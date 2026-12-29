//! Symmetric back-to-back [`BidirectionalBarChart`] (`@ant-design/plots` `BidirectionalBar`)
//! supporting Horizontal (left/right pyramid) and Vertical (top/bottom mirrored) layouts with a
//! central category axis, dual independent series colors & positioned legend with Shift/double-click
//! solo isolation, declarative [`ChartAnnotation`]s, crosshair guides, collision-free data labels,
//! element selection callbacks, orientation toggle, and delta/ratio hover tooltips. Rendered via
//! `canvas_with` with strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    BoolHandler, Color, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button, rounded_corners_poly,
};
use super::plot_kit::{
    AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, ChartStateStyle, CrosshairMode, CrosshairSpec, DataLabelPlacement,
    HighlightMode, LabelCandidate, LegendFilterState, build_positioned_legend,
    chart_enter_progress, chart_hover_cb, chart_select_cb, estimate_label_size, nearest_band_index,
    paint_annotations, paint_axis_crosshair, place_non_overlapping_labels,
    render_annotation_badges, render_gliding_tooltip_placed, render_placed_labels,
    resolve_state_token, toggle_selection_key, wrap_chart_with_legend,
};
use super::theme::{
    best_contrast_ink, chart_hover_band, chart_palette_10, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};

/// Axis orientation for [`BidirectionalBarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BidirectionalOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// One paired comparison datum inside [`BidirectionalBarChart`].
#[derive(Clone, Debug)]
pub struct BidirectionalBarItem {
    pub category: String,
    pub left: f64,
    pub right: f64,
}

impl BidirectionalBarItem {
    pub fn new(category: impl Into<String>, left: f64, right: f64) -> Self {
        Self {
            category: category.into(),
            left: if left.is_finite() { left } else { 0.0 },
            right: if right.is_finite() { right } else { 0.0 },
        }
    }
}

#[derive(Clone, Debug)]
struct BiBarUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    orient_override: Option<BidirectionalOrientation>,
    hover_idx: Option<usize>,
    hover_x: Option<f32>,
    hover_y: Option<f32>,
    measured_w: f32,
}

impl Default for BiBarUiState {
    fn default() -> Self {
        Self {
            legend: LegendFilterState::default(),
            selected_keys: HashSet::new(),
            selected_initialized: false,
            tooltip_dismissed: false,
            orient_override: None,
            hover_idx: None,
            hover_x: None,
            hover_y: None,
            measured_w: 540.0,
        }
    }
}

/// Semantic sub-parts exposed by [`BidirectionalBarChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BidirectionalBarPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

fn horiz_center_gap(cw: f32) -> f32 {
    84.0_f32.min(cw * 0.30).max(44.0)
}

fn vert_center_gap(ch: f32) -> f32 {
    26.0_f32.min(ch * 0.24).max(18.0)
}

fn format_signed_delta(delta: f64, decimals: usize, unit: &str) -> String {
    if !delta.is_finite() {
        return "—".into();
    }
    let clean = if delta.abs() < 1e-9 { 0.0 } else { delta };
    let sign = if clean > 0.0 { "+" } else { "" };
    format!("{sign}{}{unit}", format_chart_number(clean, decimals))
}

fn format_ratio(left: f64, right: f64) -> String {
    if !left.is_finite() || !right.is_finite() {
        return "—".into();
    }
    if left.abs() <= 1e-9 {
        if right.abs() <= 1e-9 {
            return "—".into();
        }
        return "∞".into();
    }
    let r = right / left;
    if r.is_finite() {
        format!("{r:.2}×")
    } else {
        "—".into()
    }
}

#[derive(Clone)]
struct BiBarCanvasCfg {
    orientation: BidirectionalOrientation,
    crosshair: CrosshairMode,
    max_val: f64,
    step: f64,
    left_color: Color,
    right_color: Color,
    show_left: bool,
    show_right: bool,
    left_alpha: f32,
    right_alpha: f32,
    hover_idx: Option<usize>,
    selected_keys: HashSet<String>,
    highlight_mode: HighlightMode,
    state_style: ChartStateStyle,
    annotations: Vec<ChartAnnotation>,
    theme: antd_tokens::theme::AntTheme,
    grid_color: Color,
    axis_color: Color,
    hover_band: Color,
}

fn paint_bibar_grid(cw: f32, ch: f32, count: usize, cfg: &BiBarCanvasCfg) -> Shape {
    let n = count.max(1);
    let max_v = cfg.max_val.max(1e-9);
    let mut shape = Shape::with_capacity(16);
    match cfg.orientation {
        BidirectionalOrientation::Horizontal => {
            let pad_t = 4.0_f32;
            let pad_b = 4.0_f32;
            let inner_h = (ch - pad_t - pad_b).max(16.0);
            let gap = horiz_center_gap(cw);
            let half_w = ((cw - gap) * 0.5 - 8.0).max(12.0);
            let lx_axis = cw * 0.5 - gap * 0.5;
            let rx_axis = cw * 0.5 + gap * 0.5;
            let mut gv = cfg.step;
            let mut guard = 0usize;
            while gv <= max_v + cfg.step * 0.01 && guard < 10 {
                let off = (gv / max_v).clamp(0.0, 1.0) as f32 * half_w;
                shape = shape.segment([lx_axis - off, pad_t], [lx_axis - off, ch - pad_b], 1.0, LineCap::Butt, cfg.grid_color);
                shape = shape.segment([rx_axis + off, pad_t], [rx_axis + off, ch - pad_b], 1.0, LineCap::Butt, cfg.grid_color);
                gv += cfg.step;
                guard += 1;
            }
            shape = shape.segment([lx_axis, pad_t], [lx_axis, ch - pad_b], 1.2, LineCap::Butt, cfg.axis_color);
            shape = shape.segment([rx_axis, pad_t], [rx_axis, ch - pad_b], 1.2, LineCap::Butt, cfg.axis_color);
            let slot_h = inner_h / n as f32;
            if let Some(hi) = cfg.hover_idx.filter(|&i| i < count) {
                let ry = pad_t + hi as f32 * slot_h;
                shape = shape.rounded_rect([0.0, ry + 1.0, cw, (slot_h - 2.0).max(2.0)], 4.0, cfg.hover_band);
            }
        }
        BidirectionalOrientation::Vertical => {
            let pad_x = 8.0_f32;
            let inner_w = (cw - pad_x * 2.0).max(16.0);
            let gap = vert_center_gap(ch);
            let half_h = ((ch - gap) * 0.5 - 6.0).max(12.0);
            let ty_axis = ch * 0.5 - gap * 0.5;
            let by_axis = ch * 0.5 + gap * 0.5;
            let mut gv = cfg.step;
            let mut guard = 0usize;
            while gv <= max_v + cfg.step * 0.01 && guard < 10 {
                let off = (gv / max_v).clamp(0.0, 1.0) as f32 * half_h;
                shape = shape.segment([pad_x, ty_axis - off], [cw - pad_x, ty_axis - off], 1.0, LineCap::Butt, cfg.grid_color);
                shape = shape.segment([pad_x, by_axis + off], [cw - pad_x, by_axis + off], 1.0, LineCap::Butt, cfg.grid_color);
                gv += cfg.step;
                guard += 1;
            }
            shape = shape.segment([pad_x, ty_axis], [cw - pad_x, ty_axis], 1.2, LineCap::Butt, cfg.axis_color);
            shape = shape.segment([pad_x, by_axis], [cw - pad_x, by_axis], 1.2, LineCap::Butt, cfg.axis_color);
            let slot_w = inner_w / n as f32;
            if let Some(hi) = cfg.hover_idx.filter(|&i| i < count) {
                let rx = pad_x + hi as f32 * slot_w;
                shape = shape.rounded_rect([rx + 1.0, 0.0, (slot_w - 2.0).max(2.0), ch], 4.0, cfg.hover_band);
            }
        }
    }
    if !cfg.annotations.is_empty() {
        let layout = AnnotationLayout::categorical(0.0, 0.0, cw, ch, count, -max_v, max_v, true);
        let (s_ann, _) = paint_annotations(shape, &cfg.annotations, layout, &cfg.theme);
        shape = s_ann;
    }
    shape
}

fn paint_bibar_canvas(
    cw: f32,
    ch: f32,
    values: &[(f64, f64)],
    categories: &[String],
    cfg: &BiBarCanvasCfg,
) -> Shape {
    let n = values.len().max(1);
    let max_v = cfg.max_val.max(1e-9);
    let has_sel = !cfg.selected_keys.is_empty();
    let has_hov = cfg.hover_idx.is_some();
    let sel_border_c = if cfg.theme.dark {
        Color::WHITE.alpha(0.85)
    } else {
        Color::BLACK.alpha(0.65)
    };
    let mut shape = Shape::with_capacity(values.len() * 2 + 8);

    match cfg.orientation {
        BidirectionalOrientation::Horizontal => {
            let pad_t = 4.0_f32;
            let pad_b = 4.0_f32;
            let inner_h = (ch - pad_t - pad_b).max(16.0);
            let gap = horiz_center_gap(cw);
            let half_w = ((cw - gap) * 0.5 - 8.0).max(12.0);
            let lx_axis = cw * 0.5 - gap * 0.5;
            let rx_axis = cw * 0.5 + gap * 0.5;
            let slot_h = inner_h / n as f32;
            let bar_h = (slot_h * 0.58).clamp(8.0, 28.0);

            for (i, &(lv, rv)) in values.iter().enumerate() {
                let cy = pad_t + (i as f32 + 0.5) * slot_h;
                let cat_s = categories.get(i).map(String::as_str).unwrap_or("");
                let is_hov = cfg.hover_idx == Some(i);
                if cfg.show_left {
                    let bw = (lv.abs() / max_v).clamp(0.0, 1.0) as f32 * half_w;
                    let is_sel = cfg.selected_keys.contains(&format!("left:{i}"))
                        || (!cat_s.is_empty() && cfg.selected_keys.contains(cat_s));
                    let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, cfg.highlight_mode);
                    let dim = tok.opacity(&cfg.state_style);
                    let fill_c = if is_hov {
                        mix(Color::WHITE, cfg.left_color, 0.10)
                    } else {
                        cfg.left_color
                    };
                    if bw > 0.5 {
                        let r = 3.0_f32.min(bw * 0.5).min(bar_h * 0.5);
                        let poly = rounded_corners_poly(
                            [lx_axis - bw, cy - bar_h * 0.5, bw, bar_h],
                            [r, 0.0, 0.0, r],
                        );
                        shape = shape.fill(poly.clone(), fill_c.alpha(cfg.left_alpha * dim));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly.clone(),
                                true,
                                3.0,
                                LineCap::Round,
                                cfg.left_color.alpha(0.28),
                            );
                            shape = shape.stroke_with(
                                poly,
                                true,
                                cfg.state_style.selected_border_width,
                                LineCap::Round,
                                sel_border_c,
                            );
                        }
                    }
                }
                if cfg.show_right {
                    let bw = (rv.abs() / max_v).clamp(0.0, 1.0) as f32 * half_w;
                    let is_sel = cfg.selected_keys.contains(&format!("right:{i}"))
                        || (!cat_s.is_empty() && cfg.selected_keys.contains(cat_s));
                    let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, cfg.highlight_mode);
                    let dim = tok.opacity(&cfg.state_style);
                    let fill_c = if is_hov {
                        mix(Color::WHITE, cfg.right_color, 0.10)
                    } else {
                        cfg.right_color
                    };
                    if bw > 0.5 {
                        let r = 3.0_f32.min(bw * 0.5).min(bar_h * 0.5);
                        let poly = rounded_corners_poly(
                            [rx_axis, cy - bar_h * 0.5, bw, bar_h],
                            [0.0, r, r, 0.0],
                        );
                        shape = shape.fill(poly.clone(), fill_c.alpha(cfg.right_alpha * dim));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly.clone(),
                                true,
                                3.0,
                                LineCap::Round,
                                cfg.right_color.alpha(0.28),
                            );
                            shape = shape.stroke_with(
                                poly,
                                true,
                                cfg.state_style.selected_border_width,
                                LineCap::Round,
                                sel_border_c,
                            );
                        }
                    }
                }
            }
        }
        BidirectionalOrientation::Vertical => {
            let pad_x = 8.0_f32;
            let inner_w = (cw - pad_x * 2.0).max(16.0);
            let gap = vert_center_gap(ch);
            let half_h = ((ch - gap) * 0.5 - 6.0).max(12.0);
            let ty_axis = ch * 0.5 - gap * 0.5;
            let by_axis = ch * 0.5 + gap * 0.5;
            let slot_w = inner_w / n as f32;
            let bar_w = (slot_w * 0.52).clamp(10.0, 44.0);

            for (i, &(lv, rv)) in values.iter().enumerate() {
                let cx = pad_x + (i as f32 + 0.5) * slot_w;
                let cat_s = categories.get(i).map(String::as_str).unwrap_or("");
                let is_hov = cfg.hover_idx == Some(i);
                if cfg.show_left {
                    let bh = (lv.abs() / max_v).clamp(0.0, 1.0) as f32 * half_h;
                    let is_sel = cfg.selected_keys.contains(&format!("left:{i}"))
                        || (!cat_s.is_empty() && cfg.selected_keys.contains(cat_s));
                    let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, cfg.highlight_mode);
                    let dim = tok.opacity(&cfg.state_style);
                    let fill_c = if is_hov {
                        mix(Color::WHITE, cfg.left_color, 0.10)
                    } else {
                        cfg.left_color
                    };
                    if bh > 0.5 {
                        let r = 3.0_f32.min(bh * 0.5).min(bar_w * 0.5);
                        let poly = rounded_corners_poly(
                            [cx - bar_w * 0.5, ty_axis - bh, bar_w, bh],
                            [r, r, 0.0, 0.0],
                        );
                        shape = shape.fill(poly.clone(), fill_c.alpha(cfg.left_alpha * dim));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly,
                                true,
                                cfg.state_style.selected_border_width,
                                LineCap::Round,
                                sel_border_c,
                            );
                        }
                    }
                }
                if cfg.show_right {
                    let bh = (rv.abs() / max_v).clamp(0.0, 1.0) as f32 * half_h;
                    let is_sel = cfg.selected_keys.contains(&format!("right:{i}"))
                        || (!cat_s.is_empty() && cfg.selected_keys.contains(cat_s));
                    let tok = resolve_state_token(is_sel, has_sel, is_hov, has_hov, cfg.highlight_mode);
                    let dim = tok.opacity(&cfg.state_style);
                    let fill_c = if is_hov {
                        mix(Color::WHITE, cfg.right_color, 0.10)
                    } else {
                        cfg.right_color
                    };
                    if bh > 0.5 {
                        let r = 3.0_f32.min(bh * 0.5).min(bar_w * 0.5);
                        let poly = rounded_corners_poly(
                            [cx - bar_w * 0.5, by_axis, bar_w, bh],
                            [0.0, 0.0, r, r],
                        );
                        shape = shape.fill(poly.clone(), fill_c.alpha(cfg.right_alpha * dim));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly,
                                true,
                                cfg.state_style.selected_border_width,
                                LineCap::Round,
                                sel_border_c,
                            );
                        }
                    }
                }
            }
        }
    }
    shape
}

/// Symmetric back-to-back comparison bar chart (`@ant-design/plots` `BidirectionalBar`).
pub struct BidirectionalBarChart {
    key: String,
    title: Option<String>,
    items: Vec<BidirectionalBarItem>,
    annotations: Vec<ChartAnnotation>,
    left_label: Option<String>,
    right_label: Option<String>,
    left_color: Option<Color>,
    right_color: Option<Color>,
    orientation: Option<BidirectionalOrientation>,
    default_orientation: BidirectionalOrientation,
    crosshair: CrosshairMode,
    data_labels: DataLabelPlacement,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    show_orientation_toggle: bool,
    show_values: bool,
    show_legend: bool,
    height: f32,
    unit: String,
    decimals: usize,
    animate: Option<ChartAnimate>,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<BidirectionalBarPart>,
}

impl BidirectionalBarChart {
    pub fn new(key: impl Into<String>, items: Vec<BidirectionalBarItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            annotations: Vec::new(),
            left_label: None,
            right_label: None,
            left_color: None,
            right_color: None,
            orientation: None,
            default_orientation: BidirectionalOrientation::Horizontal,
            crosshair: CrosshairMode::X,
            data_labels: DataLabelPlacement::Auto,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            show_orientation_toggle: true,
            show_values: true,
            show_legend: true,
            height: 260.0,
            unit: String::new(),
            decimals: 0,
            animate: None,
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
        self.animate = Some(animate);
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

    pub fn left_label(mut self, label: impl Into<String>) -> Self {
        self.left_label = Some(label.into());
        self
    }

    pub fn right_label(mut self, label: impl Into<String>) -> Self {
        self.right_label = Some(label.into());
        self
    }

    pub fn left_color(mut self, color: Color) -> Self {
        self.left_color = Some(color);
        self
    }

    pub fn right_color(mut self, color: Color) -> Self {
        self.right_color = Some(color);
        self
    }

    pub fn orientation(mut self, orientation: BidirectionalOrientation) -> Self {
        self.orientation = Some(orientation);
        self
    }

    pub fn default_orientation(mut self, orientation: BidirectionalOrientation) -> Self {
        self.default_orientation = orientation;
        self
    }

    pub fn show_orientation_toggle(mut self, show: bool) -> Self {
        self.show_orientation_toggle = show;
        self
    }

    pub fn show_values(mut self, show: bool) -> Self {
        self.show_values = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(150.0);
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

    pub fn parts(mut self, parts: PartModifiers<BidirectionalBarPart>) -> Self {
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
            .get::<BiBarUiState>(&scope, &self.key)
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

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let left_lbl = self
            .left_label
            .unwrap_or_else(|| if is_zh { "左序列" } else { "Left" }.into());
        let right_lbl = self
            .right_label
            .unwrap_or_else(|| if is_zh { "右序列" } else { "Right" }.into());
        let left_color = self.left_color.unwrap_or(palette[0]);
        let right_color = self.right_color.unwrap_or(palette[1]);
        let ctrl_orient = self.orientation.is_some();
        let orientation = self
            .orientation
            .unwrap_or_else(|| ui.orient_override.unwrap_or(self.default_orientation));
        let eff_anim = self.animate.unwrap_or_else(|| match orientation {
            BidirectionalOrientation::Horizontal => ChartAnimate::scale_in_x(),
            BidirectionalOrientation::Vertical => ChartAnimate::scale_in_y(),
        });
        let enter_anim = chart_enter_progress(cx, &self.key, eff_anim, self.replay_token);

        let show_left = ui.legend.is_visible("left", true);
        let show_right = ui.legend.is_visible("right", true);
        let show_vals = self.show_values && self.data_labels != DataLabelPlacement::None;
        let focused = ui.legend.hovered_id.as_deref();
        let left_alpha = if focused == Some("right") { 0.30 } else { 1.0 };
        let right_alpha = if focused == Some("left") { 0.30 } else { 1.0 };

        let header = if self.title.is_some() || (self.show_orientation_toggle && !ctrl_orient) {
            let mut hdr = row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .justify_between()
                .center_y();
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
            if self.show_orientation_toggle && !ctrl_orient {
                let mut chips = row().gap(4.0).center_y().shrink_by(0.0);
                for (oi, (o, lbl)) in [
                    (BidirectionalOrientation::Horizontal, if is_zh { "横向" } else { "Horiz" }),
                    (BidirectionalOrientation::Vertical, if is_zh { "纵向" } else { "Vert" }),
                ]
                .into_iter()
                .enumerate()
                {
                    let (st_o, sc_o, k_o) = (store.clone(), scope.clone(), self.key.clone());
                    chips = chips.child(build_chip_button(
                        format!("{}/orient-{oi}", self.key),
                        lbl,
                        orientation == o,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            st_o.update(&sc_o, &k_o, BiBarUiState::default, |u| {
                                u.orient_override = Some(o);
                            });
                        }),
                    ));
                }
                hdr = hdr.child(chips);
            }
            Some(self.parts.apply_part(BidirectionalBarPart::Header, hdr, theme))
        } else {
            None
        };

        let plot_body = if self.items.is_empty() {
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
            self.parts.apply_part(BidirectionalBarPart::Plot, empty_el, theme)
        } else {
            let mut max_abs = 0.0_f64;
            for item in &self.items {
                if show_left {
                    max_abs = max_abs.max(item.left.abs());
                }
                if show_right {
                    max_abs = max_abs.max(item.right.abs());
                }
            }
            let (_, nice_hi, nice_step) = compute_nice_bounds(0.0, max_abs.max(1e-6), true, 3);
            let item_cats: Vec<String> = self.items.iter().map(|it| it.category.clone()).collect();
            let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
            let local_hover = ui.hover_idx.filter(|&i| i < self.items.len());
            let hover_idx = local_hover
                .or_else(|| {
                    self.link_group
                        .as_ref()
                        .and_then(|lg| lg.resolve_index(&item_cats))
                })
                .or_else(|| {
                    if !ui.tooltip_dismissed {
                        self.default_tooltip.filter(|&i| i < self.items.len())
                    } else {
                        None
                    }
                });
            let plot_w = if ui.measured_w > 80.0 { ui.measured_w } else { 540.0 };
            let plot_h = self.height;
            let n = self.items.len();

            let ann_layout_ov = AnnotationLayout::categorical(0.0, 0.0, plot_w, plot_h, n, -nice_hi, nice_hi, true);
            let (_, ann_badges) = paint_annotations(Shape::new(), &self.annotations, ann_layout_ov, theme);

            let draw_vals: Vec<(f64, f64)> = self.items.iter().map(|it| (it.left, it.right)).collect();
            let cfg = BiBarCanvasCfg {
                orientation,
                crosshair: self.crosshair,
                max_val: nice_hi,
                step: nice_step,
                left_color,
                right_color,
                show_left,
                show_right,
                left_alpha,
                right_alpha,
                hover_idx,
                selected_keys: ui.selected_keys.clone(),
                highlight_mode: hl_mode,
                state_style,
                annotations: self.annotations.clone(),
                theme: theme.clone(),
                grid_color: theme.color_split,
                axis_color: theme.color_border,
                hover_band: chart_hover_band(theme),
            };
            let grid_cfg = cfg.clone();
            let overlay_cfg = cfg.clone();
            let draw_cats = item_cats.clone();
            let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                paint_bibar_grid(sz[0].max(1.0), sz[1].max(1.0), n, &grid_cfg)
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                paint_bibar_canvas(sz[0].max(1.0), sz[1].max(1.0), &draw_vals, &draw_cats, &cfg)
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            let revealed_data = enter_anim.wrap_plot(&self.key, data_canvas);
            let overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let mut sh = Shape::with_capacity(4);
                if let Some(hi) = overlay_cfg.hover_idx.filter(|&i| i < n)
                    && overlay_cfg.crosshair != CrosshairMode::None
                {
                    match overlay_cfg.orientation {
                        BidirectionalOrientation::Horizontal => {
                            let inner_h = (ch - 8.0).max(16.0);
                            let slot_h = inner_h / n.max(1) as f32;
                            let (s_ch, _) = paint_axis_crosshair(
                                sh,
                                &CrosshairSpec {
                                    mode: CrosshairMode::Y,
                                    x_px: None,
                                    y_px: Some(4.0 + (hi as f32 + 0.5) * slot_h),
                                    bounds: [0.0, 4.0, cw, inner_h],
                                    x_label: None,
                                    y_left_label: None,
                                    y_right_label: None,
                                },
                                &overlay_cfg.theme,
                            );
                            sh = s_ch;
                        }
                        BidirectionalOrientation::Vertical => {
                            let inner_w = (cw - 16.0).max(16.0);
                            let slot_w = inner_w / n.max(1) as f32;
                            let (s_ch, _) = paint_axis_crosshair(
                                sh,
                                &CrosshairSpec {
                                    mode: CrosshairMode::X,
                                    x_px: Some(8.0 + (hi as f32 + 0.5) * slot_w),
                                    y_px: None,
                                    bounds: [8.0, 0.0, inner_w, ch],
                                    x_label: None,
                                    y_left_label: None,
                                    y_right_label: None,
                                },
                                &overlay_cfg.theme,
                            );
                            sh = s_ch;
                        }
                    }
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
            let pick_items = self.items.clone();
            let hov_items = self.items.clone();

            let mut plot = el()
                .key(format!("{}/plot", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .clip_rounded(0.0)
                .on_layout_any(move |rect, _| {
                    let prev = st_lay
                        .get::<BiBarUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default()
                        .measured_w;
                    if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                        st_lay.update(&sc_lay, &k_lay, BiBarUiState::default, |u| {
                            u.measured_w = rect[2];
                        });
                    }
                })
                .on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |sa, ev: PointerEvent, tx| {
                        if n == 0 {
                            return;
                        }
                        let idx = match orientation {
                            BidirectionalOrientation::Horizontal => {
                                let inner_h = (ev.h - 8.0).max(1.0);
                                nearest_band_index(
                                    ev.y.clamp(4.0, 4.0 + inner_h),
                                    n,
                                    4.0,
                                    inner_h,
                                )
                                .unwrap_or(0)
                            }
                            BidirectionalOrientation::Vertical => {
                                let inner_w = (ev.w - 16.0).max(1.0);
                                nearest_band_index(
                                    ev.x.clamp(8.0, 8.0 + inner_w),
                                    n,
                                    8.0,
                                    inner_w,
                                )
                                .unwrap_or(0)
                            }
                        };
                        let cur = st_mv
                            .get::<BiBarUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default();
                        let changed_idx = cur.hover_idx != Some(idx);
                        if changed_idx
                            || cur.hover_x.is_none_or(|px| (px - ev.x).abs() > 8.0)
                            || cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 8.0)
                        {
                            st_mv.update(&sc_mv, &k_mv, BiBarUiState::default, |u| {
                                u.hover_idx = Some(idx);
                                u.hover_x = Some(ev.x);
                                u.hover_y = Some(ev.y);
                                u.tooltip_dismissed = true;
                            });
                        }
                        if changed_idx
                            && let Some(it) = hov_items.get(idx)
                        {
                            if let Some(ref lg) = lg_mv {
                                lg.set(Some(ChartLinkFocus {
                                    source_chart: k_mv.clone(),
                                    index: idx,
                                    category: it.category.clone(),
                                    series_id: None,
                                    value: Some(it.right - it.left),
                                }));
                            }
                            if let Some(ref cb) = on_hov_mv {
                                cb(
                                    sa,
                                    Some(ChartHoverEvent {
                                        chart_key: k_mv.clone(),
                                        series_id: None,
                                        category: it.category.clone(),
                                        index: idx,
                                        value: Some(it.right - it.left),
                                    }),
                                    tx,
                                );
                            }
                        }
                    },
                ))
                .on_drag_handler(DragHandler::from_erased(
                    move |sa, d: &mut Drag, tx: &mut Tx| {
                        if !enable_select || d.phase != Phase::Down || pick_items.is_empty() {
                            return;
                        }
                        let (idx, side) = match orientation {
                            BidirectionalOrientation::Horizontal => {
                                let ih = (d.h - 8.0).max(1.0);
                                let i = nearest_band_index(
                                    d.y.clamp(4.0, 4.0 + ih),
                                    pick_items.len(),
                                    4.0,
                                    ih,
                                )
                                .unwrap_or(0);
                                (i, if d.x < d.w * 0.5 { "left" } else { "right" })
                            }
                            BidirectionalOrientation::Vertical => {
                                let iw = (d.w - 16.0).max(1.0);
                                let i = nearest_band_index(
                                    d.x.clamp(8.0, 8.0 + iw),
                                    pick_items.len(),
                                    8.0,
                                    iw,
                                )
                                .unwrap_or(0);
                                (i, if d.y < d.h * 0.5 { "left" } else { "right" })
                            }
                        };
                        let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                        let skey = format!("{side}:{idx}");
                        st_dn.update(&sc_dn, &k_dn, BiBarUiState::default, |u| {
                            toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                        });
                        if let Some(ref cb) = on_sel {
                            let it = &pick_items[idx];
                            let v = if side == "left" { it.left } else { it.right };
                            cb(sa, ChartSelectEvent::new(side, it.category.clone(), idx, v), tx);
                        }
                    },
                ))
                .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                    if !inside {
                        let cur = st_ex
                            .get::<BiBarUiState>(&sc_ex, &k_ex)
                            .unwrap_or_default();
                        if cur.hover_idx.is_some() || !cur.tooltip_dismissed {
                            st_ex.update(&sc_ex, &k_ex, BiBarUiState::default, |u| {
                                u.hover_idx = None;
                                u.hover_x = None;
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

            let max_label_dec = if nice_step < 1.0 { 1 } else { 0 };
            match orientation {
                BidirectionalOrientation::Horizontal => {
                    let gap = horiz_center_gap(plot_w);
                    let mut overlay = col()
                        .key(format!("{}/overlay-h", self.key))
                        .pin(Some(0.0), Some(4.0), Some(0.0), Some(4.0))
                        .inert();
                    for (idx, item) in self.items.iter().enumerate() {
                        let l_str = format!("{}{}", format_chart_number(item.left, self.decimals), self.unit);
                        let r_str = format!("{}{}", format_chart_number(item.right, self.decimals), self.unit);
                        let l_frac = (item.left.abs() / nice_hi.max(1e-9)).clamp(0.0, 1.0) as f32;
                        let r_frac = (item.right.abs() / nice_hi.max(1e-9)).clamp(0.0, 1.0) as f32;
                        let l_inside = l_frac >= 0.34;
                        let r_inside = r_frac >= 0.34;
                        let l_fg = if l_inside && left_alpha > 0.5 {
                            best_contrast_ink(left_color)
                        } else {
                            sec_fg
                        };
                        let r_fg = if r_inside && right_alpha > 0.5 {
                            best_contrast_ink(right_color)
                        } else {
                            sec_fg
                        };
                        let l_out_span = row().grow((1.0 - l_frac).max(0.0001)).w(0.0).min_w(0.0).h_full().justify_end().center_y().pr(5.0);
                        let l_in_span = row().grow(l_frac.max(0.0001)).w(0.0).min_w(0.0).h_full().justify_start().center_y().pl(6.0);
                        let (l_out_span, l_in_span) = if show_vals && show_left && item.left.abs() > 0.0 {
                            let lbl = text(l_str).font(theme.font_tabular(9.5).lh(12.0)).color(l_fg).truncate();
                            if l_inside { (l_out_span, l_in_span.child(lbl)) } else { (l_out_span.child(lbl), l_in_span) }
                        } else {
                            (l_out_span, l_in_span)
                        };
                        let left_cell = row().grow(1.0).w(0.0).h_full().min_w(0.0).pl(10.0).clip_x().child(l_out_span).child(l_in_span);

                        let r_in_span = row().grow(r_frac.max(0.0001)).w(0.0).min_w(0.0).h_full().justify_end().center_y().pr(6.0);
                        let r_out_span = row().grow((1.0 - r_frac).max(0.0001)).w(0.0).min_w(0.0).h_full().justify_start().center_y().pl(5.0);
                        let (r_in_span, r_out_span) = if show_vals && show_right && item.right.abs() > 0.0 {
                            let lbl = text(r_str).font(theme.font_tabular(9.5).lh(12.0)).color(r_fg).truncate();
                            if r_inside { (r_in_span.child(lbl), r_out_span) } else { (r_in_span, r_out_span.child(lbl)) }
                        } else {
                            (r_in_span, r_out_span)
                        };
                        let right_cell = row().grow(1.0).w(0.0).h_full().min_w(0.0).pr(10.0).clip_x().child(r_in_span).child(r_out_span);
                        let cat_fg = if hover_idx == Some(idx) {
                            theme.color_text
                        } else {
                            ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
                        };
                        overlay = overlay.child(
                            row()
                                .key(format!("{}/cat-h-{idx}", self.key))
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .center_y()
                                .child(left_cell)
                                .child(
                                    el().w(gap).shrink_by(0.0).px(4.0).center().child(
                                        text(item.category.clone())
                                            .font(TextStyle::new(10.5, 500.0).lh(14.0))
                                            .color(cat_fg)
                                            .truncate(),
                                    ),
                                )
                                .child(right_cell),
                        );
                    }
                    plot = plot.child(overlay);
                }
                BidirectionalOrientation::Vertical => {
                    let gap = vert_center_gap(plot_h);
                    let strip = row()
                        .key(format!("{}/overlay-v", self.key))
                        .pin(Some(8.0), Some(plot_h * 0.5 - gap * 0.5), Some(8.0), None)
                        .h(gap)
                        .center_y()
                        .inert()
                        .children(self.items.iter().enumerate().map(|(idx, it)| {
                            let cat_fg = if hover_idx == Some(idx) {
                                theme.color_text
                            } else {
                                ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
                            };
                            el().grow(1.0).min_w(0.0).px(2.0).center().child(
                                text(it.category.clone())
                                    .font(TextStyle::new(10.0, 500.0).lh(13.0))
                                    .color(cat_fg)
                                    .truncate(),
                            )
                        }));
                    plot = plot.child(strip);
                    if show_vals {
                        let slot_w = (plot_w - 16.0).max(16.0) / n as f32;
                        let half_h = ((plot_h - gap) * 0.5 - 6.0).max(12.0);
                        let ty_axis = plot_h * 0.5 - gap * 0.5;
                        let by_axis = plot_h * 0.5 + gap * 0.5;
                        let mut cands = Vec::with_capacity(self.items.len() * 2);
                        for (idx, it) in self.items.iter().enumerate() {
                            let cx_p = 8.0 + (idx as f32 + 0.5) * slot_w;
                            if show_left && it.left.abs() > 0.0 {
                                let bh = (it.left.abs() / nice_hi.max(1e-9)).clamp(0.0, 1.0) as f32 * half_h;
                                let txt = format_chart_number(it.left, self.decimals);
                                let (lw, lh) = estimate_label_size(&txt, 9.0);
                                cands.push(LabelCandidate {
                                    x: cx_p - (lw + 4.0) * 0.5,
                                    y: (ty_axis - bh - lh - 2.0).max(2.0),
                                    w: lw + 4.0,
                                    h: lh,
                                    text: txt,
                                    color: sec_fg,
                                    priority: 10 + (it.left.abs().round() as i32).min(50),
                                    filled: false,
                                });
                            }
                            if show_right && it.right.abs() > 0.0 {
                                let bh = (it.right.abs() / nice_hi.max(1e-9)).clamp(0.0, 1.0) as f32 * half_h;
                                let txt = format_chart_number(it.right, self.decimals);
                                let (lw, lh) = estimate_label_size(&txt, 9.0);
                                cands.push(LabelCandidate {
                                    x: cx_p - (lw + 4.0) * 0.5,
                                    y: (by_axis + bh + 2.0).min((plot_h - lh - 2.0).max(2.0)),
                                    w: lw + 4.0,
                                    h: lh,
                                    text: txt,
                                    color: sec_fg,
                                    priority: 10 + (it.right.abs().round() as i32).min(50),
                                    filled: false,
                                });
                            }
                        }
                        let placed = place_non_overlapping_labels(
                            cands,
                            [4.0, 2.0, (plot_w - 8.0).max(16.0), (plot_h - 4.0).max(16.0)],
                            4.0,
                        );
                        for lbl_el in render_placed_labels(&self.key, placed, bg, theme) {
                            plot = plot.child(lbl_el);
                        }
                    }
                }
            }

            for b in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
                plot = plot.child(b);
            }

            let tip_content = hover_idx.and_then(|hi| {
                let item = self.items.get(hi)?;
                let delta = item.right - item.left;
                let (anchor_x, anchor_y) = match orientation {
                    BidirectionalOrientation::Horizontal => {
                        let slot_h = (plot_h - 8.0) / n.max(1) as f32;
                        let row_center_y = 4.0 + (hi as f32 + 0.5) * slot_h;
                        (ui.hover_x.unwrap_or(plot_w * 0.5), row_center_y)
                    }
                    BidirectionalOrientation::Vertical => {
                        let slot_w = (plot_w - 16.0).max(16.0) / n.max(1) as f32;
                        let slot_center_x = 8.0 + (hi as f32 + 0.5) * slot_w;
                        (slot_center_x, ui.hover_y.unwrap_or(plot_h * 0.35))
                    }
                };
                Some((
                    item.category.clone(),
                    vec![
                        ChartTooltipRow::new(left_lbl.clone(), format!("{}{}", format_chart_number(item.left, self.decimals), self.unit), Some(left_color)),
                        ChartTooltipRow::new(right_lbl.clone(), format!("{}{}", format_chart_number(item.right, self.decimals), self.unit), Some(right_color)),
                        ChartTooltipRow::new(if is_zh { "差值 (右-左)" } else { "Delta (R-L)" }, format_signed_delta(delta, self.decimals, &self.unit), None),
                        ChartTooltipRow::new(if is_zh { "比值 (右/左)" } else { "Ratio (R/L)" }, format_ratio(item.left, item.right), None),
                    ],
                    [anchor_x, anchor_y],
                ))
            });
            let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
            let tip = self.parts.apply_part(BidirectionalBarPart::Tooltip, tip, theme);
            let plot_host = el()
                .grow(1.0)
                .min_w(120.0)
                .h(plot_h)
                .child(plot)
                .child(tip);
            let plot = self.parts.apply_part(BidirectionalBarPart::Plot, plot_host, theme);

            match orientation {
                BidirectionalOrientation::Horizontal => {
                    let hi_str = format!("{}{}", format_chart_number(nice_hi, max_label_dec), self.unit);
                    let mid_str = format!("{}{}", format_chart_number(nice_hi * 0.5, max_label_dec), self.unit);
                    let gap = horiz_center_gap(plot_w);
                    let axis_row = row()
                        .w_full()
                        .min_w(0.0)
                        .center_y()
                        .child(
                            row().grow(1.0).min_w(0.0).pl(8.0).justify_between()
                                .child(text(hi_str.clone()).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                                .child(text(mid_str.clone()).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                                .child(text("0").font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg)),
                        )
                        .child(el().w(gap).shrink_by(0.0))
                        .child(
                            row().grow(1.0).min_w(0.0).pr(8.0).justify_between()
                                .child(text("0").font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                                .child(text(mid_str).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                                .child(text(hi_str).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg)),
                        );
                    col().w_full().min_w(0.0).gap(4.0).child(plot).child(axis_row)
                }
                BidirectionalOrientation::Vertical => {
                    let hi_str = format!("{}{}", format_chart_number(nice_hi, max_label_dec), self.unit);
                    let y_col = col()
                        .w(44.0)
                        .h(plot_h)
                        .py(4.0)
                        .pr(4.0)
                        .shrink_by(0.0)
                        .justify_between()
                        .items_end()
                        .child(text(hi_str.clone()).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                        .child(text("0").font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg))
                        .child(text(hi_str).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg));
                    row().w_full().min_w(0.0).child(y_col).child(plot)
                }
            }
        };

        let legend_el = if self.show_legend {
            let entries = vec![
                ChartLegendEntry {
                    id: "left".into(),
                    label: left_lbl,
                    color: left_color,
                    visible: show_left,
                    focused: focused == Some("left"),
                    dimmed: focused == Some("right"),
                    suffix: None,
                    marker: LegendMarkerKind::Square,
                },
                ChartLegendEntry {
                    id: "right".into(),
                    label: right_lbl,
                    color: right_color,
                    visible: show_right,
                    focused: focused == Some("right"),
                    dimmed: focused == Some("left"),
                    suffix: None,
                    marker: LegendMarkerKind::Square,
                },
            ];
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
                    st_t.update(&sc_t, &k_t, BiBarUiState::default, |u| {
                        u.legend.toggle_click(&sid, shift, tx.t);
                    });
                }),
                Rc::new(move |_, sid, tx| {
                    st_d.update(&sc_d, &k_d, BiBarUiState::default, |u| {
                        u.legend.toggle_double_click(&sid, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<BiBarUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, BiBarUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(BidirectionalBarPart::Legend, legend, theme))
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

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn delta_and_ratio_handle_zero_and_non_finite() {
        assert_eq!(format_signed_delta(12.0, 0, "k"), "+12k");
        assert_eq!(format_signed_delta(-5.0, 0, ""), "-5");
        assert_eq!(format_signed_delta(-0.00001, 1, ""), "0.0");
        assert_eq!(format_signed_delta(f64::NAN, 1, ""), "—");
        assert_eq!(format_ratio(0.0, 0.0), "—");
        assert_eq!(format_ratio(0.0, 10.0), "∞");
        assert_eq!(format_ratio(10.0, 25.0), "2.50×");
    }

    #[test]
    fn builds_bibar_with_annotations_crosshair_and_select() {
        let items = vec![
            BidirectionalBarItem::new("0-18", 42.0, 39.0),
            BidirectionalBarItem::new("19-30", 88.0, 96.0),
            BidirectionalBarItem::new("31-45", 112.0, 104.0),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = BidirectionalBarChart::new("bb-kit", items.clone())
                .annotation(ChartAnnotation::text(0.5, 0.05, "Peak Cohort"))
                .crosshair(CrosshairMode::Y)
                .data_labels(DataLabelPlacement::Auto)
                .element_select(true)
                .default_tooltip(2)
                .legend_position(ChartLegendPosition::Top)
                .build(&cx);
            let _ = BidirectionalBarChart::new("bb-vert", items.clone())
                .orientation(BidirectionalOrientation::Vertical)
                .default_tooltip(1)
                .build(&cx);
        }
    }

    #[test]
    fn bottom_row_tooltip_flips_upward_and_stays_unclipped() {
        use super::super::plot_kit::compute_tooltip_rect;
        use antd_tokens::types::hex;

        let rows = vec![
            ChartTooltipRow::new("2025 基期", "28k", Some(hex(0x5B8FF9))),
            ChartTooltipRow::new("2026 本期", "34k", Some(hex(0x5AD8A6))),
            ChartTooltipRow::new("差值 (右-左)", "+6k", None),
            ChartTooltipRow::new("比值 (右/左)", "1.21×", None),
        ];
        let plot_w = 540.0_f32;
        let plot_h = 260.0_f32;
        let n = 6usize;
        let slot_h = (plot_h - 8.0) / n as f32;
        let bottom_cy = 4.0 + (5.0 + 0.5) * slot_h;
        let rect = compute_tooltip_rect(410.0, bottom_cy, plot_w, plot_h, "65+", &rows);
        assert!(rect.y < bottom_cy, "expected upward flip for bottom row 65+: {rect:?}");
        assert!(rect.y >= 4.0 && rect.y + rect.h <= plot_h - 4.0 + 1e-3);
        assert!(rect.x >= 4.0 && rect.x + rect.w <= plot_w - 4.0 + 1e-3);
        // Gap-bridging band index resolves continuously across entire height
        assert_eq!(nearest_band_index(bottom_cy, n, 4.0, plot_h - 8.0), Some(5));
        assert_eq!(nearest_band_index(4.0, n, 4.0, plot_h - 8.0), Some(0));
    }
}
