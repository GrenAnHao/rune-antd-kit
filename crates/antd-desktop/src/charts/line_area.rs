//! Multi-series [`LineAreaChart`] supporting Smooth/Linear/Step curves, Standard/Stacked/100%
//! Normalized (`PercentStacked`) area modes, declarative [`ChartAnnotation`]s, dashed reference
//! lines & region bands, linked [`ChartSlider`] + `BrushX` drag-to-zoom (`Escape`/double-click
//! reset), axis crosshair with capsule badges, collision-free data labels, positioned legend with
//! Shift/double-click solo isolation, element selection callbacks, and strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::plot::CurveInterpolation;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    BoolHandler, Color, El, LineCap, PointerEvent, PointerHandler, Shape, StateAccess, Tx,
    TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button, paint_dashed_segment,
    paint_disc, place_tooltip_x, smooth_monotone_points,
};
use super::plot_kit::{
    AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, CrosshairMode, CrosshairSpec, DataLabelPlacement, ElementStateToken,
    HighlightMode, LabelCandidate, LegendFilterState, attach_brush_x, build_brush_x_overlay,
    build_positioned_legend, chart_enter_progress, chart_hover_cb, chart_select_cb,
    estimate_label_size, paint_annotations, paint_axis_crosshair, paint_brush_band,
    place_non_overlapping_labels, render_annotation_badges, render_gliding_tooltip,
    render_placed_labels, resolve_state_token, toggle_selection_key, wrap_chart_with_legend,
    write_brush_x,
};
use super::slider::{ChartSlider, ChartSliderChangeFn, ChartSliderRange};
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Curve interpolation strategy for [`LineAreaChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineCurveMode {
    #[default]
    Smooth,
    Linear,
    Step,
}

impl From<CurveInterpolation> for LineCurveMode {
    fn from(mode: CurveInterpolation) -> Self {
        match mode {
            CurveInterpolation::Smooth => Self::Smooth,
            CurveInterpolation::Linear => Self::Linear,
        }
    }
}

/// Stacking / normalization mode for multi-series [`LineAreaChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineAreaMode {
    #[default]
    Standard,
    Stacked,
    Normalized,
}

impl LineAreaMode {
    /// `@ant-design/plots` v2 alias for [`LineAreaMode::Normalized`] (100% stacked area).
    /// Preserves exhaustive matches and button key `{key}/area-Normalized`.
    #[allow(non_upper_case_globals)]
    pub const PercentStacked: Self = Self::Normalized;
}

/// One data series plotted by [`LineAreaChart`].
#[derive(Clone, Debug)]
pub struct LineSeries {
    pub id: String,
    pub label: String,
    pub values: Vec<f64>,
    pub color: Option<Color>,
    pub fill_area: bool,
    pub area_opacity: f32,
    pub stroke_width: f32,
    pub dashed: bool,
    pub visible: bool,
}

impl LineSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values,
            color: None,
            fill_area: false,
            area_opacity: 0.18,
            stroke_width: 2.0,
            dashed: false,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn area(mut self, fill: bool) -> Self {
        self.fill_area = fill;
        self
    }

    pub fn area_opacity(mut self, opacity: f32) -> Self {
        self.area_opacity = opacity.clamp(0.04, 0.72);
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.max(1.0);
        self
    }

    pub fn dashed(mut self, dashed: bool) -> Self {
        self.dashed = dashed;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// Horizontal dashed reference line drawn across [`LineAreaChart`].
#[derive(Clone, Debug)]
pub struct ChartReferenceLine {
    pub value: f64,
    pub label: Option<String>,
    pub color: Option<Color>,
}

impl ChartReferenceLine {
    pub fn new(value: f64) -> Self {
        Self {
            value,
            label: None,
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

/// Translucent horizontal band annotation drawn across [`LineAreaChart`].
#[derive(Clone, Debug)]
pub struct ChartRegionAnnotation {
    pub y_min: f64,
    pub y_max: f64,
    pub label: Option<String>,
    pub color: Option<Color>,
}

impl ChartRegionAnnotation {
    pub fn new(y_min: f64, y_max: f64) -> Self {
        Self {
            y_min: y_min.min(y_max),
            y_max: y_min.max(y_max),
            label: None,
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

#[derive(Clone, Debug, Default)]
struct LineChartUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    curve_override: Option<LineCurveMode>,
    area_mode_override: Option<LineAreaMode>,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    measured_w: f32,
}

/// Semantic sub-parts exposed by [`LineAreaChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineAreaChartPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
    Slider,
}

pub type LineSeriesToggleFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;
pub type LineCurveChangeFn = Rc<dyn Fn(StateAccess<'_>, LineCurveMode, &mut Tx)>;

fn interpolate_line_pts(pts: &[[f32; 2]], mode: LineCurveMode) -> Vec<[f32; 2]> {
    match mode {
        LineCurveMode::Smooth if pts.len() >= 3 => smooth_monotone_points(pts, 10),
        LineCurveMode::Step if pts.len() >= 2 => {
            let mut stp = Vec::with_capacity(pts.len() * 2);
            stp.push(pts[0]);
            for win in pts.windows(2) {
                stp.push([win[1][0], win[0][1]]);
                stp.push(win[1]);
            }
            stp
        }
        _ => pts.to_vec(),
    }
}

/// Builds priority-filtered, decluttered data-label candidates for one or more series so dense
/// multi-series line charts never produce colliding clouds of 30+ point labels.
#[allow(clippy::too_many_arguments)]
fn build_decluttered_line_candidates(
    series: &[LineSeries],
    vis_indices: &[usize],
    series_hi: &[Vec<f64>],
    view_len: usize,
    active_area_mode: LineAreaMode,
    decimals: usize,
    palette: &[Color; 10],
    data_labels: DataLabelPlacement,
    x_to_px: impl Fn(usize, usize) -> f32,
    y_to_px: impl Fn(f64) -> f32,
) -> Vec<LabelCandidate> {
    let mut cands = Vec::new();
    if view_len == 0 || vis_indices.is_empty() {
        return cands;
    }
    let total_pts = vis_indices.len() * view_len;
    let sparse_mode = total_pts > 12;
    let stride = if sparse_mode {
        (view_len / 4).max(2)
    } else {
        1
    };

    for &si in vis_indices {
        let s = &series[si];
        let c = s.color.unwrap_or(palette[si % palette.len()]);
        let vals = &series_hi[si];
        let (mut min_k, mut min_v) = (None, f64::INFINITY);
        let (mut max_k, mut max_v) = (None, f64::NEG_INFINITY);
        for (k, &v) in vals.iter().take(view_len).enumerate() {
            if v.is_finite() {
                if v < min_v {
                    min_v = v;
                    min_k = Some(k);
                }
                if v > max_v {
                    max_v = v;
                    max_k = Some(k);
                }
            }
        }

        for k in 0..view_len {
            let Some(&val) = vals.get(k) else { continue };
            if !val.is_finite() {
                continue;
            }
            let is_last = k + 1 == view_len;
            let is_first = k == 0;
            let is_extrema = min_k == Some(k) || max_k == Some(k);
            if sparse_mode && !(is_last || is_first || is_extrema || k % stride == 0) {
                continue;
            }
            let txt = if active_area_mode == LineAreaMode::Normalized {
                format!("{val:.0}%")
            } else {
                format_chart_number(val, decimals)
            };
            let (lw, lh) = estimate_label_size(&txt, 9.5);
            let px = x_to_px(k, view_len) - lw * 0.5;
            let py = match data_labels {
                DataLabelPlacement::Inside => y_to_px(val) + 5.0,
                _ => y_to_px(val) - lh - 5.0,
            };
            let priority = if is_last {
                40 - si as i32
            } else if is_extrema {
                30 - si as i32
            } else if is_first {
                20 - si as i32
            } else {
                10 - si as i32
            };
            cands.push(LabelCandidate {
                x: px,
                y: py,
                w: lw + 4.0,
                h: lh,
                text: txt,
                color: c,
                priority,
                filled: false,
            });
        }
    }
    cands
}

/// Multi-series GPU vector line & area chart with crosshair tooltip, annotations, slider/brush
/// zoom, stacked/normalized area modes, element selection, solo legend, and strict `0-FPS` idle.
pub struct LineAreaChart {
    key: String,
    title: Option<String>,
    labels: Vec<String>,
    series: Vec<LineSeries>,
    reference_lines: Vec<ChartReferenceLine>,
    region_annotations: Vec<ChartRegionAnnotation>,
    annotations: Vec<ChartAnnotation>,
    curve: Option<LineCurveMode>,
    default_curve: LineCurveMode,
    area_mode: Option<LineAreaMode>,
    default_area_mode: LineAreaMode,
    crosshair: CrosshairMode,
    data_labels: DataLabelPlacement,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    height: f32,
    unit: String,
    decimals: usize,
    include_zero: bool,
    show_legend: bool,
    show_curve_toggle: bool,
    show_area_mode_toggle: bool,
    show_dots: bool,
    show_slider: bool,
    slider_range: Option<ChartSliderRange>,
    default_slider_range: ChartSliderRange,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_toggle_series: Option<LineSeriesToggleFn>,
    on_curve_change: Option<LineCurveChangeFn>,
    on_slider_change: Option<ChartSliderChangeFn>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<LineAreaChartPart>,
}

impl LineAreaChart {
    pub fn new(key: impl Into<String>, labels: Vec<String>, series: Vec<LineSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            labels,
            series,
            reference_lines: Vec::new(),
            region_annotations: Vec::new(),
            annotations: Vec::new(),
            curve: None,
            default_curve: LineCurveMode::Smooth,
            area_mode: None,
            default_area_mode: LineAreaMode::Standard,
            crosshair: CrosshairMode::X,
            data_labels: DataLabelPlacement::None,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            height: 240.0,
            unit: String::new(),
            decimals: 1,
            include_zero: true,
            show_legend: true,
            show_curve_toggle: false,
            show_area_mode_toggle: false,
            show_dots: false,
            show_slider: false,
            slider_range: None,
            default_slider_range: ChartSliderRange::default(),
            animate: ChartAnimate::grow_in_x(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_toggle_series: None,
            on_curve_change: None,
            on_slider_change: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn curve(mut self, mode: LineCurveMode) -> Self {
        self.curve = Some(mode);
        self
    }

    pub fn default_curve(mut self, mode: LineCurveMode) -> Self {
        self.default_curve = mode;
        self
    }

    pub fn area_mode(mut self, mode: LineAreaMode) -> Self {
        self.area_mode = Some(mode);
        self
    }

    pub fn default_area_mode(mut self, mode: LineAreaMode) -> Self {
        self.default_area_mode = mode;
        self
    }

    pub fn show_area_mode_toggle(mut self, show: bool) -> Self {
        self.show_area_mode_toggle = show;
        self
    }

    pub fn reference_line(mut self, line: ChartReferenceLine) -> Self {
        self.reference_lines.push(line);
        self
    }

    pub fn region_annotation(mut self, annotation: ChartRegionAnnotation) -> Self {
        self.region_annotations.push(annotation);
        self
    }

    pub fn annotation(mut self, annotation: ChartAnnotation) -> Self {
        self.annotations.push(annotation);
        self
    }

    pub fn annotations(mut self, annotations: Vec<ChartAnnotation>) -> Self {
        self.annotations.extend(annotations);
        self
    }

    pub fn crosshair(mut self, mode: CrosshairMode) -> Self {
        self.crosshair = mode;
        self
    }

    pub fn data_labels(mut self, placement: DataLabelPlacement) -> Self {
        self.data_labels = placement;
        self
    }

    pub fn legend_position(mut self, position: ChartLegendPosition) -> Self {
        self.legend_position = position;
        self
    }

    pub fn interaction(mut self, interaction: ChartInteraction) -> Self {
        self.interaction = interaction;
        self
    }

    pub fn element_select(mut self, enabled: bool) -> Self {
        self.interaction.element_select = enabled;
        self
    }

    pub fn brush_x_filter(mut self, enabled: bool) -> Self {
        self.interaction.brush_x_filter = enabled;
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChartSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(chart_select_cb(f));
        self
    }

    pub fn on_select_rc(mut self, cb: ChartSelectFn) -> Self {
        self.on_select = Some(cb);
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
        self
    }

    pub fn default_selected(mut self, key: impl Into<String>) -> Self {
        self.default_selected = Some(key.into());
        self
    }

    pub fn default_tooltip(mut self, index: usize) -> Self {
        self.default_tooltip = Some(index);
        self
    }

    pub fn link_group(mut self, group: ChartLinkGroup) -> Self {
        self.link_group = Some(group);
        self
    }

    pub fn on_hover<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<ChartHoverEvent>, &mut Tx) + 'static,
    ) -> Self {
        self.on_hover = Some(chart_hover_cb(f));
        self
    }

    pub fn on_hover_rc(mut self, cb: ChartHoverFn) -> Self {
        self.on_hover = Some(cb);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.0);
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn include_zero(mut self, include: bool) -> Self {
        self.include_zero = include;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_curve_toggle(mut self, show: bool) -> Self {
        self.show_curve_toggle = show;
        self
    }

    pub fn show_dots(mut self, show: bool) -> Self {
        self.show_dots = show;
        self
    }

    pub fn show_slider(mut self, show: bool) -> Self {
        self.show_slider = show;
        self
    }

    pub fn slider_range(mut self, start: f32, end: f32) -> Self {
        self.slider_range = Some(ChartSliderRange::new(start, end));
        self
    }

    pub fn default_slider_range(mut self, start: f32, end: f32) -> Self {
        self.default_slider_range = ChartSliderRange::new(start, end);
        self
    }

    pub fn on_slider_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChartSliderRange, &mut Tx) + 'static,
    ) -> Self {
        self.on_slider_change = Some(Rc::new(move |sa, r, tx| {
            f(sa.downcast::<S>(), r, tx);
        }));
        self
    }

    pub fn on_toggle_series<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle_series = Some(Rc::new(move |sa, id, vis, tx| {
            f(sa.downcast::<S>(), id, vis, tx);
        }));
        self
    }

    pub fn on_curve_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, LineCurveMode, &mut Tx) + 'static,
    ) -> Self {
        self.on_curve_change = Some(Rc::new(move |sa, mode, tx| {
            f(sa.downcast::<S>(), mode, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LineAreaChartPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<LineChartUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                let resolved = if def_sel.contains(':') {
                    def_sel.clone()
                } else if let Some(ci) = self.labels.iter().position(|c| c == def_sel)
                    && let Some(first_s) = self.series.first()
                {
                    format!("{}:{ci}", first_s.id)
                } else {
                    def_sel.clone()
                };
                ui.selected_keys.insert(resolved);
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let brush_key = format!("{}/brush", self.key);
        let brush_stored = store.get::<super::plot_kit::BrushXState>(&scope, &brush_key);
        let brush_state = brush_stored.unwrap_or(super::plot_kit::BrushXState {
            range: self.default_slider_range,
            drag_preview: None,
        });

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_curve = self.curve.is_some();
        let ctrl_area = self.area_mode.is_some();
        let active_curve = self
            .curve
            .unwrap_or_else(|| ui.curve_override.unwrap_or(self.default_curve));
        let active_area_mode = self
            .area_mode
            .unwrap_or_else(|| ui.area_mode_override.unwrap_or(self.default_area_mode));
        let ctrl_toggle = self.on_toggle_series.is_some();

        let is_vis = |s: &LineSeries| {
            if ctrl_toggle {
                s.visible
            } else {
                ui.legend.is_visible(&s.id, s.visible)
            }
        };

        let slider_key = format!("{}/slider", self.key);
        let full_len = self
            .labels
            .len()
            .max(self.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        let zoom_enabled = self.show_slider || self.interaction.brush_x_filter;
        let active_range = if zoom_enabled {
            self.slider_range.unwrap_or(brush_state.range)
        } else {
            ChartSliderRange::default()
        };
        let (slice_lo, slice_hi) = if zoom_enabled {
            active_range.slice_indices(full_len)
        } else {
            (0, full_len)
        };
        let view_len = slice_hi.saturating_sub(slice_lo);
        let view_labels: Vec<String> = (slice_lo..slice_hi)
            .map(|i| {
                self.labels
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("#{}", i + 1))
            })
            .collect();

        let vis_indices: Vec<usize> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| is_vis(s))
            .map(|(i, _)| i)
            .collect();
        let mut stacked_totals = vec![0.0_f64; view_len];
        for &si in &vis_indices {
            for (k, tot) in stacked_totals.iter_mut().enumerate().take(view_len) {
                let v = self.series[si]
                    .values
                    .get(slice_lo + k)
                    .copied()
                    .unwrap_or(0.0);
                if v.is_finite() && v > 0.0 {
                    *tot += v;
                }
            }
        }

        let is_stacked = matches!(active_area_mode, LineAreaMode::Stacked | LineAreaMode::Normalized);
        let mut series_lo: Vec<Vec<f64>> = vec![vec![0.0; view_len]; self.series.len()];
        let mut series_hi: Vec<Vec<f64>> = vec![vec![0.0; view_len]; self.series.len()];
        let mut series_raw: Vec<Vec<f64>> = vec![vec![f64::NAN; view_len]; self.series.len()];
        let mut running = vec![0.0_f64; view_len];

        for &si in &vis_indices {
            for k in 0..view_len {
                let raw = self.series[si]
                    .values
                    .get(slice_lo + k)
                    .copied()
                    .unwrap_or(f64::NAN);
                series_raw[si][k] = raw;
                let pos = if raw.is_finite() { raw.max(0.0) } else { 0.0 };
                match active_area_mode {
                    LineAreaMode::Standard => {
                        series_lo[si][k] = 0.0;
                        series_hi[si][k] = raw;
                    }
                    LineAreaMode::Stacked => {
                        series_lo[si][k] = running[k];
                        running[k] += pos;
                        series_hi[si][k] = running[k];
                    }
                    LineAreaMode::Normalized => {
                        let denom = stacked_totals[k].max(1e-9);
                        series_lo[si][k] = (running[k] / denom) * 100.0;
                        running[k] += pos;
                        series_hi[si][k] = (running[k] / denom) * 100.0;
                    }
                }
            }
        }

        // Fold legacy ref lines / regions + new ChartAnnotations into one unified list.
        let mut all_annotations: Vec<ChartAnnotation> = Vec::new();
        if active_area_mode != LineAreaMode::Normalized {
            for ann in &self.region_annotations {
                let mut ca = ChartAnnotation::region(ann.y_min, ann.y_max);
                if let Some(ref lbl) = ann.label {
                    ca = ca.with_label(lbl.clone());
                }
                if let Some(c) = ann.color {
                    ca = ca.with_color(c);
                }
                all_annotations.push(ca);
            }
            for rl in &self.reference_lines {
                let mut ca = ChartAnnotation::line_y(rl.value);
                if let Some(ref lbl) = rl.label {
                    ca = ca.with_label(lbl.clone());
                }
                if let Some(c) = rl.color {
                    ca = ca.with_color(c);
                }
                all_annotations.push(ca);
            }
            for ca in &self.annotations {
                // Remap global Point/LineX indices into zoomed slice window when applicable.
                match ca {
                    ChartAnnotation::Point {
                        x_idx,
                        y,
                        label,
                        color,
                    } => {
                        if *x_idx >= slice_lo && *x_idx < slice_hi {
                            all_annotations.push(ChartAnnotation::Point {
                                x_idx: x_idx - slice_lo,
                                y: *y,
                                label: label.clone(),
                                color: *color,
                            });
                        }
                    }
                    ChartAnnotation::LineX {
                        value,
                        label,
                        color,
                        dashed,
                    } => {
                        let local = *value - slice_lo as f64;
                        if local >= 0.0 && local <= view_len.saturating_sub(1) as f64 {
                            all_annotations.push(ChartAnnotation::LineX {
                                value: local,
                                label: label.clone(),
                                color: *color,
                                dashed: *dashed,
                            });
                        }
                    }
                    other => all_annotations.push(other.clone()),
                }
            }
        } else {
            for ca in &self.annotations {
                if matches!(ca, ChartAnnotation::RegionX { .. } | ChartAnnotation::Text { .. }) {
                    all_annotations.push(ca.clone());
                }
            }
        }

        let (y_lo, y_hi, y_step) = if active_area_mode == LineAreaMode::Normalized {
            (0.0, 100.0, 25.0)
        } else {
            let mut d_min = f64::INFINITY;
            let mut d_max = f64::NEG_INFINITY;
            for &si in &vis_indices {
                for &v in &series_hi[si] {
                    if v.is_finite() {
                        d_min = d_min.min(v);
                        d_max = d_max.max(v);
                    }
                }
            }
            for ann in &all_annotations {
                match ann {
                    ChartAnnotation::LineY { value, .. } if value.is_finite() => {
                        d_min = d_min.min(*value);
                        d_max = d_max.max(*value);
                    }
                    ChartAnnotation::Region { y_min, y_max, .. }
                        if y_min.is_finite() && y_max.is_finite() =>
                    {
                        d_min = d_min.min(*y_min);
                        d_max = d_max.max(*y_max);
                    }
                    ChartAnnotation::Point { y, .. } if y.is_finite() => {
                        d_min = d_min.min(*y);
                        d_max = d_max.max(*y);
                    }
                    _ => {}
                }
            }
            if !d_min.is_finite() {
                d_min = 0.0;
                d_max = 100.0;
            }
            compute_nice_bounds(d_min, d_max, self.include_zero || is_stacked, 4)
        };
        let y_span = (y_hi - y_lo).max(1e-6);
        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            540.0
        };
        let plot_h = self.height;
        let pad_x = 12.0_f32;
        let pad_top = 12.0_f32;
        let pad_bot = 8.0_f32;
        let inner_w = (plot_w - pad_x * 2.0).max(24.0);
        let inner_h = (plot_h - pad_top - pad_bot).max(24.0);

        let y_to_px_h = move |v: f64, ih: f32| -> f32 {
            let t = ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32;
            pad_top + ih * (1.0 - t)
        };
        let x_to_px_w = move |idx: usize, count: usize, iw: f32| -> f32 {
            if count <= 1 {
                pad_x + iw * 0.5
            } else {
                pad_x + iw * (idx as f32 / (count - 1) as f32)
            }
        };
        let y_to_px = |v: f64| y_to_px_h(v, inner_h);
        let x_to_px = |idx: usize, count: usize| x_to_px_w(idx, count, inner_w);

        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let local_hover = ui.hover_idx.filter(|&i| i < view_len);
        let hover_idx = local_hover
            .or_else(|| {
                self.link_group
                    .as_ref()
                    .and_then(|lg| lg.resolve_index(&view_labels))
            })
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip.filter(|&i| i < view_len)
                } else {
                    None
                }
            });
        let focused_sid = ui.legend.hovered_id.as_deref();
        let has_sel = !ui.selected_keys.is_empty();

        // Crosshair labels computed on host theme before canvas closure.
        let x_cross_lbl = hover_idx.and_then(|hi| view_labels.get(hi).cloned());
        let y_cross_lbl = ui.hover_y.map(|hy| {
            let frac = (1.0 - ((hy - pad_top) / inner_h)).clamp(0.0, 1.0) as f64;
            let v = y_lo + frac * y_span;
            if active_area_mode == LineAreaMode::Normalized {
                format!("{v:.0}%")
            } else {
                format_chart_number(v, self.decimals)
            }
        });
        let crosshair_spec_mode = self.crosshair;

        // Precompute overlay annotation badges at layout size.
        let ann_layout_overlay =
            AnnotationLayout::categorical(pad_x, pad_top, inner_w, inner_h, view_len, y_lo, y_hi, false);
        let (_, ann_badges) = paint_annotations(Shape::new(), &all_annotations, ann_layout_overlay, theme);

        // Build crosshair capsule badges separately with real measured dims.
        let (_, crosshair_badges) = if let Some(hi) = hover_idx {
            let hx = x_to_px(hi, view_len.max(1));
            paint_axis_crosshair(
                Shape::new(),
                &CrosshairSpec {
                    mode: crosshair_spec_mode,
                    x_px: Some(hx),
                    y_px: ui.hover_y,
                    bounds: [pad_x, pad_top, inner_w, inner_h],
                    x_label: x_cross_lbl.as_deref(),
                    y_left_label: y_cross_lbl.as_deref(),
                    y_right_label: None,
                },
                theme,
            )
        } else {
            (Shape::new(), Vec::new())
        };

        type DrawSeriesMeta = (String, Color, f32, bool, bool, f32, Vec<f64>, Vec<f64>);
        // Clone data needed inside `canvas_with` (1:1 real `[cw, ch]` drawing).
        let draw_series_meta: Vec<DrawSeriesMeta> = vis_indices
            .iter()
            .map(|&si| {
                let s = &self.series[si];
                (
                    s.id.clone(),
                    s.color.unwrap_or(palette[si % palette.len()]),
                    s.stroke_width,
                    s.dashed,
                    s.fill_area,
                    s.area_opacity,
                    series_lo[si].clone(),
                    series_hi[si].clone(),
                )
            })
            .collect();
        let draw_anns = all_annotations.clone();
        let draw_selected = ui.selected_keys.clone();
        let draw_focused = ui.legend.hovered_id.clone();
        let draw_theme = theme.clone();
        let draw_brush = if self.interaction.brush_x_filter {
            brush_state
        } else {
            super::plot_kit::BrushXState::default()
        };
        let draw_show_dots = self.show_dots;
        let draw_hover_y = ui.hover_y;
        let draw_grid_c = theme.color_split;
        let draw_border_c = theme.color_border;
        let draw_crosshair_c = if theme.dark {
            Color::WHITE.alpha(0.28)
        } else {
            Color::BLACK.alpha(0.22)
        };
        let draw_labels_snap = view_labels.clone();
        let grid_anns = all_annotations.clone();
        let grid_theme = theme.clone();

        let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let iw = (cw - pad_x * 2.0).max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let layout = AnnotationLayout::categorical(pad_x, pad_top, iw, ih, view_len, y_lo, y_hi, false);
            let mut shape = Shape::with_capacity(20);
            let mut t_val = y_lo;
            let mut guard = 0usize;
            while t_val <= y_hi + y_step * 0.01 && guard < 12 {
                let py = y_to_px_h(t_val, ih);
                let gc = if (t_val - y_lo).abs() < 1e-6 {
                    draw_border_c
                } else {
                    draw_grid_c
                };
                shape = shape.segment([0.0, py], [cw, py], 1.0, LineCap::Butt, gc);
                t_val += y_step;
                guard += 1;
            }
            let (s_ann, _) = paint_annotations(shape, &grid_anns, layout, &grid_theme);
            s_ann
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let data_series_meta = draw_series_meta.clone();
        let data_selected = draw_selected.clone();
        let data_focused = draw_focused.clone();
        let data_labels_snap = draw_labels_snap.clone();
        let data_theme = draw_theme.clone();
        let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let iw = (cw - pad_x * 2.0).max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let base_y = pad_top + ih;
            let mut shape = Shape::with_capacity(32);
            let mut static_dots: Vec<(f32, f32, Color, bool)> = Vec::new();
            let eff_hl = if data_focused.is_some() {
                HighlightMode::ByColor
            } else {
                hl_mode
            };

            for (sid, color, sw_base, dashed, fill_area, area_op, lo_vals, hi_vals) in &data_series_meta {
                let is_foc = data_focused.as_deref() == Some(sid.as_str());
                let series_has_sel = data_selected.iter().any(|k| {
                    k.starts_with(&format!("{sid}:"))
                        || k == sid
                        || data_labels_snap.iter().any(|lbl| lbl == k)
                });
                let tok = resolve_state_token(
                    series_has_sel,
                    has_sel,
                    is_foc,
                    data_focused.is_some(),
                    eff_hl,
                );
                let stroke_alpha = if data_focused.is_some() && !is_foc {
                    state_style.inactive_opacity
                } else {
                    tok.opacity(&state_style)
                };
                let stroke_w = *sw_base
                    + if matches!(tok, ElementStateToken::Selected) {
                        1.2
                    } else if is_foc {
                        state_style.active_stroke_boost
                    } else {
                        0.0
                    };

                let hi_pts: Vec<[f32; 2]> = hi_vals
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| v.is_finite())
                    .map(|(k, &v)| [x_to_px_w(k, view_len, iw), y_to_px_h(v, ih)])
                    .collect();
                if hi_pts.is_empty() {
                    continue;
                }
                let draw_hi = interpolate_line_pts(&hi_pts, active_curve);
                let want_fill = *fill_area || is_stacked;

                if want_fill && draw_hi.len() >= 2 {
                    if is_stacked {
                        let lo_pts: Vec<[f32; 2]> = lo_vals
                            .iter()
                            .enumerate()
                            .map(|(k, &v)| [x_to_px_w(k, view_len, iw), y_to_px_h(v, ih)])
                            .collect();
                        let draw_lo = interpolate_line_pts(&lo_pts, active_curve);
                        let mut poly = Vec::with_capacity(draw_hi.len() + draw_lo.len());
                        poly.extend_from_slice(&draw_hi);
                        poly.extend(draw_lo.into_iter().rev());
                        let base_a = if active_area_mode == LineAreaMode::Normalized {
                            0.62
                        } else {
                            area_op.clamp(0.18, 0.34)
                        };
                        shape = shape.fill(poly, color.alpha(base_a * stroke_alpha));
                    } else {
                        let bands = 8usize;
                        let base_a = area_op.min(0.24) * stroke_alpha;
                        for b in 0..bands {
                            let f0 = b as f32 / bands as f32;
                            let f1 = (b + 1) as f32 / bands as f32;
                            let mut poly = Vec::with_capacity(draw_hi.len() * 2);
                            for &[px, py] in &draw_hi {
                                poly.push([px, py + (base_y - py) * f0]);
                            }
                            for &[px, py] in draw_hi.iter().rev() {
                                poly.push([px, py + (base_y - py) * f1]);
                            }
                            let band_a = base_a * (1.0 - f0).powf(1.35) * 0.65;
                            shape = shape.fill(poly, color.alpha(band_a));
                        }
                    }
                }

                if draw_hi.len() >= 2 {
                    let sc = color.alpha(stroke_alpha);
                    if *dashed {
                        for win in draw_hi.windows(2) {
                            shape = paint_dashed_segment(shape, win[0], win[1], stroke_w, [6.0, 4.0], sc);
                        }
                    } else {
                        shape = shape.stroke(draw_hi, stroke_w, sc);
                    }
                }

                for (k, &val) in hi_vals.iter().enumerate() {
                    if !val.is_finite() {
                        continue;
                    }
                    let cat_s = data_labels_snap.get(k).map(String::as_str).unwrap_or("");
                    let sel_key = format!("{sid}:{}", slice_lo + k);
                    let pt_sel = data_selected.contains(&sel_key)
                        || (!cat_s.is_empty() && data_selected.contains(cat_s));
                    if pt_sel || (draw_show_dots && stroke_alpha > 0.4) {
                        static_dots.push((x_to_px_w(k, view_len, iw), y_to_px_h(val, ih), *color, pt_sel));
                    }
                }
            }

            let ring_center = if data_theme.dark { bg } else { Color::WHITE };
            for (dx, dy, dc, is_sel) in static_dots {
                if is_sel {
                    shape = paint_disc(shape, dx, dy, 8.0, dc.alpha(0.22));
                    shape = paint_disc(shape, dx, dy, 6.5, ring_center);
                    shape = paint_disc(shape, dx, dy, 4.5, dc);
                } else {
                    shape = paint_disc(shape, dx, dy, 3.2, dc);
                    shape = paint_disc(shape, dx, dy, 1.5, ring_center);
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_data = enter_anim.wrap_plot(&self.key, data_canvas);

        let overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let iw = (cw - pad_x * 2.0).max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let mut shape = Shape::with_capacity(16);

            if let Some(hi) = hover_idx {
                let hx = x_to_px_w(hi, view_len.max(1), iw);
                if matches!(crosshair_spec_mode, CrosshairMode::X | CrosshairMode::XY) {
                    shape = shape.segment(
                        [hx, pad_top],
                        [hx, pad_top + ih],
                        1.0,
                        LineCap::Butt,
                        draw_crosshair_c,
                    );
                }
                if matches!(crosshair_spec_mode, CrosshairMode::Y | CrosshairMode::XY)
                    && let Some(hy) = draw_hover_y
                {
                    let clamped_y = hy.clamp(pad_top, pad_top + ih);
                    shape = shape.segment(
                        [pad_x, clamped_y],
                        [pad_x + iw, clamped_y],
                        1.0,
                        LineCap::Butt,
                        draw_crosshair_c,
                    );
                }
                let ring_center = if draw_theme.dark { bg } else { Color::WHITE };
                let eff_hl = if draw_focused.is_some() {
                    HighlightMode::ByColor
                } else {
                    hl_mode
                };
                for (sid, color, _, _, _, _, _, hi_vals) in &draw_series_meta {
                    let is_foc = draw_focused.as_deref() == Some(sid.as_str());
                    let series_has_sel = draw_selected
                        .iter()
                        .any(|k| k.starts_with(&format!("{sid}:")) || k == sid);
                    let tok = resolve_state_token(
                        series_has_sel,
                        has_sel,
                        is_foc,
                        draw_focused.is_some(),
                        eff_hl,
                    );
                    let stroke_alpha = if draw_focused.is_some() && !is_foc {
                        state_style.inactive_opacity
                    } else {
                        tok.opacity(&state_style)
                    };
                    if let Some(&val) = hi_vals.get(hi)
                        && val.is_finite()
                    {
                        let dx = x_to_px_w(hi, view_len, iw);
                        let dy = y_to_px_h(val, ih);
                        let dc = color.alpha(stroke_alpha);
                        shape = paint_disc(shape, dx, dy, 8.0, dc.alpha(0.22));
                        shape = paint_disc(shape, dx, dy, 6.5, ring_center);
                        shape = paint_disc(shape, dx, dy, 4.5, dc);
                    }
                }
            }

            paint_brush_band(shape, draw_brush, cw, ch, pad_x, &draw_theme)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let _ = draw_anns;

        // Data labels (priority-filtered extrema + generous anti-collision padding >= 10px)
        let data_label_els = if self.data_labels != DataLabelPlacement::None && view_len > 0 {
            let cands = build_decluttered_line_candidates(
                &self.series,
                &vis_indices,
                &series_hi,
                view_len,
                active_area_mode,
                self.decimals,
                &palette,
                self.data_labels,
                x_to_px,
                y_to_px,
            );
            let placed =
                place_non_overlapping_labels(cands, [pad_x, 2.0, inner_w, plot_h - 4.0], 12.0);
            render_placed_labels(&self.key, placed, bg, theme)
        } else {
            Vec::new()
        };

        // Y-axis tick column
        let mut y_axis = col()
            .w(46.0)
            .h(plot_h)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut tick_vals = Vec::new();
        let mut cur = y_lo;
        let mut g = 0usize;
        while cur <= y_hi + y_step * 0.01 && g < 12 {
            tick_vals.push(cur);
            cur += y_step;
            g += 1;
        }
        for tv in tick_vals.into_iter().rev() {
            let lbl = if active_area_mode == LineAreaMode::Normalized {
                format!("{tv:.0}%")
            } else {
                format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 })
            };
            y_axis = y_axis.child(
                text(lbl)
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
        }

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_labels = view_labels.clone();
        let hov_first_sid = vis_indices.first().map(|&si| self.series[si].id.clone());
        let hov_first_vals = vis_indices.first().map(|&si| series_raw[si].clone());

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<LineChartUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, LineChartUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if view_len == 0 || ev.w <= 16.0 {
                        return;
                    }
                    let eff_w = (ev.w - pad_x * 2.0).max(1.0);
                    let frac = ((ev.x - pad_x) / eff_w).clamp(0.0, 1.0);
                    let idx = if view_len <= 1 {
                        0
                    } else {
                        (frac * (view_len - 1) as f32).round() as usize
                    }
                    .min(view_len - 1);
                    let want_y = matches!(crosshair_spec_mode, CrosshairMode::Y | CrosshairMode::XY);
                    let cur = st_mv
                        .get::<LineChartUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let next_y = if want_y { Some(ev.y) } else { None };
                    let changed_idx = cur.hover_idx != Some(idx);
                    if changed_idx || (want_y && cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 2.0)) {
                        st_mv.update(&sc_mv, &k_mv, LineChartUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_y = next_y;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_idx {
                        let cat = hov_labels.get(idx).cloned().unwrap_or_default();
                        let val = hov_first_vals
                            .as_ref()
                            .and_then(|v| v.get(idx).copied())
                            .filter(|v| v.is_finite());
                        if let Some(ref lg) = lg_mv {
                            lg.set(Some(ChartLinkFocus {
                                source_chart: k_mv.clone(),
                                index: idx,
                                category: cat.clone(),
                                series_id: hov_first_sid.clone(),
                                value: val,
                            }));
                        }
                        if let Some(ref cb) = on_hov_mv {
                            cb(
                                sa,
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: hov_first_sid.clone(),
                                    category: cat,
                                    index: slice_lo + idx,
                                    value: val,
                                }),
                                tx,
                            );
                        }
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<LineChartUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || cur.hover_y.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, LineChartUiState::default, |u| {
                            u.hover_idx = None;
                            u.hover_y = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if let Some(ref lg) = lg_ex {
                        lg.clear_from(&k_ex);
                    }
                    if let Some(ref cb) = on_hov_ex {
                        cb(sa, None, tx);
                    }
                }
            }))
            .child(grid_canvas)
            .child(revealed_data)
            .child(overlay_canvas);

        // Compose BrushX + point click-to-select onto one single `on_drag_handler` slot.
        let click_cb = if self.interaction.element_select {
            let pick_data: Vec<(String, Vec<f64>, Vec<f64>)> = vis_indices
                .iter()
                .map(|&si| (self.series[si].id.clone(), series_hi[si].clone(), series_raw[si].clone()))
                .collect();
            let labels_c = view_labels.clone();
            let multi = self.interaction.multi_select;
            let on_sel = self.on_select.clone();
            let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
            Some(Rc::new(move |sa: StateAccess<'_>, x: f32, y: f32, w: f32, h: f32, additive: bool, tx: &mut Tx| {
                if view_len == 0 || pick_data.is_empty() {
                    return;
                }
                let eff_w = (w - pad_x * 2.0).max(1.0);
                let eff_h = (h - pad_top - pad_bot).max(1.0);
                let frac = ((x - pad_x) / eff_w).clamp(0.0, 1.0);
                let k = if view_len <= 1 { 0 } else { (frac * (view_len - 1) as f32).round() as usize }.min(view_len - 1);
                let mut best: Option<(usize, f32)> = None;
                for (di, (_, hi_vals, _)) in pick_data.iter().enumerate() {
                    if let Some(&hv) = hi_vals.get(k)
                        && hv.is_finite()
                    {
                        let py = pad_top + eff_h * (1.0 - ((hv - y_lo) / y_span).clamp(0.0, 1.0) as f32);
                        let dist = (py - y).abs();
                        if best.is_none_or(|b| dist < b.1) {
                            best = Some((di, dist));
                        }
                    }
                }
                if let Some((di, _)) = best {
                    let sid = pick_data[di].0.clone();
                    let raw_v = pick_data[di].2.get(k).copied().unwrap_or(0.0);
                    let g_idx = slice_lo + k;
                    let skey = format!("{sid}:{g_idx}");
                    st_s.update(&sc_s, &k_s, LineChartUiState::default, |u| {
                        toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                    });
                    if let Some(ref cb) = on_sel {
                        let cat = labels_c.get(k).cloned().unwrap_or_default();
                        cb(sa, ChartSelectEvent::new(sid, cat, g_idx, raw_v), tx);
                    }
                }
            }) as super::plot_kit::PlotClickFn)
        } else {
            None
        };

        if self.interaction.brush_x_filter || click_cb.is_some() {
            plot_box = attach_brush_x(
                plot_box,
                store.clone(),
                scope.clone(),
                self.key.clone(),
                active_range,
                0.1,
                pad_x,
                self.interaction.brush_x_filter,
                click_cb,
            );
        }

        for badge_el in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
            plot_box = plot_box.child(badge_el);
        }
        for lbl_el in data_label_els {
            plot_box = plot_box.child(lbl_el);
        }
        for ch_el in crosshair_badges {
            plot_box = plot_box.child(ch_el);
        }
        if self.interaction.brush_x_filter {
            let (st_r, sc_r, k_r) = (store.clone(), scope.clone(), self.key.clone());
            for ov in build_brush_x_overlay(
                &self.key,
                brush_state,
                is_zh,
                theme,
                TxHandler::from_erased(move |_, _| {
                    write_brush_x(&st_r, &sc_r, &k_r, ChartSliderRange::default());
                }),
            ) {
                plot_box = plot_box.child(ov);
            }
        }

        // Gliding `.g2-tooltip` floating card
        let tip_content = hover_idx.map(|hi| {
            let cat_lbl = view_labels
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let mut tip_rows = Vec::with_capacity(vis_indices.len());
            for &si in &vis_indices {
                let s = &self.series[si];
                let raw = series_raw[si].get(hi).copied().unwrap_or(f64::NAN);
                if raw.is_finite() {
                    let c = s.color.unwrap_or(palette[si % palette.len()]);
                    let vs = if active_area_mode == LineAreaMode::Normalized {
                        let tot = stacked_totals.get(hi).copied().unwrap_or(1.0).max(1e-9);
                        format!("{:.1}%", (raw.max(0.0) / tot) * 100.0)
                    } else if self.unit.is_empty() {
                        format_chart_number(raw, self.decimals)
                    } else {
                        format!("{} {}", format_chart_number(raw, self.decimals), self.unit)
                    };
                    tip_rows.push(ChartTooltipRow::new(s.label.clone(), vs, Some(c)));
                }
            }
            let tip_x = place_tooltip_x(x_to_px(hi, view_len.max(1)), plot_w, 164.0);
            (cat_lbl, tip_rows, [tip_x, 8.0])
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(LineAreaChartPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip);
        }

        let plot_box = self.parts.apply_part(LineAreaChartPart::Plot, plot_box, theme);

        // X-axis category labels
        let x_labels = row()
            .w_full()
            .pl(58.0)
            .pr(12.0)
            .justify_between()
            .children(view_labels.iter().enumerate().filter_map(|(i, lbl)| {
                let stride = (view_labels.len() / 8).max(1);
                if i % stride == 0 || i + 1 == view_labels.len() {
                    Some(
                        text(lbl.clone())
                            .font(theme.font_tabular(10.5).lh(14.0))
                            .color(sec_fg)
                            .truncate(),
                    )
                } else {
                    None
                }
            }));

        // Header + controls
        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = self.title {
            header = header.child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut ctrls = row().gap(4.0).flex_wrap().center_y();
        if self.show_area_mode_toggle {
            for (mode, lbl) in [
                (LineAreaMode::Standard, loc.mode_standard.as_str()),
                (LineAreaMode::Stacked, loc.mode_stacked.as_str()),
                (LineAreaMode::Normalized, loc.mode_normalized.as_str()),
            ] {
                let st_a = store.clone();
                let sc_a = scope.clone();
                let k_a = self.key.clone();
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/area-{mode:?}", self.key),
                    lbl,
                    active_area_mode == mode,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_area {
                            st_a.update(&sc_a, &k_a, LineChartUiState::default, |u| {
                                u.area_mode_override = Some(mode);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_curve_toggle {
            for (mode, lbl) in [
                (LineCurveMode::Smooth, loc.curve_smooth.as_str()),
                (LineCurveMode::Linear, loc.curve_linear.as_str()),
                (LineCurveMode::Step, loc.curve_step.as_str()),
            ] {
                let st_m = store.clone();
                let sc_m = scope.clone();
                let k_m = self.key.clone();
                let cb_m = self.on_curve_change.clone();
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/curve-{mode:?}", self.key),
                    lbl,
                    active_curve == mode,
                    theme,
                    TxHandler::from_erased(move |sa, tx| {
                        if !ctrl_curve {
                            st_m.update(&sc_m, &k_m, LineChartUiState::default, |u| {
                                u.curve_override = Some(mode);
                            });
                        }
                        if let Some(f) = &cb_m {
                            f(sa, mode, tx);
                        }
                    }),
                ));
            }
        }
        header = header.child(ctrls);
        let header = self.parts.apply_part(LineAreaChartPart::Header, header, theme);

        let mut plot_body = col()
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .child(row().w_full().min_w(0.0).child(y_axis).child(plot_box))
            .child(x_labels);

        if self.show_slider {
            let preview_vals = self
                .series
                .iter()
                .find(|s| is_vis(s))
                .map(|s| s.values.clone())
                .unwrap_or_default();
            let mut slider = ChartSlider::new(slider_key)
                .default_range(self.default_slider_range.start, self.default_slider_range.end)
                .labels(self.labels.clone())
                .preview_values(preview_vals);
            if let Some(r) = self.slider_range {
                slider = slider.range(r.start, r.end);
            } else if self.interaction.brush_x_filter || brush_stored.is_some() {
                slider = slider.range(active_range.start, active_range.end);
            }
            let st_sl = store.clone();
            let sc_sl = scope.clone();
            let k_sl = self.key.clone();
            let user_sl_cb = self.on_slider_change.clone();
            let ctrl_sl = self.slider_range.is_some();
            slider = slider.on_change_rc(Rc::new(move |sa, r, tx| {
                if !ctrl_sl {
                    write_brush_x(&st_sl, &sc_sl, &k_sl, r);
                }
                if let Some(ref f) = user_sl_cb {
                    f(sa, r, tx);
                }
            }));
            let slider_el = slider.build(cx);
            let slider_row = row()
                .w_full()
                .min_w(0.0)
                .child(el().w(46.0).shrink_by(0.0))
                .child(el().grow(1.0).min_w(0.0).child(slider_el));
            plot_body = plot_body.child(
                self.parts
                    .apply_part(LineAreaChartPart::Slider, slider_row, theme),
            );
        }

        let legend_el = if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(si, s)| {
                    let vis = is_vis(s);
                    let c = s.color.unwrap_or(palette[si % palette.len()]);
                    ChartLegendEntry {
                        id: s.id.clone(),
                        label: s.label.clone(),
                        color: c,
                        visible: vis,
                        focused: focused_sid == Some(s.id.as_str()),
                        dimmed: focused_sid.is_some() && focused_sid != Some(s.id.as_str()),
                        suffix: None,
                        marker: if s.dashed {
                            LegendMarkerKind::Dash
                        } else {
                            LegendMarkerKind::Line
                        },
                    }
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let cb_t = self.on_toggle_series.clone();
            let legend = build_positioned_legend(
                &self.key,
                entries,
                self.legend_position,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |sa, sid, shift, tx| {
                    let mut next_vis = true;
                    if !ctrl_toggle {
                        st_t.update(&sc_t, &k_t, LineChartUiState::default, |u| {
                            next_vis = u.legend.toggle_click(&sid, shift, tx.t);
                        });
                    }
                    if let Some(f) = &cb_t {
                        f(sa, &sid, next_vis, tx);
                    }
                }),
                Rc::new(move |_, sid, tx| {
                    if !ctrl_toggle {
                        st_d.update(&sc_d, &k_d, LineChartUiState::default, |u| {
                            u.legend.toggle_double_click(&sid, tx.t);
                        });
                    }
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<LineChartUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, LineChartUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(LineAreaChartPart::Legend, legend, theme))
        } else {
            None
        };

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(wrap_chart_with_legend(
                Some(header),
                plot_body,
                legend_el,
                self.legend_position,
            ));

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn percent_stacked_alias_matches_normalized() {
        assert_eq!(LineAreaMode::PercentStacked, LineAreaMode::Normalized);
        assert_eq!(format!("{:?}", LineAreaMode::PercentStacked), "Normalized");
    }

    #[test]
    fn builds_with_annotations_crosshair_labels_brush_and_positions() {
        let labels = vec!["Jan", "Feb", "Mar", "Apr", "May"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        let series = vec![
            LineSeries::new("s1", "A", vec![12.0, 28.0, 19.0, 42.0, 35.0]).area(true),
            LineSeries::new("s2", "B", vec![8.0, 14.0, 22.0, 26.0, 30.0]),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = LineAreaChart::new("ln-kit", labels.clone(), series.clone())
                .annotation(ChartAnnotation::line_x_labeled(2.0, "Mid"))
                .annotation(ChartAnnotation::region_x_labeled(0.2, 0.6, "Window"))
                .annotation(ChartAnnotation::point(3, 42.0, "Peak"))
                .crosshair(CrosshairMode::XY)
                .data_labels(DataLabelPlacement::Top)
                .legend_position(ChartLegendPosition::Right)
                .brush_x_filter(true)
                .element_select(true)
                .build(&cx);
            let _ = LineAreaChart::new("ln-empty", vec![], vec![])
                .area_mode(LineAreaMode::PercentStacked)
                .build(&cx);
        }
    }

    #[test]
    fn dense_three_series_labels_never_collide() {
        let theme = AntTheme::light();
        let palette = chart_palette_10(&theme);
        let series = vec![
            LineSeries::new("a", "A", vec![10.0, 12.0, 15.0, 18.0, 20.0, 24.0, 26.0, 30.0, 29.0, 32.0, 35.0, 40.0]),
            LineSeries::new("b", "B", vec![11.0, 13.0, 16.0, 19.0, 21.0, 25.0, 27.0, 31.0, 30.0, 33.0, 36.0, 41.0]),
            LineSeries::new("c", "C", vec![12.0, 14.0, 17.0, 20.0, 22.0, 26.0, 28.0, 32.0, 31.0, 34.0, 37.0, 42.0]),
        ];
        let series_hi: Vec<Vec<f64>> = series.iter().map(|s| s.values.clone()).collect();
        let cands = build_decluttered_line_candidates(
            &series,
            &[0, 1, 2],
            &series_hi,
            12,
            LineAreaMode::Standard,
            0,
            &palette,
            DataLabelPlacement::Top,
            |k, n| 12.0 + (k as f32 / (n - 1) as f32) * 516.0,
            |v| 12.0 + (1.0 - v as f32 / 50.0) * 200.0,
        );
        // Priority filtering keeps far fewer than 36 raw points.
        assert!(cands.len() < 36);
        let placed = place_non_overlapping_labels(cands, [12.0, 2.0, 516.0, 236.0], 12.0);
        assert!(!placed.is_empty());
        for i in 0..placed.len() {
            for j in (i + 1)..placed.len() {
                let a = &placed[i];
                let b = &placed[j];
                let separated = a.x + a.w + 11.5 <= b.x
                    || b.x + b.w + 11.5 <= a.x
                    || a.y + a.h + 11.5 <= b.y
                    || b.y + b.h + 11.5 <= a.y;
                assert!(separated, "line labels collided: {a:?} vs {b:?}");
            }
        }
        // Default placement remains decluttered (None).
        let def = LineAreaChart::new("ln-def", vec![], vec![]);
        assert_eq!(def.data_labels, DataLabelPlacement::None);
        assert_eq!(def.animate.enter_type, crate::charts::plot_kit::AnimateType::GrowInX);
        assert_eq!(def.interaction.effective_highlight(), HighlightMode::None);
    }

    #[test]
    fn line_sprint29_default_selected_tooltip_and_link_group() {
        let theme = AntTheme::dark();
        let cx = UiCtx::standalone(&theme);
        let labels = vec!["Mon".into(), "Tue".into(), "Wed".into()];
        let series = vec![
            LineSeries::new("s1", "S1", vec![10.0, 20.0, 15.0]),
            LineSeries::new("s2", "S2", vec![8.0, 14.0, 22.0]),
        ];
        let lg = ChartLinkGroup::new("sync-ln-bar");
        lg.set(Some(ChartLinkFocus {
            source_chart: "bar".into(),
            index: 2,
            category: "Wed".into(),
            series_id: None,
            value: Some(22.0),
        }));
        let _ = LineAreaChart::new("ln-s29", labels, series)
            .default_selected("s1:1")
            .default_tooltip(0)
            .link_group(lg)
            .animate(ChartAnimate::grow_in_x())
            .replay_token(2)
            .build(&cx);
        let st = cx
            .store()
            .get::<LineChartUiState>(cx.scope(), "ln-s29")
            .expect("line state initialized");
        assert!(st.selected_initialized);
        assert!(st.selected_keys.contains("s1:1"));
    }
}
