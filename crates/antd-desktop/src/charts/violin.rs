//! Statistical [`ViolinChart`] (`@ant-design/plots` `Violin`) combining Gaussian Kernel Density
//! Estimation (Silverman's rule-of-thumb bandwidth) with an embedded mini IQR box plot, whisker
//! span, high-contrast median marker, declarative [`ChartAnnotation`]s, crosshair capsule badges,
//! collision-free median data labels, element selection callbacks, and positioned legend with
//! Shift/double-click solo isolation. Rendered via `canvas_with` with strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::f64::consts::PI;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    BoolHandler, Color, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};
use std::rc::Rc;

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button, paint_disc,
    paint_ring_stroke,
};
use super::plot_kit::{
    AnnotationBadge, AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent,
    ChartHoverFn, ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup,
    ChartSelectEvent, ChartSelectFn, ChartStateStyle, CrosshairMode, CrosshairSpec,
    DataLabelPlacement, HighlightMode, LabelCandidate, LegendFilterState, build_positioned_legend,
    chart_enter_progress, chart_hover_cb, chart_select_cb, estimate_label_size, paint_annotations,
    paint_axis_crosshair, place_non_overlapping_labels, render_annotation_badges,
    render_gliding_tooltip_placed, render_placed_labels, resolve_state_token, toggle_selection_key,
    wrap_chart_with_legend,
};
use super::theme::{
    chart_hover_band, chart_palette_10, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};

/// Summary statistics computed from finite samples inside one [`ViolinGroup`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViolinStats {
    pub count: usize,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub mean: f64,
    pub q3: f64,
    pub max: f64,
    pub std_dev: f64,
    pub bandwidth: f64,
}

impl ViolinStats {
    /// Computes five-number summary, mean, sample standard deviation, and Silverman KDE
    /// bandwidth from `samples`. Non-finite values are filtered out; returns `None` when no finite
    /// sample exists.
    pub fn from_samples(samples: &[f64]) -> Option<Self> {
        let mut sorted: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite()).collect();
        if sorted.is_empty() {
            return None;
        }
        sorted.sort_by(f64::total_cmp);
        Some(stats_from_sorted(&sorted, 1.0))
    }
}

fn stats_from_sorted(sorted: &[f64], bw_scale: f64) -> ViolinStats {
    let n = sorted.len();
    let min = sorted[0];
    let max = sorted[n - 1];
    let q1 = quantile_sorted(sorted, 0.25);
    let median = quantile_sorted(sorted, 0.5);
    let q3 = quantile_sorted(sorted, 0.75);
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        sorted.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let std_dev = var.sqrt().max(0.0);
    let span = (max - min).max(0.0);
    let raw_bw = if std_dev > 1e-12 && n > 1 {
        1.06 * std_dev * (n as f64).powf(-0.2)
    } else if span > 1e-12 {
        span * 0.08
    } else {
        (mean.abs() * 0.05).max(0.5)
    };
    let bandwidth = (raw_bw * bw_scale.clamp(0.25, 4.0)).max(1e-6);
    ViolinStats {
        count: n,
        min,
        q1,
        median,
        mean,
        q3,
        max,
        std_dev,
        bandwidth,
    }
}

fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = p.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let t = idx - lo as f64;
    sorted[lo] * (1.0 - t) + sorted[hi] * t
}

fn compute_kde_curve(
    sorted: &[f64],
    bandwidth: f64,
    y_lo: f64,
    y_hi: f64,
    steps: usize,
) -> (Vec<(f64, f64)>, f64) {
    let n = sorted.len();
    let count = steps.max(8);
    if n == 0 || !bandwidth.is_finite() || bandwidth <= 0.0 || y_hi <= y_lo {
        return (Vec::new(), 0.0);
    }
    let inv_h = 1.0 / bandwidth;
    let norm = inv_h / (n as f64 * (2.0 * PI).sqrt());
    let span = y_hi - y_lo;
    let mut curve = Vec::with_capacity(count + 1);
    let mut max_d = 0.0_f64;
    for i in 0..=count {
        let t = i as f64 / count as f64;
        let y = y_lo + span * t;
        let mut acc = 0.0_f64;
        for &x in sorted {
            let z = (y - x) * inv_h;
            acc += (-0.5 * z * z).exp();
        }
        let d = (acc * norm).max(0.0);
        if d.is_finite() {
            max_d = max_d.max(d);
            curve.push((y, d));
        } else {
            curve.push((y, 0.0));
        }
    }
    (curve, max_d)
}

/// One distribution group plotted by [`ViolinChart`].
#[derive(Clone, Debug)]
pub struct ViolinGroup {
    pub id: String,
    pub label: String,
    pub samples: Vec<f64>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl ViolinGroup {
    pub fn new(id: impl Into<String>, label: impl Into<String>, samples: Vec<f64>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            samples,
            color: None,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// Display mode toggle for [`ViolinChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ViolinDisplayMode {
    #[default]
    Both,
    Violin,
    Box,
}

#[derive(Clone, Debug)]
struct ViolinUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    mode_override: Option<ViolinDisplayMode>,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    measured_w: f32,
}

impl Default for ViolinUiState {
    fn default() -> Self {
        Self {
            legend: LegendFilterState::default(),
            selected_keys: HashSet::new(),
            selected_initialized: false,
            tooltip_dismissed: false,
            mode_override: None,
            hover_idx: None,
            hover_y: None,
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`ViolinChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViolinPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

#[derive(Clone)]
struct PreparedViolin {
    id: String,
    label: String,
    stats: ViolinStats,
    color: Color,
    curve: Vec<(f64, f64)>,
    max_density: f64,
}

#[derive(Clone)]
struct ViolinCanvasCfg {
    y_lo: f64,
    y_hi: f64,
    y_step: f64,
    pad_t: f32,
    pad_b: f32,
    mode: ViolinDisplayMode,
    crosshair: CrosshairMode,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    focused_idx: Option<usize>,
    selected_ids: HashSet<String>,
    highlight_mode: HighlightMode,
    state_style: ChartStateStyle,
    annotations: Vec<ChartAnnotation>,
    theme: antd_tokens::theme::AntTheme,
    grid_color: Color,
    hover_band: Color,
    surface_bg: Color,
    ink_color: Color,
}

fn paint_violin_grid(cw: f32, ch: f32, item_count: usize, cfg: &ViolinCanvasCfg) -> Shape {
    let inner_h = (ch - cfg.pad_t - cfg.pad_b).max(20.0);
    let y_span = (cfg.y_hi - cfg.y_lo).max(1e-9);
    let to_y = |v: f64| -> f32 {
        let frac = ((v - cfg.y_lo) / y_span).clamp(0.0, 1.0) as f32;
        cfg.pad_t + inner_h * (1.0 - frac)
    };
    let slot_w = cw / item_count.max(1) as f32;
    let mut shape = Shape::with_capacity(16);
    let mut gv = cfg.y_lo;
    let mut guard = 0usize;
    while gv <= cfg.y_hi + cfg.y_step * 0.01 && guard < 12 {
        let py = to_y(gv);
        shape = shape.segment([0.0, py], [cw, py], 1.0, LineCap::Butt, cfg.grid_color);
        gv += cfg.y_step;
        guard += 1;
    }
    let layout = AnnotationLayout::categorical(0.0, cfg.pad_t, cw, inner_h, item_count, cfg.y_lo, cfg.y_hi, true);
    let (s_ann, _) = paint_annotations(shape, &cfg.annotations, layout, &cfg.theme);
    shape = s_ann;
    if let Some(hi) = cfg.hover_idx.filter(|&i| i < item_count) {
        let bx = hi as f32 * slot_w + 2.0;
        let bw = (slot_w - 4.0).max(2.0);
        shape = shape.rounded_rect(
            [bx, cfg.pad_t * 0.5, bw, ch - cfg.pad_t * 0.5 - cfg.pad_b * 0.5],
            4.0,
            cfg.hover_band,
        );
    }
    shape
}

fn paint_violin_canvas(
    cw: f32,
    ch: f32,
    items: &[PreparedViolin],
    cfg: &ViolinCanvasCfg,
) -> Shape {
    let n = items.len().max(1);
    let inner_h = (ch - cfg.pad_t - cfg.pad_b).max(20.0);
    let y_span = (cfg.y_hi - cfg.y_lo).max(1e-9);
    let to_y = |v: f64| -> f32 {
        let frac = ((v - cfg.y_lo) / y_span).clamp(0.0, 1.0) as f32;
        cfg.pad_t + inner_h * (1.0 - frac)
    };
    let slot_w = cw / n as f32;
    let lobe_half = (slot_w * 0.36).clamp(10.0, 56.0);

    let mut shape = Shape::with_capacity(items.len() * 8 + 8);
    let has_sel = !cfg.selected_ids.is_empty();
    let has_hov = cfg.focused_idx.is_some() || cfg.hover_idx.is_some();
    let eff_hl = if cfg.focused_idx.is_some() {
        HighlightMode::ByColor
    } else {
        cfg.highlight_mode
    };
    for (i, item) in items.iter().enumerate() {
        let cx_i = (i as f32 + 0.5) * slot_w;
        let is_sel = cfg.selected_ids.contains(&item.id)
            || cfg.selected_ids.contains(&item.label)
            || cfg.selected_ids.contains(&format!("{}:{i}", item.id));
        let is_hov = cfg.focused_idx == Some(i) || cfg.hover_idx == Some(i);
        let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, eff_hl);
        let alpha = if cfg.focused_idx.is_some() && cfg.focused_idx != Some(i) {
            cfg.state_style.inactive_opacity
        } else {
            tok.opacity(&cfg.state_style)
        };
        let c = item.color;

        if matches!(cfg.mode, ViolinDisplayMode::Both | ViolinDisplayMode::Violin)
            && item.curve.len() >= 2
            && item.max_density > 0.0
        {
            let inv_max = 1.0 / item.max_density;
            let mut poly = Vec::with_capacity(item.curve.len() * 2);
            for &(yv, dv) in &item.curve {
                let half = (dv * inv_max) as f32 * lobe_half;
                poly.push([cx_i + half, to_y(yv)]);
            }
            for &(yv, dv) in item.curve.iter().rev() {
                let half = (dv * inv_max) as f32 * lobe_half;
                poly.push([cx_i - half, to_y(yv)]);
            }
            let draw_c = if is_hov {
                mix(Color::WHITE, c, 0.14)
            } else {
                c
            };
            let fill_a = if is_sel {
                0.44
            } else if is_hov {
                0.38
            } else {
                0.30
            };
            shape = shape.fill(poly.clone(), draw_c.alpha(fill_a * alpha));
            if is_sel {
                shape = shape.stroke_with(
                    poly.clone(),
                    true,
                    3.6,
                    LineCap::Round,
                    c.alpha(0.24),
                );
            }
            shape = shape.stroke_with(
                poly,
                true,
                if is_sel {
                    2.2
                } else if is_hov {
                    1.9
                } else {
                    1.5
                },
                LineCap::Round,
                draw_c.alpha(alpha),
            );
        }

        if matches!(cfg.mode, ViolinDisplayMode::Both | ViolinDisplayMode::Box) {
            let y_min = to_y(item.stats.min);
            let y_q1 = to_y(item.stats.q1);
            let y_med = to_y(item.stats.median);
            let y_q3 = to_y(item.stats.q3);
            let y_max = to_y(item.stats.max);
            let box_half = if cfg.mode == ViolinDisplayMode::Box {
                (slot_w * 0.20).clamp(9.0, 26.0)
            } else {
                (lobe_half * 0.20).clamp(3.5, 7.0)
            };
            let spine_c = mix(cfg.ink_color, c, 0.45);
            shape = shape.segment(
                [cx_i, y_max],
                [cx_i, y_min],
                if cfg.mode == ViolinDisplayMode::Box { 1.6 } else { 1.3 },
                LineCap::Round,
                spine_c.alpha(0.75 * alpha),
            );
            if cfg.mode == ViolinDisplayMode::Box {
                let cap = box_half * 0.65;
                shape = shape.segment([cx_i - cap, y_max], [cx_i + cap, y_max], 1.6, LineCap::Round, c.alpha(alpha));
                shape = shape.segment([cx_i - cap, y_min], [cx_i + cap, y_min], 1.6, LineCap::Round, c.alpha(alpha));
            }
            let b_top = y_q3.min(y_q1);
            let b_h = (y_q1 - y_q3).abs().max(2.0);
            let bx = cx_i - box_half;
            let bw = box_half * 2.0;
            let box_fill = if cfg.mode == ViolinDisplayMode::Box {
                c.alpha(0.32 * alpha)
            } else {
                spine_c.alpha(0.84 * alpha)
            };
            shape = shape.rounded_rect([bx, b_top, bw, b_h], 2.5_f32.min(b_h * 0.5).min(box_half), box_fill);
            if cfg.mode == ViolinDisplayMode::Box {
                shape = shape.stroke_with(
                    vec![[bx, b_top], [bx + bw, b_top], [bx + bw, b_top + b_h], [bx, b_top + b_h]],
                    true,
                    1.5,
                    LineCap::Butt,
                    c.alpha(alpha),
                );
                shape = shape.segment([bx, y_med], [bx + bw, y_med], 2.4, LineCap::Butt, cfg.ink_color.alpha(alpha));
            } else {
                let dot_r = (box_half * 0.62).clamp(3.2, 4.8);
                shape = paint_disc(shape, cx_i, y_med, dot_r + 0.6, c.alpha(alpha));
                shape = paint_disc(shape, cx_i, y_med, (dot_r - 0.9).max(1.8), Color::WHITE.alpha(alpha));
                shape = paint_ring_stroke(shape, cx_i, y_med, dot_r + 0.6, 0.8, cfg.surface_bg.alpha(0.55 * alpha));
            }
        }
    }
    shape
}

/// Paints polar radial KDE density lobes + optional inner mini boxplot spines around a circle.
fn paint_polar_violin_canvas(
    cw: f32,
    ch: f32,
    items: &[PreparedViolin],
    cfg: &ViolinCanvasCfg,
) -> Shape {
    let n = items.len().max(1);
    let cx_p = cw * 0.5;
    let cy_p = ch * 0.5;
    let outer_r = (cw.min(ch) * 0.36).max(48.0);
    let inner_r = (outer_r * 0.18).max(14.0);
    let y_span = (cfg.y_hi - cfg.y_lo).max(1e-9);
    let to_r = |v: f64| inner_r + (outer_r - inner_r) * ((v - cfg.y_lo) / y_span).clamp(0.0, 1.0) as f32;
    let cat_sweep = TAU / n as f32;
    let half_lobe_rad = (cat_sweep * 0.36).clamp(0.08, 0.36);

    let mut shape = Shape::with_capacity(items.len() * 6 + 12);
    let mut gv = cfg.y_lo;
    let mut guard = 0usize;
    while gv <= cfg.y_hi + cfg.y_step * 0.01 && guard < 12 {
        shape = paint_ring_stroke(shape, cx_p, cy_p, to_r(gv), 1.0, cfg.grid_color);
        gv += cfg.y_step;
        guard += 1;
    }

    let has_sel = !cfg.selected_ids.is_empty();
    let has_hov = cfg.focused_idx.is_some() || cfg.hover_idx.is_some();
    let eff_hl = if cfg.focused_idx.is_some() {
        HighlightMode::ByColor
    } else {
        cfg.highlight_mode
    };
    for (i, item) in items.iter().enumerate() {
        let theta = -FRAC_PI_2 + (i as f32 + 0.5) * cat_sweep;
        let (dx, dy) = (theta.cos(), theta.sin());
        shape = shape.segment(
            [cx_p + dx * inner_r, cy_p + dy * inner_r],
            [cx_p + dx * outer_r, cy_p + dy * outer_r],
            1.0,
            LineCap::Butt,
            cfg.grid_color.alpha(0.65),
        );

        let is_sel = cfg.selected_ids.contains(&item.id)
            || cfg.selected_ids.contains(&item.label)
            || cfg.selected_ids.contains(&format!("{}:{i}", item.id));
        let is_hov = cfg.focused_idx == Some(i) || cfg.hover_idx == Some(i);
        let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, eff_hl);
        let alpha = if cfg.focused_idx.is_some() && cfg.focused_idx != Some(i) {
            cfg.state_style.inactive_opacity
        } else {
            tok.opacity(&cfg.state_style)
        };
        let c = item.color;
        let draw_c = if is_hov { mix(Color::WHITE, c, 0.14) } else { c };

        if matches!(cfg.mode, ViolinDisplayMode::Both | ViolinDisplayMode::Violin)
            && item.curve.len() >= 2
            && item.max_density > 0.0
        {
            let inv_max = 1.0 / item.max_density;
            let mut poly = Vec::with_capacity(item.curve.len() * 2);
            for &(yv, dv) in &item.curve {
                let rad = to_r(yv);
                let a = theta + (dv * inv_max) as f32 * half_lobe_rad;
                poly.push([cx_p + a.cos() * rad, cy_p + a.sin() * rad]);
            }
            for &(yv, dv) in item.curve.iter().rev() {
                let rad = to_r(yv);
                let a = theta - (dv * inv_max) as f32 * half_lobe_rad;
                poly.push([cx_p + a.cos() * rad, cy_p + a.sin() * rad]);
            }
            let fill_a = if is_sel {
                0.46
            } else if is_hov {
                0.40
            } else {
                0.30
            };
            shape = shape.fill(poly.clone(), draw_c.alpha(fill_a * alpha));
            shape = shape.stroke_with(
                poly,
                true,
                if is_sel { 2.1 } else { 1.5 },
                LineCap::Round,
                draw_c.alpha(alpha),
            );
        }

        if matches!(cfg.mode, ViolinDisplayMode::Both | ViolinDisplayMode::Box) {
            let r_min = to_r(item.stats.min);
            let r_q1 = to_r(item.stats.q1);
            let r_med = to_r(item.stats.median);
            let r_q3 = to_r(item.stats.q3);
            let r_max = to_r(item.stats.max);
            let spine_c = mix(cfg.ink_color, c, 0.45);
            shape = shape.segment(
                [cx_p + dx * r_min, cy_p + dy * r_min],
                [cx_p + dx * r_max, cy_p + dy * r_max],
                1.4,
                LineCap::Round,
                spine_c.alpha(0.75 * alpha),
            );
            shape = shape.segment(
                [cx_p + dx * r_q1, cy_p + dy * r_q1],
                [cx_p + dx * r_q3, cy_p + dy * r_q3],
                if cfg.mode == ViolinDisplayMode::Box { 7.5 } else { 4.8 },
                LineCap::Round,
                spine_c.alpha(0.86 * alpha),
            );
            let mx = cx_p + dx * r_med;
            let my = cy_p + dy * r_med;
            shape = paint_disc(shape, mx, my, 4.0, c.alpha(alpha));
            shape = paint_disc(shape, mx, my, 2.2, Color::WHITE.alpha(alpha));
        }
    }
    shape
}

/// Gaussian KDE violin distribution chart (`@ant-design/plots` `Violin`).
pub struct ViolinChart {
    key: String,
    title: Option<String>,
    groups: Vec<ViolinGroup>,
    annotations: Vec<ChartAnnotation>,
    crosshair: CrosshairMode,
    data_labels: DataLabelPlacement,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    height: f32,
    unit: String,
    decimals: usize,
    kde_samples: usize,
    bandwidth_scale: f64,
    polar: bool,
    display_mode: Option<ViolinDisplayMode>,
    default_display_mode: ViolinDisplayMode,
    show_display_toggle: bool,
    show_legend: bool,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<ViolinPart>,
}

impl ViolinChart {
    pub fn new(key: impl Into<String>, groups: Vec<ViolinGroup>) -> Self {
        Self {
            key: key.into(),
            title: None,
            groups,
            annotations: Vec::new(),
            crosshair: CrosshairMode::X,
            data_labels: DataLabelPlacement::None,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            height: 240.0,
            unit: String::new(),
            decimals: 1,
            kde_samples: 72,
            bandwidth_scale: 1.0,
            polar: false,
            display_mode: None,
            default_display_mode: ViolinDisplayMode::Both,
            show_display_toggle: true,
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
        self.height = height.max(140.0);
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

    pub fn kde_samples(mut self, samples: usize) -> Self {
        self.kde_samples = samples.clamp(24, 160);
        self
    }

    pub fn bandwidth_scale(mut self, scale: f64) -> Self {
        self.bandwidth_scale = if scale.is_finite() {
            scale.clamp(0.25, 4.0)
        } else {
            1.0
        };
        self
    }

    /// Renders symmetric KDE violin density lobes radially around a polar coordinate grid.
    pub fn polar(mut self, polar: bool) -> Self {
        self.polar = polar;
        self
    }

    pub fn display_mode(mut self, mode: ViolinDisplayMode) -> Self {
        self.display_mode = Some(mode);
        self
    }

    pub fn default_display_mode(mut self, mode: ViolinDisplayMode) -> Self {
        self.default_display_mode = mode;
        self
    }

    pub fn show_box(mut self, show: bool) -> Self {
        self.default_display_mode = if show {
            ViolinDisplayMode::Both
        } else {
            ViolinDisplayMode::Violin
        };
        self
    }

    pub fn show_display_toggle(mut self, show: bool) -> Self {
        self.show_display_toggle = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ViolinPart>) -> Self {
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
            .get::<ViolinUiState>(&scope, &self.key)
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

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_mode = self.display_mode.is_some();
        let mode = self
            .display_mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_display_mode));

        let mut raw_visible: Vec<(usize, &ViolinGroup, Vec<f64>, ViolinStats, Color)> = Vec::new();
        let mut d_min = f64::INFINITY;
        let mut d_max = f64::NEG_INFINITY;
        for (idx, g) in self.groups.iter().enumerate() {
            if !ui.legend.is_visible(&g.id, g.visible) {
                continue;
            }
            let mut sorted: Vec<f64> = g.samples.iter().copied().filter(|v| v.is_finite()).collect();
            if sorted.is_empty() {
                continue;
            }
            sorted.sort_by(f64::total_cmp);
            let stats = stats_from_sorted(&sorted, self.bandwidth_scale);
            let pad = (stats.bandwidth * 2.2)
                .min((stats.max - stats.min).max(stats.bandwidth) * 0.5 + stats.bandwidth);
            d_min = d_min.min(stats.min - pad);
            d_max = d_max.max(stats.max + pad);
            let c = g.color.unwrap_or(palette[idx % palette.len()]);
            raw_visible.push((idx, g, sorted, stats, c));
        }
        for ann in &self.annotations {
            if let ChartAnnotation::LineY { value, .. } = ann
                && value.is_finite()
            {
                d_min = d_min.min(*value);
                d_max = d_max.max(*value);
            }
        }

        let header = if self.title.is_some() || (self.show_display_toggle && !ctrl_mode) {
            let mut hdr = row().w_full().min_w(0.0).flex_wrap().gap(8.0).justify_between().center_y();
            if let Some(t) = self.title {
                hdr = hdr.child(
                    text(t)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                );
            }
            if self.show_display_toggle && !ctrl_mode {
                let modes = [
                    (ViolinDisplayMode::Both, if is_zh { "组合" } else { "Both" }),
                    (ViolinDisplayMode::Violin, if is_zh { "小提琴" } else { "Violin" }),
                    (ViolinDisplayMode::Box, if is_zh { "箱线" } else { "Box" }),
                ];
                let mut chips = row().gap(4.0).center_y().shrink_by(0.0);
                for (mi, (m, lbl)) in modes.into_iter().enumerate() {
                    let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                    chips = chips.child(build_chip_button(
                        format!("{}/mode-{mi}", self.key),
                        lbl,
                        mode == m,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            st_m.update(&sc_m, &k_m, ViolinUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }),
                    ));
                }
                hdr = hdr.child(chips);
            }
            Some(self.parts.apply_part(ViolinPart::Header, hdr, theme))
        } else {
            None
        };

        let plot_body = if raw_visible.is_empty() || !d_min.is_finite() || !d_max.is_finite() {
            let empty_el = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .min_w(0.0)
                .h(self.height)
                .center()
                .child(
                    text(if is_zh { "暂无数据" } else { "No data" })
                        .font(theme.font_sm())
                        .color(sec_fg),
                );
            self.parts.apply_part(ViolinPart::Plot, empty_el, theme)
        } else {
            let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max, false, 4);
            let y_span = (y_hi - y_lo).max(1e-9);
            let mut prepared = Vec::with_capacity(raw_visible.len());
            for (_, g, sorted, stats, c) in raw_visible {
                let tail = (stats.bandwidth * 2.5).max(1e-6);
                let c_lo = (stats.min - tail).max(y_lo);
                let c_hi = (stats.max + tail).min(y_hi);
                let (curve, max_density) =
                    compute_kde_curve(&sorted, stats.bandwidth, c_lo, c_hi, self.kde_samples);
                prepared.push(PreparedViolin {
                    id: g.id.clone(),
                    label: g.label.clone(),
                    stats,
                    color: c,
                    curve,
                    max_density,
                });
            }

            let focused_idx = ui
                .legend
                .hovered_id
                .as_deref()
                .and_then(|fid| prepared.iter().position(|p| p.id == fid));
            let prep_labels: Vec<String> = prepared.iter().map(|p| p.label.clone()).collect();
            let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
            let local_hover = ui.hover_idx.filter(|&i| i < prepared.len());
            let hover_idx = local_hover
                .or_else(|| {
                    self.link_group
                        .as_ref()
                        .and_then(|lg| lg.resolve_index(&prep_labels))
                })
                .or_else(|| {
                    if !ui.tooltip_dismissed {
                        self.default_tooltip.filter(|&i| i < prepared.len())
                    } else {
                        None
                    }
                });
            let is_polar = self.polar;
            let plot_w = if is_polar {
                self.height.max(250.0) + 56.0
            } else if ui.measured_w > 80.0 {
                ui.measured_w
            } else {
                520.0
            };
            let plot_h = if is_polar { plot_w } else { self.height };
            let pad_t = 14.0_f32;
            let pad_b = 10.0_f32;
            let inner_h = (plot_h - pad_t - pad_b).max(20.0);
            let n = prepared.len();
            let slot_w = plot_w / n.max(1) as f32;

            let ann_layout_ov = AnnotationLayout::categorical(0.0, pad_t, plot_w, inner_h, n, y_lo, y_hi, true);
            let (_, ann_badges) = if is_polar {
                (Shape::new(), Vec::new())
            } else {
                paint_annotations(Shape::new(), &self.annotations, ann_layout_ov, theme)
            };

            let x_badge_lbl = hover_idx.and_then(|hi| prepared.get(hi).map(|p| p.label.clone()));
            let y_badge_lbl = ui.hover_y.map(|hy| {
                let frac = (1.0 - (hy - pad_t) / inner_h).clamp(0.0, 1.0) as f64;
                format!("{}{}", format_chart_number(y_lo + frac * y_span, self.decimals), self.unit)
            });
            let (_, ch_badges) = if !is_polar && let Some(hi) = hover_idx {
                paint_axis_crosshair(
                    Shape::new(),
                    &CrosshairSpec {
                        mode: self.crosshair,
                        x_px: Some((hi as f32 + 0.5) * slot_w),
                        y_px: ui.hover_y,
                        bounds: [0.0, pad_t, plot_w, inner_h],
                        x_label: x_badge_lbl.as_deref(),
                        y_left_label: y_badge_lbl.as_deref(),
                        y_right_label: None,
                    },
                    theme,
                )
            } else {
                (Shape::new(), Vec::new())
            };

            let data_label_els = if !is_polar && self.data_labels != DataLabelPlacement::None {
                let badge_rects = estimate_ann_badge_rects(&ann_badges, plot_w, plot_h);
                let raw_cands: Vec<LabelCandidate> = prepared
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let txt = format!("{}{}", format_chart_number(p.stats.median, self.decimals), self.unit);
                        let (lw, lh) = estimate_label_size(&txt, 9.5);
                        let py = pad_t + inner_h * (1.0 - ((p.stats.max - y_lo) / y_span).clamp(0.0, 1.0) as f32) - lh - 4.0;
                        LabelCandidate {
                            x: (i as f32 + 0.5) * slot_w - lw * 0.5,
                            y: py.max(2.0),
                            w: lw + 4.0,
                            h: lh,
                            text: txt,
                            color: p.color,
                            priority: 10,
                            filled: false,
                        }
                    })
                    .collect();
                let cands = filter_labels_avoiding_badges(raw_cands, &badge_rects, plot_h);
                let placed = place_non_overlapping_labels(cands, [2.0, 2.0, plot_w - 4.0, plot_h - 4.0], 6.0);
                render_placed_labels(&self.key, placed, bg, theme)
            } else {
                Vec::new()
            };

            let cfg = ViolinCanvasCfg {
                y_lo,
                y_hi,
                y_step,
                pad_t,
                pad_b,
                mode,
                crosshair: self.crosshair,
                hover_idx,
                hover_y: ui.hover_y,
                focused_idx,
                selected_ids: ui.selected_keys.clone(),
                highlight_mode: hl_mode,
                state_style,
                annotations: self.annotations.clone(),
                theme: theme.clone(),
                grid_color: theme.color_split,
                hover_band: chart_hover_band(theme),
                surface_bg: bg,
                ink_color: theme.color_text,
            };
            let grid_cfg = cfg.clone();
            let overlay_cfg = cfg.clone();
            let draw_items = prepared.clone();
            let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                if is_polar {
                    Shape::new()
                } else {
                    paint_violin_grid(sz[0].max(1.0), sz[1].max(1.0), n, &grid_cfg)
                }
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                if is_polar {
                    paint_polar_violin_canvas(sz[0].max(1.0), sz[1].max(1.0), &draw_items, &cfg)
                } else {
                    paint_violin_canvas(sz[0].max(1.0), sz[1].max(1.0), &draw_items, &cfg)
                }
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            let revealed_data = enter_anim.wrap_plot(&self.key, data_canvas);
            let overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                if is_polar {
                    return Shape::new();
                }
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let ih = (ch - overlay_cfg.pad_t - overlay_cfg.pad_b).max(20.0);
                let sw = cw / n.max(1) as f32;
                let mut sh = Shape::with_capacity(4);
                if let Some(hi) = overlay_cfg.hover_idx.filter(|&i| i < n) {
                    let (s_ch, _) = paint_axis_crosshair(
                        sh,
                        &CrosshairSpec {
                            mode: overlay_cfg.crosshair,
                            x_px: Some((hi as f32 + 0.5) * sw),
                            y_px: overlay_cfg.hover_y,
                            bounds: [0.0, overlay_cfg.pad_t, cw, ih],
                            x_label: None,
                            y_left_label: None,
                            y_right_label: None,
                        },
                        &overlay_cfg.theme,
                    );
                    sh = s_ch;
                }
                sh
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

            let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
            let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
            let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
            let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
            let lg_mv = self.link_group.clone();
            let lg_ex = self.link_group.clone();
            let on_hov_mv = self.on_hover.clone();
            let on_hov_ex = self.on_hover.clone();
            let enable_select = self.interaction.element_select;
            let multi = self.interaction.multi_select;
            let on_sel = self.on_select.clone();
            let pick_items: Vec<(String, String, f64)> = prepared
                .iter()
                .map(|p| (p.id.clone(), p.label.clone(), p.stats.median))
                .collect();
            let hov_items = pick_items.clone();

            let hit_group = move |x: f32, y: f32, w: f32, h: f32| -> Option<usize> {
                if n == 0 {
                    return None;
                }
                if is_polar {
                    let dx = x - w * 0.5;
                    let dy = y - h * 0.5;
                    let r = dx.hypot(dy);
                    let max_r = (w.min(h) * 0.36).max(48.0) + 20.0;
                    if r < 8.0 || r > max_r {
                        return None;
                    }
                    let mut a = dy.atan2(dx) + FRAC_PI_2;
                    if a < 0.0 {
                        a += TAU;
                    }
                    Some(((a / (TAU / n as f32)).floor() as usize).min(n - 1))
                } else {
                    Some(
                        ((x / w.max(1.0)) * n as f32)
                            .floor()
                            .clamp(0.0, (n - 1) as f32) as usize,
                    )
                }
            };

            let mut plot_clipped = el()
                .key(format!("{}/plot", self.key))
                .grow(1.0)
                .min_w(120.0)
                .h(plot_h)
                .clip_rounded(0.0)
                .on_layout_any(move |rect, _| {
                    if !is_polar {
                        let prev = st_lay
                            .get::<ViolinUiState>(&sc_lay, &k_lay)
                            .unwrap_or_default()
                            .measured_w;
                        if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                            st_lay.update(&sc_lay, &k_lay, ViolinUiState::default, |u| {
                                u.measured_w = rect[2];
                            });
                        }
                    }
                })
                .on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |sa, ev: PointerEvent, tx| {
                        let idx_opt = hit_group(ev.x, ev.y, ev.w, ev.h);
                        let want_y = is_polar || matches!(self.crosshair, CrosshairMode::Y | CrosshairMode::XY);
                        let cur = st_mv
                            .get::<ViolinUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default();
                        let changed_idx = cur.hover_idx != idx_opt;
                        if changed_idx || (want_y && cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 2.5)) {
                            st_mv.update(&sc_mv, &k_mv, ViolinUiState::default, |u| {
                                u.hover_idx = idx_opt;
                                u.hover_y = if want_y { Some(ev.y) } else { None };
                                u.tooltip_dismissed = true;
                            });
                        }
                        if changed_idx {
                            if let Some(idx) = idx_opt
                                && let Some((id, lbl, med)) = hov_items.get(idx)
                            {
                                if let Some(ref lg) = lg_mv {
                                    lg.set(Some(ChartLinkFocus {
                                        source_chart: k_mv.clone(),
                                        index: idx,
                                        category: lbl.clone(),
                                        series_id: Some(id.clone()),
                                        value: Some(*med),
                                    }));
                                }
                                if let Some(ref cb) = on_hov_mv {
                                    cb(
                                        sa,
                                        Some(ChartHoverEvent {
                                            chart_key: k_mv.clone(),
                                            series_id: Some(id.clone()),
                                            category: lbl.clone(),
                                            index: idx,
                                            value: Some(*med),
                                        }),
                                        tx,
                                    );
                                }
                            } else if let Some(ref lg) = lg_mv {
                                lg.clear_from(&k_mv);
                            }
                        }
                    },
                ))
                .on_drag_handler(DragHandler::from_erased(
                    move |sa, d: &mut Drag, tx: &mut Tx| {
                        if !enable_select || d.phase != Phase::Down || pick_items.is_empty() {
                            return;
                        }
                        if let Some(idx) = hit_group(d.x, d.y, d.w, d.h) {
                            let (ref id, ref lbl, med) = pick_items[idx];
                            let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                            st_dn.update(&sc_dn, &k_dn, ViolinUiState::default, |u| {
                                toggle_selection_key(&mut u.selected_keys, id.clone(), multi, additive);
                            });
                            if let Some(ref cb) = on_sel {
                                cb(sa, ChartSelectEvent::new(id.clone(), lbl.clone(), idx, med), tx);
                            }
                        }
                    },
                ))
                .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                    if !inside {
                        let cur = st_ex
                            .get::<ViolinUiState>(&sc_ex, &k_ex)
                            .unwrap_or_default();
                        if cur.hover_idx.is_some() || cur.hover_y.is_some() || !cur.tooltip_dismissed {
                            st_ex.update(&sc_ex, &k_ex, ViolinUiState::default, |u| {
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

            if is_polar {
                let outer_r = (plot_w.min(plot_h) * 0.36).max(48.0);
                let cat_sweep = TAU / n.max(1) as f32;
                for (ci, item) in prepared.iter().enumerate() {
                    let a = -FRAC_PI_2 + (ci as f32 + 0.5) * cat_sweep;
                    let lx = plot_w * 0.5 + a.cos() * (outer_r + 18.0) - 26.0;
                    let ly = plot_h * 0.5 + a.sin() * (outer_r + 18.0) - 7.0;
                    plot_clipped = plot_clipped.child(
                        el().pin(
                            Some(lx.clamp(2.0, (plot_w - 54.0).max(2.0))),
                            Some(ly.clamp(2.0, (plot_h - 16.0).max(2.0))),
                            None,
                            None,
                        )
                        .w(52.0)
                        .h(14.0)
                        .center()
                        .inert()
                        .child(
                            text(item.label.clone())
                                .font(theme.font_tabular(9.5).lh(12.0))
                                .color(if hover_idx == Some(ci) {
                                    theme.color_text
                                } else {
                                    sec_fg
                                })
                                .truncate(),
                        ),
                    );
                }
            } else {
                for b in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
                    plot_clipped = plot_clipped.child(b);
                }
                for dl in data_label_els {
                    plot_clipped = plot_clipped.child(dl);
                }
                for ch in ch_badges {
                    plot_clipped = plot_clipped.child(ch);
                }
            }

            let tip_content = hover_idx.and_then(|hi| {
                let item = prepared.get(hi)?;
                let st = &item.stats;
                let fmt = |v: f64| format!("{}{}", format_chart_number(v, self.decimals), self.unit);
                let anchor = if is_polar {
                    let a = -FRAC_PI_2 + (hi as f32 + 0.5) * (TAU / n.max(1) as f32);
                    let r = plot_w.min(plot_h) * 0.24;
                    [plot_w * 0.5 + a.cos() * r, ui.hover_y.unwrap_or(plot_h * 0.5 + a.sin() * r)]
                } else {
                    [(hi as f32 + 0.5) * slot_w, ui.hover_y.unwrap_or(plot_h * 0.35)]
                };
                Some((
                    item.label.clone(),
                    vec![
                        ChartTooltipRow::new(if is_zh { "样本数" } else { "Count" }, st.count.to_string(), Some(item.color)),
                        ChartTooltipRow::new("Max", fmt(st.max), None),
                        ChartTooltipRow::new("Q3", fmt(st.q3), None),
                        ChartTooltipRow::new(if is_zh { "中位数" } else { "Median" }, fmt(st.median), None),
                        ChartTooltipRow::new(if is_zh { "均值" } else { "Mean" }, fmt(st.mean), None),
                        ChartTooltipRow::new("Q1", fmt(st.q1), None),
                        ChartTooltipRow::new("Min", fmt(st.min), None),
                    ],
                    anchor,
                ))
            });
            let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
            let tip = self.parts.apply_part(ViolinPart::Tooltip, tip, theme);
            let plot_host = if is_polar {
                el().size(plot_w, plot_h)
                    .shrink_by(0.0)
                    .child(plot_clipped)
                    .child(tip)
            } else {
                el().grow(1.0)
                    .min_w(120.0)
                    .h(plot_h)
                    .child(plot_clipped)
                    .child(tip)
            };

            let plot = self.parts.apply_part(ViolinPart::Plot, plot_host, theme);

            if is_polar {
                col().w_full().min_w(0.0).center().child(plot)
            } else {
                let mut y_col = col()
                    .w(46.0)
                    .h(plot_h)
                    .pt(pad_t - 4.0)
                    .pb(pad_b - 2.0)
                    .pr(6.0)
                    .shrink_by(0.0)
                    .justify_between()
                    .items_end();
                let mut ticks = Vec::new();
                let mut cur = y_lo;
                let mut guard = 0usize;
                while cur <= y_hi + y_step * 0.01 && guard < 12 {
                    ticks.push(cur);
                    cur += y_step;
                    guard += 1;
                }
                let tick_dec = if y_step < 1.0 { 1 } else { 0 };
                for tv in ticks.into_iter().rev() {
                    y_col = y_col.child(
                        text(format_chart_number(tv, tick_dec))
                            .font(theme.font_tabular(10.0).lh(13.0))
                            .color(sec_fg)
                            .truncate(),
                    );
                }

                let x_cats = row().w_full().min_w(0.0).pl(46.0).children(prepared.iter().map(|p| {
                    el().grow(1.0).min_w(0.0).center().child(
                        text(p.label.clone())
                            .font(TextStyle::new(10.5, 400.0).lh(14.0))
                            .color(sec_fg)
                            .truncate(),
                    )
                }));

                col()
                    .w_full()
                    .min_w(0.0)
                    .gap(6.0)
                    .child(row().w_full().min_w(0.0).child(y_col).child(plot))
                    .child(x_cats)
            }
        };

        let legend_el = if self.show_legend && !self.groups.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .groups
                .iter()
                .enumerate()
                .map(|(i, g)| {
                    let focused = ui.legend.hovered_id.as_deref() == Some(g.id.as_str());
                    let dimmed = ui.legend.hovered_id.is_some() && !focused;
                    ChartLegendEntry {
                        id: g.id.clone(),
                        label: g.label.clone(),
                        color: g.color.unwrap_or(palette[i % palette.len()]),
                        visible: ui.legend.is_visible(&g.id, g.visible),
                        focused,
                        dimmed,
                        suffix: None,
                        marker: LegendMarkerKind::Circle,
                    }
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
                Rc::new(move |_, sid, shift, tx| {
                    st_t.update(&sc_t, &k_t, ViolinUiState::default, |u| {
                        u.legend.toggle_click(&sid, shift, tx.t);
                    });
                }),
                Rc::new(move |_, sid, tx| {
                    st_d.update(&sc_d, &k_d, ViolinUiState::default, |u| {
                        u.legend.toggle_double_click(&sid, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<ViolinUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, ViolinUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(ViolinPart::Legend, legend, theme))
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
                header,
                plot_body,
                legend_el,
                self.legend_position,
            ));

        self.parts.apply_root(root, theme)
    }
}

fn estimate_ann_badge_rects(
    badges: &[AnnotationBadge],
    container_w: f32,
    container_h: f32,
) -> Vec<[f32; 4]> {
    badges
        .iter()
        .map(|b| {
            let (bw, bh) = estimate_label_size(&b.text, 9.5);
            let pill_w = (bw + 10.0).min((container_w - 4.0).max(16.0));
            let pill_h = bh.max(16.0);
            let top = b.y.clamp(2.0, (container_h - pill_h - 2.0).max(2.0));
            let left = if b.align_right {
                let right_off =
                    (container_w - b.x).clamp(2.0, (container_w - pill_w - 2.0).max(2.0));
                (container_w - right_off - pill_w).max(2.0)
            } else {
                b.x.clamp(2.0, (container_w - pill_w - 2.0).max(2.0))
            };
            [left, top, pill_w, pill_h]
        })
        .collect()
}

fn rects_collide_pad(a: [f32; 4], b: [f32; 4], pad: f32) -> bool {
    !(a[0] + a[2] + pad <= b[0]
        || b[0] + b[2] + pad <= a[0]
        || a[1] + a[3] + pad <= b[1]
        || b[1] + b[3] + pad <= a[1])
}

/// Filters or nudges violin data labels away from reference-line annotation badges (e.g., `SLO 35ms`,
/// `P95 SLO 30ms`) so top distribution labels never collide with annotation capsules.
fn filter_labels_avoiding_badges(
    candidates: Vec<LabelCandidate>,
    badge_rects: &[[f32; 4]],
    container_h: f32,
) -> Vec<LabelCandidate> {
    let pad = 6.0_f32;
    let mut kept = Vec::with_capacity(candidates.len());
    for mut cand in candidates {
        let max_y = (container_h - cand.h - 2.0).max(2.0);
        let rect = [cand.x, cand.y, cand.w, cand.h];
        if badge_rects.iter().all(|&b| !rects_collide_pad(rect, b, pad)) {
            kept.push(cand);
            continue;
        }
        let step = cand.h + pad + 2.0;
        for dy in [-step, step] {
            let ny = (cand.y + dy).clamp(2.0, max_y);
            let shifted = [cand.x, ny, cand.w, cand.h];
            if badge_rects.iter().all(|&b| !rects_collide_pad(shifted, b, pad)) {
                cand.y = ny;
                kept.push(cand);
                break;
            }
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn stats_handles_edge_cases() {
        assert!(ViolinStats::from_samples(&[]).is_none());
        assert!(ViolinStats::from_samples(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY]).is_none());
        let single = ViolinStats::from_samples(&[42.0]).expect("single sample");
        assert_eq!((single.count, single.median), (1, 42.0));
        assert!(single.bandwidth.is_finite() && single.bandwidth > 0.0);
        let constant = ViolinStats::from_samples(&[5.0, 5.0, 5.0, 5.0]).expect("constant");
        assert_eq!(constant.std_dev, 0.0);
        let neg = ViolinStats::from_samples(&[-10.0, -5.0, 0.0, 5.0, 10.0, f64::NAN]).expect("neg");
        assert_eq!((neg.count, neg.q1, neg.median, neg.q3), (5, -5.0, 0.0, 5.0));
    }

    #[test]
    fn kde_curve_is_symmetric_and_finite() {
        let sorted = vec![10.0, 10.0, 10.0, 10.0];
        let st = stats_from_sorted(&sorted, 1.0);
        let (curve, max_d) = compute_kde_curve(&sorted, st.bandwidth, st.min - 2.0, st.max + 2.0, 32);
        assert_eq!(curve.len(), 33);
        assert!(max_d.is_finite() && max_d > 0.0);
        assert!((curve[0].1 - curve[32].1).abs() < 1e-9);
    }

    #[test]
    fn builds_with_annotations_crosshair_labels_and_select() {
        let groups = vec![
            ViolinGroup::new("a", "API-A", vec![12.0, 15.0, 18.0, 22.0, 30.0]),
            ViolinGroup::new("b", "API-B", vec![7.0, 9.0, 11.0, 14.0]),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = ViolinChart::new("v-kit", groups.clone())
                .annotation(ChartAnnotation::line_y_labeled(20.0, "SLO"))
                .crosshair(CrosshairMode::XY)
                .data_labels(DataLabelPlacement::Top)
                .element_select(true)
                .legend_position(ChartLegendPosition::Top)
                .build(&cx);
            let _ = ViolinChart::new("v-polar", groups.clone())
                .polar(true)
                .display_mode(ViolinDisplayMode::Both)
                .build(&cx);
        }
    }

    #[test]
    fn violin_labels_avoid_slo_annotation_badge_collision() {
        let badges = vec![AnnotationBadge {
            x: 516.0,
            y: 36.0,
            text: "P95 SLO 30ms".into(),
            color: Color::WHITE,
            filled: false,
            align_right: true,
        }];
        let badge_rects = estimate_ann_badge_rects(&badges, 520.0, 240.0);
        let cands = vec![LabelCandidate {
            x: badge_rects[0][0] + 4.0,
            y: 36.0,
            w: 44.0,
            h: 14.0,
            text: "P95".into(),
            color: Color::WHITE,
            priority: 10,
            filled: false,
        }];
        let filtered = filter_labels_avoiding_badges(cands, &badge_rects, 240.0);
        for lbl in &filtered {
            assert!(
                !rects_collide_pad([lbl.x, lbl.y, lbl.w, lbl.h], badge_rects[0], 5.5),
                "label collided with SLO badge: {lbl:?} vs {:?}",
                badge_rects[0]
            );
        }
    }
}
