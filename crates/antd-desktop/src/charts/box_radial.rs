//! Statistical [`BoxPlot`] (Min / Q1 / Median / Q3 / Max five-number summary + IQR + outliers +
//! crosshair + `on_select`) and concentric [`RadialBarChart`] (rounded `circular_arc` 4× RGSS
//! rings, center summary readout, and `on_select`). Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::{hex, mix};
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_interactive_legend,
    paint_crosshair, paint_disc, paint_ring_stroke, place_tooltip_x, update_hover_series,
};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, HighlightMode,
    chart_enter_progress, chart_hover_cb, render_gliding_tooltip, resolve_state_token,
};
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Five-number summary datum for [`BoxPlot`].
#[derive(Clone, Debug)]
pub struct BoxDatum {
    pub label: String,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub outliers: Vec<f64>,
    pub color: Option<Color>,
}

impl BoxDatum {
    pub fn new(
        label: impl Into<String>,
        min: f64,
        q1: f64,
        median: f64,
        q3: f64,
        max: f64,
    ) -> Self {
        Self {
            label: label.into(),
            min,
            q1,
            median,
            q3,
            max,
            outliers: Vec::new(),
            color: None,
        }
    }

    pub fn outliers(mut self, outliers: Vec<f64>) -> Self {
        self.outliers = outliers;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns sanitized Interquartile Range `Q3 - Q1`.
    pub fn iqr(&self) -> f64 {
        (self.q3 - self.q1).max(0.0)
    }
}

/// Payload emitted when a box is clicked inside [`BoxPlot`].
#[derive(Clone, Debug)]
pub struct BoxPlotSelectEvent {
    pub index: usize,
    pub label: String,
    pub median: f64,
    pub iqr: f64,
}

/// Type-erased selection handler for [`BoxPlot`].
pub type BoxPlotSelectFn = Rc<dyn Fn(StateAccess<'_>, BoxPlotSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Copy, Debug)]
struct BoxUiState {
    hover_idx: Option<usize>,
    selected_idx: Option<usize>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for BoxUiState {
    fn default() -> Self {
        Self {
            hover_idx: None,
            selected_idx: None,
            hover_pos: [0.0, 0.0],
            measured_w: 500.0,
        }
    }
}

/// Semantic sub-parts exposed by [`BoxPlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BoxPlotPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

/// Five-number summary box-and-whisker chart (`@ant-design/plots` `Box`).
pub struct BoxPlot {
    key: String,
    title: Option<String>,
    data: Vec<BoxDatum>,
    height: f32,
    unit: String,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<BoxPlotSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<BoxPlotPart>,
}

impl BoxPlot {
    pub fn new(key: impl Into<String>, data: Vec<BoxDatum>) -> Self {
        Self {
            key: key.into(),
            title: None,
            data,
            height: 230.0,
            unit: String::new(),
            decimals: 1,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::zoom_in(),
            replay_token: 0,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, BoxPlotSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BoxPlotPart>) -> Self {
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
            .get::<BoxUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let hl_mode = self.interaction.effective_highlight();
        let state_style = self.interaction.state_style;
        let enable_select = self.interaction.element_select;

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let (mut d_min, mut d_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for b in &self.data {
            d_min = d_min.min(b.min);
            d_max = d_max.max(b.max);
            for &o in &b.outliers {
                if o.is_finite() {
                    d_min = d_min.min(o);
                    d_max = d_max.max(o);
                }
            }
        }
        if !d_min.is_finite() || !d_max.is_finite() {
            d_min = 0.0;
            d_max = 100.0;
        }
        let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max, false, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            500.0
        };
        let plot_h = self.height;
        let pad_t = 14.0_f32;
        let pad_b = 10.0_f32;
        let n = self.data.len().max(1);
        let hover_idx = ui.hover_idx.filter(|&i| i < self.data.len());
        let selected_idx = ui.selected_idx.filter(|&i| i < self.data.len());
        let active_idx = hover_idx.or(selected_idx);

        let draw_data = self.data.clone();
        let split_c = theme.color_split;
        let text_c = theme.color_text;
        let primary_c = theme.primary.base;
        let cross_c = scale_alpha(theme.color_text_tertiary, 0.75);
        let hover_band_c = if theme.dark {
            Color::WHITE.alpha(0.06)
        } else {
            Color::BLACK.alpha(0.04)
        };
        let sel_bg_c = scale_alpha(theme.primary.base, if theme.dark { 0.14 } else { 0.08 });

        let box_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let inner_h = (ch - pad_t - pad_b).max(24.0);
            let to_y = |v: f64| pad_t + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = cw / n as f32;
            let box_w = (slot_w * 0.44).clamp(14.0, 44.0);
            let cap_w = box_w * 0.56;

            let mut sh = Shape::with_capacity(draw_data.len() * 6 + 10);
            let mut gv = y_lo;
            let mut guard = 0usize;
            while gv <= y_hi + y_step * 0.01 && guard < 12 {
                let py = to_y(gv);
                sh = sh.segment([0.0, py], [cw, py], 1.0, LineCap::Butt, split_c);
                gv += y_step;
                guard += 1;
            }

            if let Some(hi) = hover_idx {
                sh = sh.rounded_rect(
                    [hi as f32 * slot_w + 4.0, pad_t, (slot_w - 8.0).max(4.0), inner_h],
                    4.0,
                    hover_band_c,
                );
            }
            if let Some(si) = selected_idx {
                sh = sh.rounded_rect(
                    [si as f32 * slot_w + 4.0, pad_t, (slot_w - 8.0).max(4.0), inner_h],
                    4.0,
                    sel_bg_c,
                );
            }

            if let Some(ai) = active_idx
                && let Some(b) = draw_data.get(ai)
            {
                let cx_b = (ai as f32 + 0.5) * slot_w;
                let ym = to_y(b.median);
                sh = paint_crosshair(sh, Some(cx_b), Some(ym), [0.0, pad_t, cw, inner_h], cross_c);
            }

            for (i, b) in draw_data.iter().enumerate() {
                let cx_b = (i as f32 + 0.5) * slot_w;
                let c = b.color.unwrap_or(palette[i % palette.len()]);
                let tok = resolve_state_token(
                    selected_idx == Some(i),
                    selected_idx.is_some(),
                    hover_idx == Some(i),
                    hover_idx.is_some(),
                    hl_mode,
                );
                let alpha = tok.opacity(&state_style);
                let y_min = to_y(b.min);
                let y_q1 = to_y(b.q1);
                let y_med = to_y(b.median);
                let y_q3 = to_y(b.q3);
                let y_max = to_y(b.max);

                sh = sh.segment([cx_b, y_max], [cx_b, y_q3], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                sh = sh.segment([cx_b, y_q1], [cx_b, y_min], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                sh = sh.segment([cx_b - cap_w * 0.5, y_max], [cx_b + cap_w * 0.5, y_max], 1.6, LineCap::Round, scale_alpha(c, alpha));
                sh = sh.segment([cx_b - cap_w * 0.5, y_min], [cx_b + cap_w * 0.5, y_min], 1.6, LineCap::Round, scale_alpha(c, alpha));
                let box_top = y_q3.min(y_q1);
                let box_h = (y_q1 - y_q3).abs().max(2.0);
                sh = sh.rounded_rect([cx_b - box_w * 0.5, box_top, box_w, box_h], 3.0, scale_alpha(c, 0.30 * alpha));
                sh = sh.stroke_with(
                    vec![
                        [cx_b - box_w * 0.5, box_top],
                        [cx_b + box_w * 0.5, box_top],
                        [cx_b + box_w * 0.5, box_top + box_h],
                        [cx_b - box_w * 0.5, box_top + box_h],
                    ],
                    true,
                    if selected_idx == Some(i) { 2.2 } else { 1.6 },
                    LineCap::Butt,
                    if selected_idx == Some(i) { primary_c } else { scale_alpha(c, alpha) },
                );
                sh = sh.segment(
                    [cx_b - box_w * 0.5, y_med],
                    [cx_b + box_w * 0.5, y_med],
                    2.2,
                    LineCap::Butt,
                    scale_alpha(text_c, alpha),
                );
                for &ov in &b.outliers {
                    if ov.is_finite() {
                        let oy = to_y(ov);
                        sh = paint_disc(sh, cx_b, oy, 3.5, bg);
                        sh = paint_ring_stroke(sh, cx_b, oy, 3.5, 1.4, scale_alpha(c, alpha));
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
        let data_dn = self.data.clone();
        let data_mv = self.data.clone();
        let on_sel_cb = self.on_select;
        let on_hov_mv = self.on_hover;
        let data_len = self.data.len();

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .cursor(Cursor::Pointer)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<BoxUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, BoxUiState::default, |u| u.measured_w = rect[2]);
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if data_len == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * data_len as f32)
                        .floor()
                        .clamp(0.0, (data_len - 1) as f32) as usize;
                    let cur = st_mv
                        .get::<BoxUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed = cur.hover_idx != Some(idx);
                    let moved = (ev.x - cur.hover_pos[0]).abs() > 2.0
                        || (ev.y - cur.hover_pos[1]).abs() > 2.0;
                    if changed || moved {
                        st_mv.update(&sc_mv, &k_mv, BoxUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_pos = [ev.x, ev.y];
                        });
                        if changed && let Some(ref cb) = on_hov_mv && let Some(b) = data_mv.get(idx) {
                            cb(
                                sa,
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: None,
                                    category: b.label.clone(),
                                    index: idx,
                                    value: Some(b.median),
                                }),
                                tx,
                            );
                        }
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<BoxUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, BoxUiState::default, |u| u.hover_idx = None);
                    }
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if !enable_select {
                    return;
                }
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 && data_len > 0 {
                    let idx = ((d.x / d.w.max(1.0)) * data_len as f32)
                        .floor()
                        .clamp(0.0, (data_len - 1) as f32) as usize;
                    st_dn.update(&sc_dn, &k_dn, BoxUiState::default, |u| {
                        u.selected_idx = if u.selected_idx == Some(idx) { None } else { Some(idx) };
                    });
                    if let (Some(cb), Some(b)) = (&on_sel_cb, data_dn.get(idx)) {
                        cb(
                            sa,
                            BoxPlotSelectEvent {
                                index: idx,
                                label: b.label.clone(),
                                median: b.median,
                                iqr: b.iqr(),
                            },
                            tx,
                        );
                    }
                }
            }))
            .child(enter.wrap_plot(&self.key, box_canvas));

        let tip_content = active_idx.and_then(|hi| self.data.get(hi).map(|b| (hi, b))).map(|(hi, b)| {
            let c = b.color.unwrap_or(palette[hi % palette.len()]);
            let mut rows = vec![
                ChartTooltipRow::new("Max", format!("{}{}", format_chart_number(b.max, self.decimals), self.unit), Some(c)),
                ChartTooltipRow::new("Q3", format!("{}{}", format_chart_number(b.q3, self.decimals), self.unit), None),
                ChartTooltipRow::new(loc.median.clone(), format!("{}{}", format_chart_number(b.median, self.decimals), self.unit), None),
                ChartTooltipRow::new("IQR", format!("{}{}", format_chart_number(b.iqr(), self.decimals), self.unit), None),
                ChartTooltipRow::new("Q1", format!("{}{}", format_chart_number(b.q1, self.decimals), self.unit), None),
                ChartTooltipRow::new("Min", format!("{}{}", format_chart_number(b.min, self.decimals), self.unit), None),
            ];
            if !b.outliers.is_empty() {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "异常值" } else { "Outliers" },
                    format!("{}", b.outliers.len()),
                    None,
                ));
            }
            let slot_w = plot_w / n as f32;
            let tx_px = place_tooltip_x((hi as f32 + 0.5) * slot_w, plot_w, 152.0);
            let ty_px = if hover_idx.is_some() {
                (ui.hover_pos[1] - 58.0).clamp(6.0, (plot_h - 130.0).max(6.0))
            } else {
                8.0
            };
            (b.label.clone(), rows, [tx_px, ty_px])
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(BoxPlotPart::Tooltip, tip, theme);
            plot = plot.child(tip);
        }

        let plot = self.parts.apply_part(BoxPlotPart::Plot, plot, theme);

        let mut y_col = col()
            .w(44.0)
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
        for tv in ticks.into_iter().rev() {
            y_col = y_col.child(
                text(format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
        }

        let x_cats = row().w_full().pl(44.0).children(self.data.iter().map(|b| {
            el().grow(1.0).min_w(0.0).center().child(
                text(b.label.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(14.0))
                    .color(sec_fg)
                    .truncate(),
            )
        }));

        let (st_esc, sc_esc, k_esc) = (store, scope, self.key.clone());
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, BoxUiState::default, |u| {
                    u.selected_idx = None;
                });
            }));

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(BoxPlotPart::Header, hdr, theme));
        }

        root = root
            .child(row().w_full().min_w(0.0).child(y_col).child(plot))
            .child(x_cats);
        self.parts.apply_root(root, theme)
    }
}

/// Summary aggregation displayed at the center of [`RadialBarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadialCenterMode {
    #[default]
    Average,
    Max,
    Total,
}

/// One concentric bar entry inside [`RadialBarChart`].
#[derive(Clone, Debug)]
pub struct RadialBarItem {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
}

impl RadialBarItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: if value.is_finite() { value.max(0.0) } else { 0.0 },
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Payload emitted when a ring or legend entry is selected inside [`RadialBarChart`].
#[derive(Clone, Debug)]
pub struct RadialBarSelectEvent {
    pub id: String,
    pub label: String,
    pub value: f64,
}

/// Type-erased selection handler for [`RadialBarChart`].
pub type RadialBarSelectFn = Rc<dyn Fn(StateAccess<'_>, RadialBarSelectEvent, &mut Tx)>;

#[derive(Clone, Debug, Default)]
struct RadialBarUiState {
    hidden_ids: HashSet<String>,
    hovered_id: Option<String>,
    selected_id: Option<String>,
    hover_pos: [f32; 2],
}

/// Semantic sub-parts exposed by [`RadialBarChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RadialBarPart {
    Root,
    Header,
    Rings,
    Legend,
}

/// Concentric radial bar ("Jade / 玉珏图") chart reusing `circular_arc::build_circular_arc_ctx`
/// with rounded arc caps, center summary readout, and automatic `Pending/Failed` CPU fallback.
pub struct RadialBarChart {
    key: String,
    title: Option<String>,
    items: Vec<RadialBarItem>,
    max_value: Option<f64>,
    size: f32,
    decimals: usize,
    show_legend: bool,
    show_center_summary: bool,
    center_mode: RadialCenterMode,
    center_label: Option<String>,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<RadialBarSelectFn>,
    parts: PartModifiers<RadialBarPart>,
}

impl RadialBarChart {
    pub fn new(key: impl Into<String>, items: Vec<RadialBarItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            max_value: None,
            size: 210.0,
            decimals: 0,
            show_legend: true,
            show_center_summary: true,
            center_mode: RadialCenterMode::Average,
            center_label: None,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::sector_in(),
            replay_token: 0,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max.max(1e-6));
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(140.0, 340.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(2);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_center_summary(mut self, show: bool) -> Self {
        self.show_center_summary = show;
        self
    }

    pub fn center_mode(mut self, mode: RadialCenterMode) -> Self {
        self.center_mode = mode;
        self
    }

    pub fn center_label(mut self, label: impl Into<String>) -> Self {
        self.center_label = Some(label.into());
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
        f: impl Fn(&mut S, RadialBarSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RadialBarPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<RadialBarUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let hl_mode = self.interaction.effective_highlight();
        let state_style = self.interaction.state_style;
        let enable_select = self.interaction.element_select;
        let hovered_id = ui.hovered_id.as_deref();
        let selected_id = ui.selected_id.as_deref();
        let focused = hovered_id.or(selected_id);
        // AntV G2 blue-to-cyan ramp when per-item color is unset.
        let ramp_start = if theme.dark { hex(0x4096FF) } else { hex(0x1677FF) };
        let ramp_end = hex(0x36CFC9);
        let track_c = if theme.dark {
            Color {
                a: 1.0,
                ..mix(Color::WHITE, bg, 0.08)
            }
        } else {
            hex(0xF5F7FA)
        };
        let total_items = self.items.len();
        let ramp_color = |i: usize| -> Color {
            if total_items <= 1 {
                ramp_start
            } else {
                let t = i as f32 / (total_items - 1) as f32;
                mix(ramp_end, ramp_start, t)
            }
        };
        let vis_items: Vec<(usize, &RadialBarItem, Color)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| !ui.hidden_ids.contains(&it.id))
            .map(|(i, it)| (i, it, it.color.unwrap_or_else(|| ramp_color(i))))
            .collect();

        let max_v = self.max_value.unwrap_or_else(|| {
            vis_items
                .iter()
                .map(|(_, it, _)| it.value)
                .fold(0.0_f64, f64::max)
                .max(1.0)
        });

        let sz = self.size;
        let count = vis_items.len().max(1);
        let step_px = ((sz * 0.30) / count as f32).clamp(11.0, 18.0);
        let stroke_w = (step_px * 0.62).clamp(6.0, 12.0);
        let sweep_rad = TAU * 0.75;
        let start_rad = -FRAC_PI_2;

        let mut rings = el()
            .key(format!("{}/rings", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .cursor(Cursor::Pointer);

        let mut rings_visual = el()
            .key(format!("{}/rings-visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        for (rank, &(_, item, c)) in vis_items.iter().enumerate() {
            let ring_sz = (sz - rank as f32 * step_px * 2.0).max(52.0);
            let offset = (sz - ring_sz) * 0.5;
            let eff_sw = stroke_w.min(ring_sz * 0.22);
            let frac = (item.value / max_v).clamp(0.0, 1.0) as f32;
            let tok = resolve_state_token(
                selected_id == Some(item.id.as_str()),
                selected_id.is_some(),
                hovered_id == Some(item.id.as_str()),
                hovered_id.is_some(),
                hl_mode,
            );
            let alpha = tok.opacity(&state_style);
            let arc = build_circular_arc_ctx(
                cx,
                CircularArcSpec {
                    size: ring_sz,
                    stroke_width: eff_sw,
                    start_rad,
                    sweep_rad,
                    frac,
                    success_frac: None,
                    cap: ArcCap::Round,
                    steps: None,
                    trail_color: track_c,
                    active_color: scale_alpha(c, alpha),
                    success_color: theme.success.base,
                    gradient_stops: None,
                },
            );
            rings_visual = rings_visual.child(
                el().key(format!("{}/arc-{}", self.key, item.id))
                    .pin(Some(offset), Some(offset), None, None)
                    .size(ring_sz, ring_sz)
                    .inert()
                    .child(arc),
            );

            // Crisp right-aligned category label neatly hugging the 12-o'clock start cap.
            let ring_r = (ring_sz * 0.5 - eff_sw * 0.5 - 1.0).max(16.0);
            let lbl_w = (sz * 0.42).clamp(48.0, 88.0);
            let lbl_x = (sz * 0.5 - lbl_w - 9.0).max(2.0);
            let lbl_y = (sz * 0.5 - ring_r - 6.5).clamp(0.0, (sz - 14.0).max(0.0));
            let is_act = focused == Some(item.id.as_str());
            rings_visual = rings_visual.child(
                row()
                    .key(format!("{}/rlbl-{}", self.key, item.id))
                    .pin(Some(lbl_x), Some(lbl_y), None, None)
                    .w(lbl_w)
                    .h(13.0)
                    .justify_end()
                    .center_y()
                    .inert()
                    .child(
                        text(item.label.clone())
                            .font(TextStyle::new(9.5, if is_act { 600.0 } else { 500.0 }).lh(11.5))
                            .color(if is_act {
                                theme.color_text
                            } else {
                                sec_fg
                            })
                            .truncate(),
                    ),
            );
        }

        rings = rings.child(enter.wrap_sector_plot(
            cx,
            &self.key,
            rings_visual,
            bg,
            -FRAC_PI_2,
            TAU,
        ));

        // Hover & click ring band hit-testing -> highlight + floating tooltip / select
        let hit_items: Vec<(String, String, f64, Color)> = vis_items
            .iter()
            .map(|(_, it, c)| (it.id.clone(), it.label.clone(), it.value, *c))
            .collect();
        let mv_items = hit_items.clone();
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let on_sel_ring = self.on_select.clone();
        rings = rings
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let dx = ev.x - ev.w * 0.5;
                    let dy = ev.y - ev.h * 0.5;
                    let dist = dx.hypot(dy);
                    let outer_r = ev.w.min(ev.h) * 0.5;
                    let rank_f = (outer_r - dist) / step_px;
                    let next = if rank_f >= 0.0 && (rank_f as usize) < mv_items.len() {
                        Some(mv_items[rank_f as usize].0.clone())
                    } else {
                        None
                    };
                    let cur = st_mv
                        .get::<RadialBarUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = next.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if cur.hovered_id != next || moved {
                        st_mv.update(&sc_mv, &k_mv, RadialBarUiState::default, |u| {
                            u.hovered_id = next;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<RadialBarUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hovered_id.is_some() {
                        st_ex.update(&sc_ex, &k_ex, RadialBarUiState::default, |u| {
                            u.hovered_id = None;
                        });
                    }
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if !enable_select {
                    return;
                }
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 {
                    let dx = d.x - d.w * 0.5;
                    let dy = d.y - d.h * 0.5;
                    let dist = dx.hypot(dy);
                    let outer_r = d.w.min(d.h) * 0.5;
                    let rank_f = (outer_r - dist) / step_px;
                    if rank_f >= 0.0 && (rank_f as usize) < hit_items.len() {
                        let (id, label, value, _) = hit_items[rank_f as usize].clone();
                        st_dn.update(&sc_dn, &k_dn, RadialBarUiState::default, |u| {
                            u.selected_id = if u.selected_id.as_deref() == Some(id.as_str()) {
                                None
                            } else {
                                Some(id.clone())
                            };
                        });
                        if let Some(cb) = &on_sel_ring {
                            cb(sa, RadialBarSelectEvent { id, label, value }, tx);
                        }
                    } else {
                        st_dn.update(&sc_dn, &k_dn, RadialBarUiState::default, |u| {
                            u.selected_id = None;
                        });
                    }
                }
            }));

        if self.show_center_summary && !vis_items.is_empty() {
            let (summary_lbl, summary_val) = if let Some(fid) = focused
                && let Some((_, it, _)) = vis_items.iter().find(|(_, x, _)| x.id == fid)
            {
                (it.label.clone(), format_chart_number(it.value, self.decimals))
            } else {
                let vals: Vec<f64> = vis_items.iter().map(|(_, it, _)| it.value).collect();
                let sum: f64 = vals.iter().sum();
                let (def_lbl, num) = match self.center_mode {
                    RadialCenterMode::Average => (
                        if is_zh { "均值" } else { "Avg" },
                        sum / vals.len().max(1) as f64,
                    ),
                    RadialCenterMode::Max => (
                        if is_zh { "最高" } else { "Max" },
                        vals.iter().copied().fold(0.0_f64, f64::max),
                    ),
                    RadialCenterMode::Total => (if is_zh { "合计" } else { "Total" }, sum),
                };
                (
                    self.center_label.clone().unwrap_or_else(|| def_lbl.into()),
                    format_chart_number(num, self.decimals),
                )
            };
            let hole_d = (sz - count as f32 * step_px * 2.0 - 8.0).clamp(44.0, 96.0);
            rings = rings.child(
                col()
                    .key(format!("{}/center", self.key))
                    .pin(
                        Some((sz - hole_d) * 0.5),
                        Some((sz - hole_d) * 0.5),
                        None,
                        None,
                    )
                    .size(hole_d, hole_d)
                    .center()
                    .gap(1.0)
                    .inert()
                    .child(
                        text(summary_val)
                            .font(theme.font_tabular((hole_d * 0.28).clamp(12.0, 20.0)).lh(22.0))
                            .color(theme.color_text)
                            .truncate(),
                    )
                    .child(
                        text(summary_lbl)
                            .font(TextStyle::new(10.0, 500.0).lh(12.0))
                            .color(sec_fg)
                            .truncate(),
                    ),
            );
        }

        // Direct child of `rings` painted AFTER rings/center so nothing occludes the tooltip.
        let tip_content = ui
            .hovered_id
            .as_deref()
            .and_then(|hid| vis_items.iter().find(|(_, x, _)| x.id == hid))
            .map(|(_, it, c)| {
                let tx_px = place_tooltip_x(ui.hover_pos[0], sz, 138.0);
                let ty_px = (ui.hover_pos[1] - 46.0).clamp(4.0, (sz - 52.0).max(4.0));
                (
                    self.title.clone().unwrap_or_else(|| it.label.clone()),
                    vec![ChartTooltipRow::new(
                        it.label.clone(),
                        format_chart_number(it.value, self.decimals),
                        Some(*c),
                    )],
                    [tx_px, ty_px],
                )
            });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            rings = rings.child(tip);
        }

        let rings = self.parts.apply_part(RadialBarPart::Rings, rings, theme);

        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, RadialBarUiState::default, |u| {
                    u.selected_id = None;
                });
            }));

        if let Some(t) = self.title {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
            root = root.child(self.parts.apply_part(RadialBarPart::Header, hdr, theme));
        }

        root = root.child(row().w_full().center().child(rings));

        if self.show_legend && !self.items.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| ChartLegendEntry {
                    id: it.id.clone(),
                    label: it.label.clone(),
                    color: it.color.unwrap_or_else(|| ramp_color(i)),
                    visible: !ui.hidden_ids.contains(&it.id),
                    focused: focused == Some(it.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(it.id.as_str()),
                    suffix: Some(format_chart_number(it.value, self.decimals)),
                    marker: LegendMarkerKind::Circle,
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let items_leg = self.items.clone();
            let on_sel_leg = self.on_select;
            let legend = build_interactive_legend(
                &self.key,
                entries,
                theme,
                Rc::new(move |sa, id, next_vis, tx| {
                    st_t.update(&sc_t, &k_t, RadialBarUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id.clone());
                        }
                    });
                    if let (Some(cb), Some(it)) = (&on_sel_leg, items_leg.iter().find(|x| x.id == id)) {
                        cb(
                            sa,
                            RadialBarSelectEvent {
                                id: it.id.clone(),
                                label: it.label.clone(),
                                value: it.value,
                            },
                            tx,
                        );
                    }
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<RadialBarUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_id,
                        |u, v| u.hovered_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(RadialBarPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn box_iqr_and_radial_modes_build_cleanly() {
        let d = BoxDatum::new("A", 5.0, 10.0, 15.0, 22.0, 30.0).outliers(vec![40.0]);
        assert!((d.iqr() - 12.0).abs() < 1e-6);
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = BoxPlot::new("bx", vec![d.clone()]).title("Box").build(&cx);
            let _ = BoxPlot::new("bx-empty", vec![]).build(&cx);
            let _ = RadialBarChart::new(
                "rb",
                vec![RadialBarItem::new("a", "Rust", 90.0), RadialBarItem::new("b", "WGSL", 60.0)],
            )
            .center_mode(RadialCenterMode::Max)
            .build(&cx);
        }
    }
}
