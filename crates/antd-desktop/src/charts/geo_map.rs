//! Native GPU offline vector maps ([`ChoroplethMap`] & [`GeoScatterMap`]) aligned with
//! `@ant-design/maps`. Powered by embedded quantized Natural Earth 110m (175 countries, Taiwan
//! merged into `CN`) and China DataV GeoAtlas (34 provinces + separate `100000_JD` South China Sea
//! inset), pre-triangulated `rune::Area` caches (`OnceLock`, zero `thread_local!`), 3-layer
//! decoupled rendering (cached opaque-stroke basemap + `LiveShape` overlay + decoupled `Live`
//! tooltip), `16x8` spatial grid hit testing, projection/classify/palette/label controls,
//! cursor-centered wheel zoom, drag pan with `Escape` rollback, and strict `0-FPS` idle by default.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{hex, mix};
use rune::{
    Color, Cursor, Drag, DragHandler, El, Icon, LineCap, Live, LiveShape, LoopSpec, Phase,
    PointerEvent, PointerHandler, Shadow, Shape, StateAccess, TextStyle, Tx, TxHandler, WheelEvent,
    WheelHandler, canvas_live, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, build_chip_button, paint_disc, paint_ring_stroke,
};
use super::plot_kit::{
    ChartAnimate, build_persistent_live_tooltip_card, chart_enter_progress,
};
use super::geo_data::{GeoMapData, GeoRegionScope, match_datum, normalize_lookup_key};
use super::geo_projection::{
    MapProjection, MapViewportTransform, ProjectedMapCache, ScsInsetCache, aabb_intersects,
};
use super::theme::{
    ChartColorScale, chart_surface, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::{ChartsLocale, DesktopLocale};

const ZOOM_BTN_STEP: f32 = 1.25;
const LEGEND_BAR_W: f32 = 220.0;
const CHORO_TIP_W: f32 = 204.0;
const CHORO_TIP_H: f32 = 98.0;
const SCATTER_PT_TIP_W: f32 = 196.0;
const SCATTER_PT_TIP_H: f32 = 82.0;
const SCATTER_LINE_TIP_W: f32 = 186.0;
const SCATTER_LINE_TIP_H: f32 = 70.0;

/// Choropleth classification mode aligned with `@ant-design/maps`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum GeoClassifyMode {
    /// Continuous linear normalization between dataset min and max.
    #[default]
    Linear,
    /// Five equal-count quantile bins computed from finite dataset values.
    Quantile,
    /// Explicit ascending threshold breakpoints splitting values into `breaks.len() + 1` bins.
    Threshold(Vec<f64>),
}

impl GeoClassifyMode {
    fn tag(&self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Quantile => 1,
            Self::Threshold(_) => 2,
        }
    }

    fn fingerprint(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.tag().hash(&mut h);
        if let Self::Threshold(breaks) = self {
            breaks.len().hash(&mut h);
            for &b in breaks {
                normalize_f64(b).to_bits().hash(&mut h);
            }
        }
        h.finish()
    }
}

/// Calibrated Light/Dark sequential color ramps for [`ChoroplethMap`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GeoColorRamp {
    #[default]
    AntBlue,
    Viridis,
    Warm,
    Teal,
}

impl GeoColorRamp {
    /// Returns all built-in choropleth color ramps in display order.
    pub const fn all() -> [Self; 4] {
        [Self::AntBlue, Self::Viridis, Self::Warm, Self::Teal]
    }

    /// Maps normalized value `t` in `0.0..=1.0` to a calibrated Light/Dark 5-stop sRGB color.
    pub fn sample(self, t_raw: f32, dark: bool) -> Color {
        let t = if t_raw.is_finite() {
            t_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match (self, dark) {
            (Self::AntBlue, false) => ramp5(
                t,
                [
                    hex(0xDCEEFF),
                    hex(0x91CAFF),
                    hex(0x4096FF),
                    hex(0x1677FF),
                    hex(0x003EB3),
                ],
            ),
            (Self::AntBlue, true) => ramp5(
                t,
                [
                    hex(0x152B47),
                    hex(0x164C8C),
                    hex(0x1E72D4),
                    hex(0x459BFF),
                    hex(0x99CEFF),
                ],
            ),
            (Self::Viridis, false) => ramp5(
                t,
                [
                    hex(0x440154),
                    hex(0x3B528B),
                    hex(0x21918C),
                    hex(0x5EC962),
                    hex(0xFDE725),
                ],
            ),
            (Self::Viridis, true) => ramp5(
                t,
                [
                    hex(0x2D1040),
                    hex(0x2F669E),
                    hex(0x22A884),
                    hex(0x7AD151),
                    hex(0xFDE725),
                ],
            ),
            (Self::Warm, false) => ramp5(
                t,
                [
                    hex(0xFFF7E6),
                    hex(0xFFD591),
                    hex(0xFA8C16),
                    hex(0xF5222D),
                    hex(0x820014),
                ],
            ),
            (Self::Warm, true) => ramp5(
                t,
                [
                    hex(0x2B1E11),
                    hex(0x613400),
                    hex(0xD46B08),
                    hex(0xFF7875),
                    hex(0xFFC069),
                ],
            ),
            (Self::Teal, false) => ramp5(
                t,
                [
                    hex(0xE6FFFB),
                    hex(0x87E8DE),
                    hex(0x36CFC9),
                    hex(0x08979C),
                    hex(0x00474F),
                ],
            ),
            (Self::Teal, true) => ramp5(
                t,
                [
                    hex(0x112123),
                    hex(0x11494A),
                    hex(0x13C2C2),
                    hex(0x5CDBD3),
                    hex(0xB5F5EC),
                ],
            ),
        }
    }

    fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::AntBlue, true) => "蓝",
            (Self::AntBlue, false) => "Blue",
            (Self::Viridis, true) => "翠紫",
            (Self::Viridis, false) => "Viridis",
            (Self::Warm, true) => "暖橙",
            (Self::Warm, false) => "Warm",
            (Self::Teal, true) => "青绿",
            (Self::Teal, false) => "Teal",
        }
    }
}

#[derive(Clone, Copy)]
enum ActiveRamp {
    Ramp(GeoColorRamp),
    Scale(ChartColorScale),
}

impl ActiveRamp {
    fn sample(self, t: f32, dark: bool) -> Color {
        match self {
            Self::Ramp(r) => r.sample(t, dark),
            Self::Scale(s) => s.sample(t, dark),
        }
    }

    fn fingerprint(self) -> u64 {
        let mut h = DefaultHasher::new();
        match self {
            Self::Ramp(r) => {
                0u8.hash(&mut h);
                r.hash(&mut h);
            }
            Self::Scale(s) => {
                1u8.hash(&mut h);
                s.hash(&mut h);
            }
        }
        h.finish()
    }
}

#[inline]
fn ramp5(t: f32, stops: [Color; 5]) -> Color {
    let seg = (t.clamp(0.0, 1.0) * 4.0).min(3.9999);
    let idx = seg.floor() as usize;
    let local_t = seg - idx as f32;
    mix(stops[idx + 1], stops[idx], local_t)
}

#[inline]
fn opaque_over(fg: Color, bg: Color) -> Color {
    Color {
        a: 1.0,
        ..alpha_over(fg, bg)
    }
}

#[inline]
fn normalize_f64(v: f64) -> f64 {
    if !v.is_finite() || v.abs() < 1e-12 {
        0.0
    } else {
        v
    }
}

/// Choropleth region value binding (`code` matches ISO-2, ISO-3, 6-digit China adcode,
/// Chinese province name/short name, or English name).
#[derive(Clone, Debug)]
pub struct GeoRegionDatum {
    pub code: String,
    pub name: Option<String>,
    pub value: f64,
}

impl GeoRegionDatum {
    pub fn new(code: impl Into<String>, value: f64) -> Self {
        Self {
            code: code.into(),
            name: None,
            value,
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Event emitted when a region is clicked/selected on [`ChoroplethMap`].
#[derive(Clone, Debug, PartialEq)]
pub struct GeoRegionSelectEvent {
    pub code: String,
    pub alt_code: String,
    pub name_en: String,
    pub name_zh: String,
    pub value: Option<f64>,
}

/// Type-erased callback invoked when a region is selected on [`ChoroplethMap`].
pub type GeoRegionSelectFn = Rc<dyn Fn(StateAccess<'_>, GeoRegionSelectEvent, &mut Tx)>;

/// Scatter city/hub bubble placed by `(lon, lat)` degrees on [`GeoScatterMap`].
#[derive(Clone, Debug)]
pub struct GeoPointDatum {
    pub id: String,
    pub label: String,
    pub lon: f32,
    pub lat: f32,
    pub value: f64,
    pub color: Option<Color>,
}

impl GeoPointDatum {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        lon: f32,
        lat: f32,
        value: f64,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            lon,
            lat,
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Curved arc fly-line rendered between two `(lon, lat)` coordinates on [`GeoScatterMap`].
#[derive(Clone, Debug)]
pub struct GeoFlyLine {
    pub from_lon: f32,
    pub from_lat: f32,
    pub to_lon: f32,
    pub to_lat: f32,
    pub label: Option<String>,
    pub value: Option<f64>,
    pub color: Option<Color>,
}

impl GeoFlyLine {
    pub fn new(from_lon: f32, from_lat: f32, to_lon: f32, to_lat: f32) -> Self {
        Self {
            from_lon,
            from_lat,
            to_lon,
            to_lat,
            label: None,
            value: None,
            color: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = Some(value);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Debug)]
struct GeoMapUiState {
    scope_override: Option<GeoRegionScope>,
    proj_override: Option<MapProjection>,
    classify_override: Option<GeoClassifyMode>,
    ramp_override: Option<GeoColorRamp>,
    labels_override: Option<bool>,
    animated_override: Option<bool>,
    zoom: f32,
    pan_snapshot: [f32; 2],
    hover_code: Option<String>,
    hover_pt: Option<String>,
    hover_line: Option<usize>,
    selected_code: Option<String>,
    measured_w: f32,
}

impl Default for GeoMapUiState {
    fn default() -> Self {
        Self {
            scope_override: None,
            proj_override: None,
            classify_override: None,
            ramp_override: None,
            labels_override: None,
            animated_override: None,
            zoom: 1.0,
            pan_snapshot: [0.0, 0.0],
            hover_code: None,
            hover_pt: None,
            hover_line: None,
            selected_code: None,
            measured_w: 640.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BasemapCacheKey {
    scope: GeoRegionScope,
    proj: MapProjection,
    dark: bool,
    color_key: u64,
    classify_key: u64,
    data_fp: u64,
    cw_q: i32,
    ch_q: i32,
    zoom_octave: i32,
    pan_bucket: [i32; 2],
    custom_ptr: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ScsCacheKey {
    scope: GeoRegionScope,
    proj: MapProjection,
    dark: bool,
    color_key: u64,
    classify_key: u64,
    data_fp: u64,
    plot_h_q: i32,
}

#[derive(Clone)]
struct CachedBasemap {
    key: BasemapCacheKey,
    shape: Shape,
    fills: Arc<Vec<Color>>,
}

#[derive(Clone)]
struct CachedScsInset {
    key: ScsCacheKey,
    shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OverlaySyncKey {
    basemap_key: BasemapCacheKey,
    hover_idx: Option<usize>,
    select_idx: Option<usize>,
    ratio_q: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScatterOverlaySyncKey {
    scope: GeoRegionScope,
    proj: MapProjection,
    dark: bool,
    cw_q: i32,
    ch_q: i32,
    zoom_q: i32,
    pan_q: [i32; 2],
    hover_pt: Option<String>,
    hover_line: Option<usize>,
    data_fp: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DotOverlaySyncKey {
    scope: GeoRegionScope,
    proj: MapProjection,
    dark: bool,
    color_key: u64,
    cw_q: i32,
    ch_q: i32,
    zoom_q: i32,
    pan_q: [i32; 2],
    hover_pt: Option<String>,
    select_pt: Option<String>,
    min_r_q: i32,
    max_r_q: i32,
    data_fp: u64,
}

struct GeoRuntimeMirror {
    zoom: f32,
    pan: [f32; 2],
    baked_zoom: f32,
    baked_pan: [f32; 2],
    last_live_ratio: f32,
    last_live_offset: [f32; 2],
    measured_w: f32,
    hover_idx: Option<usize>,
    hover_code: Option<String>,
    hover_pt: Option<String>,
    hover_line: Option<usize>,
    select_idx: Option<usize>,
    select_pt: Option<String>,
    had_tip: bool,
    last_tip: Option<(String, Vec<ChartTooltipRow>)>,
    choro_overlay_key: Option<OverlaySyncKey>,
    scatter_overlay_key: Option<ScatterOverlaySyncKey>,
    dot_overlay_key: Option<DotOverlaySyncKey>,
}

impl Default for GeoRuntimeMirror {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: [0.0, 0.0],
            baked_zoom: 1.0,
            baked_pan: [0.0, 0.0],
            last_live_ratio: 1.0,
            last_live_offset: [0.0, 0.0],
            measured_w: 640.0,
            hover_idx: None,
            hover_code: None,
            hover_pt: None,
            hover_line: None,
            select_idx: None,
            select_pt: None,
            had_tip: false,
            last_tip: None,
            choro_overlay_key: None,
            scatter_overlay_key: None,
            dot_overlay_key: None,
        }
    }
}

#[derive(Clone)]
struct GeoLiveHandles {
    live_pan: Live<[f32; 2]>,
    live_zoom_ratio: Live<f32>,
    live_tip_offset: Live<[f32; 2]>,
    live_tip_opacity: Live<f32>,
    live_overlay: LiveShape,
    mirror: Rc<RefCell<GeoRuntimeMirror>>,
}

impl Default for GeoLiveHandles {
    fn default() -> Self {
        Self {
            live_pan: Live::new([0.0, 0.0]),
            live_zoom_ratio: Live::new(1.0),
            live_tip_offset: Live::new([8.0, 8.0]),
            live_tip_opacity: Live::new(0.0),
            live_overlay: LiveShape::default(),
            mirror: Rc::new(RefCell::new(GeoRuntimeMirror::default())),
        }
    }
}

/// Semantic sub-parts exposed by [`ChoroplethMap`] and [`GeoScatterMap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GeoMapPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

/// Cartographic palette calibrated for Light and Dark themes.
/// Every stroke color is pre-blended to fully opaque (`a = 1.0`) so Rune's `push_shape_culled`
/// stays on the zero-triangulation `KIND_SEGMENT` fast path across all borders and graticules.
#[derive(Clone, Copy, Debug)]
struct MapPalette {
    ocean: Color,
    inset_ocean: Color,
    neatline: Color,
    graticule: Color,
    inset_graticule: Color,
    neutral_land: Color,
    border: Color,
    hover_border: Color,
    select_border: Color,
    dash_line: Color,
    island_fill: Color,
    panel_bg: Color,
    fly_halo_bg: Color,
}

impl MapPalette {
    fn from_theme(theme: &AntTheme) -> Self {
        if theme.dark {
            let ocean = hex(0x0D1520);
            let inset_ocean = hex(0x0A111B);
            let neutral_land = hex(0x1D293A);
            Self {
                ocean,
                inset_ocean,
                neatline: hex(0x283A52),
                graticule: opaque_over(hex(0x3B5373).alpha(0.28), ocean),
                inset_graticule: opaque_over(hex(0x3B5373).alpha(0.28), inset_ocean),
                neutral_land,
                border: ocean,
                hover_border: hex(0xFAAD14),
                select_border: opaque_over(theme.primary.hover, neutral_land),
                dash_line: hex(0xE07A80),
                island_fill: hex(0x314562),
                panel_bg: hex(0x172130),
                fly_halo_bg: mix(neutral_land, ocean, 0.5),
            }
        } else {
            let ocean = hex(0xEFF4F9);
            let inset_ocean = hex(0xE8F0F7);
            let neutral_land = hex(0xE6ECF2);
            Self {
                ocean,
                inset_ocean,
                neatline: hex(0xB8CBE0),
                graticule: opaque_over(hex(0x94AEC9).alpha(0.28), ocean),
                inset_graticule: opaque_over(hex(0x94AEC9).alpha(0.28), inset_ocean),
                neutral_land,
                border: opaque_over(Color::WHITE, neutral_land),
                hover_border: hex(0x003EB3),
                select_border: opaque_over(theme.primary.base, neutral_land),
                dash_line: hex(0xCF464E),
                island_fill: hex(0xCBD7E6),
                panel_bg: hex(0xFFFFFF),
                fly_halo_bg: mix(neutral_land, ocean, 0.5),
            }
        }
    }
}

/// Placed collision-free label box produced by [`place_region_labels`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedLabel {
    pub idx: usize,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Offline vector regional choropleth map (`@ant-design/maps` `Choropleth`) with 3-layer decoupled
/// rendering, Natural Earth / AlbersChina / Mercator / Equirectangular projections, classification
/// modes (`Linear` / `Quantile` / `Threshold`), calibrated Light/Dark color ramps, collision-free
/// region labels, South China Sea inset, smooth/stepped legend with hover marker, cursor-centered
/// wheel zoom (`0.8×..8.0×`), drag pan with `Escape` rollback, and click selection. Strict `0-FPS` idle.
pub struct ChoroplethMap {
    key: String,
    title: Option<String>,
    scope: Option<GeoRegionScope>,
    default_scope: GeoRegionScope,
    projection: Option<MapProjection>,
    custom_map: Option<Arc<GeoMapData>>,
    custom_data: Vec<GeoRegionDatum>,
    show_scope_toggle: bool,
    show_projection_toggle: bool,
    classify_mode: Option<GeoClassifyMode>,
    show_classify_toggle: bool,
    color_ramp: Option<GeoColorRamp>,
    show_palette_toggle: bool,
    show_labels: Option<bool>,
    show_labels_toggle: bool,
    world_data: Vec<GeoRegionDatum>,
    china_data: Vec<GeoRegionDatum>,
    selected: Option<String>,
    on_select: Option<GeoRegionSelectFn>,
    scale: Option<ChartColorScale>,
    height: f32,
    unit: String,
    decimals: usize,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<GeoMapPart>,
}

impl ChoroplethMap {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            scope: None,
            default_scope: GeoRegionScope::World,
            projection: None,
            custom_map: None,
            custom_data: Vec::new(),
            show_scope_toggle: true,
            show_projection_toggle: false,
            classify_mode: None,
            show_classify_toggle: false,
            color_ramp: None,
            show_palette_toggle: false,
            show_labels: None,
            show_labels_toggle: false,
            world_data: Vec::new(),
            china_data: Vec::new(),
            selected: None,
            on_select: None,
            scale: None,
            height: 360.0,
            unit: String::new(),
            decimals: 0,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn scope(mut self, scope: GeoRegionScope) -> Self {
        self.scope = Some(scope);
        self
    }

    pub fn default_scope(mut self, scope: GeoRegionScope) -> Self {
        self.default_scope = scope;
        self
    }

    pub fn projection(mut self, projection: MapProjection) -> Self {
        self.projection = Some(projection);
        self
    }

    pub fn show_projection_toggle(mut self, show: bool) -> Self {
        self.show_projection_toggle = show;
        self
    }

    pub fn classify_mode(mut self, mode: GeoClassifyMode) -> Self {
        self.classify_mode = Some(mode);
        self
    }

    pub fn show_classify_toggle(mut self, show: bool) -> Self {
        self.show_classify_toggle = show;
        self
    }

    pub fn color_ramp(mut self, ramp: GeoColorRamp) -> Self {
        self.color_ramp = Some(ramp);
        self
    }

    pub fn show_palette_toggle(mut self, show: bool) -> Self {
        self.show_palette_toggle = show;
        self
    }

    pub fn show_labels(mut self, show: bool) -> Self {
        self.show_labels = Some(show);
        self
    }

    pub fn show_labels_toggle(mut self, show: bool) -> Self {
        self.show_labels_toggle = show;
        self
    }

    pub fn custom_map(mut self, map: Arc<GeoMapData>) -> Self {
        self.custom_map = Some(map);
        self
    }

    pub fn custom_data(mut self, data: Vec<GeoRegionDatum>) -> Self {
        self.custom_data = data;
        self
    }

    pub fn show_scope_toggle(mut self, show: bool) -> Self {
        self.show_scope_toggle = show;
        self
    }

    pub fn world_data(mut self, data: Vec<GeoRegionDatum>) -> Self {
        self.world_data = data;
        self
    }

    pub fn china_data(mut self, data: Vec<GeoRegionDatum>) -> Self {
        self.china_data = data;
        self
    }

    pub fn selected(mut self, code: impl Into<String>) -> Self {
        self.selected = Some(code.into());
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, GeoRegionSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn on_select_any(mut self, f: GeoRegionSelectFn) -> Self {
        self.on_select = Some(f);
        self
    }

    pub fn scale(mut self, scale: ChartColorScale) -> Self {
        self.scale = Some(scale);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(180.0);
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<GeoMapPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope_id = cx.scope().to_owned();
        let ui = store
            .get::<GeoMapUiState>(&scope_id, &self.key)
            .unwrap_or_default();
        let handles =
            store.get_or_insert_with::<GeoLiveHandles>(&scope_id, &self.key, GeoLiveHandles::default);

        let is_custom = self.custom_map.is_some();
        let ctrl_scope = self.scope.is_some();
        let ctrl_proj = self.projection.is_some();
        let ctrl_classify = self.classify_mode.is_some();
        let ctrl_ramp = self.color_ramp.is_some();
        let ctrl_labels = self.show_labels.is_some();
        let active_scope = self
            .scope
            .unwrap_or_else(|| ui.scope_override.unwrap_or(self.default_scope));
        let proj = self.projection.unwrap_or_else(|| {
            ui.proj_override
                .filter(|p| is_custom || is_valid_projection_for_scope(*p, active_scope))
                .unwrap_or_else(|| {
                    if is_custom {
                        MapProjection::Equirectangular
                    } else {
                        MapProjection::default_for(active_scope)
                    }
                })
        });

        let custom_ptr = self
            .custom_map
            .as_ref()
            .map_or(0, |arc| Arc::as_ptr(arc) as usize);
        let cache: Arc<ProjectedMapCache> = if let Some(custom) = &self.custom_map {
            Arc::new(ProjectedMapCache::build(custom, proj, false))
        } else {
            Arc::clone(ProjectedMapCache::builtin(active_scope, proj))
        };

        let bg = chart_surface(theme);
        let pal = MapPalette::from_theme(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let data: &[GeoRegionDatum] = if is_custom && !self.custom_data.is_empty() {
            &self.custom_data
        } else if active_scope == GeoRegionScope::World {
            &self.world_data
        } else {
            &self.china_data
        };
        let lookup = build_region_lookup(data);
        let (lo, hi, total_val, sorted_vals) = compute_value_stats(data);
        let default_breaks = compute_default_thresholds(&sorted_vals);

        let active_classify = self
            .classify_mode
            .clone()
            .or_else(|| ui.classify_override.clone())
            .unwrap_or(GeoClassifyMode::Linear);
        let resolved_classify = match &active_classify {
            GeoClassifyMode::Threshold(b) if b.is_empty() => {
                GeoClassifyMode::Threshold(default_breaks.clone())
            }
            other => other.clone(),
        };
        let active_ramp = if let Some(r) = self.color_ramp {
            ActiveRamp::Ramp(r)
        } else if let Some(r) = ui.ramp_override {
            ActiveRamp::Ramp(r)
        } else if let Some(s) = self.scale {
            ActiveRamp::Scale(s)
        } else {
            ActiveRamp::Ramp(GeoColorRamp::AntBlue)
        };
        let active_ramp_enum = match active_ramp {
            ActiveRamp::Ramp(r) => Some(r),
            ActiveRamp::Scale(_) => None,
        };
        let labels_on = self
            .show_labels
            .unwrap_or_else(|| ui.labels_override.unwrap_or(false));

        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            640.0
        };
        let plot_h = self.height;
        let (pad_x, pad_y) = if !is_custom && active_scope == GeoRegionScope::China {
            (18.0, 14.0)
        } else {
            (12.0, 12.0)
        };

        let cur_zoom = ui.zoom.clamp(0.8, 8.0);
        let (zoom_octave, baked_zoom) = zoom_octave_base(cur_zoom);
        let (pan_bucket, baked_pan) = compute_pan_bucket(ui.pan_snapshot, plot_w, plot_h, baked_zoom);
        let data_fp = hash_region_data(data);
        let color_key = active_ramp.fingerprint();
        let classify_key = resolved_classify.fingerprint();
        let cw_q = (plot_w * 0.5).round() as i32;
        let ch_q = (plot_h * 0.5).round() as i32;

        let basemap_key = BasemapCacheKey {
            scope: active_scope,
            proj,
            dark: theme.dark,
            color_key,
            classify_key,
            data_fp,
            cw_q,
            ch_q,
            zoom_octave,
            pan_bucket,
            custom_ptr,
        };

        // Keep `CachedBasemap` entry alive in `WidgetStore` even when `cx.memo` hits cache.
        let mut cached_fills_opt: Option<Arc<Vec<Color>>> = store.read_with::<CachedBasemap, _>(
            &scope_id,
            &self.key,
            |entry| {
                if entry.key == basemap_key {
                    Some(Arc::clone(&entry.fills))
                } else {
                    None
                }
            },
        ).flatten();

        // Layer 1: Cached Static Basemap `Shape` in `WidgetStore` + `cx.memo` keyed WITHOUT
        // `hover_code`, `hover_pos`, `selected_code`, `pan`, or fine `zoom`.
        let cache_l1 = Arc::clone(&cache);
        let basemap_key_l1 = basemap_key.clone();
        let store_l1 = store.clone();
        let scope_l1 = scope_id.clone();
        let key_l1 = self.key.clone();
        let sorted_l1 = sorted_vals.clone();
        let classify_l1 = resolved_classify.clone();
        let lookup_l1 = &lookup;
        let layer1 = cx
            .with_scope(&self.key)
            .memo("basemap", basemap_key.clone(), |_| {
                let shape = store_l1
                    .read_with::<CachedBasemap, _>(&scope_l1, &key_l1, |entry| {
                        (entry.key == basemap_key_l1).then(|| entry.shape.clone())
                    })
                    .flatten()
                    .unwrap_or_else(|| {
                        let fills: Vec<Color> = cache_l1
                            .features
                            .iter()
                            .map(|feat| {
                                match_datum(
                                    &feat.code,
                                    &feat.alt_code,
                                    &feat.name_zh,
                                    &feat.name_en,
                                    lookup_l1,
                                )
                                .map_or(pal.neutral_land, |d| {
                                    let t = classify_value(d.value, lo, hi, &sorted_l1, &classify_l1);
                                    active_ramp.sample(t, theme.dark)
                                })
                            })
                            .collect();
                        let fills_arc = Arc::new(fills);
                        let built = build_choropleth_basemap_shape(
                            &cache_l1,
                            &fills_arc,
                            plot_w,
                            plot_h,
                            pad_x,
                            pad_y,
                            baked_zoom,
                            baked_pan,
                            pal,
                        );
                        store_l1.set_silent(
                            &scope_l1,
                            &key_l1,
                            CachedBasemap {
                                key: basemap_key_l1.clone(),
                                shape: built.clone(),
                                fills: fills_arc,
                            },
                        );
                        built
                    });
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape)
            });

        // Ensure fills arc is available for O(1) hover coloring & SCS inset even on cold first pass.
        if cached_fills_opt.is_none() {
            cached_fills_opt = store
                .read_with::<CachedBasemap, _>(&scope_id, &self.key, |entry| {
                    (entry.key == basemap_key).then(|| Arc::clone(&entry.fills))
                })
                .flatten();
        }
        let feature_fills: Arc<Vec<Color>> = cached_fills_opt.unwrap_or_else(|| {
            Arc::new(
                cache
                    .features
                    .iter()
                    .map(|feat| {
                        match_datum(
                            &feat.code,
                            &feat.alt_code,
                            &feat.name_zh,
                            &feat.name_en,
                            &lookup,
                        )
                        .map_or(pal.neutral_land, |d| {
                            let t = classify_value(d.value, lo, hi, &sorted_vals, &resolved_classify);
                            active_ramp.sample(t, theme.dark)
                        })
                    })
                    .collect(),
            )
        });

        let active_selected = self.selected.as_deref().or(ui.selected_code.as_deref());
        let mut hover_idx: Option<usize> = None;
        let mut select_idx: Option<usize> = None;
        let mut hover_datum: Option<&GeoRegionDatum> = None;
        for (idx, feat) in cache.features.iter().enumerate() {
            if ui.hover_code.as_deref() == Some(feat.code.as_str()) {
                hover_idx = Some(idx);
                hover_datum = match_datum(
                    &feat.code,
                    &feat.alt_code,
                    &feat.name_zh,
                    &feat.name_en,
                    &lookup,
                );
            }
            if active_selected == Some(feat.code.as_str()) {
                select_idx = Some(idx);
            }
        }

        // Sync runtime mirror & GPU live handles without bumping `WidgetStore` rev.
        // Keep `m.pan` as the authoritative live pan so `tx.live_only()` drags never snap back on hover rebuilds.
        let (eff_zoom, eff_pan) = {
            let mut m = handles.mirror.borrow_mut();
            m.measured_w = plot_w;
            m.zoom = cur_zoom;
            m.baked_zoom = baked_zoom;
            m.baked_pan = baked_pan;
            m.hover_idx = hover_idx;
            m.hover_code = ui.hover_code.clone();
            m.select_idx = select_idx;
            let ez = m.zoom;
            let ep = m.pan;
            let ratio = ez / baked_zoom;
            let offset = [ep[0] - baked_pan[0] * ratio, ep[1] - baked_pan[1] * ratio];
            if (m.last_live_ratio - ratio).abs() > 1e-5 {
                handles.live_zoom_ratio.set(ratio);
                m.last_live_ratio = ratio;
            }
            if (m.last_live_offset[0] - offset[0]).abs() > 1e-4
                || (m.last_live_offset[1] - offset[1]).abs() > 1e-4
            {
                handles.live_pan.set(offset);
                m.last_live_offset = offset;
            }

            let sync_key = OverlaySyncKey {
                basemap_key: basemap_key.clone(),
                hover_idx,
                select_idx,
                ratio_q: (ratio * 20.0).round() as i32,
            };
            if m.choro_overlay_key.as_ref() != Some(&sync_key) {
                let ov = build_choropleth_overlay_shape(
                    &cache,
                    &feature_fills,
                    hover_idx,
                    select_idx,
                    plot_w,
                    plot_h,
                    pad_x,
                    pad_y,
                    baked_zoom,
                    baked_pan,
                    ratio,
                    theme.dark,
                    pal,
                );
                handles.live_overlay.set(ov);
                m.choro_overlay_key = Some(sync_key);
            }
            (ez, ep)
        };

        // Layer 2: Single Hovered + Single Selected region `LiveShape` (~20-200 verts).
        let layer2 = canvas_live(&handles.live_overlay)
            .key(format!("{}/l2-overlay", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        // Explicit transform nesting clipped by outer unscaled `plot.clip_rounded(...)`.
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let transformed_layers = enter.wrap_plot(
            &self.key,
            el().key(format!("{}/xf-pan", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .live_offset(&handles.live_pan)
                .child(
                    el().key(format!("{}/xf-zoom", self.key))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .origin(0.5, 0.5)
                        .live_scale(&handles.live_zoom_ratio)
                        .child(layer1)
                        .child(layer2),
                ),
        );

        // Prepare unscaled interactive handlers sharing the projected cache & live handles.
        let (st_wh, sc_wh, k_wh) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_dr, sc_dr, k_dr) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope_id.clone(), self.key.clone());

        let h_wh = handles.clone();
        let h_dr = handles.clone();
        let h_mv = handles.clone();
        let h_ex = handles.clone();

        let cache_dr = Arc::clone(&cache);
        let cache_mv = Arc::clone(&cache);
        let cache_ex = Arc::clone(&cache);
        let fills_dr = Arc::clone(&feature_fills);
        let fills_mv = Arc::clone(&feature_fills);
        let fills_ex = Arc::clone(&feature_fills);
        let on_sel_cb = self.on_select.clone();
        let ctrl_sel = self.selected.is_some();
        let dark = theme.dark;
        let select_meta: Vec<GeoRegionSelectEvent> = cache
            .features
            .iter()
            .map(|f| {
                let d = match_datum(&f.code, &f.alt_code, &f.name_zh, &f.name_en, &lookup);
                GeoRegionSelectEvent {
                    code: f.code.clone(),
                    alt_code: f.alt_code.clone(),
                    name_en: f.name_en.clone(),
                    name_zh: f.name_zh.clone(),
                    value: d.map(|x| x.value),
                }
            })
            .collect();

        let interactive_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .cursor(if ui.hover_pt.is_some() || ui.hover_line.is_some() {
                Cursor::Pointer
            } else {
                Cursor::Grab
            })
            .on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
                if !ev.dy.is_finite() || ev.dy.abs() <= 1e-4 {
                    return false;
                }
                let steps = ev
                    .ticks
                    .filter(|t| t.is_finite() && t.abs() > 1e-4)
                    .unwrap_or_else(|| {
                        if ev.dy.abs() >= 40.0 {
                            ev.dy / 120.0
                        } else {
                            ev.dy / 60.0
                        }
                    })
                    .clamp(-3.0, 3.0);
                let factor = 1.15_f32.powf(steps);
                let (nz, np) = {
                    let mut m = h_wh.mirror.borrow_mut();
                    let w = m.measured_w.max(120.0);
                    let (nz, np) = MapViewportTransform::zoom_around_cursor(
                        m.zoom,
                        m.pan,
                        m.zoom * factor,
                        [ev.x, ev.y],
                        w,
                        plot_h,
                    );
                    m.zoom = nz;
                    m.pan = np;
                    let ratio = nz / m.baked_zoom.max(1e-4);
                    h_wh.live_zoom_ratio.set(ratio);
                    h_wh.live_pan.set([
                        np[0] - m.baked_pan[0] * ratio,
                        np[1] - m.baked_pan[1] * ratio,
                    ]);
                    (nz, np)
                };
                st_wh.update(&sc_wh, &k_wh, GeoMapUiState::default, |u| {
                    u.zoom = nz;
                    u.pan_snapshot = np;
                });
                tx.instant();
                true
            }))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                match d.phase {
                    Phase::Down => {
                        let cur_pan = h_dr.mirror.borrow().pan;
                        d.set_data_rect([cur_pan[0], cur_pan[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.dx.hypot(d.dy) > 2.0 {
                            let need_rebake = {
                                let mut m = h_dr.mirror.borrow_mut();
                                let w = m.measured_w.max(120.0);
                                let next_pan = MapViewportTransform::clamp_pan(
                                    [p0x + d.dx, p0y + d.dy],
                                    w,
                                    plot_h,
                                    m.zoom,
                                );
                                m.pan = next_pan;
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    next_pan[0] - m.baked_pan[0] * ratio,
                                    next_pan[1] - m.baked_pan[1] * ratio,
                                ]);
                                if m.baked_zoom > 1.15 {
                                    let (next_bucket, _) =
                                        compute_pan_bucket(next_pan, w, plot_h, m.baked_zoom);
                                    let (cur_bucket, _) =
                                        compute_pan_bucket(m.baked_pan, w, plot_h, m.baked_zoom);
                                    next_bucket != cur_bucket
                                } else {
                                    false
                                }
                            };
                            if need_rebake {
                                let np = h_dr.mirror.borrow().pan;
                                st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                    u.pan_snapshot = np;
                                });
                                tx.instant();
                            } else {
                                tx.live_only();
                            }
                        }
                    }
                    Phase::Up => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.cancelled() {
                            {
                                let mut m = h_dr.mirror.borrow_mut();
                                m.pan = [p0x, p0y];
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    p0x - m.baked_pan[0] * ratio,
                                    p0y - m.baked_pan[1] * ratio,
                                ]);
                            }
                            st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                u.pan_snapshot = [p0x, p0y];
                            });
                            tx.instant();
                        } else if d.dx.hypot(d.dy) <= 4.0 {
                            let (hit_idx, next_sel_idx, baked_zoom, baked_pan, w, ratio) = {
                                let m = h_dr.mirror.borrow();
                                let w = m.measured_w.max(120.0);
                                let tf = MapViewportTransform::fit(
                                    cache_dr.proj_bounds,
                                    w,
                                    plot_h,
                                    pad_x,
                                    pad_y,
                                    m.zoom,
                                    m.pan,
                                );
                                let canon = tf.to_canonical([d.x, d.y]);
                                let hit = cache_dr.hit_test_canonical_fast(canon, m.hover_idx);
                                let next_sel = hit.and_then(|hi| {
                                    if ctrl_sel {
                                        m.select_idx
                                    } else if m.select_idx == Some(hi) {
                                        None
                                    } else {
                                        Some(hi)
                                    }
                                });
                                (
                                    hit,
                                    next_sel,
                                    m.baked_zoom,
                                    m.baked_pan,
                                    w,
                                    m.zoom / m.baked_zoom.max(1e-4),
                                )
                            };
                            if let Some(hi) = hit_idx {
                                let ev = select_meta[hi].clone();
                                if !ctrl_sel {
                                    let hov_idx = {
                                        let mut m = h_dr.mirror.borrow_mut();
                                        m.select_idx = next_sel_idx;
                                        m.hover_idx
                                    };
                                    h_dr.live_overlay.set(build_choropleth_overlay_shape(
                                        &cache_dr,
                                        &fills_dr,
                                        hov_idx,
                                        next_sel_idx,
                                        w,
                                        plot_h,
                                        pad_x,
                                        pad_y,
                                        baked_zoom,
                                        baked_pan,
                                        ratio,
                                        dark,
                                        pal,
                                    ));
                                    st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                        if u.selected_code.as_deref() == Some(ev.code.as_str()) {
                                            u.selected_code = None;
                                        } else {
                                            u.selected_code = Some(ev.code.clone());
                                        }
                                    });
                                }
                                if let Some(cb) = &on_sel_cb {
                                    cb(sa, ev, tx);
                                }
                            }
                        }
                    }
                }
            }))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, tx| {
                    let (changed, next_idx, next_code, w, sel_idx, baked_zoom, baked_pan, ratio) = {
                        let mut m = h_mv.mirror.borrow_mut();
                        let w = m.measured_w.max(120.0);
                        let tf = MapViewportTransform::fit(
                            cache_mv.proj_bounds,
                            w,
                            plot_h,
                            pad_x,
                            pad_y,
                            m.zoom,
                            m.pan,
                        );
                        let canon = tf.to_canonical([ev.x, ev.y]);
                        let found = cache_mv.hit_test_canonical_fast(canon, m.hover_idx);
                        let changed = found != m.hover_idx;
                        if changed {
                            m.hover_idx = found;
                            m.hover_code = found.map(|i| cache_mv.features[i].code.clone());
                            m.choro_overlay_key = None;
                        }
                        let ratio = m.zoom / m.baked_zoom.max(1e-4);
                        (
                            changed,
                            found,
                            m.hover_code.clone(),
                            w,
                            m.select_idx,
                            m.baked_zoom,
                            m.baked_pan,
                            ratio,
                        )
                    };

                    if let Some(_idx) = next_idx {
                        let (tx_px, ty_px) = place_clamped_tooltip(
                            [ev.x, ev.y],
                            w,
                            plot_h,
                            CHORO_TIP_W,
                            CHORO_TIP_H,
                        );
                        let mut m = h_mv.mirror.borrow_mut();
                        if !m.had_tip {
                            h_mv.live_tip_offset.snap([tx_px, ty_px]);
                            h_mv.live_tip_opacity.set(1.0);
                            m.had_tip = true;
                        } else {
                            h_mv.live_tip_offset.set([tx_px, ty_px]);
                            if h_mv.live_tip_opacity.get() < 0.999 {
                                h_mv.live_tip_opacity.set(1.0);
                            }
                        }
                    }

                    if !changed {
                        // Layer 3 decoupled fast path: moving inside the same region only moves
                        // the tooltip `Live<[f32; 2]>` offset — zero view rebuild, zero redraw!
                        if next_idx.is_some() {
                            tx.live_only();
                        }
                        return;
                    }

                    // Region changed: update Layer 2 LiveShape (1 hovered + 1 selected) + tooltip text.
                    h_mv.live_overlay.set(build_choropleth_overlay_shape(
                        &cache_mv,
                        &fills_mv,
                        next_idx,
                        sel_idx,
                        w,
                        plot_h,
                        pad_x,
                        pad_y,
                        baked_zoom,
                        baked_pan,
                        ratio,
                        dark,
                        pal,
                    ));
                    st_mv.update(&sc_mv, &k_mv, GeoMapUiState::default, |u| {
                        u.hover_code = next_code;
                    });
                    tx.instant();
                },
            ))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    let (had_hover, sel_idx, w, baked_zoom, baked_pan, ratio) = {
                        let mut m = h_ex.mirror.borrow_mut();
                        let had = m.hover_idx.take().is_some() || m.hover_code.take().is_some();
                        m.had_tip = false;
                        if had {
                            m.choro_overlay_key = None;
                        }
                        (
                            had,
                            m.select_idx,
                            m.measured_w.max(120.0),
                            m.baked_zoom,
                            m.baked_pan,
                            m.zoom / m.baked_zoom.max(1e-4),
                        )
                    };
                    if had_hover {
                        h_ex.live_tip_opacity.set(0.0);
                        h_ex.live_overlay.set(build_choropleth_overlay_shape(
                            &cache_ex,
                            &fills_ex,
                            None,
                            sel_idx,
                            w,
                            plot_h,
                            pad_x,
                            pad_y,
                            baked_zoom,
                            baked_pan,
                            ratio,
                            dark,
                            pal,
                        ));
                        st_ex.update(&sc_ex, &k_ex, GeoMapUiState::default, |u| {
                            u.hover_code = None;
                        });
                        tx.instant();
                    }
                }
            });

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(theme.border_radius)
            .fill(if cache.globe_outline.is_some() {
                if theme.dark {
                    hex(0x09101A)
                } else {
                    hex(0xF8FAFC)
                }
            } else {
                pal.ocean
            })
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<GeoMapUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, GeoMapUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(transformed_layers)
            .child(interactive_layer);

        // Collision-free screen-space region labels overlay (unscaled crisp typography).
        if labels_on {
            let vp = MapViewportTransform::fit(
                cache.proj_bounds,
                plot_w,
                plot_h,
                pad_x,
                pad_y,
                eff_zoom,
                eff_pan,
            );
            let candidates: Vec<(usize, String, [f32; 2], f64)> = cache
                .features
                .iter()
                .enumerate()
                .filter_map(|(idx, feat)| {
                    let s = vp.to_screen(feat.center);
                    if s[0] < -20.0 || s[0] > plot_w + 20.0 || s[1] < -12.0 || s[1] > plot_h + 12.0 {
                        return None;
                    }
                    let datum = match_datum(
                        &feat.code,
                        &feat.alt_code,
                        &feat.name_zh,
                        &feat.name_en,
                        &lookup,
                    );
                    let area_prio = (feat.aabb[1] - feat.aabb[0]) * (feat.aabb[3] - feat.aabb[2]);
                    let priority = datum.map_or(area_prio as f64 * 0.01, |d| d.value + 100.0);
                    let label = short_region_label(feat, active_scope, is_zh);
                    (!label.is_empty()).then_some((idx, label, s, priority))
                })
                .collect();
            let placed = place_region_labels(&candidates, [0.0, 0.0, plot_w, plot_h], 9.5, 42);
            let lbl_bg = opaque_over(pal.panel_bg.alpha(0.84), pal.ocean);
            let lbl_fg = ensure_chart_aa_contrast(theme.color_text, lbl_bg, theme.dark);
            let mut label_layer = el()
                .key(format!("{}/labels", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert();
            for item in placed {
                label_layer = label_layer.child(
                    el().key(format!("{}/lbl-{}", self.key, item.idx))
                        .pin(Some(item.x), Some(item.y), None, None)
                        .px(3.0)
                        .py(1.0)
                        .radius(2.0)
                        .fill(lbl_bg)
                        .child(
                            text(item.text)
                                .font(TextStyle::new(9.5, 500.0).lh(11.0))
                                .color(lbl_fg),
                        ),
                );
            }
            plot = plot.child(label_layer);
        }

        // Cached South China Sea (`南海诸岛`) inset box on China scope.
        if let Some(inset) = &cache.scs_inset {
            let scs_key = ScsCacheKey {
                scope: active_scope,
                proj,
                dark: theme.dark,
                color_key,
                classify_key,
                data_fp,
                plot_h_q: plot_h.round() as i32,
            };
            plot = plot.child(build_scs_inset_cached(
                &self.key,
                inset,
                &cache,
                Some(&feature_fills),
                plot_h,
                pal,
                loc,
                theme,
                scs_key,
                &store,
                &scope_id,
                cx,
            ));
        }

        // Bottom-left floating monochrome SVG zoom controls pill.
        plot = plot.child(build_zoom_toolbar(
            &self.key,
            eff_zoom,
            plot_h,
            &store,
            &scope_id,
            &handles,
            pal,
            loc,
            theme,
            cx,
        ));

        // Layer 3: Always-mounted unclipped persistent hover tooltip moved via `live_offset` + `live_opacity`.
        let tip_content = if let Some(idx) = hover_idx {
            let feat = &cache.features[idx];
            let title = hover_datum
                .and_then(|d| d.name.clone())
                .unwrap_or_else(|| format_bilingual_name(&feat.name_zh, &feat.name_en, is_zh));
            let swatch = hover_datum.map(|d| {
                let t = classify_value(d.value, lo, hi, &sorted_vals, &resolved_classify);
                active_ramp.sample(t, theme.dark)
            });
            let code_label = if feat.alt_code.is_empty() {
                feat.code.clone()
            } else {
                format!("{} · {}", feat.code, feat.alt_code)
            };
            let mut rows = vec![ChartTooltipRow::new("ID", code_label, None)];
            if let Some(d) = hover_datum {
                rows.push(ChartTooltipRow::new(
                    loc.actual.clone(),
                    format!("{}{}", format_chart_number(d.value, self.decimals), self.unit),
                    swatch,
                ));
                if total_val > 0.0 {
                    let pct = (d.value / total_val * 100.0).clamp(0.0, 100.0);
                    rows.push(ChartTooltipRow::new(
                        loc.share.clone(),
                        format!("{pct:.1}%"),
                        None,
                    ));
                }
            } else {
                rows.push(ChartTooltipRow::new(
                    loc.actual.clone(),
                    loc.no_data.clone(),
                    Some(pal.neutral_land),
                ));
            }
            let content = (title, rows);
            handles.mirror.borrow_mut().last_tip = Some(content.clone());
            Some(content)
        } else {
            handles.mirror.borrow().last_tip.clone()
        };
        let tip = self.parts.apply_part(
            GeoMapPart::Tooltip,
            build_persistent_live_tooltip_card(
                &self.key,
                tip_content,
                &handles.live_tip_offset,
                &handles.live_tip_opacity,
                theme,
            ),
            theme,
        );
        let plot = self.parts.apply_part(GeoMapPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .child(plot)
            .child(tip);

        let header = build_map_header(
            &self.key,
            self.title,
            active_scope,
            ctrl_scope,
            self.show_scope_toggle && !is_custom,
            proj,
            ctrl_proj,
            self.show_projection_toggle && !is_custom,
            Some((&resolved_classify, ctrl_classify, self.show_classify_toggle, &default_breaks)),
            Some((active_ramp_enum, ctrl_ramp, self.show_palette_toggle)),
            self.show_labels_toggle,
            labels_on,
            ctrl_labels,
            false,
            false,
            false,
            None,
            &store,
            &scope_id,
            &handles,
            loc,
            is_zh,
            theme,
        );
        let header = self.parts.apply_part(GeoMapPart::Header, header, theme);

        // Continuous (Linear) or stepped (Quantile/Threshold) legend bar with live hover pointer.
        let hover_t = hover_datum
            .map(|d| classify_value(d.value, lo, hi, &sorted_vals, &resolved_classify));
        let legend = build_choropleth_legend(
            hover_t,
            active_ramp,
            &resolved_classify,
            lo,
            hi,
            &sorted_vals,
            self.decimals,
            &self.unit,
            sec_fg,
            theme,
        );
        let legend = self.parts.apply_part(GeoMapPart::Legend, legend, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(plot_wrap)
            .child(legend);

        self.parts.apply_root(root, theme)
    }
}

/// Offline vector scatter + curved Bezier fly-line map (`@ant-design/maps` `DotMap` / `LineMap`)
/// with 3-layer separation: Layer 1 (cached opaque-stroke basemap + `cx.memo`), Layer 2
/// (`LiveShape` fly-lines + scatter bubbles with opaque strokes), and Layer 3 (optional pulse rings,
/// zero looping elements when `animated = false`). Strict `0-FPS` idle by default.
pub struct GeoScatterMap {
    key: String,
    title: Option<String>,
    scope: Option<GeoRegionScope>,
    default_scope: GeoRegionScope,
    projection: Option<MapProjection>,
    custom_map: Option<Arc<GeoMapData>>,
    show_scope_toggle: bool,
    show_projection_toggle: bool,
    show_labels: Option<bool>,
    show_labels_toggle: bool,
    animated: Option<bool>,
    default_animated: bool,
    show_animation_toggle: bool,
    points: Vec<GeoPointDatum>,
    fly_lines: Vec<GeoFlyLine>,
    height: f32,
    unit: String,
    decimals: usize,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<GeoMapPart>,
}

impl GeoScatterMap {
    pub fn new(key: impl Into<String>, points: Vec<GeoPointDatum>) -> Self {
        Self {
            key: key.into(),
            title: None,
            scope: None,
            default_scope: GeoRegionScope::World,
            projection: None,
            custom_map: None,
            show_scope_toggle: true,
            show_projection_toggle: false,
            show_labels: None,
            show_labels_toggle: false,
            animated: None,
            default_animated: false,
            show_animation_toggle: false,
            points,
            fly_lines: Vec::new(),
            height: 360.0,
            unit: String::new(),
            decimals: 0,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn scope(mut self, scope: GeoRegionScope) -> Self {
        self.scope = Some(scope);
        self
    }

    pub fn default_scope(mut self, scope: GeoRegionScope) -> Self {
        self.default_scope = scope;
        self
    }

    pub fn projection(mut self, projection: MapProjection) -> Self {
        self.projection = Some(projection);
        self
    }

    pub fn show_projection_toggle(mut self, show: bool) -> Self {
        self.show_projection_toggle = show;
        self
    }

    pub fn show_labels(mut self, show: bool) -> Self {
        self.show_labels = Some(show);
        self
    }

    pub fn show_labels_toggle(mut self, show: bool) -> Self {
        self.show_labels_toggle = show;
        self
    }

    pub fn custom_map(mut self, map: Arc<GeoMapData>) -> Self {
        self.custom_map = Some(map);
        self
    }

    pub fn show_scope_toggle(mut self, show: bool) -> Self {
        self.show_scope_toggle = show;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = Some(animated);
        self
    }

    pub fn default_animated(mut self, animated: bool) -> Self {
        self.default_animated = animated;
        self
    }

    pub fn show_animation_toggle(mut self, show: bool) -> Self {
        self.show_animation_toggle = show;
        self
    }

    pub fn fly_lines(mut self, lines: Vec<GeoFlyLine>) -> Self {
        self.fly_lines = lines;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(180.0);
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<GeoMapPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope_id = cx.scope().to_owned();
        let ui = store
            .get::<GeoMapUiState>(&scope_id, &self.key)
            .unwrap_or_default();
        let handles =
            store.get_or_insert_with::<GeoLiveHandles>(&scope_id, &self.key, GeoLiveHandles::default);

        let is_custom = self.custom_map.is_some();
        let ctrl_scope = self.scope.is_some();
        let ctrl_proj = self.projection.is_some();
        let ctrl_labels = self.show_labels.is_some();
        let active_scope = self
            .scope
            .unwrap_or_else(|| ui.scope_override.unwrap_or(self.default_scope));
        let proj = self.projection.unwrap_or_else(|| {
            ui.proj_override
                .filter(|p| is_custom || is_valid_projection_for_scope(*p, active_scope))
                .unwrap_or_else(|| {
                    if is_custom {
                        MapProjection::Equirectangular
                    } else {
                        MapProjection::default_for(active_scope)
                    }
                })
        });
        let ctrl_anim = self.animated.is_some();
        let is_anim = self
            .animated
            .unwrap_or_else(|| ui.animated_override.unwrap_or(self.default_animated));
        let labels_on = self
            .show_labels
            .unwrap_or_else(|| ui.labels_override.unwrap_or(false));

        let custom_ptr = self
            .custom_map
            .as_ref()
            .map_or(0, |arc| Arc::as_ptr(arc) as usize);
        let cache: Arc<ProjectedMapCache> = if let Some(custom) = &self.custom_map {
            Arc::new(ProjectedMapCache::build(custom, proj, false))
        } else {
            Arc::clone(ProjectedMapCache::builtin(active_scope, proj))
        };

        let bg = chart_surface(theme);
        let pal = MapPalette::from_theme(theme);
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            640.0
        };
        let plot_h = self.height;
        let (pad_x, pad_y) = if !is_custom && active_scope == GeoRegionScope::China {
            (18.0, 14.0)
        } else {
            (12.0, 12.0)
        };

        let cur_zoom = ui.zoom.clamp(0.8, 8.0);
        let (zoom_octave, baked_zoom) = zoom_octave_base(cur_zoom);
        let (pan_bucket, baked_pan) = compute_pan_bucket(ui.pan_snapshot, plot_w, plot_h, baked_zoom);
        let cw_q = (plot_w * 0.5).round() as i32;
        let ch_q = (plot_h * 0.5).round() as i32;
        let basemap_key = BasemapCacheKey {
            scope: active_scope,
            proj,
            dark: theme.dark,
            color_key: 0x5CA7_7E00,
            classify_key: 0,
            data_fp: 0,
            cw_q,
            ch_q,
            zoom_octave,
            pan_bucket,
            custom_ptr,
        };

        // Keep `CachedBasemap` alive in `WidgetStore` even on `cx.memo` hit.
        let _ = store.read_with::<CachedBasemap, _>(&scope_id, &self.key, |_| ());

        // Layer 1: Cached neutral opaque-stroke basemap `Shape` + `cx.memo`.
        let cache_l1 = Arc::clone(&cache);
        let basemap_key_l1 = basemap_key.clone();
        let store_l1 = store.clone();
        let scope_l1 = scope_id.clone();
        let key_l1 = self.key.clone();
        let layer1 = cx
            .with_scope(&self.key)
            .memo("basemap", basemap_key.clone(), |_| {
                let shape = store_l1
                    .read_with::<CachedBasemap, _>(&scope_l1, &key_l1, |entry| {
                        (entry.key == basemap_key_l1).then(|| entry.shape.clone())
                    })
                    .flatten()
                    .unwrap_or_else(|| {
                        let fills: Arc<Vec<Color>> =
                            Arc::new(vec![pal.neutral_land; cache_l1.features.len()]);
                        let built = build_choropleth_basemap_shape(
                            &cache_l1,
                            &fills,
                            plot_w,
                            plot_h,
                            pad_x,
                            pad_y,
                            baked_zoom,
                            baked_pan,
                            pal,
                        );
                        store_l1.set_silent(
                            &scope_l1,
                            &key_l1,
                            CachedBasemap {
                                key: basemap_key_l1.clone(),
                                shape: built.clone(),
                                fills,
                            },
                        );
                        built
                    });
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape)
            });

        type FlyCanonItem = ([f32; 2], [f32; 2], Color);
        type PtCanonItem = (String, String, [f32; 2], f32, Color, f64);
        // Pre-project fly-lines and scatter bubbles once (shared by Layer 2 & hit testing).
        let fly_canon: Arc<Vec<FlyCanonItem>> = Arc::new(
            self.fly_lines
                .iter()
                .map(|fl| {
                    (
                        proj.project(fl.from_lon, fl.from_lat),
                        proj.project(fl.to_lon, fl.to_lat),
                        fl.color.unwrap_or(theme.primary.base),
                    )
                })
                .collect(),
        );
        let max_v = self
            .points
            .iter()
            .map(|p| p.value)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let pts_canon: Arc<Vec<PtCanonItem>> = Arc::new(
            self.points
                .iter()
                .map(|p| {
                    let r = 4.8 + ((p.value / max_v).clamp(0.0, 1.0) as f32).sqrt() * 10.2;
                    let c = p.color.unwrap_or(theme.warning.base);
                    (
                        p.id.clone(),
                        p.label.clone(),
                        proj.project(p.lon, p.lat),
                        r,
                        c,
                        p.value,
                    )
                })
                .collect(),
        );
        let scatter_fp = hash_scatter_data(&self.points, &self.fly_lines);

        // Sync runtime mirror & GPU live handles for basemap transform + Layer 2 overlay.
        // Keep `m.pan` as the authoritative live pan so `tx.live_only()` drags never snap back on hover rebuilds.
        let (eff_zoom, eff_pan) = {
            let mut m = handles.mirror.borrow_mut();
            m.measured_w = plot_w;
            m.zoom = cur_zoom;
            m.baked_zoom = baked_zoom;
            m.baked_pan = baked_pan;
            m.hover_pt = ui.hover_pt.clone();
            m.hover_line = ui.hover_line;
            let ez = m.zoom;
            let ep = m.pan;
            let ratio = ez / baked_zoom;
            let offset = [ep[0] - baked_pan[0] * ratio, ep[1] - baked_pan[1] * ratio];
            if (m.last_live_ratio - ratio).abs() > 1e-5 {
                handles.live_zoom_ratio.set(ratio);
                m.last_live_ratio = ratio;
            }
            if (m.last_live_offset[0] - offset[0]).abs() > 1e-4
                || (m.last_live_offset[1] - offset[1]).abs() > 1e-4
            {
                handles.live_pan.set(offset);
                m.last_live_offset = offset;
            }

            let sk = ScatterOverlaySyncKey {
                scope: active_scope,
                proj,
                dark: theme.dark,
                cw_q,
                ch_q,
                zoom_q: (ez * 100.0).round() as i32,
                pan_q: [ep[0].round() as i32, ep[1].round() as i32],
                hover_pt: ui.hover_pt.clone(),
                hover_line: ui.hover_line,
                data_fp: scatter_fp,
            };
            if m.scatter_overlay_key.as_ref() != Some(&sk) {
                let ov = build_scatter_overlay_shape(
                    &cache,
                    &fly_canon,
                    &pts_canon,
                    plot_w,
                    plot_h,
                    pad_x,
                    pad_y,
                    ez,
                    ep,
                    ui.hover_pt.as_deref(),
                    ui.hover_line,
                    pal,
                );
                handles.live_overlay.set(ov);
                m.scatter_overlay_key = Some(sk);
            }
            (ez, ep)
        };

        // Layer 1 inside live_offset + live_scale transform wrapper (unscaled clip on outer `plot`).
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let transformed_basemap = enter.wrap_plot(
            &self.key,
            el().key(format!("{}/xf-pan", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .live_offset(&handles.live_pan)
                .child(
                    el().key(format!("{}/xf-zoom", self.key))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .origin(0.5, 0.5)
                        .live_scale(&handles.live_zoom_ratio)
                        .child(layer1),
                ),
        );

        // Layer 2: Unscaled crisp `LiveShape` for fly-lines & bubbles (opaque strokes -> `KIND_SEGMENT`).
        let layer2 = canvas_live(&handles.live_overlay)
            .key(format!("{}/l2-scatter", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        let (st_wh, sc_wh, k_wh) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_dr, sc_dr, k_dr) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope_id.clone(), self.key.clone());

        let h_wh = handles.clone();
        let h_dr = handles.clone();
        let h_mv = handles.clone();
        let h_ex = handles.clone();

        let cache_dr = Arc::clone(&cache);
        let cache_mv = Arc::clone(&cache);
        let cache_ex = Arc::clone(&cache);
        let fly_dr = Arc::clone(&fly_canon);
        let fly_mv = Arc::clone(&fly_canon);
        let fly_ex = Arc::clone(&fly_canon);
        let pts_dr = Arc::clone(&pts_canon);
        let pts_mv = Arc::clone(&pts_canon);
        let pts_ex = Arc::clone(&pts_canon);

        let interactive_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .cursor(if ui.hover_pt.is_some() || ui.hover_line.is_some() {
                Cursor::Pointer
            } else {
                Cursor::Grab
            })
            .on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
                if !ev.dy.is_finite() || ev.dy.abs() <= 1e-4 {
                    return false;
                }
                let steps = ev
                    .ticks
                    .filter(|t| t.is_finite() && t.abs() > 1e-4)
                    .unwrap_or_else(|| {
                        if ev.dy.abs() >= 40.0 {
                            ev.dy / 120.0
                        } else {
                            ev.dy / 60.0
                        }
                    })
                    .clamp(-3.0, 3.0);
                let factor = 1.15_f32.powf(steps);
                let (nz, np) = {
                    let mut m = h_wh.mirror.borrow_mut();
                    let w = m.measured_w.max(120.0);
                    let (nz, np) = MapViewportTransform::zoom_around_cursor(
                        m.zoom,
                        m.pan,
                        m.zoom * factor,
                        [ev.x, ev.y],
                        w,
                        plot_h,
                    );
                    m.zoom = nz;
                    m.pan = np;
                    let ratio = nz / m.baked_zoom.max(1e-4);
                    h_wh.live_zoom_ratio.set(ratio);
                    h_wh.live_pan.set([
                        np[0] - m.baked_pan[0] * ratio,
                        np[1] - m.baked_pan[1] * ratio,
                    ]);
                    m.scatter_overlay_key = None;
                    (nz, np)
                };
                st_wh.update(&sc_wh, &k_wh, GeoMapUiState::default, |u| {
                    u.zoom = nz;
                    u.pan_snapshot = np;
                });
                tx.instant();
                true
            }))
            .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, tx| {
                match d.phase {
                    Phase::Down => {
                        let cur_pan = h_dr.mirror.borrow().pan;
                        d.set_data_rect([cur_pan[0], cur_pan[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.dx.hypot(d.dy) > 2.0 {
                            let (need_rebake, np, ez, w, hov_pt, hov_line) = {
                                let mut m = h_dr.mirror.borrow_mut();
                                let w = m.measured_w.max(120.0);
                                let next_pan = MapViewportTransform::clamp_pan(
                                    [p0x + d.dx, p0y + d.dy],
                                    w,
                                    plot_h,
                                    m.zoom,
                                );
                                m.pan = next_pan;
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    next_pan[0] - m.baked_pan[0] * ratio,
                                    next_pan[1] - m.baked_pan[1] * ratio,
                                ]);
                                let rb = if m.baked_zoom > 1.15 {
                                    let (nb, _) =
                                        compute_pan_bucket(next_pan, w, plot_h, m.baked_zoom);
                                    let (cb, _) =
                                        compute_pan_bucket(m.baked_pan, w, plot_h, m.baked_zoom);
                                    nb != cb
                                } else {
                                    false
                                };
                                m.scatter_overlay_key = None;
                                (rb, next_pan, m.zoom, w, m.hover_pt.clone(), m.hover_line)
                            };
                            h_dr.live_overlay.set(build_scatter_overlay_shape(
                                &cache_dr,
                                &fly_dr,
                                &pts_dr,
                                w,
                                plot_h,
                                pad_x,
                                pad_y,
                                ez,
                                np,
                                hov_pt.as_deref(),
                                hov_line,
                                pal,
                            ));
                            if need_rebake {
                                st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                    u.pan_snapshot = np;
                                });
                                tx.instant();
                            } else {
                                tx.live_only();
                            }
                        }
                    }
                    Phase::Up => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.cancelled() {
                            let (ez, w, hov_pt, hov_line) = {
                                let mut m = h_dr.mirror.borrow_mut();
                                m.pan = [p0x, p0y];
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    p0x - m.baked_pan[0] * ratio,
                                    p0y - m.baked_pan[1] * ratio,
                                ]);
                                m.scatter_overlay_key = None;
                                (m.zoom, m.measured_w.max(120.0), m.hover_pt.clone(), m.hover_line)
                            };
                            h_dr.live_overlay.set(build_scatter_overlay_shape(
                                &cache_dr,
                                &fly_dr,
                                &pts_dr,
                                w,
                                plot_h,
                                pad_x,
                                pad_y,
                                ez,
                                [p0x, p0y],
                                hov_pt.as_deref(),
                                hov_line,
                                pal,
                            ));
                            st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                u.pan_snapshot = [p0x, p0y];
                            });
                            tx.instant();
                        } else if is_anim {
                            let np = h_dr.mirror.borrow().pan;
                            st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                u.pan_snapshot = np;
                            });
                            tx.instant();
                        }
                    }
                }
            }))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, tx| {
                    let (w, ez, ep, prev_pt, prev_line) = {
                        let m = h_mv.mirror.borrow();
                        (
                            m.measured_w.max(120.0),
                            m.zoom,
                            m.pan,
                            m.hover_pt.clone(),
                            m.hover_line,
                        )
                    };
                    let tf = MapViewportTransform::fit(
                        cache_mv.proj_bounds,
                        w,
                        plot_h,
                        pad_x,
                        pad_y,
                        ez,
                        ep,
                    );
                    let pt = [ev.x, ev.y];
                    let mut best_pt: Option<(String, f32)> = None;
                    for (id, _, cpos, r, _, _) in pts_mv.iter() {
                        let sp = tf.to_screen(*cpos);
                        let d = (ev.x - sp[0]).hypot(ev.y - sp[1]);
                        if d <= *r + 10.0 && best_pt.as_ref().is_none_or(|b| d < b.1) {
                            best_pt = Some((id.clone(), d));
                        }
                    }
                    let (next_pt, next_line) = if let Some((id, _)) = best_pt {
                        (Some(id), None)
                    } else {
                        let mut best_line: Option<(usize, f32)> = None;
                        for (idx, &(cp0, cp2, _)) in fly_mv.iter().enumerate() {
                            let arc_pts = sample_fly_arc(tf.to_screen(cp0), tf.to_screen(cp2), 20);
                            let d = min_dist_to_polyline(pt, &arc_pts);
                            if d <= 8.0 && best_line.as_ref().is_none_or(|b| d < b.1) {
                                best_line = Some((idx, d));
                            }
                        }
                        (None, best_line.map(|b| b.0))
                    };

                    if let Some(_pid) = &next_pt {
                        let (tx_px, ty_px) = place_clamped_tooltip(
                            pt,
                            w,
                            plot_h,
                            SCATTER_PT_TIP_W,
                            SCATTER_PT_TIP_H,
                        );
                        let mut m = h_mv.mirror.borrow_mut();
                        if !m.had_tip {
                            h_mv.live_tip_offset.snap([tx_px, ty_px]);
                            h_mv.live_tip_opacity.set(1.0);
                            m.had_tip = true;
                        } else {
                            h_mv.live_tip_offset.set([tx_px, ty_px]);
                            if h_mv.live_tip_opacity.get() < 0.999 {
                                h_mv.live_tip_opacity.set(1.0);
                            }
                        }
                    } else if next_line.is_some() {
                        let (tx_px, ty_px) = place_clamped_tooltip(
                            pt,
                            w,
                            plot_h,
                            SCATTER_LINE_TIP_W,
                            SCATTER_LINE_TIP_H,
                        );
                        let mut m = h_mv.mirror.borrow_mut();
                        if !m.had_tip {
                            h_mv.live_tip_offset.snap([tx_px, ty_px]);
                            h_mv.live_tip_opacity.set(1.0);
                            m.had_tip = true;
                        } else {
                            h_mv.live_tip_offset.set([tx_px, ty_px]);
                            if h_mv.live_tip_opacity.get() < 0.999 {
                                h_mv.live_tip_opacity.set(1.0);
                            }
                        }
                    }

                    if prev_pt == next_pt && prev_line == next_line {
                        if next_pt.is_some() || next_line.is_some() {
                            tx.live_only();
                        }
                        return;
                    }

                    {
                        let mut m = h_mv.mirror.borrow_mut();
                        m.hover_pt = next_pt.clone();
                        m.hover_line = next_line;
                        m.scatter_overlay_key = None;
                    }
                    h_mv.live_overlay.set(build_scatter_overlay_shape(
                        &cache_mv,
                        &fly_mv,
                        &pts_mv,
                        w,
                        plot_h,
                        pad_x,
                        pad_y,
                        ez,
                        ep,
                        next_pt.as_deref(),
                        next_line,
                        pal,
                    ));
                    st_mv.update(&sc_mv, &k_mv, GeoMapUiState::default, |u| {
                        u.hover_pt = next_pt;
                        u.hover_line = next_line;
                    });
                    tx.instant();
                },
            ))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    let (had, w, ez, ep) = {
                        let mut m = h_ex.mirror.borrow_mut();
                        let had = m.hover_pt.take().is_some() || m.hover_line.take().is_some();
                        m.had_tip = false;
                        if had {
                            m.scatter_overlay_key = None;
                        }
                        (had, m.measured_w.max(120.0), m.zoom, m.pan)
                    };
                    if had {
                        h_ex.live_tip_opacity.set(0.0);
                        h_ex.live_overlay.set(build_scatter_overlay_shape(
                            &cache_ex,
                            &fly_ex,
                            &pts_ex,
                            w,
                            plot_h,
                            pad_x,
                            pad_y,
                            ez,
                            ep,
                            None,
                            None,
                            pal,
                        ));
                        st_ex.update(&sc_ex, &k_ex, GeoMapUiState::default, |u| {
                            u.hover_pt = None;
                            u.hover_line = None;
                        });
                        tx.instant();
                    }
                }
            });

        // Layer 3: Optional GPU pulse rings ONLY (0 looping elements when `animated = false`).
        // Pulsing never touches or redraws Layer 1 (basemap) or Layer 2 (arcs/bubbles).
        let vp = MapViewportTransform::fit(
            cache.proj_bounds,
            plot_w,
            plot_h,
            pad_x,
            pad_y,
            eff_zoom,
            eff_pan,
        );
        let mut pulse_layer = el()
            .key(format!("{}/l3-pulse", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if is_anim && theme.motion {
            for (pi, (_, _, cpos, r, c, _)) in pts_canon.iter().enumerate() {
                let pos = vp.to_screen(*cpos);
                if pos[0] < -24.0
                    || pos[0] > plot_w + 24.0
                    || pos[1] < -24.0
                    || pos[1] > plot_h + 24.0
                {
                    continue;
                }
                let d = (*r * 2.2).clamp(16.0, 44.0);
                let ring_color = opaque_over(c.alpha(c.a * 0.55), pal.ocean);
                let ring_sh = paint_ring_stroke(
                    Shape::with_capacity(1),
                    d * 0.5,
                    d * 0.5,
                    d * 0.42,
                    1.5,
                    ring_color,
                );
                pulse_layer = pulse_layer.child(
                    el().key(format!("{}/pulse-{pi}", self.key))
                        .pin(Some(pos[0] - d * 0.5), Some(pos[1] - d * 0.5), None, None)
                        .size(d, d)
                        .inert()
                        .looping(LoopSpec::scale(2.2, (pi % 6) as f64 * 0.35, 0.78, 1.52))
                        .shape(ring_sh),
                );
            }
        }

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(theme.border_radius)
            .fill(if cache.globe_outline.is_some() {
                if theme.dark {
                    hex(0x09101A)
                } else {
                    hex(0xF8FAFC)
                }
            } else {
                pal.ocean
            })
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<GeoMapUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, GeoMapUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(transformed_basemap)
            .child(layer2)
            .child(pulse_layer)
            .child(interactive_layer);

        // Collision-free city labels overlay when enabled.
        if labels_on {
            let candidates: Vec<(usize, String, [f32; 2], f64)> = pts_canon
                .iter()
                .enumerate()
                .filter_map(|(idx, (_, label, cpos, r, _, val))| {
                    let s = vp.to_screen(*cpos);
                    if s[0] < -20.0 || s[0] > plot_w + 20.0 || s[1] < -12.0 || s[1] > plot_h + 12.0 {
                        return None;
                    }
                    Some((idx, label.clone(), [s[0], s[1] - *r - 7.0], *val))
                })
                .collect();
            let placed = place_region_labels(&candidates, [0.0, 0.0, plot_w, plot_h], 9.5, 36);
            let lbl_bg = opaque_over(pal.panel_bg.alpha(0.84), pal.ocean);
            let lbl_fg = ensure_chart_aa_contrast(theme.color_text, lbl_bg, theme.dark);
            let mut label_layer = el()
                .key(format!("{}/labels", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert();
            for item in placed {
                label_layer = label_layer.child(
                    el().key(format!("{}/lbl-{}", self.key, item.idx))
                        .pin(Some(item.x), Some(item.y), None, None)
                        .px(3.0)
                        .py(1.0)
                        .radius(2.0)
                        .fill(lbl_bg)
                        .child(
                            text(item.text)
                                .font(TextStyle::new(9.5, 500.0).lh(11.0))
                                .color(lbl_fg),
                        ),
                );
            }
            plot = plot.child(label_layer);
        }

        if let Some(inset) = &cache.scs_inset {
            let scs_key = ScsCacheKey {
                scope: active_scope,
                proj,
                dark: theme.dark,
                color_key: 0x5CA7_7E00,
                classify_key: 0,
                data_fp: 0,
                plot_h_q: plot_h.round() as i32,
            };
            plot = plot.child(build_scs_inset_cached(
                &self.key,
                inset,
                &cache,
                None,
                plot_h,
                pal,
                loc,
                theme,
                scs_key,
                &store,
                &scope_id,
                cx,
            ));
        }

        plot = plot.child(build_zoom_toolbar(
            &self.key,
            eff_zoom,
            plot_h,
            &store,
            &scope_id,
            &handles,
            pal,
            loc,
            theme,
            cx,
        ));

        let tip_content = if let Some(pid) = ui.hover_pt.as_deref()
            && let Some(p) = self.points.iter().find(|pt| pt.id == pid)
        {
            let coord = format!("{:.2}°, {:.2}°", p.lon, p.lat);
            let content = (
                p.label.clone(),
                vec![
                    ChartTooltipRow::new("Coord", coord, None),
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(p.value, self.decimals), self.unit),
                        Some(p.color.unwrap_or(theme.warning.base)),
                    ),
                ],
            );
            handles.mirror.borrow_mut().last_tip = Some(content.clone());
            Some(content)
        } else if let Some(li) = ui.hover_line
            && let Some(fl) = self.fly_lines.get(li)
        {
            let title = fl.label.clone().unwrap_or_else(|| {
                format!(
                    "({:.1},{:.1}) → ({:.1},{:.1})",
                    fl.from_lon, fl.from_lat, fl.to_lon, fl.to_lat
                )
            });
            let val_text = fl.value.map_or_else(
                || "—".to_owned(),
                |v| format!("{}{}", format_chart_number(v, self.decimals), self.unit),
            );
            let content = (
                title,
                vec![ChartTooltipRow::new(
                    loc.actual.clone(),
                    val_text,
                    Some(fl.color.unwrap_or(theme.primary.base)),
                )],
            );
            handles.mirror.borrow_mut().last_tip = Some(content.clone());
            Some(content)
        } else {
            handles.mirror.borrow().last_tip.clone()
        };
        let tip = self.parts.apply_part(
            GeoMapPart::Tooltip,
            build_persistent_live_tooltip_card(
                &self.key,
                tip_content,
                &handles.live_tip_offset,
                &handles.live_tip_opacity,
                theme,
            ),
            theme,
        );
        let plot = self.parts.apply_part(GeoMapPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .child(plot)
            .child(tip);
        let header = build_map_header(
            &self.key,
            self.title,
            active_scope,
            ctrl_scope,
            self.show_scope_toggle && !is_custom,
            proj,
            ctrl_proj,
            self.show_projection_toggle && !is_custom,
            None,
            None,
            self.show_labels_toggle,
            labels_on,
            ctrl_labels,
            self.show_animation_toggle,
            is_anim,
            ctrl_anim,
            None,
            &store,
            &scope_id,
            &handles,
            loc,
            is_zh,
            theme,
        );
        let header = self.parts.apply_part(GeoMapPart::Header, header, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(plot_wrap);

        self.parts.apply_root(root, theme)
    }
}

/// Event emitted when a point dot is clicked/selected on [`DotMap`].
#[derive(Clone, Debug, PartialEq)]
pub struct GeoPointSelectEvent {
    pub id: String,
    pub label: String,
    pub lon: f32,
    pub lat: f32,
    pub value: f64,
}

/// Type-erased callback invoked when a point dot is selected on [`DotMap`].
pub type GeoPointSelectFn = Rc<dyn Fn(StateAccess<'_>, GeoPointSelectEvent, &mut Tx)>;

/// Dedicated offline vector proportional dot map (`@ant-design/maps` `DotMap` / `点地图`)
/// with 3-layer decoupled rendering: Layer 1 (cached opaque-stroke basemap + `cx.memo`), Layer 2
/// (`LiveShape` size- and color-mapped dots with active hover ring, selected double ring, and
/// strictly opaque `a = 1.0` strokes for `KIND_SEGMENT` fast path), and Layer 3 (optional ripple
/// rings defaulting to **`false`** = strict `0 FPS` idle). Uses gliding `.g2-tooltip` and
/// finite `FadeIn` enter animation.
pub struct DotMap {
    key: String,
    title: Option<String>,
    scope: Option<GeoRegionScope>,
    default_scope: GeoRegionScope,
    projection: Option<MapProjection>,
    custom_map: Option<Arc<GeoMapData>>,
    show_scope_toggle: bool,
    show_projection_toggle: bool,
    color_ramp: Option<GeoColorRamp>,
    scale: Option<ChartColorScale>,
    show_palette_toggle: bool,
    show_labels: Option<bool>,
    show_labels_toggle: bool,
    ripple: Option<bool>,
    default_ripple: bool,
    show_ripple_toggle: bool,
    size_min: f32,
    size_max: f32,
    points: Vec<GeoPointDatum>,
    selected: Option<String>,
    on_select: Option<GeoPointSelectFn>,
    height: f32,
    unit: String,
    decimals: usize,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<GeoMapPart>,
}

impl DotMap {
    pub fn new(key: impl Into<String>, points: Vec<GeoPointDatum>) -> Self {
        Self {
            key: key.into(),
            title: None,
            scope: None,
            default_scope: GeoRegionScope::World,
            projection: None,
            custom_map: None,
            show_scope_toggle: true,
            show_projection_toggle: false,
            color_ramp: None,
            scale: None,
            show_palette_toggle: false,
            show_labels: None,
            show_labels_toggle: false,
            ripple: None,
            default_ripple: false,
            show_ripple_toggle: false,
            size_min: 4.5,
            size_max: 16.0,
            points,
            selected: None,
            on_select: None,
            height: 360.0,
            unit: String::new(),
            decimals: 0,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn scope(mut self, scope: GeoRegionScope) -> Self {
        self.scope = Some(scope);
        self
    }

    pub fn default_scope(mut self, scope: GeoRegionScope) -> Self {
        self.default_scope = scope;
        self
    }

    pub fn show_scope_toggle(mut self, show: bool) -> Self {
        self.show_scope_toggle = show;
        self
    }

    pub fn projection(mut self, projection: MapProjection) -> Self {
        self.projection = Some(projection);
        self
    }

    pub fn show_projection_toggle(mut self, show: bool) -> Self {
        self.show_projection_toggle = show;
        self
    }

    pub fn custom_map(mut self, map: Arc<GeoMapData>) -> Self {
        self.custom_map = Some(map);
        self
    }

    pub fn color_ramp(mut self, ramp: GeoColorRamp) -> Self {
        self.color_ramp = Some(ramp);
        self
    }

    pub fn scale(mut self, scale: ChartColorScale) -> Self {
        self.scale = Some(scale);
        self
    }

    pub fn show_palette_toggle(mut self, show: bool) -> Self {
        self.show_palette_toggle = show;
        self
    }

    pub fn show_labels(mut self, show: bool) -> Self {
        self.show_labels = Some(show);
        self
    }

    pub fn show_labels_toggle(mut self, show: bool) -> Self {
        self.show_labels_toggle = show;
        self
    }

    /// Opt-in ripple pulse rings on dots (defaults to `false` for strict `0 FPS` idle).
    pub fn ripple(mut self, enabled: bool) -> Self {
        self.ripple = Some(enabled);
        self
    }

    pub fn default_ripple(mut self, enabled: bool) -> Self {
        self.default_ripple = enabled;
        self
    }

    pub fn show_ripple_toggle(mut self, show: bool) -> Self {
        self.show_ripple_toggle = show;
        self
    }

    /// Configures dot radius mapping range `[min_r, max_r]` in logical points.
    pub fn size_range(mut self, min_r: f32, max_r: f32) -> Self {
        let a = if min_r.is_finite() { min_r.clamp(2.0, 28.0) } else { 4.5 };
        let b = if max_r.is_finite() { max_r.clamp(2.0, 36.0) } else { 16.0 };
        self.size_min = a.min(b);
        self.size_max = a.max(b).max(self.size_min + 0.5);
        self
    }

    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, GeoPointSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn on_select_any(mut self, f: GeoPointSelectFn) -> Self {
        self.on_select = Some(f);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(180.0);
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<GeoMapPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope_id = cx.scope().to_owned();
        let ui = store
            .get::<GeoMapUiState>(&scope_id, &self.key)
            .unwrap_or_default();
        let handles =
            store.get_or_insert_with::<GeoLiveHandles>(&scope_id, &self.key, GeoLiveHandles::default);

        let is_custom = self.custom_map.is_some();
        let ctrl_scope = self.scope.is_some();
        let ctrl_proj = self.projection.is_some();
        let ctrl_ramp = self.color_ramp.is_some();
        let ctrl_labels = self.show_labels.is_some();
        let ctrl_ripple = self.ripple.is_some();
        let active_scope = self
            .scope
            .unwrap_or_else(|| ui.scope_override.unwrap_or(self.default_scope));
        let proj = self.projection.unwrap_or_else(|| {
            ui.proj_override
                .filter(|p| is_custom || is_valid_projection_for_scope(*p, active_scope))
                .unwrap_or_else(|| {
                    if is_custom {
                        MapProjection::Equirectangular
                    } else {
                        MapProjection::default_for(active_scope)
                    }
                })
        });
        let is_ripple = self
            .ripple
            .unwrap_or_else(|| ui.animated_override.unwrap_or(self.default_ripple));
        let labels_on = self
            .show_labels
            .unwrap_or_else(|| ui.labels_override.unwrap_or(false));
        let active_ramp = if let Some(r) = self.color_ramp {
            ActiveRamp::Ramp(r)
        } else if let Some(r) = ui.ramp_override {
            ActiveRamp::Ramp(r)
        } else if let Some(s) = self.scale {
            ActiveRamp::Scale(s)
        } else {
            ActiveRamp::Ramp(GeoColorRamp::AntBlue)
        };
        let active_ramp_enum = match active_ramp {
            ActiveRamp::Ramp(r) => Some(r),
            ActiveRamp::Scale(_) => None,
        };
        let active_selected = self.selected.clone().or_else(|| ui.selected_code.clone());
        let ctrl_sel = self.selected.is_some();

        let custom_ptr = self
            .custom_map
            .as_ref()
            .map_or(0, |arc| Arc::as_ptr(arc) as usize);
        let cache: Arc<ProjectedMapCache> = if let Some(custom) = &self.custom_map {
            Arc::new(ProjectedMapCache::build(custom, proj, false))
        } else {
            Arc::clone(ProjectedMapCache::builtin(active_scope, proj))
        };

        let bg = chart_surface(theme);
        let pal = MapPalette::from_theme(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            640.0
        };
        let plot_h = self.height;
        let (pad_x, pad_y) = if !is_custom && active_scope == GeoRegionScope::China {
            (18.0, 14.0)
        } else {
            (12.0, 12.0)
        };

        let cur_zoom = ui.zoom.clamp(0.8, 8.0);
        let (zoom_octave, baked_zoom) = zoom_octave_base(cur_zoom);
        let (pan_bucket, baked_pan) = compute_pan_bucket(ui.pan_snapshot, plot_w, plot_h, baked_zoom);
        let cw_q = (plot_w * 0.5).round() as i32;
        let ch_q = (plot_h * 0.5).round() as i32;
        let color_key = active_ramp.fingerprint();
        let basemap_key = BasemapCacheKey {
            scope: active_scope,
            proj,
            dark: theme.dark,
            color_key: 0xD070_0000,
            classify_key: 0,
            data_fp: 0,
            cw_q,
            ch_q,
            zoom_octave,
            pan_bucket,
            custom_ptr,
        };

        let _ = store.read_with::<CachedBasemap, _>(&scope_id, &self.key, |_| ());

        let cache_l1 = Arc::clone(&cache);
        let basemap_key_l1 = basemap_key.clone();
        let store_l1 = store.clone();
        let scope_l1 = scope_id.clone();
        let key_l1 = self.key.clone();
        let layer1 = cx
            .with_scope(&self.key)
            .memo("basemap", basemap_key.clone(), |_| {
                let shape = store_l1
                    .read_with::<CachedBasemap, _>(&scope_l1, &key_l1, |entry| {
                        (entry.key == basemap_key_l1).then(|| entry.shape.clone())
                    })
                    .flatten()
                    .unwrap_or_else(|| {
                        let fills: Arc<Vec<Color>> =
                            Arc::new(vec![pal.neutral_land; cache_l1.features.len()]);
                        let built = build_choropleth_basemap_shape(
                            &cache_l1,
                            &fills,
                            plot_w,
                            plot_h,
                            pad_x,
                            pad_y,
                            baked_zoom,
                            baked_pan,
                            pal,
                        );
                        store_l1.set_silent(
                            &scope_l1,
                            &key_l1,
                            CachedBasemap {
                                key: basemap_key_l1.clone(),
                                shape: built.clone(),
                                fills,
                            },
                        );
                        built
                    });
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape)
            });

        let (lo_v, hi_v) = compute_point_value_bounds(&self.points);
        let min_r = self.size_min;
        let max_r = self.size_max;
        let pts_canon: Arc<Vec<DotCanonItem>> = Arc::new(
            self.points
                .iter()
                .map(|p| {
                    let t = dot_value_norm(p.value, lo_v, hi_v);
                    let r = dot_radius_for_norm(t, min_r, max_r);
                    let c = p
                        .color
                        .unwrap_or_else(|| active_ramp.sample(t, theme.dark));
                    (
                        p.id.clone(),
                        p.label.clone(),
                        proj.project(p.lon, p.lat),
                        r,
                        c,
                        p.value,
                    )
                })
                .collect(),
        );
        let select_meta: Vec<GeoPointSelectEvent> = self
            .points
            .iter()
            .map(|p| GeoPointSelectEvent {
                id: p.id.clone(),
                label: p.label.clone(),
                lon: p.lon,
                lat: p.lat,
                value: p.value,
            })
            .collect();
        let data_fp = hash_scatter_data(&self.points, &[]);

        let (eff_zoom, eff_pan) = {
            let mut m = handles.mirror.borrow_mut();
            m.measured_w = plot_w;
            m.zoom = cur_zoom;
            m.baked_zoom = baked_zoom;
            m.baked_pan = baked_pan;
            m.hover_pt = ui.hover_pt.clone();
            m.select_pt = active_selected.clone();
            let ez = m.zoom;
            let ep = m.pan;
            let ratio = ez / baked_zoom;
            let offset = [ep[0] - baked_pan[0] * ratio, ep[1] - baked_pan[1] * ratio];
            if (m.last_live_ratio - ratio).abs() > 1e-5 {
                handles.live_zoom_ratio.set(ratio);
                m.last_live_ratio = ratio;
            }
            if (m.last_live_offset[0] - offset[0]).abs() > 1e-4
                || (m.last_live_offset[1] - offset[1]).abs() > 1e-4
            {
                handles.live_pan.set(offset);
                m.last_live_offset = offset;
            }
            let dk = DotOverlaySyncKey {
                scope: active_scope,
                proj,
                dark: theme.dark,
                color_key,
                cw_q,
                ch_q,
                zoom_q: (ez * 100.0).round() as i32,
                pan_q: [ep[0].round() as i32, ep[1].round() as i32],
                hover_pt: ui.hover_pt.clone(),
                select_pt: active_selected.clone(),
                min_r_q: (min_r * 10.0).round() as i32,
                max_r_q: (max_r * 10.0).round() as i32,
                data_fp,
            };
            if m.dot_overlay_key.as_ref() != Some(&dk) {
                let ov = build_dot_overlay_shape(
                    &cache,
                    &pts_canon,
                    plot_w,
                    plot_h,
                    pad_x,
                    pad_y,
                    ez,
                    ep,
                    ui.hover_pt.as_deref(),
                    active_selected.as_deref(),
                    pal,
                );
                handles.live_overlay.set(ov);
                m.dot_overlay_key = Some(dk);
            }
            (ez, ep)
        };

        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let transformed_basemap = enter.wrap_plot(
            &self.key,
            el().key(format!("{}/xf-pan", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .live_offset(&handles.live_pan)
                .child(
                    el().key(format!("{}/xf-zoom", self.key))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .origin(0.5, 0.5)
                        .live_scale(&handles.live_zoom_ratio)
                        .child(layer1),
                ),
        );

        let layer2 = canvas_live(&handles.live_overlay)
            .key(format!("{}/l2-dots", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        let (st_wh, sc_wh, k_wh) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_dr, sc_dr, k_dr) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope_id.clone(), self.key.clone());
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope_id.clone(), self.key.clone());

        let h_wh = handles.clone();
        let h_dr = handles.clone();
        let h_mv = handles.clone();
        let h_ex = handles.clone();

        let cache_dr = Arc::clone(&cache);
        let cache_mv = Arc::clone(&cache);
        let cache_ex = Arc::clone(&cache);
        let pts_dr = Arc::clone(&pts_canon);
        let pts_mv = Arc::clone(&pts_canon);
        let pts_ex = Arc::clone(&pts_canon);
        let on_sel_cb = self.on_select.clone();

        let interactive_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .cursor(if ui.hover_pt.is_some() {
                Cursor::Pointer
            } else {
                Cursor::Grab
            })
            .on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, tx| {
                if !ev.dy.is_finite() || ev.dy.abs() <= 1e-4 {
                    return false;
                }
                let steps = ev
                    .ticks
                    .filter(|t| t.is_finite() && t.abs() > 1e-4)
                    .unwrap_or_else(|| {
                        if ev.dy.abs() >= 40.0 {
                            ev.dy / 120.0
                        } else {
                            ev.dy / 60.0
                        }
                    })
                    .clamp(-3.0, 3.0);
                let factor = 1.15_f32.powf(steps);
                let (nz, np) = {
                    let mut m = h_wh.mirror.borrow_mut();
                    let w = m.measured_w.max(120.0);
                    let (nz, np) = MapViewportTransform::zoom_around_cursor(
                        m.zoom,
                        m.pan,
                        m.zoom * factor,
                        [ev.x, ev.y],
                        w,
                        plot_h,
                    );
                    m.zoom = nz;
                    m.pan = np;
                    let ratio = nz / m.baked_zoom.max(1e-4);
                    h_wh.live_zoom_ratio.set(ratio);
                    h_wh.live_pan.set([
                        np[0] - m.baked_pan[0] * ratio,
                        np[1] - m.baked_pan[1] * ratio,
                    ]);
                    m.dot_overlay_key = None;
                    (nz, np)
                };
                st_wh.update(&sc_wh, &k_wh, GeoMapUiState::default, |u| {
                    u.zoom = nz;
                    u.pan_snapshot = np;
                });
                tx.instant();
                true
            }))
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                match d.phase {
                    Phase::Down => {
                        let cur_pan = h_dr.mirror.borrow().pan;
                        d.set_data_rect([cur_pan[0], cur_pan[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.dx.hypot(d.dy) > 2.0 {
                            let (need_rebake, np, ez, w, hov_pt, sel_pt) = {
                                let mut m = h_dr.mirror.borrow_mut();
                                let w = m.measured_w.max(120.0);
                                let next_pan = MapViewportTransform::clamp_pan(
                                    [p0x + d.dx, p0y + d.dy],
                                    w,
                                    plot_h,
                                    m.zoom,
                                );
                                m.pan = next_pan;
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    next_pan[0] - m.baked_pan[0] * ratio,
                                    next_pan[1] - m.baked_pan[1] * ratio,
                                ]);
                                let rb = if m.baked_zoom > 1.15 {
                                    let (nb, _) =
                                        compute_pan_bucket(next_pan, w, plot_h, m.baked_zoom);
                                    let (cb, _) =
                                        compute_pan_bucket(m.baked_pan, w, plot_h, m.baked_zoom);
                                    nb != cb
                                } else {
                                    false
                                };
                                m.dot_overlay_key = None;
                                (rb, next_pan, m.zoom, w, m.hover_pt.clone(), m.select_pt.clone())
                            };
                            h_dr.live_overlay.set(build_dot_overlay_shape(
                                &cache_dr,
                                &pts_dr,
                                w,
                                plot_h,
                                pad_x,
                                pad_y,
                                ez,
                                np,
                                hov_pt.as_deref(),
                                sel_pt.as_deref(),
                                pal,
                            ));
                            if need_rebake {
                                st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                    u.pan_snapshot = np;
                                });
                                tx.instant();
                            } else {
                                tx.live_only();
                            }
                        }
                    }
                    Phase::Up => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.cancelled() {
                            let (ez, w, hov_pt, sel_pt) = {
                                let mut m = h_dr.mirror.borrow_mut();
                                m.pan = [p0x, p0y];
                                let ratio = m.zoom / m.baked_zoom.max(1e-4);
                                h_dr.live_pan.set([
                                    p0x - m.baked_pan[0] * ratio,
                                    p0y - m.baked_pan[1] * ratio,
                                ]);
                                m.dot_overlay_key = None;
                                (m.zoom, m.measured_w.max(120.0), m.hover_pt.clone(), m.select_pt.clone())
                            };
                            h_dr.live_overlay.set(build_dot_overlay_shape(
                                &cache_dr,
                                &pts_dr,
                                w,
                                plot_h,
                                pad_x,
                                pad_y,
                                ez,
                                [p0x, p0y],
                                hov_pt.as_deref(),
                                sel_pt.as_deref(),
                                pal,
                            ));
                            st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                u.pan_snapshot = [p0x, p0y];
                            });
                            tx.instant();
                        } else if d.dx.hypot(d.dy) <= 4.0 {
                            let (hit_idx, next_sel, w, ez, ep, hov_pt) = {
                                let m = h_dr.mirror.borrow();
                                let w = m.measured_w.max(120.0);
                                let tf = MapViewportTransform::fit(
                                    cache_dr.proj_bounds,
                                    w,
                                    plot_h,
                                    pad_x,
                                    pad_y,
                                    m.zoom,
                                    m.pan,
                                );
                                let mut best: Option<(usize, f32)> = None;
                                for (idx, (_, _, cpos, r, _, _)) in pts_dr.iter().enumerate() {
                                    let sp = tf.to_screen(*cpos);
                                    let dist = (d.x - sp[0]).hypot(d.y - sp[1]);
                                    if dist <= *r + 8.0 && best.is_none_or(|b| dist < b.1) {
                                        best = Some((idx, dist));
                                    }
                                }
                                let hit = best.map(|b| b.0);
                                let ns = hit.and_then(|hi| {
                                    let id = &pts_dr[hi].0;
                                    if ctrl_sel {
                                        m.select_pt.clone()
                                    } else if m.select_pt.as_deref() == Some(id.as_str()) {
                                        None
                                    } else {
                                        Some(id.clone())
                                    }
                                });
                                (hit, ns, w, m.zoom, m.pan, m.hover_pt.clone())
                            };
                            if let Some(hi) = hit_idx {
                                let ev = select_meta[hi].clone();
                                if !ctrl_sel {
                                    {
                                        let mut m = h_dr.mirror.borrow_mut();
                                        m.select_pt = next_sel.clone();
                                        m.dot_overlay_key = None;
                                    }
                                    h_dr.live_overlay.set(build_dot_overlay_shape(
                                        &cache_dr,
                                        &pts_dr,
                                        w,
                                        plot_h,
                                        pad_x,
                                        pad_y,
                                        ez,
                                        ep,
                                        hov_pt.as_deref(),
                                        next_sel.as_deref(),
                                        pal,
                                    ));
                                    st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                        u.selected_code = next_sel;
                                    });
                                }
                                if let Some(cb) = &on_sel_cb {
                                    cb(sa, ev, tx);
                                }
                            }
                        } else if is_ripple {
                            let np = h_dr.mirror.borrow().pan;
                            st_dr.update(&sc_dr, &k_dr, GeoMapUiState::default, |u| {
                                u.pan_snapshot = np;
                            });
                            tx.instant();
                        }
                    }
                }
            }))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, tx| {
                    let (w, ez, ep, prev_pt, sel_pt) = {
                        let m = h_mv.mirror.borrow();
                        (
                            m.measured_w.max(120.0),
                            m.zoom,
                            m.pan,
                            m.hover_pt.clone(),
                            m.select_pt.clone(),
                        )
                    };
                    let tf = MapViewportTransform::fit(
                        cache_mv.proj_bounds,
                        w,
                        plot_h,
                        pad_x,
                        pad_y,
                        ez,
                        ep,
                    );
                    let mut best: Option<(String, f32)> = None;
                    for (id, _, cpos, r, _, _) in pts_mv.iter() {
                        let sp = tf.to_screen(*cpos);
                        let d = (ev.x - sp[0]).hypot(ev.y - sp[1]);
                        if d <= *r + 8.0 && best.as_ref().is_none_or(|b| d < b.1) {
                            best = Some((id.clone(), d));
                        }
                    }
                    let next_pt = best.map(|b| b.0);
                    if next_pt.is_some() {
                        let (tx_px, ty_px) = place_clamped_tooltip(
                            [ev.x, ev.y],
                            w,
                            plot_h,
                            SCATTER_PT_TIP_W,
                            SCATTER_PT_TIP_H,
                        );
                        let mut m = h_mv.mirror.borrow_mut();
                        if !m.had_tip {
                            h_mv.live_tip_offset.snap([tx_px, ty_px]);
                            h_mv.live_tip_opacity.set(1.0);
                            m.had_tip = true;
                        } else {
                            h_mv.live_tip_offset.set([tx_px, ty_px]);
                            if h_mv.live_tip_opacity.get() < 0.999 {
                                h_mv.live_tip_opacity.set(1.0);
                            }
                        }
                    }
                    if prev_pt == next_pt {
                        if next_pt.is_some() {
                            tx.live_only();
                        }
                        return;
                    }
                    {
                        let mut m = h_mv.mirror.borrow_mut();
                        m.hover_pt = next_pt.clone();
                        m.dot_overlay_key = None;
                    }
                    h_mv.live_overlay.set(build_dot_overlay_shape(
                        &cache_mv,
                        &pts_mv,
                        w,
                        plot_h,
                        pad_x,
                        pad_y,
                        ez,
                        ep,
                        next_pt.as_deref(),
                        sel_pt.as_deref(),
                        pal,
                    ));
                    st_mv.update(&sc_mv, &k_mv, GeoMapUiState::default, |u| {
                        u.hover_pt = next_pt;
                    });
                    tx.instant();
                },
            ))
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    let (had, w, ez, ep, sel_pt) = {
                        let mut m = h_ex.mirror.borrow_mut();
                        let had = m.hover_pt.take().is_some();
                        m.had_tip = false;
                        if had {
                            m.dot_overlay_key = None;
                        }
                        (had, m.measured_w.max(120.0), m.zoom, m.pan, m.select_pt.clone())
                    };
                    if had {
                        h_ex.live_tip_opacity.set(0.0);
                        h_ex.live_overlay.set(build_dot_overlay_shape(
                            &cache_ex,
                            &pts_ex,
                            w,
                            plot_h,
                            pad_x,
                            pad_y,
                            ez,
                            ep,
                            None,
                            sel_pt.as_deref(),
                            pal,
                        ));
                        st_ex.update(&sc_ex, &k_ex, GeoMapUiState::default, |u| {
                            u.hover_pt = None;
                        });
                        tx.instant();
                    }
                }
            });

        // Layer 3: Opt-in GPU ripple pulse rings (strictly ZERO looping elements when `ripple == false`).
        let vp = MapViewportTransform::fit(
            cache.proj_bounds,
            plot_w,
            plot_h,
            pad_x,
            pad_y,
            eff_zoom,
            eff_pan,
        );
        let mut pulse_layer = el()
            .key(format!("{}/l3-ripple", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if is_ripple && theme.motion {
            for (pi, (_, _, cpos, r, c, _)) in pts_canon.iter().enumerate() {
                let pos = vp.to_screen(*cpos);
                if pos[0] < -24.0
                    || pos[0] > plot_w + 24.0
                    || pos[1] < -24.0
                    || pos[1] > plot_h + 24.0
                {
                    continue;
                }
                let d = (*r * 2.4).clamp(16.0, 48.0);
                let ring_color = opaque_over(c.alpha(c.a * 0.55), pal.ocean);
                let ring_sh = paint_ring_stroke(
                    Shape::with_capacity(1),
                    d * 0.5,
                    d * 0.5,
                    d * 0.42,
                    1.5,
                    ring_color,
                );
                pulse_layer = pulse_layer.child(
                    el().key(format!("{}/ripple-{pi}", self.key))
                        .pin(Some(pos[0] - d * 0.5), Some(pos[1] - d * 0.5), None, None)
                        .size(d, d)
                        .inert()
                        .looping(LoopSpec::scale(2.2, (pi % 6) as f64 * 0.35, 0.78, 1.56))
                        .shape(ring_sh),
                );
            }
        }

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(theme.border_radius)
            .fill(if cache.globe_outline.is_some() {
                if theme.dark {
                    hex(0x09101A)
                } else {
                    hex(0xF8FAFC)
                }
            } else {
                pal.ocean
            })
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<GeoMapUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, GeoMapUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .child(transformed_basemap)
            .child(layer2)
            .child(pulse_layer)
            .child(interactive_layer);

        if labels_on {
            let candidates: Vec<(usize, String, [f32; 2], f64)> = pts_canon
                .iter()
                .enumerate()
                .filter_map(|(idx, (_, label, cpos, r, _, val))| {
                    let s = vp.to_screen(*cpos);
                    if s[0] < -20.0 || s[0] > plot_w + 20.0 || s[1] < -12.0 || s[1] > plot_h + 12.0 {
                        return None;
                    }
                    Some((idx, label.clone(), [s[0], s[1] - *r - 7.0], *val))
                })
                .collect();
            let placed = place_region_labels(&candidates, [0.0, 0.0, plot_w, plot_h], 9.5, 36);
            let lbl_bg = opaque_over(pal.panel_bg.alpha(0.84), pal.ocean);
            let lbl_fg = ensure_chart_aa_contrast(theme.color_text, lbl_bg, theme.dark);
            let mut label_layer = el()
                .key(format!("{}/labels", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert();
            for item in placed {
                label_layer = label_layer.child(
                    el().key(format!("{}/lbl-{}", self.key, item.idx))
                        .pin(Some(item.x), Some(item.y), None, None)
                        .px(3.0)
                        .py(1.0)
                        .radius(2.0)
                        .fill(lbl_bg)
                        .child(
                            text(item.text)
                                .font(TextStyle::new(9.5, 500.0).lh(11.0))
                                .color(lbl_fg),
                        ),
                );
            }
            plot = plot.child(label_layer);
        }

        if let Some(inset) = &cache.scs_inset {
            let scs_key = ScsCacheKey {
                scope: active_scope,
                proj,
                dark: theme.dark,
                color_key: 0xD070_0000,
                classify_key: 0,
                data_fp: 0,
                plot_h_q: plot_h.round() as i32,
            };
            plot = plot.child(build_scs_inset_cached(
                &self.key,
                inset,
                &cache,
                None,
                plot_h,
                pal,
                loc,
                theme,
                scs_key,
                &store,
                &scope_id,
                cx,
            ));
        }

        plot = plot.child(build_zoom_toolbar(
            &self.key,
            eff_zoom,
            plot_h,
            &store,
            &scope_id,
            &handles,
            pal,
            loc,
            theme,
            cx,
        ));

        let tip_content = if let Some(pid) = ui.hover_pt.as_deref()
            && let Some(p) = self.points.iter().find(|pt| pt.id == pid)
        {
            let t = dot_value_norm(p.value, lo_v, hi_v);
            let swatch = p.color.unwrap_or_else(|| active_ramp.sample(t, theme.dark));
            let coord = format!("{:.2}°, {:.2}°", p.lon, p.lat);
            let content = (
                p.label.clone(),
                vec![
                    ChartTooltipRow::new("Coord", coord, None),
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(p.value, self.decimals), self.unit),
                        Some(swatch),
                    ),
                ],
            );
            handles.mirror.borrow_mut().last_tip = Some(content.clone());
            Some(content)
        } else {
            handles.mirror.borrow().last_tip.clone()
        };
        let tip = self.parts.apply_part(
            GeoMapPart::Tooltip,
            build_persistent_live_tooltip_card(
                &self.key,
                tip_content,
                &handles.live_tip_offset,
                &handles.live_tip_opacity,
                theme,
            ),
            theme,
        );
        let plot = self.parts.apply_part(GeoMapPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .child(plot)
            .child(tip);
        let ripple_labels = (
            if is_zh { "涟漪开" } else { "Ripple on" },
            if is_zh { "涟漪关" } else { "Ripple off" },
        );
        let header = build_map_header(
            &self.key,
            self.title,
            active_scope,
            ctrl_scope,
            self.show_scope_toggle && !is_custom,
            proj,
            ctrl_proj,
            self.show_projection_toggle && !is_custom,
            None,
            Some((active_ramp_enum, ctrl_ramp, self.show_palette_toggle)),
            self.show_labels_toggle,
            labels_on,
            ctrl_labels,
            self.show_ripple_toggle,
            is_ripple,
            ctrl_ripple,
            Some(ripple_labels),
            &store,
            &scope_id,
            &handles,
            loc,
            is_zh,
            theme,
        );
        let header = self.parts.apply_part(GeoMapPart::Header, header, theme);
        let legend = build_dot_map_legend(
            active_ramp,
            lo_v,
            hi_v,
            min_r,
            max_r,
            self.decimals,
            &self.unit,
            sec_fg,
            theme,
        );
        let legend = self.parts.apply_part(GeoMapPart::Legend, legend, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(plot_wrap)
            .child(legend);

        self.parts.apply_root(root, theme)
    }
}

type DotCanonItem = (String, String, [f32; 2], f32, Color, f64);

fn compute_point_value_bounds(points: &[GeoPointDatum]) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for p in points {
        if p.value.is_finite() {
            lo = lo.min(p.value);
            hi = hi.max(p.value);
        }
    }
    if !lo.is_finite() {
        (0.0, 100.0)
    } else {
        (lo, hi)
    }
}

#[inline]
fn dot_value_norm(val: f64, lo: f64, hi: f64) -> f32 {
    if !val.is_finite() {
        return 0.0;
    }
    let span = hi - lo;
    if !span.is_finite() || span.abs() < 1e-6 {
        0.5
    } else {
        ((val - lo) / span).clamp(0.0, 1.0) as f32
    }
}

#[inline]
fn dot_radius_for_norm(t: f32, min_r: f32, max_r: f32) -> f32 {
    let safe_t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    min_r + safe_t.sqrt() * (max_r - min_r).max(0.0)
}

#[allow(clippy::too_many_arguments)]
fn build_dot_overlay_shape(
    cache: &ProjectedMapCache,
    pts_canon: &[DotCanonItem],
    cw: f32,
    ch: f32,
    pad_x: f32,
    pad_y: f32,
    zoom: f32,
    pan: [f32; 2],
    hover_pt: Option<&str>,
    select_pt: Option<&str>,
    pal: MapPalette,
) -> Shape {
    let tf = MapViewportTransform::fit(cache.proj_bounds, cw, ch, pad_x, pad_y, zoom, pan);
    let mut shape = Shape::with_capacity(pts_canon.len() * 5 + 4);
    let collar_c = Color::WHITE;
    for (id, _, cpos, r, c, _) in pts_canon {
        let pos = tf.to_screen(*cpos);
        if pos[0] < -32.0 || pos[0] > cw + 32.0 || pos[1] < -32.0 || pos[1] > ch + 32.0 {
            continue;
        }
        let is_hov = hover_pt == Some(id.as_str());
        let is_sel = select_pt == Some(id.as_str());
        let eff_r = *r * if is_hov { 1.14 } else { 1.0 };
        let fill_c = opaque_over(c.alpha(c.a * if is_hov || is_sel { 0.96 } else { 0.84 }), pal.neutral_land);
        let ring_c = opaque_over(collar_c.alpha(0.92), pal.neutral_land);

        // Selected double ring (strictly opaque strokes -> `KIND_SEGMENT` fast path).
        if is_sel {
            shape = paint_ring_stroke(shape, pos[0], pos[1], eff_r + 5.0, 1.6, pal.select_border);
            shape = paint_ring_stroke(shape, pos[0], pos[1], eff_r + 2.2, 1.2, collar_c);
        } else if is_hov {
            shape = paint_ring_stroke(shape, pos[0], pos[1], eff_r + 3.6, 1.8, pal.hover_border);
        }

        // Filled proportional dot with crisp opaque collar stroke.
        shape = paint_disc(shape, pos[0], pos[1], eff_r, fill_c);
        shape = paint_ring_stroke(shape, pos[0], pos[1], eff_r, 1.2, ring_c);
    }
    shape
}

#[allow(clippy::too_many_arguments)]
fn build_dot_map_legend(
    active_ramp: ActiveRamp,
    lo: f64,
    hi: f64,
    min_r: f32,
    max_r: f32,
    decimals: usize,
    unit: &str,
    sec_fg: Color,
    theme: &AntTheme,
) -> El {
    let mid_r = (min_r + max_r) * 0.5;
    let size_dots = row().gap(10.0).center_y().children([
        (min_r.clamp(3.0, 8.0), lo),
        (mid_r.clamp(5.0, 11.0), (lo + hi) * 0.5),
        (max_r.clamp(7.0, 14.0), hi),
    ].into_iter().map(|(r, val)| {
        let d = r * 2.0;
        let dot_c = active_ramp.sample(dot_value_norm(val, lo, hi), theme.dark);
        row()
            .gap(4.0)
            .center_y()
            .child(el().size(d, d).radius(r).shrink_by(0.0).fill(dot_c))
            .child(
                text(format!("{}{unit}", format_chart_number(val, decimals)))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            )
    }));

    let bar_segs = 24usize;
    let ramp_bar = row()
        .w(140.0)
        .h(8.0)
        .radius(4.0)
        .clip_rounded(4.0)
        .border(1.0, theme.color_border_secondary)
        .children((0..bar_segs).map(|i| {
            let t = i as f32 / (bar_segs - 1) as f32;
            el().grow(1.0).h_full().fill(active_ramp.sample(t, theme.dark))
        }));

    row()
        .w_full()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .center_y()
        .child(size_dots)
        .child(ramp_bar)
}

#[inline]
fn zoom_octave_base(zoom: f32) -> (i32, f32) {
    let z = zoom.clamp(0.8, 8.0);
    if z < 1.45 {
        (0, 1.0)
    } else if z < 2.85 {
        (1, 2.0)
    } else if z < 5.70 {
        (2, 4.0)
    } else {
        (3, 8.0)
    }
}

fn compute_pan_bucket(pan: [f32; 2], plot_w: f32, plot_h: f32, baked_zoom: f32) -> ([i32; 2], [f32; 2]) {
    if baked_zoom <= 1.15 {
        return ([0, 0], [0.0, 0.0]);
    }
    let step_x = (plot_w * 0.4).max(80.0);
    let step_y = (plot_h * 0.4).max(80.0);
    let bx = (pan[0] / step_x).round() as i32;
    let by = (pan[1] / step_y).round() as i32;
    ([bx, by], [bx as f32 * step_x, by as f32 * step_y])
}

#[allow(clippy::too_many_arguments)]
fn build_choropleth_basemap_shape(
    cache: &ProjectedMapCache,
    fills: &[Color],
    cw: f32,
    ch: f32,
    pad_x: f32,
    pad_y: f32,
    baked_zoom: f32,
    baked_pan: [f32; 2],
    pal: MapPalette,
) -> Shape {
    let tf = MapViewportTransform::fit(cache.proj_bounds, cw, ch, pad_x, pad_y, baked_zoom, baked_pan);
    let aff = tf.affine();
    let stroke_w = (1.0 / baked_zoom.sqrt()).clamp(0.55, 1.15);
    let cull_rect = (baked_zoom > 1.15).then(|| tf.visible_canonical_bounds(cw, ch, 0.6));

    let mut shape = Shape::with_capacity(cache.features.len() * 3 + 24);
    if let (Some(g_area), Some(g_outline)) = (&cache.globe_area, &cache.globe_outline) {
        shape = shape.fill_area(&g_area.transformed(aff), pal.ocean);
        for line in &cache.graticule {
            let spts: Vec<[f32; 2]> = line.iter().map(|&p| tf.to_screen(p)).collect();
            shape = shape.stroke(spts, 0.65, pal.graticule);
        }
        let out_s: Vec<[f32; 2]> = g_outline.iter().map(|&p| tf.to_screen(p)).collect();
        shape = shape.stroke_with(out_s, true, 1.1, LineCap::Round, pal.neatline);
    } else {
        for line in &cache.graticule {
            let spts: Vec<[f32; 2]> = line.iter().map(|&p| tf.to_screen(p)).collect();
            shape = shape.stroke(spts, 0.65, pal.graticule);
        }
    }

    for (idx, feat) in cache.features.iter().enumerate() {
        if let Some(cr) = cull_rect
            && !aabb_intersects(feat.aabb, cr)
        {
            continue;
        }
        let fill = fills.get(idx).copied().unwrap_or(pal.neutral_land);
        shape = shape.fill_area(&feat.area.transformed(aff), fill);
        for ring in &feat.rings {
            let sring: Vec<[f32; 2]> = ring.iter().map(|&p| tf.to_screen(p)).collect();
            shape = shape.stroke_with(sring, true, stroke_w, LineCap::Round, pal.border);
        }
    }
    shape
}

#[allow(clippy::too_many_arguments)]
fn build_choropleth_overlay_shape(
    cache: &ProjectedMapCache,
    fills: &[Color],
    hover_idx: Option<usize>,
    select_idx: Option<usize>,
    cw: f32,
    ch: f32,
    pad_x: f32,
    pad_y: f32,
    baked_zoom: f32,
    baked_pan: [f32; 2],
    zoom_ratio: f32,
    dark: bool,
    pal: MapPalette,
) -> Shape {
    if hover_idx.is_none() && select_idx.is_none() {
        return Shape::new();
    }
    let tf = MapViewportTransform::fit(cache.proj_bounds, cw, ch, pad_x, pad_y, baked_zoom, baked_pan);
    let aff = tf.affine();
    let inv_r = 1.0 / zoom_ratio.clamp(0.45, 2.5);
    let sel_w = (2.0 * inv_r).clamp(1.0, 3.0);
    let hov_w = (2.0 * inv_r).clamp(1.0, 3.0);

    let mut shape = Shape::with_capacity(8);
    if let Some(idx) = select_idx
        && let Some(feat) = cache.features.get(idx)
    {
        for ring in &feat.rings {
            let sring: Vec<[f32; 2]> = ring.iter().map(|&p| tf.to_screen(p)).collect();
            shape = shape.stroke_with(sring, true, sel_w, LineCap::Round, pal.select_border);
        }
    }
    if let Some(idx) = hover_idx
        && let Some(feat) = cache.features.get(idx)
    {
        let base_fill = fills.get(idx).copied().unwrap_or(pal.neutral_land);
        shape = shape.fill_area(&feat.area.transformed(aff), lighten_or_highlight(base_fill, dark));
        for ring in &feat.rings {
            let sring: Vec<[f32; 2]> = ring.iter().map(|&p| tf.to_screen(p)).collect();
            shape = shape.stroke_with(sring, true, hov_w, LineCap::Round, pal.hover_border);
        }
    }
    shape
}

type ScatterPtCanon = (String, String, [f32; 2], f32, Color, f64);

#[allow(clippy::too_many_arguments)]
fn build_scatter_overlay_shape(
    cache: &ProjectedMapCache,
    fly_canon: &[([f32; 2], [f32; 2], Color)],
    pts_canon: &[ScatterPtCanon],
    cw: f32,
    ch: f32,
    pad_x: f32,
    pad_y: f32,
    zoom: f32,
    pan: [f32; 2],
    hover_pt: Option<&str>,
    hover_line: Option<usize>,
    pal: MapPalette,
) -> Shape {
    let tf = MapViewportTransform::fit(cache.proj_bounds, cw, ch, pad_x, pad_y, zoom, pan);
    let mut shape = Shape::with_capacity(fly_canon.len() * 4 + pts_canon.len() * 5);

    for (li, &(cp0, cp2, fc)) in fly_canon.iter().enumerate() {
        let is_hov = hover_line == Some(li);
        let arc_pts = sample_fly_arc(tf.to_screen(cp0), tf.to_screen(cp2), 28);
        // Pre-blend multi-segment arc strokes to opaque `a = 1.0` for `KIND_SEGMENT` fast path.
        let halo_c = opaque_over(fc.alpha(fc.a * if is_hov { 0.28 } else { 0.14 }), pal.fly_halo_bg);
        let core_c = opaque_over(fc.alpha(fc.a * if is_hov { 1.0 } else { 0.86 }), pal.ocean);
        shape = shape.stroke(arc_pts.clone(), if is_hov { 5.8 } else { 3.6 }, halo_c);
        shape = shape.stroke(arc_pts.clone(), if is_hov { 2.4 } else { 1.45 }, core_c);
        if let Some(tri) = arc_arrowhead(&arc_pts, if is_hov { 7.0 } else { 5.6 }) {
            shape = shape.fill(tri, opaque_over(fc, pal.ocean));
        }
    }

    let collar_c = Color::WHITE;
    for (id, _, cpos, r, c, _) in pts_canon {
        let pos = tf.to_screen(*cpos);
        if pos[0] < -24.0 || pos[0] > cw + 24.0 || pos[1] < -24.0 || pos[1] > ch + 24.0 {
            continue;
        }
        let is_hov = hover_pt == Some(id.as_str());
        // Glowing concentric borderless discs (no aliased `.border()` circles).
        shape = paint_disc(
            shape,
            pos[0],
            pos[1],
            *r * if is_hov { 1.7 } else { 1.55 },
            c.alpha(c.a * if is_hov { 0.24 } else { 0.12 }),
        );
        shape = paint_disc(
            shape,
            pos[0],
            pos[1],
            *r * if is_hov { 1.12 } else { 1.0 },
            c.alpha(c.a * if is_hov { 0.42 } else { 0.26 }),
        );
        let ring_c = opaque_over(c.alpha(c.a * if is_hov { 0.96 } else { 0.70 }), pal.neutral_land);
        shape = paint_ring_stroke(
            shape,
            pos[0],
            pos[1],
            *r * if is_hov { 1.12 } else { 1.0 },
            if is_hov { 1.75 } else { 1.0 },
            ring_c,
        );
        shape = paint_disc(shape, pos[0], pos[1], if is_hov { 5.6 } else { 4.6 }, collar_c);
        shape = paint_disc(shape, pos[0], pos[1], if is_hov { 3.8 } else { 3.2 }, opaque_over(*c, collar_c));
    }

    shape
}

#[allow(clippy::too_many_arguments)]
fn build_scs_inset_cached(
    key: &str,
    inset: &ScsInsetCache,
    cache: &ProjectedMapCache,
    feature_fills: Option<&[Color]>,
    plot_h: f32,
    pal: MapPalette,
    loc: &ChartsLocale,
    theme: &AntTheme,
    scs_key: ScsCacheKey,
    store: &WidgetStore,
    scope_id: &str,
    cx: &UiCtx,
) -> El {
    let inset_h = (plot_h * 0.34).clamp(84.0, 126.0);
    let inset_w = (inset_h * 0.78).round();

    // Keep cached SCS inset `Shape` entry alive in `WidgetStore` even when `cx.memo` hits cache.
    let _ = store.read_with::<CachedScsInset, _>(scope_id, key, |_| ());

    let store_s = store.clone();
    let scope_s = scope_id.to_owned();
    let key_s = key.to_owned();
    let scs_key_s = scs_key.clone();
    let shape_el = cx.with_scope(key).memo("scs-inset", scs_key, |_| {
        let sh = store_s
            .read_with::<CachedScsInset, _>(&scope_s, &key_s, |entry| {
                (entry.key == scs_key_s).then(|| entry.shape.clone())
            })
            .flatten()
            .unwrap_or_else(|| {
                let tf = MapViewportTransform::fit(
                    inset.proj_bounds,
                    inset_w,
                    inset_h,
                    4.0,
                    4.0,
                    1.0,
                    [0.0, 0.0],
                );
                let affine = tf.affine();
                let mut sh = Shape::with_capacity(
                    inset.graticule.len()
                        + inset.coastal_indices.len() * 2
                        + inset.islands.len()
                        + inset.lines.len(),
                );
                for line in &inset.graticule {
                    let spts: Vec<[f32; 2]> = line.iter().map(|&p| tf.to_screen(p)).collect();
                    sh = sh.stroke(spts, 0.5, pal.inset_graticule);
                }
                for &fi in &inset.coastal_indices {
                    let feat = &cache.features[fi];
                    let fill = feature_fills
                        .and_then(|fs| fs.get(fi).copied())
                        .unwrap_or(pal.neutral_land);
                    sh = sh.fill_area(&feat.area.transformed(affine), fill);
                    for ring in &feat.rings {
                        let sring: Vec<[f32; 2]> = ring.iter().map(|&p| tf.to_screen(p)).collect();
                        sh = sh.stroke_with(sring, true, 0.55, LineCap::Round, pal.border);
                    }
                }
                for (area, ring) in inset.island_areas.iter().zip(&inset.islands) {
                    sh = sh.fill_area(&area.transformed(affine), pal.island_fill);
                    let sring: Vec<[f32; 2]> = ring.iter().map(|&p| tf.to_screen(p)).collect();
                    sh = sh.stroke_with(sring, true, 0.45, LineCap::Round, pal.neatline);
                }
                for dash in &inset.lines {
                    let spts: Vec<[f32; 2]> = dash.iter().map(|&p| tf.to_screen(p)).collect();
                    sh = sh.stroke_with(spts, false, 1.6, LineCap::Round, pal.dash_line);
                }
                store_s.set_silent(
                    &scope_s,
                    &key_s,
                    CachedScsInset {
                        key: scs_key_s.clone(),
                        shape: sh.clone(),
                    },
                );
                sh
            });
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).shape(sh)
    });

    let lbl_fg = ensure_chart_aa_contrast(theme.color_text_secondary, pal.inset_ocean, theme.dark);
    el().key(format!("{key}/scs-inset"))
        .pin(None, None, Some(12.0), Some(12.0))
        .size(inset_w, inset_h)
        .radius(4.0)
        .fill(pal.inset_ocean)
        .border(1.0, pal.neatline)
        .clip_rounded(4.0)
        .inert()
        .child(shape_el)
        .child(
            el().pin(Some(4.0), None, None, Some(3.0))
                .px(3.0)
                .py(1.0)
                .radius(2.0)
                .fill(pal.inset_ocean)
                .child(
                    text(loc.south_china_sea.clone())
                        .font(TextStyle::new(9.5, 500.0).lh(11.0))
                        .color(lbl_fg),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_choropleth_legend(
    hover_t: Option<f32>,
    active_ramp: ActiveRamp,
    classify: &GeoClassifyMode,
    lo: f64,
    hi: f64,
    sorted_vals: &[f64],
    decimals: usize,
    unit: &str,
    sec_fg: Color,
    theme: &AntTheme,
) -> El {
    let pointer_track = if let Some(t) = hover_t {
        let px = (t * LEGEND_BAR_W).clamp(4.0, LEGEND_BAR_W - 4.0);
        let marker_sh = Shape::with_capacity(1).fill(
            vec![[px - 4.5, 0.0], [px + 4.5, 0.0], [px, 6.5]],
            theme.color_text,
        );
        el().w(LEGEND_BAR_W).h(8.0).inert().shape(marker_sh)
    } else {
        el().w(LEGEND_BAR_W).h(8.0)
    };

    let (bar_segs, tick_labels): (usize, Vec<String>) = match classify {
        GeoClassifyMode::Linear => (
            32,
            vec![
                format!("{}{unit}", format_chart_number(lo, decimals)),
                format!("{}{unit}", format_chart_number((lo + hi) * 0.5, decimals)),
                format!("{}{unit}", format_chart_number(hi, decimals)),
            ],
        ),
        GeoClassifyMode::Quantile => {
            let qs = quantile_breaks(sorted_vals, 5);
            let q_lo = qs.first().copied().unwrap_or(lo);
            let q_mid = qs.get(qs.len() / 2).copied().unwrap_or((lo + hi) * 0.5);
            let q_hi = qs.last().copied().unwrap_or(hi);
            (
                5,
                vec![
                    format!("{}{unit}", format_chart_number(q_lo, decimals)),
                    format!("{}{unit}", format_chart_number(q_mid, decimals)),
                    format!("{}{unit}", format_chart_number(q_hi, decimals)),
                ],
            )
        }
        GeoClassifyMode::Threshold(breaks) => {
            let clean = clean_sorted_breaks(breaks);
            let segs = (clean.len() + 1).clamp(1, 8);
            let mut lbls = Vec::with_capacity(3);
            lbls.push(format!("<{}{unit}", format_chart_number(clean.first().copied().unwrap_or(lo), decimals)));
            if clean.len() >= 2 {
                let mid = clean[clean.len() / 2];
                lbls.push(format!("{}{unit}", format_chart_number(mid, decimals)));
            }
            lbls.push(format!("≥{}{unit}", format_chart_number(clean.last().copied().unwrap_or(hi), decimals)));
            (segs, lbls)
        }
    };

    let legend_bar = row()
        .w(LEGEND_BAR_W)
        .h(10.0)
        .radius(5.0)
        .clip_rounded(5.0)
        .border(1.0, theme.color_border_secondary)
        .children((0..bar_segs).map(|i| {
            let t = if bar_segs <= 1 {
                0.5
            } else {
                i as f32 / (bar_segs - 1) as f32
            };
            el().grow(1.0)
                .h_full()
                .fill(active_ramp.sample(t, theme.dark))
        }));
    let ticks_row = row()
        .w(LEGEND_BAR_W)
        .justify_between()
        .center_y()
        .children(tick_labels.into_iter().map(|lbl| {
            text(lbl)
                .font(theme.font_tabular(10.0).lh(13.0))
                .color(sec_fg)
        }));
    row().w_full().justify_end().center_y().child(
        col()
            .gap(2.0)
            .child(pointer_track)
            .child(legend_bar)
            .child(ticks_row),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_zoom_toolbar(
    key: &str,
    zoom: f32,
    plot_h: f32,
    store: &WidgetStore,
    scope_id: &str,
    handles: &GeoLiveHandles,
    pal: MapPalette,
    loc: &ChartsLocale,
    theme: &AntTheme,
    cx: &UiCtx,
) -> El {
    let fg = ensure_chart_aa_contrast(theme.color_text, pal.panel_bg, theme.dark);
    let pill_bg = pal.panel_bg.alpha(if theme.dark { 0.86 } else { 0.88 });
    let icon_btn = |id: &str, icon: &'static Icon, label: &str, handler: TxHandler| {
        el().key(format!("{key}/{id}"))
            .role("button")
            .label(label.to_owned())
            .size(24.0, 24.0)
            .radius(999.0)
            .hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(AntIcon::new(icon).size(12.0).color(fg).build(cx))
    };

    let (st_zi, sid_zi, k_zi, h_zi) = (store.clone(), scope_id.to_owned(), key.to_owned(), handles.clone());
    let (st_zo, sid_zo, k_zo, h_zo) = (store.clone(), scope_id.to_owned(), key.to_owned(), handles.clone());
    let (st_zr, sid_zr, k_zr, h_zr) = (store.clone(), scope_id.to_owned(), key.to_owned(), handles.clone());

    row()
        .key(format!("{key}/zoom-bar"))
        .pin(Some(10.0), None, None, Some(10.0))
        .px(4.0)
        .py(2.0)
        .gap(2.0)
        .center_y()
        .radius(999.0)
        .fill(pill_bg)
        .border(1.0, theme.color_border_secondary)
        .box_shadow(Shadow {
            x: 0.0,
            y: 3.0,
            blur: 10.0,
            color: Color::BLACK.alpha(if theme.dark { 0.38 } else { 0.10 }),
            ..Shadow::default()
        })
        .child(icon_btn(
            "zoom-out",
            &core_icons::MINUS,
            &loc.zoom_out,
            TxHandler::from_erased(move |_, tx| {
                let (nz, np) = {
                    let mut m = h_zo.mirror.borrow_mut();
                    let w = m.measured_w.max(120.0);
                    let (nz, np) = MapViewportTransform::zoom_around_cursor(
                        m.zoom,
                        m.pan,
                        m.zoom / ZOOM_BTN_STEP,
                        [w * 0.5, plot_h * 0.5],
                        w,
                        plot_h,
                    );
                    m.zoom = nz;
                    m.pan = np;
                    let ratio = nz / m.baked_zoom.max(1e-4);
                    let off = [np[0] - m.baked_pan[0] * ratio, np[1] - m.baked_pan[1] * ratio];
                    h_zo.live_zoom_ratio.set(ratio);
                    h_zo.live_pan.set(off);
                    m.last_live_ratio = ratio;
                    m.last_live_offset = off;
                    m.choro_overlay_key = None;
                    m.scatter_overlay_key = None;
                    m.dot_overlay_key = None;
                    (nz, np)
                };
                st_zo.update(&sid_zo, &k_zo, GeoMapUiState::default, |u| {
                    u.zoom = nz;
                    u.pan_snapshot = np;
                });
                tx.instant();
            }),
        ))
        .child(
            text(format!("{}%", (zoom * 100.0).round() as i32))
                .key(format!("{key}/zoom-badge"))
                .font(theme.font_tabular(10.5).lh(13.0))
                .color(fg)
                .px(5.0),
        )
        .child(icon_btn(
            "zoom-in",
            &core_icons::PLUS,
            &loc.zoom_in,
            TxHandler::from_erased(move |_, tx| {
                let (nz, np) = {
                    let mut m = h_zi.mirror.borrow_mut();
                    let w = m.measured_w.max(120.0);
                    let (nz, np) = MapViewportTransform::zoom_around_cursor(
                        m.zoom,
                        m.pan,
                        m.zoom * ZOOM_BTN_STEP,
                        [w * 0.5, plot_h * 0.5],
                        w,
                        plot_h,
                    );
                    m.zoom = nz;
                    m.pan = np;
                    let ratio = nz / m.baked_zoom.max(1e-4);
                    let off = [np[0] - m.baked_pan[0] * ratio, np[1] - m.baked_pan[1] * ratio];
                    h_zi.live_zoom_ratio.set(ratio);
                    h_zi.live_pan.set(off);
                    m.last_live_ratio = ratio;
                    m.last_live_offset = off;
                    m.choro_overlay_key = None;
                    m.scatter_overlay_key = None;
                    m.dot_overlay_key = None;
                    (nz, np)
                };
                st_zi.update(&sid_zi, &k_zi, GeoMapUiState::default, |u| {
                    u.zoom = nz;
                    u.pan_snapshot = np;
                });
                tx.instant();
            }),
        ))
        .child(el().w(1.0).h(14.0).mx(2.0).fill(theme.color_split))
        .child(icon_btn(
            "zoom-reset",
            &core_icons::RELOAD,
            &loc.zoom_reset,
            TxHandler::from_erased(move |_, tx| {
                {
                    let mut m = h_zr.mirror.borrow_mut();
                    m.zoom = 1.0;
                    m.pan = [0.0, 0.0];
                    m.baked_zoom = 1.0;
                    m.baked_pan = [0.0, 0.0];
                    m.last_live_ratio = 1.0;
                    m.last_live_offset = [0.0, 0.0];
                    h_zr.live_zoom_ratio.set(1.0);
                    h_zr.live_pan.set([0.0, 0.0]);
                    m.choro_overlay_key = None;
                    m.scatter_overlay_key = None;
                    m.dot_overlay_key = None;
                }
                st_zr.update(&sid_zr, &k_zr, GeoMapUiState::default, |u| {
                    u.zoom = 1.0;
                    u.pan_snapshot = [0.0, 0.0];
                });
                tx.instant();
            }),
        ))
}

#[allow(clippy::too_many_arguments)]
fn build_map_header(
    key: &str,
    title: Option<String>,
    active_scope: GeoRegionScope,
    ctrl_scope: bool,
    show_scope_toggle: bool,
    active_proj: MapProjection,
    ctrl_proj: bool,
    show_proj_toggle: bool,
    classify_opt: Option<(&GeoClassifyMode, bool, bool, &[f64])>,
    palette_opt: Option<(Option<GeoColorRamp>, bool, bool)>,
    show_labels_toggle: bool,
    labels_on: bool,
    ctrl_labels: bool,
    show_anim_toggle: bool,
    is_anim: bool,
    ctrl_anim: bool,
    anim_labels: Option<(&str, &str)>,
    store: &WidgetStore,
    scope_id: &str,
    handles: &GeoLiveHandles,
    loc: &ChartsLocale,
    is_zh: bool,
    theme: &AntTheme,
) -> El {
    let mut header = row()
        .w_full()
        .min_w(0.0)
        .justify_between()
        .center_y()
        .flex_wrap()
        .gap(8.0);
    if let Some(t) = title {
        header = header.child(
            text(t)
                .font(theme.font_strong())
                .color(theme.color_text)
                .truncate(),
        );
    }
    let mut ctrls = row().w_full().min_w(0.0).gap(4.0).flex_wrap().center_y();
    if show_scope_toggle {
        for (sc, lbl) in [
            (GeoRegionScope::World, loc.map_world.as_str()),
            (GeoRegionScope::China, loc.map_china.as_str()),
        ] {
            let st_s = store.clone();
            let sid = scope_id.to_owned();
            let k_s = key.to_owned();
            let h_s = handles.clone();
            ctrls = ctrls.child(build_chip_button(
                format!("{key}/scope-{sc:?}"),
                lbl,
                active_scope == sc,
                theme,
                TxHandler::from_erased(move |_, tx| {
                    if !ctrl_scope {
                        {
                            let mut m = h_s.mirror.borrow_mut();
                            m.zoom = 1.0;
                            m.pan = [0.0, 0.0];
                            m.baked_zoom = 1.0;
                            m.baked_pan = [0.0, 0.0];
                            m.hover_idx = None;
                            m.hover_code = None;
                            m.hover_pt = None;
                            m.hover_line = None;
                            m.select_idx = None;
                            m.select_pt = None;
                            m.had_tip = false;
                            m.last_live_ratio = 1.0;
                            m.last_live_offset = [0.0, 0.0];
                            m.choro_overlay_key = None;
                            m.scatter_overlay_key = None;
                            m.dot_overlay_key = None;
                        }
                        h_s.live_zoom_ratio.set(1.0);
                        h_s.live_pan.set([0.0, 0.0]);
                        h_s.live_overlay.set(Shape::new());
                        st_s.update(&sid, &k_s, GeoMapUiState::default, |u| {
                            u.scope_override = Some(sc);
                            u.proj_override = None;
                            u.zoom = 1.0;
                            u.pan_snapshot = [0.0, 0.0];
                            u.hover_code = None;
                            u.hover_pt = None;
                            u.hover_line = None;
                            u.selected_code = None;
                        });
                        tx.instant();
                    }
                }),
            ));
        }
    }

    if show_proj_toggle {
        let projs: &[MapProjection] = match active_scope {
            GeoRegionScope::World => &[
                MapProjection::NaturalEarth,
                MapProjection::Mercator,
                MapProjection::Equirectangular,
            ],
            GeoRegionScope::China => &[MapProjection::AlbersChina, MapProjection::Mercator],
        };
        for &pr in projs {
            let st_p = store.clone();
            let sid_p = scope_id.to_owned();
            let k_p = key.to_owned();
            let h_p = handles.clone();
            ctrls = ctrls.child(build_chip_button(
                format!("{key}/proj-{pr:?}"),
                projection_label(pr, is_zh),
                active_proj == pr,
                theme,
                TxHandler::from_erased(move |_, tx| {
                    if !ctrl_proj {
                        {
                            let mut m = h_p.mirror.borrow_mut();
                            m.zoom = 1.0;
                            m.pan = [0.0, 0.0];
                            m.baked_zoom = 1.0;
                            m.baked_pan = [0.0, 0.0];
                            m.hover_idx = None;
                            m.hover_code = None;
                            m.hover_pt = None;
                            m.hover_line = None;
                            m.had_tip = false;
                            m.last_live_ratio = 1.0;
                            m.last_live_offset = [0.0, 0.0];
                            m.choro_overlay_key = None;
                            m.scatter_overlay_key = None;
                            m.dot_overlay_key = None;
                        }
                        h_p.live_zoom_ratio.set(1.0);
                        h_p.live_pan.set([0.0, 0.0]);
                        h_p.live_overlay.set(Shape::new());
                        st_p.update(&sid_p, &k_p, GeoMapUiState::default, |u| {
                            u.proj_override = Some(pr);
                            u.zoom = 1.0;
                            u.pan_snapshot = [0.0, 0.0];
                            u.hover_code = None;
                        });
                        tx.instant();
                    }
                }),
            ));
        }
    }

    if let Some((active_cls, ctrl_cls, true, default_breaks)) = classify_opt {
        let breaks_owned = default_breaks.to_vec();
        let active_tag = active_cls.tag();
        for (tag, id, lbl) in [
            (0u8, "Linear", if is_zh { "线性" } else { "Linear" }),
            (1u8, "Quantile", if is_zh { "分位" } else { "Quantile" }),
            (2u8, "Threshold", if is_zh { "阈值" } else { "Threshold" }),
        ] {
            let st_c = store.clone();
            let sid_c = scope_id.to_owned();
            let k_c = key.to_owned();
            let brk = breaks_owned.clone();
            ctrls = ctrls.child(build_chip_button(
                format!("{key}/classify-{id}"),
                lbl,
                active_tag == tag,
                theme,
                TxHandler::from_erased(move |_, tx| {
                    if !ctrl_cls {
                        let next_mode = match tag {
                            0 => GeoClassifyMode::Linear,
                            1 => GeoClassifyMode::Quantile,
                            _ => GeoClassifyMode::Threshold(brk.clone()),
                        };
                        st_c.update(&sid_c, &k_c, GeoMapUiState::default, |u| {
                            u.classify_override = Some(next_mode);
                        });
                        tx.instant();
                    }
                }),
            ));
        }
    }

    if let Some((active_ramp, ctrl_ramp, true)) = palette_opt {
        for ramp in GeoColorRamp::all() {
            let st_r = store.clone();
            let sid_r = scope_id.to_owned();
            let k_r = key.to_owned();
            ctrls = ctrls.child(build_chip_button(
                format!("{key}/ramp-{ramp:?}"),
                ramp.label(is_zh),
                active_ramp == Some(ramp),
                theme,
                TxHandler::from_erased(move |_, tx| {
                    if !ctrl_ramp {
                        st_r.update(&sid_r, &k_r, GeoMapUiState::default, |u| {
                            u.ramp_override = Some(ramp);
                        });
                        tx.instant();
                    }
                }),
            ));
        }
    }

    if show_labels_toggle {
        let st_l = store.clone();
        let sid_l = scope_id.to_owned();
        let k_l = key.to_owned();
        ctrls = ctrls.child(build_chip_button(
            format!("{key}/labels-toggle"),
            if is_zh { "标签" } else { "Labels" },
            labels_on,
            theme,
            TxHandler::from_erased(move |_, tx| {
                if !ctrl_labels {
                    st_l.update(&sid_l, &k_l, GeoMapUiState::default, |u| {
                        u.labels_override = Some(!labels_on);
                    });
                    tx.instant();
                }
            }),
        ));
    }

    if show_anim_toggle {
        let st_a = store.clone();
        let sid_a = scope_id.to_owned();
        let k_a = key.to_owned();
        let lbl = if let Some((on_lbl, off_lbl)) = anim_labels {
            if is_anim { on_lbl } else { off_lbl }
        } else if is_anim {
            loc.pulse_on.as_str()
        } else {
            loc.pulse_off.as_str()
        };
        ctrls = ctrls.child(build_chip_button(
            format!("{key}/anim-toggle"),
            lbl,
            is_anim,
            theme,
            TxHandler::from_erased(move |_, tx| {
                if !ctrl_anim {
                    st_a.update(&sid_a, &k_a, GeoMapUiState::default, |u| {
                        u.animated_override = Some(!is_anim);
                    });
                    tx.instant();
                }
            }),
        ));
    }
    header.child(ctrls)
}

fn is_valid_projection_for_scope(proj: MapProjection, scope: GeoRegionScope) -> bool {
    match scope {
        GeoRegionScope::World => matches!(
            proj,
            MapProjection::NaturalEarth | MapProjection::Mercator | MapProjection::Equirectangular
        ),
        GeoRegionScope::China => matches!(proj, MapProjection::AlbersChina | MapProjection::Mercator),
    }
}

fn projection_label(proj: MapProjection, is_zh: bool) -> &'static str {
    match (proj, is_zh) {
        (MapProjection::NaturalEarth, true) => "自然地球",
        (MapProjection::NaturalEarth, false) => "NE",
        (MapProjection::AlbersChina, true) => "阿尔伯斯",
        (MapProjection::AlbersChina, false) => "Albers",
        (MapProjection::Mercator, true) => "墨卡托",
        (MapProjection::Mercator, false) => "Mercator",
        (MapProjection::Equirectangular, true) => "等距圆柱",
        (MapProjection::Equirectangular, false) => "Equirect",
    }
}

fn short_region_label(
    feat: &super::geo_projection::ProjectedFeatureCache,
    scope: GeoRegionScope,
    is_zh: bool,
) -> String {
    if scope == GeoRegionScope::China {
        if is_zh {
            super::geo_data::strip_cn_admin_suffix(&feat.name_zh).to_owned()
        } else if !feat.alt_code.is_empty() {
            feat.alt_code.clone()
        } else {
            feat.name_en.clone()
        }
    } else if is_zh {
        if feat.name_zh.chars().count() <= 4 && !feat.name_zh.is_empty() {
            feat.name_zh.clone()
        } else {
            feat.code.clone()
        }
    } else if feat.name_en.len() <= 8 && !feat.name_en.is_empty() {
        feat.name_en.clone()
    } else {
        feat.code.clone()
    }
}

/// Greedy screen-space AABB collision-rejection label placer ordered by descending priority.
pub(crate) fn place_region_labels(
    candidates: &[(usize, String, [f32; 2], f64)],
    bounds: [f32; 4], // [x, y, w, h]
    font_size: f32,
    max_labels: usize,
) -> Vec<PlacedLabel> {
    let mut ordered: Vec<&(usize, String, [f32; 2], f64)> = candidates.iter().collect();
    ordered.sort_by(|a, b| {
        let pa = if a.3.is_finite() { a.3 } else { f64::NEG_INFINITY };
        let pb = if b.3.is_finite() { b.3 } else { f64::NEG_INFINITY };
        pb.total_cmp(&pa).then_with(|| a.0.cmp(&b.0))
    });

    let [bx, by, bw, bh] = bounds;
    let margin = 4.0_f32;
    let pad_h = 6.0_f32;
    let h = font_size + 4.0;
    let mut placed: Vec<PlacedLabel> = Vec::new();

    for &(idx, ref label, center, _) in ordered {
        if placed.len() >= max_labels {
            break;
        }
        if !center[0].is_finite() || !center[1].is_finite() || label.is_empty() {
            continue;
        }
        let text_w: f32 = label
            .chars()
            .map(|c| {
                if c.is_ascii() {
                    font_size * 0.60
                } else {
                    font_size * 1.05
                }
            })
            .sum();
        let w = (text_w + pad_h).max(16.0);
        let x = center[0] - w * 0.5;
        let y = center[1] - h * 0.5;
        if x < bx + margin || x + w > bx + bw - margin || y < by + margin || y + h > by + bh - margin
        {
            continue;
        }
        let rect = [x - margin, x + w + margin, y - margin, y + h + margin];
        let collides = placed
            .iter()
            .any(|p| aabb_intersects(rect, [p.x, p.x + p.w, p.y, p.y + p.h]));
        if !collides {
            placed.push(PlacedLabel {
                idx,
                text: label.clone(),
                x,
                y,
                w,
                h,
            });
        }
    }
    placed
}

fn build_region_lookup(data: &[GeoRegionDatum]) -> HashMap<String, &GeoRegionDatum> {
    let mut map = HashMap::with_capacity(data.len());
    for d in data {
        map.insert(normalize_lookup_key(&d.code), d);
    }
    map
}

fn compute_value_stats(data: &[GeoRegionDatum]) -> (f64, f64, f64, Vec<f64>) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut total = 0.0_f64;
    let mut sorted = Vec::with_capacity(data.len());
    for d in data {
        if d.value.is_finite() {
            lo = lo.min(d.value);
            hi = hi.max(d.value);
            sorted.push(d.value);
            if d.value > 0.0 {
                total += d.value;
            }
        }
    }
    sorted.sort_by(f64::total_cmp);
    if !lo.is_finite() {
        (0.0, 100.0, 0.0, sorted)
    } else {
        (lo, hi, total, sorted)
    }
}

fn clean_sorted_breaks(breaks: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = breaks.iter().copied().filter(|v| v.is_finite()).collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

fn quantile_breaks(sorted_vals: &[f64], bins: usize) -> Vec<f64> {
    let n = sorted_vals.len();
    if n == 0 || bins == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![sorted_vals[0]];
    }
    let mut out = Vec::with_capacity(bins + 1);
    for k in 0..=bins {
        let pos = ((n - 1) * k) as f64 / bins as f64;
        let i0 = pos.floor() as usize;
        let i1 = pos.ceil().min((n - 1) as f64) as usize;
        let frac = pos - i0 as f64;
        let v = sorted_vals[i0] * (1.0 - frac) + sorted_vals[i1] * frac;
        out.push(v);
    }
    out
}

fn compute_default_thresholds(sorted_vals: &[f64]) -> Vec<f64> {
    let n = sorted_vals.len();
    if n < 2 {
        return vec![25.0, 50.0, 75.0];
    }
    let q = quantile_breaks(sorted_vals, 5);
    let inner = clean_sorted_breaks(&q[1..q.len().saturating_sub(1)]);
    if inner.is_empty() {
        vec![sorted_vals[0]]
    } else {
        inner
    }
}

/// Maps `value` to normalized `t` in `[0.0, 1.0]` under `mode` without ever producing `NaN`.
pub(crate) fn classify_value(
    value: f64,
    lo: f64,
    hi: f64,
    sorted_vals: &[f64],
    mode: &GeoClassifyMode,
) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    match mode {
        GeoClassifyMode::Linear => {
            let span = (hi - lo).max(1e-6);
            ((value - lo) / span).clamp(0.0, 1.0) as f32
        }
        GeoClassifyMode::Quantile => {
            let n = sorted_vals.len();
            if n <= 1 || (sorted_vals[n - 1] - sorted_vals[0]).abs() < 1e-9 {
                return 0.5;
            }
            let pos = sorted_vals.partition_point(|&v| v < value);
            let frac = (pos as f64 / (n - 1) as f64).clamp(0.0, 1.0);
            let bin = (frac * 5.0).floor().min(4.0) as usize;
            bin as f32 / 4.0
        }
        GeoClassifyMode::Threshold(breaks) => {
            let clean = clean_sorted_breaks(breaks);
            if clean.is_empty() {
                let span = (hi - lo).max(1e-6);
                return ((value - lo) / span).clamp(0.0, 1.0) as f32;
            }
            let bin = clean.partition_point(|&b| b <= value);
            (bin as f32 / clean.len() as f32).clamp(0.0, 1.0)
        }
    }
}

fn hash_region_data(data: &[GeoRegionDatum]) -> u64 {
    let mut h = DefaultHasher::new();
    data.len().hash(&mut h);
    for d in data {
        d.code.hash(&mut h);
        normalize_f64(d.value).to_bits().hash(&mut h);
    }
    h.finish()
}

fn hash_scatter_data(points: &[GeoPointDatum], fly_lines: &[GeoFlyLine]) -> u64 {
    let mut h = DefaultHasher::new();
    points.len().hash(&mut h);
    for p in points {
        p.id.hash(&mut h);
        p.lon.to_bits().hash(&mut h);
        p.lat.to_bits().hash(&mut h);
        normalize_f64(p.value).to_bits().hash(&mut h);
    }
    fly_lines.len().hash(&mut h);
    for fl in fly_lines {
        fl.from_lon.to_bits().hash(&mut h);
        fl.from_lat.to_bits().hash(&mut h);
        fl.to_lon.to_bits().hash(&mut h);
        fl.to_lat.to_bits().hash(&mut h);
    }
    h.finish()
}

fn format_bilingual_name(name_zh: &str, name_en: &str, is_zh: bool) -> String {
    if name_zh == name_en || name_zh.is_empty() {
        name_en.to_owned()
    } else if name_en.is_empty() {
        name_zh.to_owned()
    } else if is_zh {
        format!("{name_zh} · {name_en}")
    } else {
        format!("{name_en} · {name_zh}")
    }
}

fn lighten_or_highlight(color: Color, dark: bool) -> Color {
    if dark {
        mix(Color::WHITE, color, 0.14)
    } else {
        mix(Color::WHITE, color, 0.18)
    }
}

fn place_clamped_tooltip(
    anchor: [f32; 2],
    plot_w: f32,
    plot_h: f32,
    tip_w: f32,
    tip_h: f32,
) -> (f32, f32) {
    let tx = if anchor[0] > plot_w * 0.58 {
        anchor[0] - tip_w - 14.0
    } else {
        anchor[0] + 14.0
    };
    let ty = if anchor[1] > plot_h * 0.62 {
        anchor[1] - tip_h - 12.0
    } else {
        anchor[1] + 12.0
    };
    (
        tx.clamp(8.0, (plot_w - tip_w - 8.0).max(8.0)),
        ty.clamp(8.0, (plot_h - tip_h - 8.0).max(8.0)),
    )
}

fn sample_fly_arc(p0: [f32; 2], p2: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let dx = p2[0] - p0[0];
    let dy = p2[1] - p0[1];
    let dist = dx.hypot(dy);
    let lift = (dist * 0.18).clamp(14.0, 68.0);
    // Curve gently upward/poleward relative to screen horizon for readable arcs.
    let (nx, ny) = if dist > 1e-3 {
        let mut px = -dy / dist;
        let mut py = dx / dist;
        if py > 0.0 {
            px = -px;
            py = -py;
        }
        (px * 0.35, (py * 0.65 - 0.35).clamp(-1.0, -0.35))
    } else {
        (0.0, -1.0)
    };
    let mx = (p0[0] + p2[0]) * 0.5 + nx * lift;
    let my = (p0[1] + p2[1]) * 0.5 + ny * lift;
    let n = steps.max(8);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        pts.push([
            mt * mt * p0[0] + 2.0 * mt * t * mx + t * t * p2[0],
            mt * mt * p0[1] + 2.0 * mt * t * my + t * t * p2[1],
        ]);
    }
    pts
}

fn arc_arrowhead(pts: &[[f32; 2]], size: f32) -> Option<Vec<[f32; 2]>> {
    if pts.len() < 4 {
        return None;
    }
    let idx = ((pts.len() - 1) * 88) / 100;
    let tip = pts[idx.min(pts.len() - 1)];
    let prev = pts[idx.saturating_sub(1)];
    let dx = tip[0] - prev[0];
    let dy = tip[1] - prev[1];
    let len = dx.hypot(dy);
    if len < 1e-4 {
        return None;
    }
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let half_w = size * 0.46;
    Some(vec![
        tip,
        [tip[0] - ux * size + px * half_w, tip[1] - uy * size + py * half_w],
        [tip[0] - ux * size - px * half_w, tip[1] - uy * size - py * half_w],
    ])
}

fn min_dist_to_polyline(pt: [f32; 2], poly: &[[f32; 2]]) -> f32 {
    let mut best = f32::INFINITY;
    for seg in poly.windows(2) {
        let d = dist_point_to_segment(pt, seg[0], seg[1]);
        if d < best {
            best = d;
        }
    }
    best
}

fn dist_point_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_palette_strokes_are_strictly_opaque() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let pal = MapPalette::from_theme(&theme);
            for (name, c) in [
                ("ocean", pal.ocean),
                ("inset_ocean", pal.inset_ocean),
                ("neatline", pal.neatline),
                ("graticule", pal.graticule),
                ("inset_graticule", pal.inset_graticule),
                ("border", pal.border),
                ("hover_border", pal.hover_border),
                ("select_border", pal.select_border),
                ("dash_line", pal.dash_line),
            ] {
                assert!(
                    c.a >= 0.9995,
                    "dark={} palette stroke `{name}` must be opaque for KIND_SEGMENT fast path, got a={}",
                    theme.dark,
                    c.a
                );
            }
        }
    }

    #[test]
    fn classify_modes_handle_linear_quantile_threshold_and_edge_cases() {
        let vals = vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0];
        let (lo, hi) = (10.0, 100.0);

        // Linear
        assert!((classify_value(10.0, lo, hi, &vals, &GeoClassifyMode::Linear) - 0.0).abs() < 1e-5);
        assert!((classify_value(55.0, lo, hi, &vals, &GeoClassifyMode::Linear) - 0.5).abs() < 1e-5);
        assert!((classify_value(100.0, lo, hi, &vals, &GeoClassifyMode::Linear) - 1.0).abs() < 1e-5);
        assert!(classify_value(f64::NAN, lo, hi, &vals, &GeoClassifyMode::Linear).is_finite());

        // Quantile (monotonic across 5 bins)
        let q_low = classify_value(10.0, lo, hi, &vals, &GeoClassifyMode::Quantile);
        let q_mid = classify_value(55.0, lo, hi, &vals, &GeoClassifyMode::Quantile);
        let q_high = classify_value(100.0, lo, hi, &vals, &GeoClassifyMode::Quantile);
        assert!((q_low - 0.0).abs() < 1e-5);
        assert!(q_mid > q_low && q_mid < q_high);
        assert!((q_high - 1.0).abs() < 1e-5);

        // Constant & singleton edge cases
        assert!(classify_value(42.0, 42.0, 42.0, &[42.0], &GeoClassifyMode::Quantile).is_finite());
        assert!(classify_value(42.0, 42.0, 42.0, &[], &GeoClassifyMode::Linear).is_finite());

        // Threshold (unsorted input + NaN ignored)
        let mode = GeoClassifyMode::Threshold(vec![80.0, f64::NAN, 20.0, 50.0]);
        assert!((classify_value(10.0, lo, hi, &vals, &mode) - 0.0).abs() < 1e-5);
        assert!((classify_value(20.0, lo, hi, &vals, &mode) - 1.0 / 3.0).abs() < 1e-4);
        assert!((classify_value(60.0, lo, hi, &vals, &mode) - 2.0 / 3.0).abs() < 1e-4);
        assert!((classify_value(95.0, lo, hi, &vals, &mode) - 1.0).abs() < 1e-5);

        // Empty threshold falls back to linear
        let empty_t = GeoClassifyMode::Threshold(Vec::new());
        assert!((classify_value(55.0, lo, hi, &vals, &empty_t) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn color_ramps_produce_distinct_opaque_light_and_dark_colors() {
        for ramp in GeoColorRamp::all() {
            for dark in [false, true] {
                let c0 = ramp.sample(0.0, dark);
                let c1 = ramp.sample(0.5, dark);
                let c2 = ramp.sample(1.0, dark);
                for c in [c0, c1, c2] {
                    assert!(c.a >= 0.9995, "{ramp:?} dark={dark} must be opaque");
                    assert!(c.r.is_finite() && c.g.is_finite() && c.b.is_finite());
                }
                let diff = (c0.r - c2.r).abs() + (c0.g - c2.g).abs() + (c0.b - c2.b).abs();
                assert!(diff > 0.25, "{ramp:?} dark={dark} endpoints too close: {diff}");
            }
            assert!(ramp.sample(f32::NAN, false).r.is_finite());
        }
    }

    #[test]
    fn label_collision_rejection_keeps_higher_priority_and_bounds() {
        let candidates = vec![
            (0, "High".into(), [120.0, 100.0], 95.0),
            (1, "Overlap".into(), [122.0, 101.0], 20.0),
            (2, "Far".into(), [260.0, 100.0], 50.0),
            (3, "OutOfBounds".into(), [2.0, 100.0], 120.0),
        ];
        let placed = place_region_labels(&candidates, [0.0, 0.0, 400.0, 200.0], 9.5, 10);
        let ids: Vec<usize> = placed.iter().map(|p| p.idx).collect();
        assert!(ids.contains(&0), "high-priority label must be placed: {placed:?}");
        assert!(!ids.contains(&1), "overlapping lower-priority label must be rejected: {placed:?}");
        assert!(ids.contains(&2), "non-overlapping label must be placed: {placed:?}");
        assert!(!ids.contains(&3), "out-of-bounds label must be rejected: {placed:?}");

        for i in 0..placed.len() {
            let a = &placed[i];
            assert!(a.x >= 4.0 && a.x + a.w <= 396.0 && a.y >= 4.0 && a.y + a.h <= 196.0);
            for b in &placed[(i + 1)..] {
                assert!(
                    !aabb_intersects(
                        [a.x, a.x + a.w, a.y, a.y + a.h],
                        [b.x, b.x + b.w, b.y, b.y + b.h]
                    ),
                    "placed labels overlapped: {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn zoom_octave_and_pan_bucket_keep_fine_gestures_cached() {
        assert_eq!(zoom_octave_base(1.0), (0, 1.0));
        assert_eq!(zoom_octave_base(1.15), (0, 1.0));
        assert_eq!(zoom_octave_base(1.40), (0, 1.0));
        assert_eq!(zoom_octave_base(2.0), (1, 2.0));
        assert_eq!(zoom_octave_base(5.96), (3, 8.0));

        assert_eq!(compute_pan_bucket([120.0, -80.0], 640.0, 400.0, 1.0), ([0, 0], [0.0, 0.0]));
        let (b0, _) = compute_pan_bucket([10.0, 5.0], 640.0, 400.0, 4.0);
        let (b1, _) = compute_pan_bucket([40.0, -20.0], 640.0, 400.0, 4.0);
        assert_eq!(b0, b1, "small pan deltas stay in the same frustum bucket");
    }

    #[test]
    fn cartographic_palette_and_tooltip_clamping_match_spec() {
        let light = MapPalette::from_theme(&AntTheme::light());
        let dark = MapPalette::from_theme(&AntTheme::dark());
        let eq_c = |a: Color, b: Color| {
            (a.r - b.r).abs() < 1e-3 && (a.g - b.g).abs() < 1e-3 && (a.b - b.b).abs() < 1e-3
        };
        assert!(eq_c(light.ocean, hex(0xEFF4F9)), "light ocean must be #EFF4F9");
        assert!(eq_c(dark.ocean, hex(0x0D1520)), "dark ocean must be #0D1520");
        assert!(eq_c(dark.hover_border, hex(0xFAAD14)), "dark hover outline must be #FAAD14");
        assert!(eq_c(light.hover_border, hex(0x003EB3)), "light hover outline must be #003EB3");

        for anchor in [[0.0, 0.0], [639.0, 0.0], [0.0, 399.0], [639.0, 399.0]] {
            let (tx, ty) = place_clamped_tooltip(anchor, 640.0, 400.0, CHORO_TIP_W, CHORO_TIP_H);
            assert!(
                tx >= 8.0 && tx + CHORO_TIP_W <= 632.0 && ty >= 8.0 && ty + CHORO_TIP_H <= 392.0,
                "tooltip out of bounds for anchor {anchor:?}: ({tx}, {ty})"
            );
        }

        let scatter = GeoScatterMap::new("t-scatter", vec![]);
        assert!(!scatter.default_animated, "GeoScatterMap must default to static 0-FPS idle");
    }

    #[test]
    fn dot_map_defaults_size_color_and_renders_both_themes() {
        let mut nan_pt = GeoPointDatum::new("gz", "Guangzhou", 113.3, 23.1, 0.0);
        nan_pt.value = f64::NAN;
        let pts = vec![
            GeoPointDatum::new("bj", "Beijing", 116.4, 39.9, 100.0),
            GeoPointDatum::new("sh", "Shanghai", 121.5, 31.2, 400.0),
            nan_pt,
        ];
        let dm = DotMap::new("t-dots", pts.clone());
        assert!(!dm.default_ripple, "DotMap must default ripple=false for 0-FPS idle");
        assert!(dm.ripple.is_none());

        let (lo, hi) = compute_point_value_bounds(&pts);
        assert!((lo - 100.0).abs() < 1e-6 && (hi - 400.0).abs() < 1e-6);
        assert!((dot_value_norm(100.0, lo, hi) - 0.0).abs() < 1e-5);
        assert!((dot_value_norm(400.0, lo, hi) - 1.0).abs() < 1e-5);
        assert_eq!(dot_value_norm(f64::NAN, lo, hi), 0.0);
        assert!((dot_value_norm(50.0, 50.0, 50.0) - 0.5).abs() < 1e-5);
        assert!((dot_radius_for_norm(0.0, 4.5, 16.0) - 4.5).abs() < 1e-4);
        assert!((dot_radius_for_norm(1.0, 4.5, 16.0) - 16.0).abs() < 1e-4);

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = DotMap::new("dm-world", pts.clone())
                .title("Dots")
                .size_range(5.0, 15.0)
                .color_ramp(GeoColorRamp::Viridis)
                .show_ripple_toggle(true)
                .show_palette_toggle(true)
                .animate(ChartAnimate::fade_in())
                .replay_token(1)
                .build(&cx);
            let _ = ChoroplethMap::new("ch-anim")
                .animate(ChartAnimate::fade_in())
                .replay_token(2)
                .build(&cx);
            let _ = GeoScatterMap::new("sc-anim", pts.clone())
                .animate(ChartAnimate::fade_in())
                .replay_token(3)
                .build(&cx);
        }
    }
}
