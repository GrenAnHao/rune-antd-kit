//! Statistical [`BoxPlot`] (Min / Q1 / Median / Q3 / Max five-number summary + IQR + outliers +
//! crosshair + `on_select`) and concentric [`RadialBarChart`] (rounded `circular_arc` 4× RGSS
//! rings, center summary readout, and `on_select`). Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::circular_arc::{
    ArcCap, CircularArcSpec, build_circular_arc_ctx_animated,
};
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
    paint_annular_sector, paint_crosshair, paint_disc, paint_ring_stroke, update_hover_series,
};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, HighlightMode,
    chart_enter_progress, chart_hover_cb, render_gliding_tooltip_placed, resolve_state_token,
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
    pub group: Option<String>,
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
            group: None,
            min,
            q1,
            median,
            q3,
            max,
            outliers: Vec::new(),
            color: None,
        }
    }

    /// Assigns this datum to a named series group for grouped multi-series [`BoxPlot`].
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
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

/// Five-number summary box-and-whisker chart (`@ant-design/plots` `Box`) supporting
/// single-series, grouped multi-series, optional outlier suppression, and polar layout.
pub struct BoxPlot {
    key: String,
    title: Option<String>,
    data: Vec<BoxDatum>,
    height: f32,
    unit: String,
    decimals: usize,
    show_outliers: bool,
    polar: bool,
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
            show_outliers: true,
            polar: false,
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

    /// Shows or hides outlier dots beyond whisker bounds (default `true`).
    pub fn show_outliers(mut self, show: bool) -> Self {
        self.show_outliers = show;
        self
    }

    /// Renders box-and-whisker summaries radially around a polar coordinate grid.
    pub fn polar(mut self, polar: bool) -> Self {
        self.polar = polar;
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

        let show_outliers = self.show_outliers;
        let is_polar = self.polar;
        let has_groups = self.data.iter().any(|d| d.group.is_some());
        let mut categories: Vec<String> = Vec::new();
        let mut groups: Vec<String> = Vec::new();
        if has_groups {
            for d in &self.data {
                if !categories.iter().any(|c| c == &d.label) {
                    categories.push(d.label.clone());
                }
                let gname = d.group.as_deref().unwrap_or("Default");
                if !groups.iter().any(|g| g == gname) {
                    groups.push(gname.to_owned());
                }
            }
        } else {
            for d in &self.data {
                categories.push(d.label.clone());
            }
        }
        let n_cats = categories.len().max(1);
        let n_groups = groups.len().max(1);

        let (mut d_min, mut d_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for b in &self.data {
            d_min = d_min.min(b.min);
            d_max = d_max.max(b.max);
            if show_outliers {
                for &o in &b.outliers {
                    if o.is_finite() {
                        d_min = d_min.min(o);
                        d_max = d_max.max(o);
                    }
                }
            }
        }
        if !d_min.is_finite() || !d_max.is_finite() {
            d_min = 0.0;
            d_max = 100.0;
        }
        let (y_lo, y_hi, y_step) = compute_nice_bounds(d_min, d_max, false, 4);
        let y_span = (y_hi - y_lo).max(1e-6);

        let plot_w = if is_polar {
            self.height.max(240.0) + 56.0
        } else if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            500.0
        };
        let plot_h = if is_polar { plot_w } else { self.height };
        let pad_t = 14.0_f32;
        let pad_b = 10.0_f32;
        let hover_idx = ui.hover_idx.filter(|&i| i < categories.len());
        let selected_idx = ui.selected_idx.filter(|&i| i < categories.len());
        let active_idx = hover_idx.or(selected_idx);

        let draw_data = self.data.clone();
        let draw_cats = categories.clone();
        let draw_groups = groups.clone();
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
            let mut sh = Shape::with_capacity(draw_data.len() * 6 + 16);

            if is_polar {
                let cx_p = cw * 0.5;
                let cy_p = ch * 0.5;
                let outer_r = (cw.min(ch) * 0.36).max(48.0);
                let inner_r = (outer_r * 0.22).max(16.0);
                let to_r = |v: f64| {
                    inner_r
                        + (outer_r - inner_r) * ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32
                };
                // Concentric value rings
                let mut gv = y_lo;
                let mut guard = 0usize;
                while gv <= y_hi + y_step * 0.01 && guard < 12 {
                    let rr = to_r(gv);
                    sh = paint_ring_stroke(sh, cx_p, cy_p, rr, 1.0, split_c);
                    gv += y_step;
                    guard += 1;
                }
                let cat_sweep = TAU / n_cats as f32;
                for ci in 0..n_cats {
                    let a_mid = -FRAC_PI_2 + (ci as f32 + 0.5) * cat_sweep;
                    if hover_idx == Some(ci) || selected_idx == Some(ci) {
                        sh = paint_annular_sector(
                            sh,
                            [cx_p, cy_p],
                            inner_r,
                            outer_r,
                            a_mid - cat_sweep * 0.48,
                            a_mid + cat_sweep * 0.48,
                            if selected_idx == Some(ci) {
                                sel_bg_c
                            } else {
                                hover_band_c
                            },
                        );
                    }
                    sh = sh.segment(
                        [cx_p + a_mid.cos() * inner_r, cy_p + a_mid.sin() * inner_r],
                        [cx_p + a_mid.cos() * outer_r, cy_p + a_mid.sin() * outer_r],
                        1.0,
                        LineCap::Butt,
                        scale_alpha(split_c, 0.7),
                    );
                }
                let draw_item_polar = |mut s: Shape, b: &BoxDatum, a_center: f32, half_ang: f32, c: Color, alpha: f32, is_sel: bool| {
                    let r_min = to_r(b.min);
                    let r_q1 = to_r(b.q1);
                    let r_med = to_r(b.median);
                    let r_q3 = to_r(b.q3);
                    let r_max = to_r(b.max);
                    let (dx, dy) = (a_center.cos(), a_center.sin());
                    s = s.segment([cx_p + dx * r_max, cy_p + dy * r_max], [cx_p + dx * r_q3, cy_p + dy * r_q3], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                    s = s.segment([cx_p + dx * r_q1, cy_p + dy * r_q1], [cx_p + dx * r_min, cy_p + dy * r_min], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                    // Tangential caps
                    let cap_ha = half_ang * 0.52;
                    for rc in [r_min, r_max] {
                        s = s.segment(
                            [cx_p + (a_center - cap_ha).cos() * rc, cy_p + (a_center - cap_ha).sin() * rc],
                            [cx_p + (a_center + cap_ha).cos() * rc, cy_p + (a_center + cap_ha).sin() * rc],
                            1.6,
                            LineCap::Round,
                            scale_alpha(c, alpha),
                        );
                    }
                    // IQR annular box
                    s = paint_annular_sector(
                        s,
                        [cx_p, cy_p],
                        r_q1.min(r_q3),
                        r_q1.max(r_q3).max(r_q1.min(r_q3) + 2.0),
                        a_center - half_ang,
                        a_center + half_ang,
                        scale_alpha(c, 0.36 * alpha),
                    );
                    let box_stroke = if is_sel { primary_c } else { scale_alpha(c, alpha) };
                    let a0 = a_center - half_ang;
                    let a1 = a_center + half_ang;
                    s = s.segment(
                        [cx_p + a0.cos() * r_q1, cy_p + a0.sin() * r_q1],
                        [cx_p + a0.cos() * r_q3, cy_p + a0.sin() * r_q3],
                        1.4,
                        LineCap::Butt,
                        box_stroke,
                    );
                    s = s.segment(
                        [cx_p + a1.cos() * r_q1, cy_p + a1.sin() * r_q1],
                        [cx_p + a1.cos() * r_q3, cy_p + a1.sin() * r_q3],
                        1.4,
                        LineCap::Butt,
                        box_stroke,
                    );
                    // High-contrast median arc
                    s = s.segment(
                        [cx_p + a0.cos() * r_med, cy_p + a0.sin() * r_med],
                        [cx_p + a1.cos() * r_med, cy_p + a1.sin() * r_med],
                        2.3,
                        LineCap::Round,
                        scale_alpha(text_c, alpha),
                    );
                    if show_outliers {
                        for &ov in &b.outliers {
                            if ov.is_finite() {
                                let ro = to_r(ov);
                                let ox = cx_p + dx * ro;
                                let oy = cy_p + dy * ro;
                                s = paint_disc(s, ox, oy, 3.2, bg);
                                s = paint_ring_stroke(s, ox, oy, 3.2, 1.3, scale_alpha(c, alpha));
                            }
                        }
                    }
                    s
                };
                if has_groups {
                    for b in &draw_data {
                        let ci = draw_cats.iter().position(|c| c == &b.label).unwrap_or(0);
                        let gname = b.group.as_deref().unwrap_or("Default");
                        let gi = draw_groups.iter().position(|g| g == gname).unwrap_or(0);
                        let slot_ang = cat_sweep * 0.72 / n_groups as f32;
                        let a_start = -FRAC_PI_2 + ci as f32 * cat_sweep + cat_sweep * 0.14;
                        let a_c = a_start + (gi as f32 + 0.5) * slot_ang;
                        let c = b.color.unwrap_or(palette[gi % palette.len()]);
                        let tok = resolve_state_token(
                            selected_idx == Some(ci),
                            selected_idx.is_some(),
                            hover_idx == Some(ci),
                            hover_idx.is_some(),
                            hl_mode,
                        );
                        sh = draw_item_polar(sh, b, a_c, (slot_ang * 0.36).clamp(0.03, 0.22), c, tok.opacity(&state_style), selected_idx == Some(ci));
                    }
                } else {
                    for (i, b) in draw_data.iter().enumerate() {
                        let a_c = -FRAC_PI_2 + (i as f32 + 0.5) * cat_sweep;
                        let c = b.color.unwrap_or(palette[i % palette.len()]);
                        let tok = resolve_state_token(
                            selected_idx == Some(i),
                            selected_idx.is_some(),
                            hover_idx == Some(i),
                            hover_idx.is_some(),
                            hl_mode,
                        );
                        sh = draw_item_polar(sh, b, a_c, (cat_sweep * 0.24).clamp(0.05, 0.24), c, tok.opacity(&state_style), selected_idx == Some(i));
                    }
                }
                return sh;
            }

            let inner_h = (ch - pad_t - pad_b).max(24.0);
            let to_y =
                |v: f64| pad_t + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
            let slot_w = cw / n_cats as f32;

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

            if !has_groups
                && let Some(ai) = active_idx
                && let Some(b) = draw_data.get(ai)
            {
                let cx_b = (ai as f32 + 0.5) * slot_w;
                let ym = to_y(b.median);
                sh = paint_crosshair(sh, Some(cx_b), Some(ym), [0.0, pad_t, cw, inner_h], cross_c);
            }

            let paint_one_box = |mut s: Shape, b: &BoxDatum, cx_b: f32, box_w: f32, c: Color, alpha: f32, is_sel: bool| {
                let cap_w = box_w * 0.56;
                let y_min = to_y(b.min);
                let y_q1 = to_y(b.q1);
                let y_med = to_y(b.median);
                let y_q3 = to_y(b.q3);
                let y_max = to_y(b.max);
                s = s.segment([cx_b, y_max], [cx_b, y_q3], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                s = s.segment([cx_b, y_q1], [cx_b, y_min], 1.5, LineCap::Butt, scale_alpha(c, alpha));
                s = s.segment([cx_b - cap_w * 0.5, y_max], [cx_b + cap_w * 0.5, y_max], 1.6, LineCap::Round, scale_alpha(c, alpha));
                s = s.segment([cx_b - cap_w * 0.5, y_min], [cx_b + cap_w * 0.5, y_min], 1.6, LineCap::Round, scale_alpha(c, alpha));
                let box_top = y_q3.min(y_q1);
                let box_h = (y_q1 - y_q3).abs().max(2.0);
                s = s.rounded_rect([cx_b - box_w * 0.5, box_top, box_w, box_h], 3.0, scale_alpha(c, 0.30 * alpha));
                s = s.stroke_with(
                    vec![
                        [cx_b - box_w * 0.5, box_top],
                        [cx_b + box_w * 0.5, box_top],
                        [cx_b + box_w * 0.5, box_top + box_h],
                        [cx_b - box_w * 0.5, box_top + box_h],
                    ],
                    true,
                    if is_sel { 2.2 } else { 1.6 },
                    LineCap::Butt,
                    if is_sel { primary_c } else { scale_alpha(c, alpha) },
                );
                s = s.segment(
                    [cx_b - box_w * 0.5, y_med],
                    [cx_b + box_w * 0.5, y_med],
                    2.2,
                    LineCap::Butt,
                    scale_alpha(text_c, alpha),
                );
                if show_outliers {
                    for &ov in &b.outliers {
                        if ov.is_finite() {
                            let oy = to_y(ov);
                            s = paint_disc(s, cx_b, oy, 3.5, bg);
                            s = paint_ring_stroke(s, cx_b, oy, 3.5, 1.4, scale_alpha(c, alpha));
                        }
                    }
                }
                s
            };

            if has_groups {
                let cluster_w = slot_w * 0.78;
                let sub_w = cluster_w / n_groups as f32;
                let box_w = (sub_w * 0.68).clamp(8.0, 28.0);
                for b in &draw_data {
                    let ci = draw_cats.iter().position(|c| c == &b.label).unwrap_or(0);
                    let gname = b.group.as_deref().unwrap_or("Default");
                    let gi = draw_groups.iter().position(|g| g == gname).unwrap_or(0);
                    let start_x = ci as f32 * slot_w + (slot_w - cluster_w) * 0.5;
                    let cx_b = start_x + (gi as f32 + 0.5) * sub_w;
                    let c = b.color.unwrap_or(palette[gi % palette.len()]);
                    let tok = resolve_state_token(
                        selected_idx == Some(ci),
                        selected_idx.is_some(),
                        hover_idx == Some(ci),
                        hover_idx.is_some(),
                        hl_mode,
                    );
                    sh = paint_one_box(sh, b, cx_b, box_w, c, tok.opacity(&state_style), selected_idx == Some(ci));
                }
            } else {
                let box_w = (slot_w * 0.44).clamp(14.0, 44.0);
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
                    sh = paint_one_box(sh, b, cx_b, box_w, c, tok.opacity(&state_style), selected_idx == Some(i));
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
        let cats_mv = categories.clone();
        let cats_dn = categories.clone();
        let on_sel_cb = self.on_select;
        let on_hov_mv = self.on_hover;
        let cat_len = categories.len();

        let hit_cat = move |x: f32, y: f32, w: f32, h: f32| -> Option<usize> {
            if cat_len == 0 {
                return None;
            }
            if is_polar {
                let dx = x - w * 0.5;
                let dy = y - h * 0.5;
                let r = dx.hypot(dy);
                let max_r = (w.min(h) * 0.36).max(48.0) + 18.0;
                if r < 8.0 || r > max_r {
                    return None;
                }
                let mut a = dy.atan2(dx) + FRAC_PI_2;
                if a < 0.0 {
                    a += TAU;
                }
                Some(((a / (TAU / cat_len as f32)).floor() as usize).min(cat_len - 1))
            } else {
                Some(
                    ((x / w.max(1.0)) * cat_len as f32)
                        .floor()
                        .clamp(0.0, (cat_len - 1) as f32) as usize,
                )
            }
        };

        let mut plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_rounded(0.0)
            .cursor(Cursor::Pointer)
            .on_layout_any(move |rect, _| {
                if !is_polar {
                    let prev = st_lay
                        .get::<BoxUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default()
                        .measured_w;
                    if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                        st_lay.update(&sc_lay, &k_lay, BoxUiState::default, |u| {
                            u.measured_w = rect[2];
                        });
                    }
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let next = hit_cat(ev.x, ev.y, ev.w, ev.h);
                    let cur = st_mv
                        .get::<BoxUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed = cur.hover_idx != next;
                    let moved = next.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if changed || moved {
                        st_mv.update(&sc_mv, &k_mv, BoxUiState::default, |u| {
                            u.hover_idx = next;
                            u.hover_pos = [ev.x, ev.y];
                        });
                        if changed && let Some(ref cb) = on_hov_mv {
                            let ev_out = next.and_then(|idx| {
                                let cat = cats_mv.get(idx)?;
                                let med = data_mv
                                    .iter()
                                    .find(|d| &d.label == cat)
                                    .map(|d| d.median);
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: None,
                                    category: cat.clone(),
                                    index: idx,
                                    value: med,
                                })
                            });
                            cb(sa, ev_out, tx);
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
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 && cat_len > 0 {
                    let idx_opt = hit_cat(d.x, d.y, d.w, d.h);
                    st_dn.update(&sc_dn, &k_dn, BoxUiState::default, |u| {
                        u.selected_idx = if u.selected_idx == idx_opt {
                            None
                        } else {
                            idx_opt
                        };
                    });
                    if let (Some(cb), Some(idx)) = (&on_sel_cb, idx_opt)
                        && let Some(cat) = cats_dn.get(idx)
                        && let Some(b) = data_dn.iter().find(|x| &x.label == cat)
                    {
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

        if is_polar {
            let outer_r = (plot_w.min(plot_h) * 0.36).max(48.0);
            let cat_sweep = TAU / n_cats as f32;
            for (ci, lbl) in categories.iter().enumerate() {
                let a = -FRAC_PI_2 + (ci as f32 + 0.5) * cat_sweep;
                let lx = plot_w * 0.5 + a.cos() * (outer_r + 18.0) - 24.0;
                let ly = plot_h * 0.5 + a.sin() * (outer_r + 18.0) - 7.0;
                plot_clipped = plot_clipped.child(
                    el().pin(
                        Some(lx.clamp(2.0, (plot_w - 50.0).max(2.0))),
                        Some(ly.clamp(2.0, (plot_h - 16.0).max(2.0))),
                        None,
                        None,
                    )
                    .w(48.0)
                    .h(14.0)
                    .center()
                    .inert()
                    .child(
                        text(lbl.clone())
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(if active_idx == Some(ci) {
                                theme.color_text
                            } else {
                                sec_fg
                            })
                            .truncate(),
                    ),
                );
            }
        }

        let tip_content = active_idx
            .and_then(|hi| categories.get(hi).map(|c| (hi, c)))
            .and_then(|(hi, cat)| {
                let anchor = if hover_idx.is_some() {
                    ui.hover_pos
                } else if is_polar {
                    let a = -FRAC_PI_2 + (hi as f32 + 0.5) * (TAU / n_cats as f32);
                    let r = plot_w.min(plot_h) * 0.24;
                    [plot_w * 0.5 + a.cos() * r, plot_h * 0.5 + a.sin() * r]
                } else {
                    let slot_w = plot_w / n_cats as f32;
                    [(hi as f32 + 0.5) * slot_w, plot_h * 0.35]
                };
                if has_groups {
                    let rows: Vec<ChartTooltipRow> = self
                        .data
                        .iter()
                        .filter(|d| &d.label == cat)
                        .map(|b| {
                            let gname = b.group.as_deref().unwrap_or("Default");
                            let gi = groups.iter().position(|g| g == gname).unwrap_or(0);
                            let c = b.color.unwrap_or(palette[gi % palette.len()]);
                            ChartTooltipRow::new(
                                gname.to_owned(),
                                format!(
                                    "{} (IQR {})",
                                    format_chart_number(b.median, self.decimals),
                                    format_chart_number(b.iqr(), self.decimals)
                                ),
                                Some(c),
                            )
                        })
                        .collect();
                    Some((cat.clone(), rows, anchor))
                } else {
                    let b = self.data.get(hi)?;
                    let c = b.color.unwrap_or(palette[hi % palette.len()]);
                    let mut rows = vec![
                        ChartTooltipRow::new("Max", format!("{}{}", format_chart_number(b.max, self.decimals), self.unit), Some(c)),
                        ChartTooltipRow::new("Q3", format!("{}{}", format_chart_number(b.q3, self.decimals), self.unit), None),
                        ChartTooltipRow::new(loc.median.clone(), format!("{}{}", format_chart_number(b.median, self.decimals), self.unit), None),
                        ChartTooltipRow::new("IQR", format!("{}{}", format_chart_number(b.iqr(), self.decimals), self.unit), None),
                        ChartTooltipRow::new("Q1", format!("{}{}", format_chart_number(b.q1, self.decimals), self.unit), None),
                        ChartTooltipRow::new("Min", format!("{}{}", format_chart_number(b.min, self.decimals), self.unit), None),
                    ];
                    if show_outliers && !b.outliers.is_empty() {
                        rows.push(ChartTooltipRow::new(
                            if is_zh { "异常值" } else { "Outliers" },
                            format!("{}", b.outliers.len()),
                            None,
                        ));
                    }
                    Some((b.label.clone(), rows, anchor))
                }
            });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
        let tip = self.parts.apply_part(BoxPlotPart::Tooltip, tip, theme);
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

        let plot = self.parts.apply_part(BoxPlotPart::Plot, plot_host, theme);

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

        let x_cats = row().w_full().pl(44.0).children(categories.iter().map(|lbl| {
            el().grow(1.0).min_w(0.0).center().child(
                text(lbl.clone())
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

        if is_polar {
            root = root.child(row().w_full().center().child(plot));
        } else {
            root = root
                .child(row().w_full().min_w(0.0).child(y_col).child(plot))
                .child(x_cats);
        }
        if has_groups {
            let leg = row().w_full().flex_wrap().gap(10.0).center_y().children(
                groups.iter().enumerate().map(|(gi, g)| {
                    row().gap(5.0).center_y().child(
                        el().size(8.0, 8.0)
                            .radius(2.0)
                            .fill(palette[gi % palette.len()]),
                    )
                    .child(
                        text(g.clone())
                            .font(TextStyle::new(11.0, 500.0).lh(14.0))
                            .color(sec_fg),
                    )
                }),
            );
            root = root.child(leg);
        }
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

/// Visual ring layout mode for [`RadialBarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadialBarMode {
    #[default]
    Standard,
    /// Single bold outer ring stacking all items sequentially end-to-end.
    Stacked,
    /// Concentric 270° grouped rings with compact paired track spacing.
    Grouped,
    /// Apple Watch style full 360° rounded-cap rings with tinted recessed tracks.
    ActivityRing,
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
    mode: RadialBarMode,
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
            mode: RadialBarMode::Standard,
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

    /// Configures ring layout mode (`Standard`, `Stacked`, `Grouped`, `ActivityRing`).
    pub fn mode(mut self, mode: RadialBarMode) -> Self {
        self.mode = mode;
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
        let active_mode = self.mode;
        let step_px = match active_mode {
            RadialBarMode::Grouped => ((sz * 0.30) / count as f32).clamp(9.0, 14.5),
            RadialBarMode::ActivityRing => ((sz * 0.34) / count as f32).clamp(13.0, 22.0),
            RadialBarMode::Stacked => 14.0,
            RadialBarMode::Standard => ((sz * 0.30) / count as f32).clamp(11.0, 18.0),
        };
        let stroke_w = match active_mode {
            RadialBarMode::ActivityRing => (step_px * 0.74).clamp(8.0, 16.0),
            RadialBarMode::Stacked => (sz * 0.14).clamp(16.0, 28.0),
            _ => (step_px * 0.62).clamp(6.0, 12.0),
        };
        let sweep_rad = match active_mode {
            RadialBarMode::ActivityRing | RadialBarMode::Stacked => TAU,
            RadialBarMode::Standard | RadialBarMode::Grouped => TAU * 0.75,
        };
        let start_rad = -FRAC_PI_2;

        let mut rings = el()
            .key(format!("{}/rings", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .cursor(Cursor::Pointer);

        let mut rings_visual = el()
            .key(format!("{}/rings-visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        if active_mode == RadialBarMode::Stacked {
            let sum_v: f64 = vis_items.iter().map(|(_, it, _)| it.value).sum::<f64>().max(1e-6);
            let outer_r = sz * 0.46;
            let inner_r = (outer_r - stroke_w).max(20.0);
            let stack_items: Vec<(String, f64, Color, f32)> = vis_items
                .iter()
                .map(|(_, it, c)| {
                    let tok = resolve_state_token(
                        selected_id == Some(it.id.as_str()),
                        selected_id.is_some(),
                        hovered_id == Some(it.id.as_str()),
                        hovered_id.is_some(),
                        hl_mode,
                    );
                    (it.id.clone(), it.value, *c, tok.opacity(&state_style))
                })
                .collect();
            let stacked_track = canvas_with(move |csz: [f32; 2], _sc: f32| {
                let c = csz[0].min(csz[1]) * 0.5;
                paint_annular_sector(Shape::with_capacity(1), [c, c], inner_r, outer_r, 0.0, TAU, track_c)
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            let stacked_segments = canvas_with(move |csz: [f32; 2], _sc: f32| {
                let c = csz[0].min(csz[1]) * 0.5;
                let mut sh = Shape::with_capacity(stack_items.len() * 2 + 2);
                let mut cursor = -FRAC_PI_2;
                for (_, val, col_c, alpha) in &stack_items {
                    let sw = ((*val / sum_v) as f32) * TAU;
                    if sw < 0.005 {
                        continue;
                    }
                    sh = paint_annular_sector(
                        sh,
                        [c, c],
                        inner_r,
                        outer_r,
                        cursor,
                        cursor + sw,
                        scale_alpha(*col_c, *alpha),
                    );
                    if stack_items.len() > 1 {
                        sh = sh.segment(
                            [c + cursor.cos() * (inner_r - 1.0), c + cursor.sin() * (inner_r - 1.0)],
                            [c + cursor.cos() * (outer_r + 1.0), c + cursor.sin() * (outer_r + 1.0)],
                            1.8,
                            LineCap::Butt,
                            bg,
                        );
                    }
                    cursor += sw;
                }
                sh
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
            rings = rings.child(stacked_track).child(enter.wrap_sector_plot(
                cx,
                &self.key,
                stacked_segments,
                bg,
                -FRAC_PI_2,
                TAU,
            ));
        } else {
            let mut labels_layer = el()
                .key(format!("{}/labels", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert();
            for (rank, &(_, item, c)) in vis_items.iter().enumerate() {
                let pair_gap = if active_mode == RadialBarMode::Grouped {
                    (rank / 2) as f32 * 4.0
                } else {
                    0.0
                };
                let ring_sz = (sz - rank as f32 * step_px * 2.0 - pair_gap * 2.0).max(52.0);
                let offset = (sz - ring_sz) * 0.5;
                let eff_sw = stroke_w.min(ring_sz * 0.24);
                let frac = (item.value / max_v).clamp(0.0, 1.0) as f32;
                let tok = resolve_state_token(
                    selected_id == Some(item.id.as_str()),
                    selected_id.is_some(),
                    hovered_id == Some(item.id.as_str()),
                    hovered_id.is_some(),
                    hl_mode,
                );
                let alpha = tok.opacity(&state_style);
                let ring_track = if active_mode == RadialBarMode::ActivityRing {
                    Color {
                        a: 1.0,
                        ..mix(c, bg, if theme.dark { 0.22 } else { 0.14 })
                    }
                } else {
                    track_c
                };
                let arc = build_circular_arc_ctx_animated(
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
                        trail_color: ring_track,
                        active_color: scale_alpha(c, alpha),
                        success_color: theme.success.base,
                        gradient_stops: None,
                    },
                    enter.shader_progress_binding(),
                );
                rings_visual = rings_visual.child(
                    el().key(format!("{}/arc-{}", self.key, item.id))
                        .pin(Some(offset), Some(offset), None, None)
                        .size(ring_sz, ring_sz)
                        .inert()
                        .child(arc),
                );

                // Omit overlapping 12-o'clock labels in full-360° ActivityRing mode.
                if active_mode != RadialBarMode::ActivityRing {
                    let ring_r = (ring_sz * 0.5 - eff_sw * 0.5 - 1.0).max(16.0);
                    let lbl_w = (sz * 0.42).clamp(48.0, 88.0);
                    let lbl_x = (sz * 0.5 - lbl_w - 9.0).max(2.0);
                    let lbl_y = (sz * 0.5 - ring_r - 6.5).clamp(0.0, (sz - 14.0).max(0.0));
                    let is_act = focused == Some(item.id.as_str());
                    labels_layer = labels_layer.child(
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
            }
            let enter_reveal = el()
                .key(format!("{}/enter-reveal", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(rings_visual);
            rings = rings.child(enter_reveal).child(labels_layer);
        }

        // Hover & click ring band hit-testing -> highlight + floating tooltip / select
        let hit_items: Vec<(String, String, f64, Color)> = vis_items
            .iter()
            .map(|(_, it, c)| (it.id.clone(), it.label.clone(), it.value, *c))
            .collect();
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let on_sel_ring = self.on_select.clone();
        let stacked_hit_sum: f64 = vis_items.iter().map(|(_, it, _)| it.value).sum::<f64>().max(1e-6);
        let stacked_hit_items = hit_items.clone();
        let stacked_hit_dn = hit_items.clone();
        let hit_radial_id = move |x: f32, y: f32, w: f32, h: f32, list: &[(String, String, f64, Color)]| -> Option<usize> {
            let dx = x - w * 0.5;
            let dy = y - h * 0.5;
            let dist = dx.hypot(dy);
            let outer_r = w.min(h) * 0.5;
            if active_mode == RadialBarMode::Stacked {
                if dist < (outer_r * 0.92 - stroke_w - 8.0).max(8.0) || dist > outer_r + 6.0 {
                    return None;
                }
                let mut a = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
                for (i, (_, _, val, _)) in list.iter().enumerate() {
                    let sw = ((*val / stacked_hit_sum) as f32) * TAU;
                    if a <= sw + 1e-4 {
                        return Some(i);
                    }
                    a -= sw;
                }
                None
            } else {
                let rank_f = (outer_r - dist) / step_px;
                if rank_f >= 0.0 && (rank_f as usize) < list.len() {
                    Some(rank_f as usize)
                } else {
                    None
                }
            }
        };
        rings = rings
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let next = hit_radial_id(ev.x, ev.y, ev.w, ev.h, &stacked_hit_items)
                        .map(|i| stacked_hit_items[i].0.clone());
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
                    if let Some(idx) = hit_radial_id(d.x, d.y, d.w, d.h, &stacked_hit_dn) {
                        let (id, label, value, _) = stacked_hit_dn[idx].clone();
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

        // Always-mounted unclipped gliding tooltip placed OUTSIDE rings clip.
        let tip_content = ui
            .hovered_id
            .as_deref()
            .and_then(|hid| vis_items.iter().find(|(_, x, _)| x.id == hid))
            .map(|(_, it, c)| {
                (
                    self.title.clone().unwrap_or_else(|| it.label.clone()),
                    vec![ChartTooltipRow::new(
                        it.label.clone(),
                        format_chart_number(it.value, self.decimals),
                        Some(*c),
                    )],
                    ui.hover_pos,
                )
            });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [sz, sz]);
        let rings_host = el()
            .size(sz, sz)
            .shrink_by(0.0)
            .child(rings)
            .child(tip);

        let rings = self.parts.apply_part(RadialBarPart::Rings, rings_host, theme);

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
            let _ = RadialBarChart::new(
                "rb-act",
                vec![RadialBarItem::new("m", "Move", 82.0), RadialBarItem::new("e", "Exercise", 65.0), RadialBarItem::new("s", "Stand", 95.0)],
            )
            .mode(RadialBarMode::ActivityRing)
            .build(&cx);
            let _ = RadialBarChart::new(
                "rb-stk",
                vec![RadialBarItem::new("a", "A", 40.0), RadialBarItem::new("b", "B", 60.0)],
            )
            .mode(RadialBarMode::Stacked)
            .build(&cx);
            let _ = BoxPlot::new(
                "bx-grp-polar",
                vec![
                    BoxDatum::new("Q1", 5.0, 10.0, 15.0, 22.0, 30.0).group("Prod").outliers(vec![38.0]),
                    BoxDatum::new("Q1", 4.0, 9.0, 13.0, 19.0, 26.0).group("Stage"),
                    BoxDatum::new("Q2", 6.0, 12.0, 18.0, 25.0, 34.0).group("Prod"),
                    BoxDatum::new("Q2", 5.0, 11.0, 16.0, 22.0, 28.0).group("Stage"),
                ],
            )
            .polar(true)
            .show_outliers(false)
            .build(&cx);
        }
    }
}
