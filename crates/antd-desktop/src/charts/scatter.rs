//! Scatter & Bubble chart ([`ScatterChart`] / [`BubbleChart`] alias) with optional 4-quadrant
//! reference lines, OLS linear regression trendline (`show_trendline`), declarative
//! [`ChartAnnotation`]s, 3rd-dimension bubble radius scaling, `BrushX` X-range zoom (`Escape` /
//! double-click reset), `XY` crosshair with axis capsule badges, element selection callbacks,
//! positioned legend with Shift/double-click solo isolation, and nearest-point hover ring +
//! opaque tooltip. Rendered via `canvas_with` with strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    BoolHandler, Color, El, LineCap, PointerEvent, PointerHandler, Shape, StateAccess, TextStyle,
    Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, paint_dashed_segment, paint_disc,
    paint_ring_stroke,
};
use super::plot_kit::{
    AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, CrosshairMode, CrosshairSpec, HighlightMode, LegendFilterState, ScatterShape,
    attach_brush_x, build_brush_x_overlay, build_positioned_legend, chart_enter_progress,
    chart_hover_cb, chart_select_cb, paint_annotations, paint_axis_crosshair, paint_brush_band,
    read_brush_x, render_annotation_badges, render_gliding_tooltip_placed, resolve_state_token,
    toggle_selection_key, wrap_chart_with_legend, write_brush_x,
};
use super::slider::ChartSliderRange;
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};

/// Ant Design Charts alias for bubble-encoded [`ScatterChart`].
pub type BubbleChart = ScatterChart;

/// One point in [`ScatterSeries`].
#[derive(Clone, Debug)]
pub struct ScatterPoint {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub label: Option<String>,
}

impl ScatterPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            size: 1.0,
            label: None,
        }
    }

    pub fn size(mut self, size: f64) -> Self {
        self.size = size.max(0.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// One colored category series in [`ScatterChart`].
#[derive(Clone, Debug)]
pub struct ScatterSeries {
    pub id: String,
    pub label: String,
    pub points: Vec<ScatterPoint>,
    pub color: Option<Color>,
    pub shape: ScatterShape,
    pub visible: bool,
}

impl ScatterSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, points: Vec<ScatterPoint>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            points,
            color: None,
            shape: ScatterShape::Circle,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn shape(mut self, shape: ScatterShape) -> Self {
        self.shape = shape;
        self
    }
}

/// Optional 4-quadrant split lines and labels for [`ScatterChart`].
#[derive(Clone, Debug)]
pub struct ScatterQuadrant {
    pub x_baseline: f64,
    pub y_baseline: f64,
    pub labels: [String; 4], // top-left, top-right, bottom-left, bottom-right
    pub tinted: bool,
}

impl ScatterQuadrant {
    pub fn new(x_baseline: f64, y_baseline: f64, labels: [impl Into<String>; 4]) -> Self {
        let [tl, tr, bl, br] = labels;
        Self {
            x_baseline,
            y_baseline,
            labels: [tl.into(), tr.into(), bl.into(), br.into()],
            tinted: false,
        }
    }

    pub fn tinted(mut self, tinted: bool) -> Self {
        self.tinted = tinted;
        self
    }
}

#[inline]
fn deterministic_jitter(si: usize, pi: usize) -> f32 {
    let mut h = (si as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((pi as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    let frac = (h & 0xFFFF) as f32 / 65535.0;
    frac * 2.0 - 1.0
}

#[allow(clippy::too_many_arguments)]
fn paint_scatter_marker(
    mut shape: Shape,
    kind: ScatterShape,
    px: f32,
    py: f32,
    r: f32,
    fill_c: Color,
    stroke_c: Color,
    stroke_w: f32,
    halo_c: Option<Color>,
) -> Shape {
    if let Some(hc) = halo_c {
        shape = paint_disc(shape, px, py, r + 4.5, hc);
    }
    match kind {
        ScatterShape::Circle => {
            shape = paint_disc(shape, px, py, r, fill_c);
            paint_ring_stroke(shape, px, py, r, stroke_w, stroke_c)
        }
        ScatterShape::Square => {
            let s = r * 0.90;
            let poly = vec![
                [px - s, py - s],
                [px + s, py - s],
                [px + s, py + s],
                [px - s, py + s],
            ];
            shape = shape.fill(poly.clone(), fill_c);
            shape.stroke_with(poly, true, stroke_w, LineCap::Round, stroke_c)
        }
        ScatterShape::Triangle => {
            let h = r * 1.15;
            let w = r * 1.08;
            let poly = vec![[px, py - h], [px + w, py + h * 0.72], [px - w, py + h * 0.72]];
            shape = shape.fill(poly.clone(), fill_c);
            shape.stroke_with(poly, true, stroke_w, LineCap::Round, stroke_c)
        }
        ScatterShape::Diamond => {
            let d = r * 1.18;
            let poly = vec![[px, py - d], [px + d, py], [px, py + d], [px - d, py]];
            shape = shape.fill(poly.clone(), fill_c);
            shape.stroke_with(poly, true, stroke_w, LineCap::Round, stroke_c)
        }
        ScatterShape::Plus => {
            let arm = r * 1.05;
            let w = (stroke_w + 0.9).max(2.0);
            shape = shape.segment([px - arm, py], [px + arm, py], w, LineCap::Round, stroke_c);
            shape.segment([px, py - arm], [px, py + arm], w, LineCap::Round, stroke_c)
        }
        ScatterShape::Cross => {
            let arm = r * 0.85;
            let w = (stroke_w + 0.8).max(2.0);
            shape = shape.segment(
                [px - arm, py - arm],
                [px + arm, py + arm],
                w,
                LineCap::Round,
                stroke_c,
            );
            shape.segment(
                [px - arm, py + arm],
                [px + arm, py - arm],
                w,
                LineCap::Round,
                stroke_c,
            )
        }
    }
}

/// Computes ordinary least-squares linear regression `(slope, intercept, r_squared)` across finite
/// `(x, y)` points. Returns `None` if fewer than 2 points exist or X variance is degenerate.
pub fn compute_linear_regression(points: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let valid: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    if valid.len() < 2 {
        return None;
    }
    let n = valid.len() as f64;
    let mx = valid.iter().map(|(x, _)| x).sum::<f64>() / n;
    let my = valid.iter().map(|(_, y)| y).sum::<f64>() / n;
    let mut sxx = 0.0_f64;
    let mut sxy = 0.0_f64;
    let mut syy = 0.0_f64;
    for &(x, y) in &valid {
        let dx = x - mx;
        let dy = y - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx <= 1e-12 {
        return None;
    }
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let r2 = if syy <= 1e-12 {
        1.0
    } else {
        ((sxy * sxy) / (sxx * syy)).clamp(0.0, 1.0)
    };
    if slope.is_finite() && intercept.is_finite() && r2.is_finite() {
        Some((slope, intercept, r2))
    } else {
        None
    }
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Debug, Default)]
struct ScatterUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    hover_pt: Option<(usize, usize)>,
    hover_pos: Option<[f32; 2]>,
    measured_w: f32,
}

/// Semantic sub-parts exposed by [`ScatterChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScatterPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

/// Categorical scatter & 3D bubble chart with quadrant baselines, optional OLS trendline,
/// `BrushX` zoom, `XY` crosshair badges, element selection, and hover tooltips.
pub struct ScatterChart {
    key: String,
    title: Option<String>,
    series: Vec<ScatterSeries>,
    annotations: Vec<ChartAnnotation>,
    x_label: Option<String>,
    y_label: Option<String>,
    size_range: (f32, f32),
    bubble_log_scale: bool,
    strip_1d: bool,
    quadrant: Option<ScatterQuadrant>,
    show_trendline: bool,
    crosshair: CrosshairMode,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    height: f32,
    decimals: usize,
    show_legend: bool,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<ScatterPart>,
}

impl ScatterChart {
    pub fn new(key: impl Into<String>, series: Vec<ScatterSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            series,
            annotations: Vec::new(),
            x_label: None,
            y_label: None,
            size_range: (5.0, 18.0),
            bubble_log_scale: false,
            strip_1d: false,
            quadrant: None,
            show_trendline: false,
            crosshair: CrosshairMode::XY,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            height: 240.0,
            decimals: 1,
            show_legend: true,
            animate: ChartAnimate::zoom_in(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

    pub fn show_trendline(mut self, show: bool) -> Self {
        self.show_trendline = show;
        self
    }

    pub fn crosshair(mut self, mode: CrosshairMode) -> Self {
        self.crosshair = mode;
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

    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.x_label = Some(label.into());
        self
    }

    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.y_label = Some(label.into());
        self
    }

    pub fn size_range(mut self, min_r: f32, max_r: f32) -> Self {
        let lo = min_r.clamp(2.5, 24.0);
        let hi = max_r.clamp(lo, 36.0);
        self.size_range = (lo, hi);
        self
    }

    pub fn bubble_log_scale(mut self, enabled: bool) -> Self {
        self.bubble_log_scale = enabled;
        self
    }

    pub fn strip_1d(mut self, enabled: bool) -> Self {
        self.strip_1d = enabled;
        self
    }

    pub fn quadrant(mut self, q: ScatterQuadrant) -> Self {
        self.quadrant = Some(q);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(150.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ScatterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<ScatterUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                ui.selected_keys.insert(def_sel.clone());
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let brush_state = read_brush_x(&store, &scope, &self.key);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let focused = ui.legend.hovered_id.as_deref();
        let has_sel = !ui.selected_keys.is_empty();

        let vis_series: Vec<(usize, &ScatterSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| ui.legend.is_visible(&s.id, s.visible))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let (mut x_min, mut x_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut y_min, mut y_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut s_min, mut s_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut all_xy: Vec<(f64, f64)> = Vec::new();
        for &(_, s, _) in &vis_series {
            for p in &s.points {
                if p.x.is_finite() && p.y.is_finite() {
                    x_min = x_min.min(p.x);
                    x_max = x_max.max(p.x);
                    y_min = y_min.min(p.y);
                    y_max = y_max.max(p.y);
                    s_min = s_min.min(p.size.max(0.0));
                    s_max = s_max.max(p.size.max(0.0));
                    all_xy.push((p.x, p.y));
                }
            }
        }
        if let Some(ref q) = self.quadrant {
            x_min = x_min.min(q.x_baseline);
            x_max = x_max.max(q.x_baseline);
            y_min = y_min.min(q.y_baseline);
            y_max = y_max.max(q.y_baseline);
        }
        if !x_min.is_finite() {
            x_min = 0.0;
            x_max = 100.0;
            y_min = 0.0;
            y_max = 100.0;
            s_min = 1.0;
            s_max = 1.0;
        }
        let (base_x_lo, base_x_hi, _) = compute_nice_bounds(x_min, x_max, false, 4);
        let (x_lo, x_hi, x_step) = if self.interaction.brush_x_filter && brush_state.is_zoomed() {
            let full_span = (base_x_hi - base_x_lo).max(1e-6);
            let zlo = base_x_lo + full_span * brush_state.range.start as f64;
            let zhi = base_x_lo + full_span * brush_state.range.end as f64;
            compute_nice_bounds(zlo, zhi.max(zlo + 1e-4), false, 4)
        } else {
            compute_nice_bounds(x_min, x_max, false, 4)
        };
        let (y_lo, y_hi, y_step) = compute_nice_bounds(y_min, y_max, false, 4);
        let x_span = (x_hi - x_lo).max(1e-6);
        let y_span = (y_hi - y_lo).max(1e-6);
        let s_span = (s_max - s_min).max(1e-6);

        let regression = if self.show_trendline {
            let filtered: Vec<(f64, f64)> = all_xy
                .into_iter()
                .filter(|&(x, _)| x >= x_lo && x <= x_hi)
                .collect();
            compute_linear_regression(&filtered)
        } else {
            None
        };

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            520.0
        };
        let plot_h = self.height;
        let pad = 16.0_f32;
        let inner_w = (plot_w - pad * 2.0).max(24.0);
        let inner_h = (plot_h - pad * 2.0).max(24.0);
        let strip_1d = self.strip_1d;
        let bubble_log = self.bubble_log_scale;
        let to_x = |v: f64| pad + inner_w * ((v - x_lo) / x_span).clamp(0.0, 1.0) as f32;
        let to_y = |yv: f64, si: usize, pi: usize| {
            if strip_1d {
                let jitter = deterministic_jitter(si, pi) * inner_h * 0.24;
                pad + inner_h * 0.5 + jitter
            } else {
                pad + inner_h * (1.0 - ((yv - y_lo) / y_span).clamp(0.0, 1.0) as f32)
            }
        };
        let to_r = |sz: f64| {
            if (s_max - s_min).abs() < 1e-6 {
                (self.size_range.0 + self.size_range.1) * 0.45
            } else if bubble_log {
                let l_lo = (s_min.max(0.0) + 1.0).ln();
                let l_hi = (s_max.max(0.0) + 1.0).ln();
                let t = (((sz.max(0.0) + 1.0).ln() - l_lo) / (l_hi - l_lo).max(1e-6)).clamp(0.0, 1.0)
                    as f32;
                self.size_range.0 + t * (self.size_range.1 - self.size_range.0)
            } else {
                let t = ((sz - s_min) / s_span).clamp(0.0, 1.0) as f32;
                self.size_range.0 + t.sqrt() * (self.size_range.1 - self.size_range.0)
            }
        };

        let ann_layout = AnnotationLayout::cartesian(pad, pad, inner_w, inner_h, x_lo, x_hi, y_lo, y_hi);
        let (_, ann_badges) = paint_annotations(Shape::new(), &self.annotations, ann_layout, theme);

        // Screen coords for hit testing (at current measured size)
        type ScatterHitPt = (usize, usize, String, String, f64, f32, f32, f32);
        let mut hit_pts: Vec<ScatterHitPt> = Vec::new();
        for &(si, s, _) in &vis_series {
            for (pi, p) in s.points.iter().enumerate() {
                if !p.x.is_finite() || !p.y.is_finite() || p.x < x_lo || p.x > x_hi {
                    continue;
                }
                let px = to_x(p.x);
                let py = to_y(p.y, si, pi);
                let r = to_r(p.size);
                hit_pts.push((
                    si,
                    pi,
                    s.id.clone(),
                    p.label.clone().unwrap_or_else(|| s.label.clone()),
                    p.y,
                    px,
                    py,
                    r,
                ));
            }
        }
        let hit_labels: Vec<String> = hit_pts.iter().map(|h| h.3.clone()).collect();
        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let effective_hover_pt = ui
            .hover_pt
            .or_else(|| {
                let li = self
                    .link_group
                    .as_ref()
                    .and_then(|lg| lg.resolve_index(&hit_labels))?;
                hit_pts.get(li).map(|h| (h.0, h.1))
            })
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    let di = self.default_tooltip?;
                    hit_pts.get(di).map(|h| (h.0, h.1))
                } else {
                    None
                }
            });

        // Pre-compute crosshair axis capsule badges
        let ch_anchor = effective_hover_pt.and_then(|(si, pi)| {
            let p = self.series.get(si)?.points.get(pi)?;
            Some([to_x(p.x), to_y(p.y, si, pi)])
        }).or(ui.hover_pos);
        let x_badge_lbl = ch_anchor.map(|pt| {
            let frac = ((pt[0] - pad) / inner_w).clamp(0.0, 1.0) as f64;
            format_chart_number(x_lo + frac * x_span, self.decimals)
        });
        let y_badge_lbl = ch_anchor.map(|pt| {
            let frac = (1.0 - (pt[1] - pad) / inner_h).clamp(0.0, 1.0) as f64;
            format_chart_number(y_lo + frac * y_span, self.decimals)
        });
        let (_, ch_badges) = if let Some(pt) = ch_anchor {
            paint_axis_crosshair(
                Shape::new(),
                &CrosshairSpec {
                    mode: self.crosshair,
                    x_px: Some(pt[0]),
                    y_px: Some(pt[1]),
                    bounds: [pad, pad, inner_w, inner_h],
                    x_label: x_badge_lbl.as_deref(),
                    y_left_label: y_badge_lbl.as_deref(),
                    y_right_label: None,
                },
                theme,
            )
        } else {
            (Shape::new(), Vec::new())
        };

        type ScatterDrawPt = (usize, f64, f64, f64);
        type ScatterDrawSeries = (usize, String, Color, ScatterShape, Vec<ScatterDrawPt>);
        // Snapshot data for 1:1 `canvas_with` closure
        let draw_series: Vec<ScatterDrawSeries> = vis_series
            .iter()
            .map(|&(si, s, c)| {
                let pts = s
                    .points
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.x.is_finite() && p.y.is_finite() && p.x >= x_lo && p.x <= x_hi)
                    .map(|(pi, p)| (pi, p.x, p.y, p.size))
                    .collect();
                (si, s.id.clone(), c, s.shape, pts)
            })
            .collect();
        let draw_quad = self.quadrant.clone();
        let draw_anns = self.annotations.clone();
        let draw_theme = theme.clone();
        let draw_brush = if self.interaction.brush_x_filter {
            brush_state
        } else {
            super::plot_kit::BrushXState::default()
        };
        let draw_selected = ui.selected_keys.clone();
        let draw_focused = ui.legend.hovered_id.clone();
        let draw_hover_pt = effective_hover_pt;
        let draw_crosshair = self.crosshair;
        let draw_sr = self.size_range;
        let draw_ch_pt = ch_anchor;

        let grid_theme = draw_theme.clone();
        let grid_quad = draw_quad;
        let grid_anns = draw_anns;
        let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(32.0);
            let ch = sz[1].max(32.0);
            let iw = (cw - pad * 2.0).max(16.0);
            let ih = (ch - pad * 2.0).max(16.0);
            let px_of = |v: f64| pad + iw * ((v - x_lo) / x_span).clamp(0.0, 1.0) as f32;
            let py_of = |v: f64| pad + ih * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let mut shape = Shape::with_capacity(24);
            let mut gx = x_lo;
            let mut g = 0usize;
            while gx <= x_hi + x_step * 0.01 && g < 12 {
                let px = px_of(gx);
                shape = shape.segment([px, pad], [px, ch - pad], 1.0, LineCap::Butt, grid_theme.color_split);
                gx += x_step;
                g += 1;
            }
            if strip_1d {
                let mid_y = pad + ih * 0.5;
                shape = shape.segment([pad, mid_y], [cw - pad, mid_y], 1.2, LineCap::Butt, grid_theme.color_border);
            } else {
                let mut gy = y_lo;
                g = 0;
                while gy <= y_hi + y_step * 0.01 && g < 12 {
                    let py = py_of(gy);
                    shape = shape.segment([pad, py], [cw - pad, py], 1.0, LineCap::Butt, grid_theme.color_split);
                    gy += y_step;
                    g += 1;
                }
            }
            if let Some(ref q) = grid_quad {
                let qx = px_of(q.x_baseline);
                let qy = py_of(q.y_baseline);
                if q.tinted && !strip_1d {
                    let tint_a = if grid_theme.dark { 0.11 } else { 0.065 };
                    let tl_c = grid_theme.warning.base.alpha(tint_a);
                    let tr_c = grid_theme.success.base.alpha(tint_a);
                    let bl_c = grid_theme.color_text_tertiary.alpha(tint_a * 0.85);
                    let br_c = grid_theme.primary.base.alpha(tint_a);
                    shape = shape.fill(vec![[pad, pad], [qx, pad], [qx, qy], [pad, qy]], tl_c);
                    shape = shape.fill(vec![[qx, pad], [cw - pad, pad], [cw - pad, qy], [qx, qy]], tr_c);
                    shape = shape.fill(vec![[pad, qy], [qx, qy], [qx, ch - pad], [pad, ch - pad]], bl_c);
                    shape = shape.fill(vec![[qx, qy], [cw - pad, qy], [cw - pad, ch - pad], [qx, ch - pad]], br_c);
                }
                shape = paint_dashed_segment(shape, [qx, pad], [qx, ch - pad], 1.25, [5.0, 4.0], grid_theme.color_text_tertiary);
                if !strip_1d {
                    shape = paint_dashed_segment(shape, [pad, qy], [cw - pad, qy], 1.25, [5.0, 4.0], grid_theme.color_text_tertiary);
                }
            }
            let layout = AnnotationLayout::cartesian(pad, pad, iw, ih, x_lo, x_hi, y_lo, y_hi);
            let (s_ann, _) = paint_annotations(shape, &grid_anns, layout, &grid_theme);
            s_ann
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let data_theme = draw_theme.clone();
        let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(32.0);
            let ch = sz[1].max(32.0);
            let iw = (cw - pad * 2.0).max(16.0);
            let ih = (ch - pad * 2.0).max(16.0);
            let px_of = |v: f64| pad + iw * ((v - x_lo) / x_span).clamp(0.0, 1.0) as f32;
            let py_of = |v: f64| pad + ih * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let py_pt_of = |v: f64, si: usize, pi: usize| {
                if strip_1d {
                    pad + ih * 0.5 + deterministic_jitter(si, pi) * ih * 0.24
                } else {
                    py_of(v)
                }
            };
            let r_of = |sz_v: f64| {
                if (s_max - s_min).abs() < 1e-6 {
                    (draw_sr.0 + draw_sr.1) * 0.45
                } else if bubble_log {
                    let l_lo = (s_min.max(0.0) + 1.0).ln();
                    let l_hi = (s_max.max(0.0) + 1.0).ln();
                    let t = (((sz_v.max(0.0) + 1.0).ln() - l_lo) / (l_hi - l_lo).max(1e-6))
                        .clamp(0.0, 1.0) as f32;
                    draw_sr.0 + t * (draw_sr.1 - draw_sr.0)
                } else {
                    let t = ((sz_v - s_min) / s_span).clamp(0.0, 1.0) as f32;
                    draw_sr.0 + t.sqrt() * (draw_sr.1 - draw_sr.0)
                }
            };
            let mut shape = Shape::with_capacity(32);

            if !strip_1d
                && let Some((slope, intercept, _)) = regression
            {
                let y0 = slope * x_lo + intercept;
                let y1 = slope * x_hi + intercept;
                shape = paint_dashed_segment(
                    shape,
                    [px_of(x_lo), py_of(y0)],
                    [px_of(x_hi), py_of(y1)],
                    1.6,
                    [7.0, 4.0],
                    scale_alpha(data_theme.primary.base, 0.85),
                );
            }

            let eff_hl = if draw_focused.is_some() {
                HighlightMode::ByColor
            } else {
                hl_mode
            };
            for (si, sid, c, s_shape, pts) in &draw_series {
                for &(pi, xv, yv, sv) in pts {
                    let px = px_of(xv);
                    let py = py_pt_of(yv, *si, pi);
                    let r = r_of(sv);
                    let skey = format!("{sid}:{pi}");
                    let is_sel = draw_selected.contains(&skey);
                    let is_hov = draw_hover_pt == Some((*si, pi));
                    let is_foc = draw_focused.as_deref() == Some(sid.as_str());
                    let tok = resolve_state_token(
                        is_sel,
                        has_sel,
                        is_hov || is_foc,
                        draw_hover_pt.is_some() || draw_focused.is_some(),
                        eff_hl,
                    );
                    let op_mul = if draw_focused.is_some() && !is_foc {
                        state_style.inactive_opacity
                    } else {
                        tok.opacity(&state_style)
                    };
                    let fill_a = if is_sel {
                        0.88
                    } else if is_hov {
                        0.82
                    } else {
                        0.58 * op_mul
                    };
                    let stroke_w = if is_sel {
                        state_style.selected_border_width.max(2.0)
                    } else if is_hov {
                        2.0
                    } else {
                        1.1
                    };
                    let stroke_c = if is_sel {
                        data_theme.primary.base
                    } else if is_hov {
                        Color::WHITE
                    } else {
                        scale_alpha(*c, 0.95 * op_mul)
                    };
                    let halo = (is_hov || is_sel).then(|| scale_alpha(*c, 0.22));
                    shape = paint_scatter_marker(
                        shape,
                        *s_shape,
                        px,
                        py,
                        r,
                        scale_alpha(*c, fill_a),
                        stroke_c,
                        stroke_w,
                        halo,
                    );
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_data = enter_anim.wrap_plot(&self.key, data_canvas);

        let overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(32.0);
            let ch = sz[1].max(32.0);
            let iw = (cw - pad * 2.0).max(16.0);
            let ih = (ch - pad * 2.0).max(16.0);
            let mut shape = Shape::with_capacity(8);
            if let Some(pt) = draw_ch_pt {
                let (s_ch, _) = paint_axis_crosshair(
                    shape,
                    &CrosshairSpec {
                        mode: draw_crosshair,
                        x_px: Some(pt[0]),
                        y_px: Some(pt[1]),
                        bounds: [pad, pad, iw, ih],
                        x_label: None,
                        y_left_label: None,
                        y_right_label: None,
                    },
                    &draw_theme,
                );
                shape = s_ch;
            }
            paint_brush_band(shape, draw_brush, cw, ch, pad, &draw_theme)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let hit_mv = hit_pts.clone();
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<ScatterUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, ScatterUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let mut best: Option<(usize, f32)> = None;
                    for (hi, &(_, _, _, _, _, px, py, r)) in hit_mv.iter().enumerate() {
                        let d = ((ev.x - px).powi(2) + (ev.y - py).powi(2)).sqrt();
                        if d <= r + 14.0 && best.is_none_or(|b| d < b.1) {
                            best = Some((hi, d));
                        }
                    }
                    let next = best.map(|(hi, _)| (hit_mv[hi].0, hit_mv[hi].1));
                    let cur = st_mv
                        .get::<ScatterUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved_far = cur.hover_pos.is_none_or(|p| (p[0] - ev.x).hypot(p[1] - ev.y) > 4.0);
                    let changed_pt = cur.hover_pt != next;
                    if changed_pt || (self.crosshair != CrosshairMode::None && moved_far) {
                        st_mv.update(&sc_mv, &k_mv, ScatterUiState::default, |u| {
                            u.hover_pt = next;
                            u.hover_pos = Some([ev.x, ev.y]);
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_pt {
                        if let Some((hi, _)) = best {
                            let (_, pi, ref sid, ref lbl, yv, _, _, _) = hit_mv[hi];
                            if let Some(ref lg) = lg_mv {
                                lg.set(Some(ChartLinkFocus {
                                    source_chart: k_mv.clone(),
                                    index: hi,
                                    category: lbl.clone(),
                                    series_id: Some(sid.clone()),
                                    value: Some(yv),
                                }));
                            }
                            if let Some(ref cb) = on_hov_mv {
                                cb(
                                    sa,
                                    Some(ChartHoverEvent {
                                        chart_key: k_mv.clone(),
                                        series_id: Some(sid.clone()),
                                        category: lbl.clone(),
                                        index: pi,
                                        value: Some(yv),
                                    }),
                                    tx,
                                );
                            }
                        } else {
                            if let Some(ref lg) = lg_mv {
                                lg.clear_from(&k_mv);
                            }
                            if let Some(ref cb) = on_hov_mv {
                                cb(sa, None, tx);
                            }
                        }
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<ScatterUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_pt.is_some() || cur.hover_pos.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, ScatterUiState::default, |u| {
                            u.hover_pt = None;
                            u.hover_pos = None;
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

        let click_cb = if self.interaction.element_select {
            let multi = self.interaction.multi_select;
            let on_sel = self.on_select.clone();
            let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
            Some(Rc::new(move |sa: StateAccess<'_>, x: f32, y: f32, _w: f32, _h: f32, additive: bool, tx: &mut Tx| {
                let mut best: Option<(usize, f32)> = None;
                for (hi, &(_, _, _, _, _, px, py, r)) in hit_pts.iter().enumerate() {
                    let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
                    if d <= r + 14.0 && best.is_none_or(|b| d < b.1) {
                        best = Some((hi, d));
                    }
                }
                if let Some((hi, _)) = best {
                    let (_, pi, ref sid, ref lbl, yv, _, _, _) = hit_pts[hi];
                    let skey = format!("{sid}:{pi}");
                    st_s.update(&sc_s, &k_s, ScatterUiState::default, |u| {
                        toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                    });
                    if let Some(ref cb) = on_sel {
                        cb(sa, ChartSelectEvent::new(sid.clone(), lbl.clone(), pi, yv), tx);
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
                brush_state.range,
                0.08,
                pad,
                self.interaction.brush_x_filter,
                click_cb,
            );
        }

        if let Some(ref q) = self.quadrant {
            let tint_a = if theme.dark { 0.11 } else { 0.065 };
            let q_tints = [
                theme.warning.base.alpha(tint_a),
                theme.success.base.alpha(tint_a),
                theme.color_text_tertiary.alpha(tint_a * 0.85),
                theme.primary.base.alpha(tint_a),
            ];
            let q_labels = [
                (pad + 6.0, pad + 4.0, &q.labels[0]),
                ((plot_w - pad - 88.0).max(pad + 6.0), pad + 4.0, &q.labels[1]),
                (pad + 6.0, (plot_h - pad - 18.0).max(pad + 4.0), &q.labels[2]),
                (
                    (plot_w - pad - 88.0).max(pad + 6.0),
                    (plot_h - pad - 18.0).max(pad + 4.0),
                    &q.labels[3],
                ),
            ];
            for (qi, (qx, qy, ql)) in q_labels.into_iter().enumerate() {
                if ql.is_empty() {
                    continue;
                }
                let q_eff_bg = if q.tinted && !self.strip_1d {
                    Color {
                        a: 1.0,
                        ..alpha_over(q_tints[qi], bg)
                    }
                } else {
                    bg
                };
                let q_fg = ensure_chart_aa_contrast(theme.color_text_secondary, q_eff_bg, theme.dark);
                plot_box = plot_box.child(
                    el().key(format!("{}/q-{qi}", self.key))
                        .pin(Some(qx), Some(qy), None, None)
                        .h(16.0)
                        .inert()
                        .center_y()
                        .child(text(ql.clone()).font(TextStyle::new(9.5, 500.0).lh(12.0)).color(q_fg)),
                );
            }
        }

        for badge_el in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
            plot_box = plot_box.child(badge_el);
        }
        for ch_el in ch_badges {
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

        let tip_content = effective_hover_pt.and_then(|(si, pi)| {
            let s = self.series.get(si)?;
            let p = s.points.get(pi)?;
            let c = s.color.unwrap_or(palette[si % palette.len()]);
            let title = p.label.clone().unwrap_or_else(|| s.label.clone());
            let mut rows = vec![
                ChartTooltipRow::new(
                    self.x_label.clone().unwrap_or_else(|| "X".into()),
                    format_chart_number(p.x, self.decimals),
                    Some(c),
                ),
                ChartTooltipRow::new(
                    self.y_label.clone().unwrap_or_else(|| "Y".into()),
                    format_chart_number(p.y, self.decimals),
                    None,
                ),
            ];
            if (s_max - s_min).abs() > 1e-6 {
                rows.push(ChartTooltipRow::new(
                    "Size",
                    format_chart_number(p.size, self.decimals),
                    None,
                ));
            }
            let py_pt = to_y(p.y, si, pi);
            Some((title, rows, [to_x(p.x), py_pt]))
        });
        let tip = self.parts.apply_part(
            ScatterPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot_box = self.parts.apply_part(ScatterPart::Plot, plot_box, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .child(plot_box)
            .child(tip);

        let mut y_col = col()
            .w(44.0)
            .h(plot_h)
            .py(pad - 6.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut gy_vals = Vec::new();
        let mut cy = y_lo;
        let mut g = 0usize;
        while cy <= y_hi + y_step * 0.01 && g < 12 {
            gy_vals.push(cy);
            cy += y_step;
            g += 1;
        }
        for tv in gy_vals.into_iter().rev() {
            let label = if strip_1d {
                String::new()
            } else {
                format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 })
            };
            y_col = y_col.child(
                text(label)
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
        }

        let mut x_row = row().w_full().pl(44.0 + pad).pr(pad).justify_between();
        let mut cx_v = x_lo;
        g = 0;
        while cx_v <= x_hi + x_step * 0.01 && g < 12 {
            x_row = x_row.child(
                text(format_chart_number(cx_v, if x_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
            cx_v += x_step;
            g += 1;
        }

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
        let mut meta_parts = Vec::new();
        if let Some(ref x) = self.x_label {
            meta_parts.push(x.clone());
        }
        if let Some(ref y) = self.y_label {
            meta_parts.push(y.clone());
        }
        if let Some((_, _, r2)) = regression {
            meta_parts.push(format!("R²={r2:.2}"));
        }
        if !meta_parts.is_empty() {
            header = header.child(
                text(meta_parts.join(" · "))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
        }
        let header = self.parts.apply_part(ScatterPart::Header, header, theme);

        let body = col()
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .child(row().w_full().min_w(0.0).child(y_col).child(plot_wrap))
            .child(x_row);

        let legend_el = if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| ChartLegendEntry {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: ui.legend.is_visible(&s.id, s.visible),
                    focused: focused == Some(s.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                    suffix: None,
                    marker: LegendMarkerKind::Circle,
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let legend = build_positioned_legend(
                &self.key,
                entries,
                self.legend_position,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |_, id, shift, tx| {
                    st_t.update(&sc_t, &k_t, ScatterUiState::default, |u| {
                        u.legend.toggle_click(&id, shift, tx.t);
                    });
                }),
                Rc::new(move |_, id, tx| {
                    st_d.update(&sc_d, &k_d, ScatterUiState::default, |u| {
                        u.legend.toggle_double_click(&id, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<ScatterUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, ScatterUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(ScatterPart::Legend, legend, theme))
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
                body,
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
    fn linear_regression_exact_and_safe() {
        let (slope, intercept, r2) =
            compute_linear_regression(&[(0.0, 1.0), (1.0, 3.0), (2.0, 5.0), (3.0, 7.0)])
                .expect("exact line");
        assert!((slope - 2.0).abs() < 1e-9);
        assert!((intercept - 1.0).abs() < 1e-9);
        assert!((r2 - 1.0).abs() < 1e-9);
        assert!(compute_linear_regression(&[(2.0, 1.0), (2.0, 5.0)]).is_none());
        assert!(compute_linear_regression(&[(1.0, 2.0)]).is_none());
        assert!(compute_linear_regression(&[(f64::NAN, 1.0), (1.0, f64::INFINITY)]).is_none());
    }

    #[test]
    fn builds_scatter_with_trendline_brush_and_crosshair() {
        let series = vec![ScatterSeries::new(
            "a",
            "Group A",
            vec![
                ScatterPoint::new(1.0, 2.0).size(10.0).label("P1"),
                ScatterPoint::new(2.0, 4.1).size(20.0),
                ScatterPoint::new(3.0, 5.9).size(30.0),
            ],
        )];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = ScatterChart::new("sc-t", series.clone())
                .show_trendline(true)
                .brush_x_filter(true)
                .crosshair(CrosshairMode::XY)
                .element_select(true)
                .legend_position(ChartLegendPosition::Right)
                .build(&cx);
        }
    }

    #[test]
    fn builds_scatter_shapes_strip_log_and_tinted_quadrants() {
        let shapes = [
            ScatterShape::Circle,
            ScatterShape::Square,
            ScatterShape::Triangle,
            ScatterShape::Diamond,
            ScatterShape::Plus,
            ScatterShape::Cross,
        ];
        let series: Vec<ScatterSeries> = shapes
            .into_iter()
            .enumerate()
            .map(|(i, sh)| {
                ScatterSeries::new(
                    format!("s{i}"),
                    format!("S{i}"),
                    vec![
                        ScatterPoint::new(i as f64 + 1.0, (i as f64 + 1.0) * 10.0)
                            .size((i + 1) as f64 * 100.0),
                        ScatterPoint::new(i as f64 + 1.5, (i as f64 + 2.0) * 8.0)
                            .size((i + 2) as f64 * 500.0),
                    ],
                )
                .shape(sh)
            })
            .collect();
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = ScatterChart::new("sc-shapes", series.clone())
                .bubble_log_scale(true)
                .quadrant(ScatterQuadrant::new(3.5, 30.0, ["Q1", "Q2", "Q3", "Q4"]).tinted(true))
                .build(&cx);
            let _ = ScatterChart::new("sc-strip", series.clone())
                .strip_1d(true)
                .build(&cx);
        }
        assert!(deterministic_jitter(0, 1).abs() <= 1.0);
        assert_eq!(deterministic_jitter(2, 5), deterministic_jitter(2, 5));
    }
}
