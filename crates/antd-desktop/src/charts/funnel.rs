//! Conversion Funnel chart ([`FunnelChart`]) featuring trapezoid, pyramid, and dynamic-height
//! shapes ([`FunnelShapeMode`]), share percentages, **adjacent stage conversion-rate arrow
//! annotations**, vertical/horizontal layout toggle, click selection (`on_select`), and opaque
//! hover tooltip. Strict `0-FPS` idle.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, place_tooltip_x};
use super::plot_kit::{
    ChartAnimate, ChartInteraction, HighlightMode, chart_enter_progress, render_gliding_tooltip,
    resolve_state_token,
};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Layout orientation for [`FunnelChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FunnelOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// Visual geometry mode for [`FunnelChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FunnelShapeMode {
    /// Equal stage thickness with value-proportional widths and tapered final base.
    #[default]
    Standard,
    /// Pointed pyramid geometry narrowing to a crisp apex at the final stage.
    Pyramid,
    /// Stage height/thickness proportional to each stage's value share.
    DynamicHeight,
}

/// One sequential conversion stage inside [`FunnelChart`].
#[derive(Clone, Debug)]
pub struct FunnelStage {
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
}

impl FunnelStage {
    pub fn new(label: impl Into<String>, value: f64) -> Self {
        let v = if value.is_finite() { value.max(0.0) } else { 0.0 };
        Self {
            label: label.into(),
            value: v,
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Payload emitted when a stage is clicked inside [`FunnelChart`].
#[derive(Clone, Debug)]
pub struct FunnelSelectEvent {
    pub index: usize,
    pub label: String,
    pub value: f64,
    pub share: f64,
    pub conversion: Option<f64>,
}

/// Type-erased selection handler for [`FunnelChart`].
pub type FunnelSelectFn = Rc<dyn Fn(StateAccess<'_>, FunnelSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Copy, Debug)]
struct FunnelUiState {
    orient_override: Option<FunnelOrientation>,
    shape_override: Option<FunnelShapeMode>,
    hover_idx: Option<usize>,
    selected_idx: Option<usize>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for FunnelUiState {
    fn default() -> Self {
        Self {
            orient_override: None,
            shape_override: None,
            hover_idx: None,
            selected_idx: None,
            hover_pos: [0.0, 0.0],
            measured_w: 520.0,
        }
    }
}

/// Semantic sub-parts exposed by [`FunnelChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FunnelPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Computes `(axis_start, axis_end, extent_start, extent_end)` along the primary axis for every stage.
pub fn compute_funnel_trapezoids(
    values: &[f64],
    mode: FunnelShapeMode,
    max_extent: f32,
    total_len: f32,
    gap: f32,
) -> Vec<(f32, f32, f32, f32)> {
    let n = values.len();
    if n == 0 {
        return Vec::new();
    }
    let clean: Vec<f64> = values
        .iter()
        .map(|&v| if v.is_finite() { v.max(0.0) } else { 0.0 })
        .collect();
    let max_v = clean.iter().copied().fold(0.0_f64, f64::max).max(1.0);
    let usable = (total_len - gap * (n.saturating_sub(1) as f32)).max(16.0);

    match mode {
        FunnelShapeMode::Standard => {
            let step = (usable / n as f32).max(12.0);
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let v = clean[i];
                let next_v = if i + 1 < n { clean[i + 1] } else { v * 0.72 };
                let w0 = ((v / max_v).clamp(0.18, 1.0) as f32) * max_extent;
                let w1 = ((next_v / max_v).clamp(0.14, 1.0) as f32) * max_extent;
                let s0 = i as f32 * (step + gap);
                out.push((s0, s0 + step, w0, w1));
            }
            out
        }
        FunnelShapeMode::Pyramid => {
            let step = (usable / n as f32).max(12.0);
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let v = clean[i];
                let w0 = ((v / max_v).clamp(0.18, 1.0) as f32) * max_extent;
                let w1 = if i + 1 < n {
                    ((clean[i + 1] / max_v).clamp(0.12, 1.0) as f32) * max_extent
                } else {
                    0.0
                };
                let s0 = i as f32 * (step + gap);
                out.push((s0, s0 + step, w0, w1));
            }
            out
        }
        FunnelShapeMode::DynamicHeight => {
            let sum_v: f64 = clean.iter().sum::<f64>().max(1e-9);
            let min_frac = (0.45 / n as f32).min(0.12);
            let raw_fracs: Vec<f32> = clean
                .iter()
                .map(|&v| ((v / sum_v) as f32).max(min_frac))
                .collect();
            let norm: f32 = raw_fracs.iter().sum::<f32>().max(1e-6);
            let mut out = Vec::with_capacity(n);
            let mut cursor = 0.0_f32;
            for (i, &rf) in raw_fracs.iter().enumerate() {
                let h = usable * (rf / norm);
                let w = ((clean[i] / max_v).clamp(0.32, 1.0) as f32) * max_extent;
                out.push((cursor, cursor + h, w, w));
                cursor += h + gap;
            }
            out
        }
    }
}

fn hit_stage_along(pos: f32, traps: &[(f32, f32, f32, f32)]) -> Option<usize> {
    if traps.is_empty() {
        return None;
    }
    traps
        .iter()
        .position(|&(s0, s1, _, _)| pos >= s0 - 2.0 && pos <= s1 + 2.0)
        .or_else(|| {
            if pos < 0.0 {
                Some(0)
            } else {
                Some(traps.len() - 1)
            }
        })
}

/// Layered conversion funnel chart (`@ant-design/plots` `Funnel`) with adjacent conversion arrows.
pub struct FunnelChart {
    key: String,
    title: Option<String>,
    stages: Vec<FunnelStage>,
    orientation: Option<FunnelOrientation>,
    default_orientation: FunnelOrientation,
    show_orientation_toggle: bool,
    shape_mode: Option<FunnelShapeMode>,
    default_shape_mode: FunnelShapeMode,
    show_shape_toggle: bool,
    show_conversion: bool,
    height: f32,
    unit: String,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<FunnelSelectFn>,
    parts: PartModifiers<FunnelPart>,
}

impl FunnelChart {
    pub fn new(key: impl Into<String>, stages: Vec<FunnelStage>) -> Self {
        Self {
            key: key.into(),
            title: None,
            stages,
            orientation: None,
            default_orientation: FunnelOrientation::Vertical,
            show_orientation_toggle: false,
            shape_mode: None,
            default_shape_mode: FunnelShapeMode::Standard,
            show_shape_toggle: false,
            show_conversion: true,
            height: 250.0,
            unit: String::new(),
            decimals: 0,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::zoom_in(),
            replay_token: 0,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn orientation(mut self, orient: FunnelOrientation) -> Self {
        self.orientation = Some(orient);
        self
    }

    pub fn default_orientation(mut self, orient: FunnelOrientation) -> Self {
        self.default_orientation = orient;
        self
    }

    pub fn show_orientation_toggle(mut self, show: bool) -> Self {
        self.show_orientation_toggle = show;
        self
    }

    pub fn shape_mode(mut self, mode: FunnelShapeMode) -> Self {
        self.shape_mode = Some(mode);
        self
    }

    pub fn default_shape_mode(mut self, mode: FunnelShapeMode) -> Self {
        self.default_shape_mode = mode;
        self
    }

    pub fn show_shape_toggle(mut self, show: bool) -> Self {
        self.show_shape_toggle = show;
        self
    }

    pub fn show_conversion(mut self, show: bool) -> Self {
        self.show_conversion = show;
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
        self.decimals = decimals.min(2);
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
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

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, FunnelSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<FunnelPart>) -> Self {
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
        let ui = store
            .get::<FunnelUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let hl_mode = self.interaction.effective_highlight();
        let state_style = self.interaction.state_style;
        let enable_select = self.interaction.element_select;

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let ctrl_orient = self.orientation.is_some();
        let active_orient = self
            .orientation
            .unwrap_or_else(|| ui.orient_override.unwrap_or(self.default_orientation));
        let ctrl_shape = self.shape_mode.is_some();
        let active_shape = self
            .shape_mode
            .unwrap_or_else(|| ui.shape_override.unwrap_or(self.default_shape_mode));

        let n = self.stages.len();
        let values: Vec<f64> = self.stages.iter().map(|s| s.value).collect();
        let first_v = self.stages.first().map_or(1.0, |s| s.value.max(1.0));
        let plot_h = self.height;
        let hover_idx = ui.hover_idx.filter(|&i| i < n);
        let selected_idx = ui.selected_idx.filter(|&i| i < n);
        let active_idx = hover_idx.or(selected_idx);

        let colors: Vec<Color> = self
            .stages
            .iter()
            .enumerate()
            .map(|(i, s)| s.color.unwrap_or(palette[i % palette.len()]))
            .collect();
        let draw_colors = colors.clone();
        let draw_values = values.clone();
        let show_conv = self.show_conversion;
        let outline_c = theme.primary.base;
        let arrow_c = scale_alpha(theme.color_text_tertiary, 0.75);

        let funnel_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let mut sh = Shape::with_capacity(n * 4 + 4);
            if n == 0 {
                return sh;
            }
            match active_orient {
                FunnelOrientation::Vertical => {
                    let gap = 3.0_f32;
                    let traps = compute_funnel_trapezoids(
                        &draw_values,
                        active_shape,
                        (cw - 8.0).max(20.0),
                        ch,
                        gap,
                    );
                    let cx_p = cw * 0.5;
                    for (i, &(y0, y1, w0, w1)) in traps.iter().enumerate() {
                        let c = draw_colors[i];
                        let tok = resolve_state_token(
                            selected_idx == Some(i),
                            selected_idx.is_some(),
                            hover_idx == Some(i),
                            hover_idx.is_some(),
                            hl_mode,
                        );
                        let alpha = tok.opacity(&state_style);
                        let poly = if w1 <= 0.5 {
                            vec![[cx_p - w0 * 0.5, y0], [cx_p + w0 * 0.5, y0], [cx_p, y1]]
                        } else {
                            vec![
                                [cx_p - w0 * 0.5, y0],
                                [cx_p + w0 * 0.5, y0],
                                [cx_p + w1 * 0.5, y1],
                                [cx_p - w1 * 0.5, y1],
                            ]
                        };
                        sh = sh.fill(poly.clone(), scale_alpha(c, alpha));
                        if selected_idx == Some(i) {
                            sh = sh.stroke_with(poly, true, 1.8, LineCap::Round, outline_c);
                        }
                        if show_conv && i + 1 < traps.len() {
                            let ax = cw - 3.0;
                            let ay0 = (y0 + y1) * 0.5;
                            let ay1 = (traps[i + 1].0 + traps[i + 1].1) * 0.5;
                            sh = sh.segment([ax, ay0], [ax, ay1], 1.1, LineCap::Round, arrow_c);
                        }
                    }
                }
                FunnelOrientation::Horizontal => {
                    let gap = 4.0_f32;
                    let trap_max_h = (ch - if show_conv { 36.0 } else { 16.0 }).max(60.0);
                    let center_y = trap_max_h * 0.5 + 8.0;
                    let traps = compute_funnel_trapezoids(
                        &draw_values,
                        active_shape,
                        trap_max_h,
                        cw,
                        gap,
                    );
                    for (i, &(x0, x1, h0, h1)) in traps.iter().enumerate() {
                        let c = draw_colors[i];
                        let tok = resolve_state_token(
                            selected_idx == Some(i),
                            selected_idx.is_some(),
                            hover_idx == Some(i),
                            hover_idx.is_some(),
                            hl_mode,
                        );
                        let alpha = tok.opacity(&state_style);
                        let poly = if h1 <= 0.5 {
                            vec![[x0, center_y - h0 * 0.5], [x1, center_y], [x0, center_y + h0 * 0.5]]
                        } else {
                            vec![
                                [x0, center_y - h0 * 0.5],
                                [x1, center_y - h1 * 0.5],
                                [x1, center_y + h1 * 0.5],
                                [x0, center_y + h0 * 0.5],
                            ]
                        };
                        sh = sh.fill(poly.clone(), scale_alpha(c, alpha));
                        if selected_idx == Some(i) {
                            sh = sh.stroke_with(poly, true, 1.8, LineCap::Round, outline_c);
                        }
                        if show_conv && i + 1 < traps.len() {
                            let ax0 = x1 - 2.0;
                            let ax1 = traps[i + 1].0 + 2.0;
                            let ay = ch - 11.0;
                            sh = sh.segment([ax0, ay], [ax1, ay], 1.1, LineCap::Round, arrow_c);
                        }
                    }
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let mut vert_rows: Vec<El> = Vec::new();
        let mut horiz_cols: Vec<El> = Vec::new();
        let conv_word = if is_zh { "转化率" } else { "Conv." };

        let layout_traps = compute_funnel_trapezoids(
            &values,
            active_shape,
            100.0,
            if active_orient == FunnelOrientation::Vertical { plot_h } else { 100.0 },
            if active_orient == FunnelOrientation::Vertical { 3.0 } else { 4.0 },
        );

        for (i, s) in self.stages.iter().enumerate() {
            let c = colors[i];
            let weight = if active_shape == FunnelShapeMode::DynamicHeight {
                (layout_traps[i].1 - layout_traps[i].0).max(1.0)
            } else {
                1.0
            };
            match active_orient {
                FunnelOrientation::Vertical => {
                    let txt = format!(
                        "{}  {}{}  ({:.0}%)",
                        s.label,
                        format_chart_number(s.value, self.decimals),
                        self.unit,
                        (s.value / first_v) * 100.0
                    );
                    let pill = el()
                        .key(format!("{}/lbl-{i}", self.key))
                        .px(8.0)
                        .h(20.0)
                        .radius(4.0)
                        .fill(c)
                        .center()
                        .inert()
                        .child(
                            text(txt)
                                .font(theme.font_tabular(10.5).lh(13.0))
                                .color(best_contrast_ink(c))
                                .truncate(),
                        );
                    let mut r_el = row().w_full().grow(weight).min_h(18.0).center_y();
                    r_el = r_el.child(el().grow(1.0).center().child(pill));
                    if self.show_conversion {
                        if i + 1 < n {
                            let conv = if s.value > 0.0 {
                                (self.stages[i + 1].value / s.value) * 100.0
                            } else {
                                0.0
                            };
                            let badge = el()
                                .key(format!("{}/conv-{i}", self.key))
                                .px(6.0)
                                .h(18.0)
                                .radius(4.0)
                                .fill(rec)
                                .border(1.0, theme.color_border_secondary)
                                .center()
                                .inert()
                                .child(
                                    text(format!("↓ {conv_word} {conv:.1}%"))
                                        .font(theme.font_tabular(9.5).lh(12.0))
                                        .color(ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark)),
                                );
                            r_el = r_el.child(el().w(116.0).shrink_by(0.0).justify_end().items_end().child(badge));
                        } else {
                            r_el = r_el.child(el().w(116.0).shrink_by(0.0));
                        }
                    }
                    vert_rows.push(r_el);
                }
                FunnelOrientation::Horizontal => {
                    let pill = el()
                        .key(format!("{}/lbl-{i}", self.key))
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .fill(c)
                        .center()
                        .inert()
                        .child(
                            text(format!("{} {}", s.label, format_chart_number(s.value, self.decimals)))
                                .font(theme.font_tabular(10.0).lh(13.0))
                                .color(best_contrast_ink(c))
                                .truncate(),
                        );
                    let mut c_el = col().grow(weight).min_w(0.0).h_full().justify_between().items_center().py(6.0);
                    c_el = c_el.child(el().grow(1.0).center().child(pill));
                    if self.show_conversion {
                        if i + 1 < n {
                            let conv = if s.value > 0.0 {
                                (self.stages[i + 1].value / s.value) * 100.0
                            } else {
                                0.0
                            };
                            c_el = c_el.child(
                                el().key(format!("{}/conv-{i}", self.key))
                                    .px(6.0)
                                    .h(18.0)
                                    .radius(4.0)
                                    .fill(rec)
                                    .border(1.0, theme.color_border_secondary)
                                    .center()
                                    .inert()
                                    .child(
                                        text(format!("→ {conv:.1}%"))
                                            .font(theme.font_tabular(9.5).lh(12.0))
                                            .color(ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark)),
                                    ),
                            );
                        } else {
                            c_el = c_el.child(el().h(18.0));
                        }
                    }
                    horiz_cols.push(c_el);
                }
            }
        }

        let overlay_layer = match active_orient {
            FunnelOrientation::Vertical => col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .gap(3.0)
                .inert()
                .children(vert_rows),
            FunnelOrientation::Horizontal => row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .gap(4.0)
                .inert()
                .children(horiz_cols),
        };
        let shape_right = if active_orient == FunnelOrientation::Vertical && self.show_conversion {
            120.0
        } else {
            0.0
        };

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let mv_vals = values.clone();
        let dn_vals = values;
        let dn_stages = self.stages.clone();
        let on_sel_cb = self.on_select;
        let plot_w = ui.measured_w.max(180.0);

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .cursor(Cursor::Pointer)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<FunnelUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, FunnelUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _tx| {
                    if n == 0 {
                        return;
                    }
                    let (pos, len, gap) = match active_orient {
                        FunnelOrientation::Vertical => (ev.y, ev.h.max(1.0), 3.0),
                        FunnelOrientation::Horizontal => (ev.x, ev.w.max(1.0), 4.0),
                    };
                    let traps = compute_funnel_trapezoids(&mv_vals, active_shape, 100.0, len, gap);
                    let idx = hit_stage_along(pos, &traps);
                    let cur = st_mv
                        .get::<FunnelUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = idx.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if cur.hover_idx != idx || moved {
                        st_mv.update(&sc_mv, &k_mv, FunnelUiState::default, |u| {
                            u.hover_idx = idx;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<FunnelUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, FunnelUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if !enable_select {
                    return;
                }
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 && n > 0 {
                    let (pos, len, gap) = match active_orient {
                        FunnelOrientation::Vertical => (d.y, d.h.max(1.0), 3.0),
                        FunnelOrientation::Horizontal => (d.x, d.w.max(1.0), 4.0),
                    };
                    let traps = compute_funnel_trapezoids(&dn_vals, active_shape, 100.0, len, gap);
                    if let Some(idx) = hit_stage_along(pos, &traps) {
                        st_dn.update(&sc_dn, &k_dn, FunnelUiState::default, |u| {
                            u.selected_idx = if u.selected_idx == Some(idx) {
                                None
                            } else {
                                Some(idx)
                            };
                        });
                        if let (Some(cb), Some(s)) = (&on_sel_cb, dn_stages.get(idx)) {
                            let conv = if idx > 0 && dn_stages[idx - 1].value > 0.0 {
                                Some((s.value / dn_stages[idx - 1].value) * 100.0)
                            } else {
                                None
                            };
                            cb(
                                sa,
                                FunnelSelectEvent {
                                    index: idx,
                                    label: s.label.clone(),
                                    value: s.value,
                                    share: (s.value / first_v) * 100.0,
                                    conversion: conv,
                                },
                                tx,
                            );
                        }
                    }
                }
            }))
            .child(enter.wrap_plot(
                &self.key,
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(shape_right), Some(0.0))
                            .inert()
                            .child(funnel_canvas),
                    )
                    .child(overlay_layer),
            ));

        let tip_content = active_idx
            .and_then(|hi| self.stages.get(hi).map(|s| (hi, s)))
            .map(|(hi, s)| {
                let c = colors[hi];
                let mut rows = vec![
                    ChartTooltipRow::new(
                        loc.actual.clone(),
                        format!("{}{}", format_chart_number(s.value, self.decimals), self.unit),
                        Some(c),
                    ),
                    ChartTooltipRow::new(
                        loc.total.clone(),
                        format!("{:.1}%", (s.value / first_v) * 100.0),
                        None,
                    ),
                ];
                if hi > 0 && self.stages[hi - 1].value > 0.0 {
                    rows.push(ChartTooltipRow::new(
                        conv_word,
                        format!("{:.1}%", (s.value / self.stages[hi - 1].value) * 100.0),
                        None,
                    ));
                }
                let tx_px = if hover_idx.is_some() {
                    place_tooltip_x(ui.hover_pos[0], plot_w, 160.0)
                } else {
                    8.0
                };
                let ty_px = if hover_idx.is_some() {
                    if ui.hover_pos[1] > plot_h * 0.58 {
                        (ui.hover_pos[1] - 84.0).max(6.0)
                    } else {
                        (ui.hover_pos[1] + 12.0).min((plot_h - 84.0).max(6.0))
                    }
                } else {
                    8.0
                };
                (s.label.clone(), rows, [tx_px, ty_px])
            });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(FunnelPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip);
        }

        let plot_box = self.parts.apply_part(FunnelPart::Plot, plot_box, theme);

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
        if self.show_shape_toggle {
            for (mode, lbl) in [
                (FunnelShapeMode::Standard, if is_zh { "标准" } else { "Standard" }),
                (FunnelShapeMode::Pyramid, if is_zh { "金字塔" } else { "Pyramid" }),
                (FunnelShapeMode::DynamicHeight, if is_zh { "动态高度" } else { "Dynamic" }),
            ] {
                let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/shape-{mode:?}", self.key),
                    lbl,
                    active_shape == mode,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_shape {
                            st_s.update(&sc_s, &k_s, FunnelUiState::default, |u| {
                                u.shape_override = Some(mode);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_orientation_toggle {
            for (o, lbl) in [
                (FunnelOrientation::Vertical, loc.orient_vertical.as_str()),
                (FunnelOrientation::Horizontal, loc.orient_horizontal.as_str()),
            ] {
                let (st_o, sc_o, k_o) = (store.clone(), scope.clone(), self.key.clone());
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/orient-{o:?}", self.key),
                    lbl,
                    active_orient == o,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_orient {
                            st_o.update(&sc_o, &k_o, FunnelUiState::default, |u| {
                                u.orient_override = Some(o);
                            });
                        }
                    }),
                ));
            }
        }
        header = header.child(ctrls);
        let header = self.parts.apply_part(FunnelPart::Header, header, theme);

        let (st_esc, sc_esc, k_esc) = (store, scope, self.key.clone());
        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, FunnelUiState::default, |u| {
                    u.selected_idx = None;
                });
            }))
            .child(header)
            .child(plot_box);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn funnel_shape_modes_produce_expected_geometry() {
        let vals = [1000.0, 600.0, 300.0, 100.0];
        let std_t = compute_funnel_trapezoids(&vals, FunnelShapeMode::Standard, 100.0, 200.0, 4.0);
        let pyr_t = compute_funnel_trapezoids(&vals, FunnelShapeMode::Pyramid, 100.0, 200.0, 4.0);
        let dyn_t = compute_funnel_trapezoids(&vals, FunnelShapeMode::DynamicHeight, 100.0, 200.0, 4.0);

        assert_eq!(std_t.len(), 4);
        assert!(std_t.last().unwrap().3 > 0.0, "Standard has flat bottom");
        assert_eq!(pyr_t.last().unwrap().3, 0.0, "Pyramid tapers to sharp apex");
        assert!(
            (dyn_t[0].1 - dyn_t[0].0) > (dyn_t[3].1 - dyn_t[3].0),
            "DynamicHeight allocates more height to larger stages"
        );
        for set in [&std_t, &pyr_t, &dyn_t] {
            for &(s0, s1, w0, w1) in set {
                assert!(s0.is_finite() && s1.is_finite() && s1 > s0);
                assert!(w0.is_finite() && w1.is_finite() && w0 >= 0.0 && w1 >= 0.0);
            }
        }
    }

    #[test]
    fn builds_light_dark_zh_and_edge_cases() {
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = FunnelChart::new(
                "fn-t",
                vec![
                    FunnelStage::new("A", 100.0),
                    FunnelStage::new("B", 50.0),
                    FunnelStage::new("C", 0.0),
                ],
            )
            .show_orientation_toggle(true)
            .show_shape_toggle(true)
            .build(&cx);
            let _ = FunnelChart::new("fn-empty", vec![]).build(&cx);
        }
    }
}
