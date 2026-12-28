//! Multi-series [`LineAreaChart`] supporting Smooth/Linear/Step curves, Standard/Stacked/100%
//! Normalized area modes, dashed reference lines & region annotations, linked [`ChartSlider`]
//! zooming, legend hover-focus/toggle, crosshair tooltip, and strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::plot::CurveInterpolation;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, El, LineCap, PointerEvent, PointerHandler, Shape, StateAccess, TextStyle, Tx, TxHandler,
    col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, build_tooltip_card, paint_crosshair, paint_dashed_segment,
    paint_disc, place_tooltip_x, smooth_monotone_points, update_hover_series,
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
            area_opacity: 0.24,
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
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    curve_override: Option<LineCurveMode>,
    area_mode_override: Option<LineAreaMode>,
    hover_idx: Option<usize>,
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

/// Multi-series GPU vector line & area chart with crosshair tooltip, annotations, slider zoom,
/// stacked/normalized area modes, and strict `0-FPS` idle.
pub struct LineAreaChart {
    key: String,
    title: Option<String>,
    labels: Vec<String>,
    series: Vec<LineSeries>,
    reference_lines: Vec<ChartReferenceLine>,
    region_annotations: Vec<ChartRegionAnnotation>,
    curve: Option<LineCurveMode>,
    default_curve: LineCurveMode,
    area_mode: Option<LineAreaMode>,
    default_area_mode: LineAreaMode,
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
    on_toggle_series: Option<LineSeriesToggleFn>,
    on_curve_change: Option<LineCurveChangeFn>,
    on_slider_change: Option<ChartSliderChangeFn>,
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
            curve: None,
            default_curve: LineCurveMode::Smooth,
            area_mode: None,
            default_area_mode: LineAreaMode::Standard,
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
            on_toggle_series: None,
            on_curve_change: None,
            on_slider_change: None,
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
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<LineChartUiState>(&scope, &self.key)
            .unwrap_or_default();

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
                s.visible && !ui.hidden_ids.contains(&s.id)
            }
        };

        let slider_key = format!("{}/slider", self.key);
        let full_len = self
            .labels
            .len()
            .max(self.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        let active_range = if self.show_slider {
            self.slider_range
                .unwrap_or_else(|| ChartSlider::read_range(cx, &slider_key, self.default_slider_range))
        } else {
            ChartSliderRange::default()
        };
        let (slice_lo, slice_hi) = if self.show_slider {
            active_range.slice_indices(full_len)
        } else {
            (0, full_len)
        };
        let view_len = slice_hi.saturating_sub(slice_lo);
        let view_labels: Vec<String> = (slice_lo..slice_hi)
            .map(|i| self.labels.get(i).cloned().unwrap_or_else(|| format!("#{}", i + 1)))
            .collect();

        // Build per-series sliced raw values and stacked/normalized upper/lower arrays.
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
                let v = self.series[si].values.get(slice_lo + k).copied().unwrap_or(0.0);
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
                let raw = self.series[si].values.get(slice_lo + k).copied().unwrap_or(f64::NAN);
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
            for rl in &self.reference_lines {
                if rl.value.is_finite() {
                    d_min = d_min.min(rl.value);
                    d_max = d_max.max(rl.value);
                }
            }
            for ann in &self.region_annotations {
                if ann.y_min.is_finite() && ann.y_max.is_finite() {
                    d_min = d_min.min(ann.y_min);
                    d_max = d_max.max(ann.y_max);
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
        let base_y = pad_top + inner_h;

        let y_to_px = |v: f64| -> f32 {
            let t = ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32;
            pad_top + inner_h * (1.0 - t)
        };
        let x_to_px = |idx: usize, count: usize| -> f32 {
            if count <= 1 {
                pad_x + inner_w * 0.5
            } else {
                pad_x + inner_w * (idx as f32 / (count - 1) as f32)
            }
        };

        let mut shape = Shape::with_capacity(28).view_box(plot_w, plot_h);

        // Region band annotations behind gridlines & series
        let mut ann_badges: Vec<(f32, String, Color)> = Vec::new();
        if active_area_mode != LineAreaMode::Normalized {
            for ann in &self.region_annotations {
                let y0 = y_to_px(ann.y_max);
                let y1 = y_to_px(ann.y_min);
                let ac = ann.color.unwrap_or(theme.primary.base);
                shape = shape.fill(
                    vec![[0.0, y0], [plot_w, y0], [plot_w, y1], [0.0, y1]],
                    ac.alpha(if theme.dark { 0.14 } else { 0.08 }),
                );
                if let Some(ref lbl) = ann.label {
                    ann_badges.push((y0 + 3.0, lbl.clone(), ac));
                }
            }
        }

        // Horizontal gridlines
        let mut t_val = y_lo;
        let mut guard = 0usize;
        while t_val <= y_hi + y_step * 0.01 && guard < 12 {
            let py = y_to_px(t_val);
            let grid_c = if (t_val - y_lo).abs() < 1e-6 {
                theme.color_border
            } else {
                theme.color_split
            };
            shape = shape.segment([0.0, py], [plot_w, py], 1.0, LineCap::Butt, grid_c);
            t_val += y_step;
            guard += 1;
        }

        // Reference dashed lines
        let mut ref_badges: Vec<(f32, String, Color)> = Vec::new();
        if active_area_mode != LineAreaMode::Normalized {
            for rl in &self.reference_lines {
                let ry = y_to_px(rl.value);
                let rc = rl.color.unwrap_or(theme.warning.base);
                shape = paint_dashed_segment(
                    shape,
                    [0.0, ry],
                    [plot_w, ry],
                    1.25,
                    [6.0, 4.0],
                    rc.alpha(0.88),
                );
                if let Some(ref lbl) = rl.label {
                    ref_badges.push((ry, lbl.clone(), rc));
                }
            }
        }

        // Crosshair vertical guide
        let hover_idx = ui.hover_idx.filter(|&i| i < view_len);
        if let Some(hi) = hover_idx {
            let hx = x_to_px(hi, view_len.max(1));
            shape = paint_crosshair(
                shape,
                Some(hx),
                None,
                [0.0, pad_top, plot_w, inner_h],
                theme.color_text_tertiary.alpha(0.68),
            );
        }

        let focused_sid = ui.hovered_series_id.as_deref();
        let mut hover_dots: Vec<(f32, f32, Color)> = Vec::new();
        let mut static_dots: Vec<(f32, f32, Color)> = Vec::new();

        let interpolate_pts = |pts: &[[f32; 2]]| -> Vec<[f32; 2]> {
            match active_curve {
                LineCurveMode::Smooth if pts.len() >= 3 => smooth_monotone_points(pts, 8),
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
        };

        for &si in &vis_indices {
            let s = &self.series[si];
            let color = s.color.unwrap_or(palette[si % palette.len()]);
            let is_focused = focused_sid == Some(s.id.as_str());
            let dimmed = focused_sid.is_some() && !is_focused;
            let stroke_alpha = if dimmed { 0.24 } else { 1.0 };
            let stroke_w = if is_focused {
                s.stroke_width + 0.9
            } else {
                s.stroke_width
            };

            let hi_pts: Vec<[f32; 2]> = series_hi[si]
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_finite())
                .map(|(k, &v)| [x_to_px(k, view_len), y_to_px(v)])
                .collect();
            if hi_pts.is_empty() {
                continue;
            }
            let draw_hi = interpolate_pts(&hi_pts);
            let want_fill = s.fill_area || is_stacked;

            if want_fill && draw_hi.len() >= 2 {
                if is_stacked {
                    let lo_pts: Vec<[f32; 2]> = series_lo[si]
                        .iter()
                        .enumerate()
                        .map(|(k, &v)| [x_to_px(k, view_len), y_to_px(v)])
                        .collect();
                    let draw_lo = interpolate_pts(&lo_pts);
                    let mut poly = Vec::with_capacity(draw_hi.len() + draw_lo.len());
                    poly.extend_from_slice(&draw_hi);
                    poly.extend(draw_lo.into_iter().rev());
                    let a = if dimmed {
                        0.12
                    } else if active_area_mode == LineAreaMode::Normalized {
                        0.72
                    } else {
                        s.area_opacity.max(0.32)
                    };
                    shape = shape.fill(poly, color.alpha(a));
                } else {
                    let bands = 5usize;
                    let base_a = if dimmed { s.area_opacity * 0.22 } else { s.area_opacity };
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
                        shape = shape.fill(poly, color.alpha(base_a * (1.0 - f0 * 0.88)));
                    }
                }
            }

            if draw_hi.len() >= 2 {
                let sc = color.alpha(stroke_alpha);
                if s.dashed {
                    for win in draw_hi.windows(2) {
                        shape = paint_dashed_segment(shape, win[0], win[1], stroke_w, [6.0, 4.0], sc);
                    }
                } else {
                    shape = shape.stroke(draw_hi, stroke_w, sc);
                }
            }

            if self.show_dots && !dimmed {
                for &[px, py] in &hi_pts {
                    static_dots.push((px, py, color));
                }
            }
            if let Some(hi) = hover_idx
                && let Some(&val) = series_hi[si].get(hi)
                && val.is_finite()
            {
                hover_dots.push((x_to_px(hi, view_len), y_to_px(val), color.alpha(stroke_alpha)));
            }
        }

        for (dx, dy, dc) in static_dots {
            shape = paint_disc(shape, dx, dy, 3.0, dc);
        }
        for (dx, dy, dc) in hover_dots {
            shape = paint_disc(shape, dx, dy, 5.0, dc);
            shape = paint_disc(shape, dx, dy, 2.2, bg);
        }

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

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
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
                move |_, ev: PointerEvent, _tx| {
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
                    let cur = st_mv
                        .get::<LineChartUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, LineChartUiState::default, |u| {
                            u.hover_idx = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<LineChartUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, LineChartUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        for (i, (ay, lbl, ac)) in ann_badges.into_iter().enumerate() {
            let fg = ensure_chart_aa_contrast(ac, bg, theme.dark);
            plot_box = plot_box.child(
                el().key(format!("{}/ann-{i}", self.key))
                    .pin(Some(6.0), Some(ay.clamp(2.0, (plot_h - 18.0).max(2.0))), None, None)
                    .px(5.0)
                    .h(16.0)
                    .radius(3.0)
                    .fill(bg)
                    .border(1.0, ac.alpha(0.45))
                    .inert()
                    .center()
                    .child(text(lbl).font(TextStyle::new(9.5, 600.0).lh(12.0)).color(fg)),
            );
        }

        for (i, (ry, lbl, rc)) in ref_badges.into_iter().enumerate() {
            let fg = ensure_chart_aa_contrast(rc, bg, theme.dark);
            plot_box = plot_box.child(
                el().key(format!("{}/ref-{i}", self.key))
                    .pin(None, Some((ry - 16.0).max(2.0)), Some(4.0), None)
                    .px(5.0)
                    .h(16.0)
                    .radius(3.0)
                    .fill(bg)
                    .border(1.0, rc.alpha(0.5))
                    .inert()
                    .center()
                    .child(text(lbl).font(TextStyle::new(9.5, 600.0).lh(12.0)).color(fg)),
            );
        }

        // Opaque floating hover tooltip card
        if let Some(hi) = hover_idx {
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
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), cat_lbl, tip_rows, theme);
            let tip_x = place_tooltip_x(x_to_px(hi, view_len.max(1)), plot_w, 152.0);
            let tip = self.parts.apply_part(LineAreaChartPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(tip_x), Some(8.0), None, None));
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

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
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
            }
            if let Some(cb) = self.on_slider_change {
                slider = slider.on_change_rc(cb);
            }
            let slider_el = slider.build(cx);
            let slider_row = row()
                .w_full()
                .min_w(0.0)
                .child(el().w(46.0).shrink_by(0.0))
                .child(el().grow(1.0).min_w(0.0).child(slider_el));
            root = root.child(
                self.parts
                    .apply_part(LineAreaChartPart::Slider, slider_row, theme),
            );
        }

        if self.show_legend && !self.series.is_empty() {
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
            let st_t = store.clone();
            let sc_t = scope.clone();
            let k_t = self.key.clone();
            let cb_t = self.on_toggle_series.clone();
            let st_h = store.clone();
            let sc_h = scope.clone();
            let k_h = self.key.clone();
            let legend = build_interactive_legend(
                &self.key,
                entries,
                theme,
                Rc::new(move |sa, sid, next_vis, tx| {
                    if !ctrl_toggle {
                        st_t.update(&sc_t, &k_t, LineChartUiState::default, |u| {
                            if next_vis {
                                u.hidden_ids.remove(&sid);
                            } else {
                                u.hidden_ids.insert(sid.clone());
                            }
                        });
                    }
                    if let Some(f) = &cb_t {
                        f(sa, &sid, next_vis, tx);
                    }
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<LineChartUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(LineAreaChartPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
