//! Native GPU offline vector maps ([`ChoroplethMap`] & [`GeoScatterMap`]) aligned with
//! `@ant-design/maps`. Zero external GeoJSON files and zero network requests; uses static
//! World & China polygons from [`super::geo_data`]. Strict `0-FPS` idle.

use std::collections::HashMap;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, TxHandler, col, el, row, text};

use super::common::{
    ChartTooltipRow, build_chip_button, build_tooltip_card, paint_disc, paint_ring_stroke,
    place_tooltip_x,
};
use super::geo_data::{GeoRegionScope, features_for, point_in_polygon, project_lon_lat, scope_bounds};
use super::theme::{
    ChartColorScale, chart_recessed, chart_surface, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Choropleth region value binding (`code` matches `GeoFeature::code`, e.g. `"CN"`, `"US"`, `"EC"`).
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
            value: value.max(0.0),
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

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Debug)]
struct GeoMapUiState {
    scope_override: Option<GeoRegionScope>,
    zoom: f32,
    hover_code: Option<String>,
    hover_pt: Option<String>,
    measured_w: f32,
}

impl Default for GeoMapUiState {
    fn default() -> Self {
        Self {
            scope_override: None,
            zoom: 1.0,
            hover_code: None,
            hover_pt: None,
            measured_w: 580.0,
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

/// Offline vector regional choropleth map (`@ant-design/maps` `Choropleth`) with color scale legend,
/// World/China switching, zoom controls, and ray-cast hover tooltip. Strict `0-FPS` idle.
pub struct ChoroplethMap {
    key: String,
    title: Option<String>,
    scope: Option<GeoRegionScope>,
    default_scope: GeoRegionScope,
    show_scope_toggle: bool,
    world_data: Vec<GeoRegionDatum>,
    china_data: Vec<GeoRegionDatum>,
    scale: ChartColorScale,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<GeoMapPart>,
}

impl ChoroplethMap {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            scope: None,
            default_scope: GeoRegionScope::World,
            show_scope_toggle: true,
            world_data: Vec::new(),
            china_data: Vec::new(),
            scale: ChartColorScale::SequentialBlue,
            height: 290.0,
            unit: String::new(),
            decimals: 0,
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

    pub fn world_data(mut self, data: Vec<GeoRegionDatum>) -> Self {
        self.world_data = data;
        self
    }

    pub fn china_data(mut self, data: Vec<GeoRegionDatum>) -> Self {
        self.china_data = data;
        self
    }

    pub fn scale(mut self, scale: ChartColorScale) -> Self {
        self.scale = scale;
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

        let ctrl_scope = self.scope.is_some();
        let active_scope = self
            .scope
            .unwrap_or_else(|| ui.scope_override.unwrap_or(self.default_scope));
        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let features = features_for(active_scope);
        let data = match active_scope {
            GeoRegionScope::World => &self.world_data,
            GeoRegionScope::China => &self.china_data,
        };
        let lookup: HashMap<&str, &GeoRegionDatum> =
            data.iter().map(|d| (d.code.as_str(), d)).collect();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for d in data {
            if d.value.is_finite() {
                lo = lo.min(d.value);
                hi = hi.max(d.value);
            }
        }
        if !lo.is_finite() {
            lo = 0.0;
            hi = 100.0;
        }
        let span = (hi - lo).max(1e-6);

        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            580.0
        };
        let plot_h = self.height;
        let bounds = scope_bounds(active_scope);

        let mut shape = Shape::with_capacity(features.len() * 2 + 8).view_box(plot_w, plot_h);
        // Subtle graticule lines
        let step_lon = if active_scope == GeoRegionScope::World { 60.0 } else { 15.0 };
        let mut lon = bounds[0];
        while lon <= bounds[1] {
            let p0 = project_lon_lat(lon, bounds[2], bounds, plot_w, plot_h, ui.zoom);
            let p1 = project_lon_lat(lon, bounds[3], bounds, plot_w, plot_h, ui.zoom);
            shape = shape.segment(p0, p1, 0.8, LineCap::Butt, theme.color_split.alpha(0.45));
            lon += step_lon;
        }
        let step_lat = if active_scope == GeoRegionScope::World { 30.0 } else { 10.0 };
        let mut lat = bounds[2];
        while lat <= bounds[3] {
            let p0 = project_lon_lat(bounds[0], lat, bounds, plot_w, plot_h, ui.zoom);
            let p1 = project_lon_lat(bounds[1], lat, bounds, plot_w, plot_h, ui.zoom);
            shape = shape.segment(p0, p1, 0.8, LineCap::Butt, theme.color_split.alpha(0.45));
            lat += step_lat;
        }

        let mut hit_polys: Vec<(String, Vec<[f32; 2]>)> = Vec::with_capacity(features.len());
        let mut hover_anchor = [plot_w * 0.5, plot_h * 0.5];
        for feat in features {
            let poly: Vec<[f32; 2]> = feat
                .polygon
                .iter()
                .map(|&(lo_d, la_d)| project_lon_lat(lo_d, la_d, bounds, plot_w, plot_h, ui.zoom))
                .collect();
            let datum = lookup.get(feat.code).copied();
            let is_hov = ui.hover_code.as_deref() == Some(feat.code);
            let fill = match datum {
                Some(d) => {
                    let t = ((d.value - lo) / span).clamp(0.0, 1.0) as f32;
                    self.scale.sample(t, theme.dark)
                }
                None => rec,
            };
            shape = shape.fill(poly.clone(), fill);
            shape = shape.stroke_with(
                poly.clone(),
                true,
                if is_hov { 2.2 } else { 1.0 },
                LineCap::Round,
                if is_hov { theme.color_text } else { bg },
            );
            if is_hov && !poly.is_empty() {
                let cx_p = poly.iter().map(|p| p[0]).sum::<f32>() / poly.len() as f32;
                let cy_p = poly.iter().map(|p| p[1]).sum::<f32>() / poly.len() as f32;
                hover_anchor = [cx_p, cy_p];
            }
            hit_polys.push((feat.code.to_owned(), poly));
        }

        let st_lay = store.clone();
        let sc_lay = scope_id.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope_id.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope_id.clone();
        let k_ex = self.key.clone();

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .radius(theme.border_radius)
            .fill(if theme.dark {
                rune::Color::srgb(0x111722)
            } else {
                rune::Color::srgb(0xEEF4FB)
            })
            .border(1.0, theme.color_border_secondary)
            .clip_x()
            .clip_y()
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
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let pt = [ev.x, ev.y];
                    let found = hit_polys
                        .iter()
                        .find(|(_, poly)| point_in_polygon(pt, poly))
                        .map(|(code, _)| code.clone());
                    let cur = st_mv
                        .get::<GeoMapUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_code;
                    if cur != found {
                        st_mv.update(&sc_mv, &k_mv, GeoMapUiState::default, |u| {
                            u.hover_code = found;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<GeoMapUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_code;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, GeoMapUiState::default, |u| {
                            u.hover_code = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        if let Some(code) = ui.hover_code.as_deref()
            && let Some(feat) = features.iter().find(|f| f.code == code)
        {
            let datum = lookup.get(code).copied();
            let title = datum
                .and_then(|d| d.name.clone())
                .unwrap_or_else(|| if is_zh { feat.name_zh } else { feat.name_en }.to_owned());
            let val_str = datum.map_or_else(
                || loc.no_data.clone(),
                |d| format!("{}{}", format_chart_number(d.value, self.decimals), self.unit),
            );
            let swatch = datum.map(|d| {
                let t = ((d.value - lo) / span).clamp(0.0, 1.0) as f32;
                self.scale.sample(t, theme.dark)
            });
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                title,
                vec![ChartTooltipRow::new(loc.actual.clone(), val_str, swatch)],
                theme,
            );
            let tx_px = place_tooltip_x(hover_anchor[0], plot_w, 150.0);
            let tip = self.parts.apply_part(GeoMapPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(tx_px), Some(10.0), None, None));
        }

        let plot = self.parts.apply_part(GeoMapPart::Plot, plot, theme);

        let header = build_map_header(
            &self.key,
            self.title,
            active_scope,
            ctrl_scope,
            self.show_scope_toggle,
            &store,
            &scope_id,
            loc,
            theme,
        );
        let header = self.parts.apply_part(GeoMapPart::Header, header, theme);

        let legend_bar = row().w(140.0).h(8.0).radius(4.0).clip_rounded(4.0).children(
            (0..12).map(|i| {
                let t = i as f32 / 11.0;
                el().grow(1.0).h_full().fill(self.scale.sample(t, theme.dark))
            }),
        );
        let legend = row()
            .w_full()
            .justify_end()
            .center_y()
            .gap(6.0)
            .child(
                text(format!("{} ({}{})", loc.low, format_chart_number(lo, self.decimals), self.unit))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            )
            .child(legend_bar)
            .child(
                text(format!("{} ({}{})", loc.high, format_chart_number(hi, self.decimals), self.unit))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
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
            .child(plot)
            .child(legend);

        self.parts.apply_root(root, theme)
    }
}

/// Offline vector scatter + curved fly-line map (`@ant-design/maps` `DotMap` / `LineMap`).
/// Strict `0-FPS` idle.
pub struct GeoScatterMap {
    key: String,
    title: Option<String>,
    scope: Option<GeoRegionScope>,
    default_scope: GeoRegionScope,
    show_scope_toggle: bool,
    points: Vec<GeoPointDatum>,
    fly_lines: Vec<GeoFlyLine>,
    height: f32,
    unit: String,
    decimals: usize,
    parts: PartModifiers<GeoMapPart>,
}

impl GeoScatterMap {
    pub fn new(key: impl Into<String>, points: Vec<GeoPointDatum>) -> Self {
        Self {
            key: key.into(),
            title: None,
            scope: None,
            default_scope: GeoRegionScope::World,
            show_scope_toggle: true,
            points,
            fly_lines: Vec::new(),
            height: 290.0,
            unit: String::new(),
            decimals: 0,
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

    pub fn parts(mut self, parts: PartModifiers<GeoMapPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope_id = cx.scope().to_owned();
        let ui = store
            .get::<GeoMapUiState>(&scope_id, &self.key)
            .unwrap_or_default();

        let ctrl_scope = self.scope.is_some();
        let active_scope = self
            .scope
            .unwrap_or_else(|| ui.scope_override.unwrap_or(self.default_scope));
        let bg = chart_surface(theme);
        let land_bg = if theme.dark {
            rune::Color::srgb(0x1F2937)
        } else {
            rune::Color::srgb(0xDCE6F2)
        };
        let features = features_for(active_scope);
        let bounds = scope_bounds(active_scope);
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            580.0
        };
        let plot_h = self.height;

        let mut shape = Shape::with_capacity(features.len() + self.fly_lines.len() + self.points.len() * 2)
            .view_box(plot_w, plot_h);
        for feat in features {
            let poly: Vec<[f32; 2]> = feat
                .polygon
                .iter()
                .map(|&(lo_d, la_d)| project_lon_lat(lo_d, la_d, bounds, plot_w, plot_h, ui.zoom))
                .collect();
            shape = shape.fill(poly.clone(), land_bg);
            shape = shape.stroke_with(poly, true, 1.0, LineCap::Round, bg);
        }

        // Fly-lines (quadratic Bezier arc curves)
        for fl in &self.fly_lines {
            let p0 = project_lon_lat(fl.from_lon, fl.from_lat, bounds, plot_w, plot_h, ui.zoom);
            let p2 = project_lon_lat(fl.to_lon, fl.to_lat, bounds, plot_w, plot_h, ui.zoom);
            let mx = (p0[0] + p2[0]) * 0.5;
            let dist = ((p2[0] - p0[0]).powi(2) + (p2[1] - p0[1]).powi(2)).sqrt();
            let my = (p0[1] + p2[1]) * 0.5 - (dist * 0.22).min(56.0);
            let mut pts = Vec::with_capacity(17);
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let mt = 1.0 - t;
                pts.push([
                    mt * mt * p0[0] + 2.0 * mt * t * mx + t * t * p2[0],
                    mt * mt * p0[1] + 2.0 * mt * t * my + t * t * p2[1],
                ]);
            }
            let fc = fl.color.unwrap_or(theme.primary.base);
            shape = shape.stroke(pts, 1.6, fc.alpha(0.78));
            shape = paint_disc(shape, p2[0], p2[1], 3.2, fc);
        }

        // Scatter bubbles
        let max_v = self
            .points
            .iter()
            .map(|p| p.value)
            .fold(0.0_f64, f64::max)
            .max(1.0);
        let mut hit_pts: Vec<(String, f32, f32, f32)> = Vec::with_capacity(self.points.len());
        let mut hover_xy = [plot_w * 0.5, plot_h * 0.5];
        for p in &self.points {
            let pos = project_lon_lat(p.lon, p.lat, bounds, plot_w, plot_h, ui.zoom);
            if pos[0] < -20.0 || pos[0] > plot_w + 20.0 || pos[1] < -20.0 || pos[1] > plot_h + 20.0 {
                continue;
            }
            let r = 4.5 + ((p.value / max_v).clamp(0.0, 1.0) as f32).sqrt() * 10.0;
            let c = p.color.unwrap_or(theme.warning.base);
            let is_hov = ui.hover_pt.as_deref() == Some(p.id.as_str());
            shape = paint_disc(shape, pos[0], pos[1], r, c.alpha(if is_hov { 0.45 } else { 0.25 }));
            shape = paint_disc(shape, pos[0], pos[1], 3.8, c);
            if is_hov {
                shape = paint_ring_stroke(shape, pos[0], pos[1], r + 2.0, 1.8, theme.color_text);
                hover_xy = pos;
            }
            hit_pts.push((p.id.clone(), pos[0], pos[1], r));
        }

        let st_lay = store.clone();
        let sc_lay = scope_id.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope_id.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope_id.clone();
        let k_ex = self.key.clone();

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .radius(theme.border_radius)
            .fill(if theme.dark {
                rune::Color::srgb(0x111722)
            } else {
                rune::Color::srgb(0xEEF4FB)
            })
            .border(1.0, theme.color_border_secondary)
            .clip_x()
            .clip_y()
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
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let mut best: Option<(String, f32)> = None;
                    for (id, px, py, r) in &hit_pts {
                        let d = ((ev.x - px).powi(2) + (ev.y - py).powi(2)).sqrt();
                        if d <= r + 14.0 && best.as_ref().is_none_or(|b| d < b.1) {
                            best = Some((id.clone(), d));
                        }
                    }
                    let next = best.map(|b| b.0);
                    let cur = st_mv
                        .get::<GeoMapUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_pt;
                    if cur != next {
                        st_mv.update(&sc_mv, &k_mv, GeoMapUiState::default, |u| {
                            u.hover_pt = next;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<GeoMapUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_pt;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, GeoMapUiState::default, |u| {
                            u.hover_pt = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        if let Some(pid) = ui.hover_pt.as_deref()
            && let Some(p) = self.points.iter().find(|pt| pt.id == pid)
        {
            let tip = build_tooltip_card(
                format!("{}/tooltip", self.key),
                p.label.clone(),
                vec![ChartTooltipRow::new(
                    loc.actual.clone(),
                    format!("{}{}", format_chart_number(p.value, self.decimals), self.unit),
                    Some(p.color.unwrap_or(theme.warning.base)),
                )],
                theme,
            );
            let tx_px = place_tooltip_x(hover_xy[0], plot_w, 150.0);
            let tip = self.parts.apply_part(GeoMapPart::Tooltip, tip, theme);
            plot = plot.child(tip.pin(Some(tx_px), Some(10.0), None, None));
        }

        let plot = self.parts.apply_part(GeoMapPart::Plot, plot, theme);
        let header = build_map_header(
            &self.key,
            self.title,
            active_scope,
            ctrl_scope,
            self.show_scope_toggle,
            &store,
            &scope_id,
            loc,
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
            .child(plot);

        self.parts.apply_root(root, theme)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_map_header(
    key: &str,
    title: Option<String>,
    active_scope: GeoRegionScope,
    ctrl_scope: bool,
    show_scope_toggle: bool,
    store: &antd_primitives::store::WidgetStore,
    scope_id: &str,
    loc: &crate::locale::ChartsLocale,
    theme: &antd_tokens::theme::AntTheme,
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
            text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
        );
    }
    let mut ctrls = row().gap(4.0).flex_wrap().center_y();
    if show_scope_toggle {
        for (sc, lbl) in [
            (GeoRegionScope::World, loc.map_world.as_str()),
            (GeoRegionScope::China, loc.map_china.as_str()),
        ] {
            let st_s = store.clone();
            let sid = scope_id.to_owned();
            let k_s = key.to_owned();
            ctrls = ctrls.child(build_chip_button(
                format!("{key}/scope-{sc:?}"),
                lbl,
                active_scope == sc,
                theme,
                TxHandler::from_erased(move |_, _| {
                    if !ctrl_scope {
                        st_s.update(&sid, &k_s, GeoMapUiState::default, |u| {
                            u.scope_override = Some(sc);
                            u.hover_code = None;
                            u.hover_pt = None;
                        });
                    }
                }),
            ));
        }
    }
    let (st_zi, sid_zi, k_zi) = (store.clone(), scope_id.to_owned(), key.to_owned());
    let (st_zo, sid_zo, k_zo) = (store.clone(), scope_id.to_owned(), key.to_owned());
    let (st_zr, sid_zr, k_zr) = (store.clone(), scope_id.to_owned(), key.to_owned());
    ctrls = ctrls
        .child(build_chip_button(
            format!("{key}/zoom-in"),
            &loc.zoom_in,
            false,
            theme,
            TxHandler::from_erased(move |_, _| {
                st_zi.update(&sid_zi, &k_zi, GeoMapUiState::default, |u| {
                    u.zoom = (u.zoom + 0.25).min(2.6);
                });
            }),
        ))
        .child(build_chip_button(
            format!("{key}/zoom-out"),
            &loc.zoom_out,
            false,
            theme,
            TxHandler::from_erased(move |_, _| {
                st_zo.update(&sid_zo, &k_zo, GeoMapUiState::default, |u| {
                    u.zoom = (u.zoom - 0.25).max(0.8);
                });
            }),
        ))
        .child(build_chip_button(
            format!("{key}/zoom-reset"),
            &loc.zoom_reset,
            false,
            theme,
            TxHandler::from_erased(move |_, _| {
                st_zr.update(&sid_zr, &k_zr, GeoMapUiState::default, |u| {
                    u.zoom = 1.0;
                });
            }),
        ));
    header.child(ctrls)
}
