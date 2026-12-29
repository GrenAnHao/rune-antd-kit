//! Nightingale Rose chart ([`RoseChart`]): equal-angle unequal-radius polar wedges rendered 1:1
//! via `canvas_with` supporting grouped & stacked multi-series layouts, configurable
//! `inner_ratio`, crisp 1px background separators, legend toggle & focus, click selection
//! (`on_select`), and polar hover tooltip. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, paint_annular_sector, paint_ring_stroke, update_hover_series,
};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, HighlightMode,
    chart_enter_progress, chart_hover_cb, render_gliding_tooltip_placed, resolve_state_token,
    sync_chart_live_vec2,
};
use super::theme::{
    chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Multi-series layout mode for [`RoseChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoseLayoutMode {
    #[default]
    Grouped,
    Stacked,
}

/// One radial series plotted by [`RoseChart`].
#[derive(Clone, Debug)]
pub struct RoseSeries {
    pub id: String,
    pub label: String,
    pub values: Vec<f64>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl RoseSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values,
            color: None,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Payload emitted when a wedge is clicked inside [`RoseChart`].
#[derive(Clone, Debug)]
pub struct RoseSelectEvent {
    pub series_id: Option<String>,
    pub category: String,
    pub category_index: usize,
    pub value: f64,
}

/// Type-erased selection handler for [`RoseChart`].
pub type RoseSelectFn = Rc<dyn Fn(StateAccess<'_>, RoseSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Debug, Default)]
struct RoseUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    mode_override: Option<RoseLayoutMode>,
    hover_cat: Option<usize>,
    selected_cat: Option<usize>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    hover_pos: [f32; 2],
}

/// Semantic sub-parts exposed by [`RoseChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RosePart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

fn sector_polygon(cx: f32, cy: f32, r0: f32, r1: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let steps = (((a1 - a0).abs() / 0.06).ceil() as usize).clamp(4, 96);
    let mut pts = Vec::with_capacity(if r0 > 0.5 { steps * 2 + 2 } else { steps + 2 });
    if r0 <= 0.5 {
        pts.push([cx, cy]);
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
    } else {
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
        for i in (0..=steps).rev() {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r0, cy + a.sin() * r0]);
        }
    }
    pts
}

#[allow(clippy::too_many_arguments)]
fn paint_rose_wedge(
    mut shape: Shape,
    center: [f32; 2],
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
    fill: Color,
    stroke_w: f32,
    stroke_c: Color,
) -> Shape {
    if (a1 - a0).abs() >= TAU - 1e-3 && r0 > 0.5 {
        shape = paint_annular_sector(shape, center, r0, r1, a0, a1, fill);
        shape = paint_ring_stroke(shape, center[0], center[1], r1, stroke_w, stroke_c);
        paint_ring_stroke(shape, center[0], center[1], r0, stroke_w, stroke_c)
    } else {
        let poly = sector_polygon(center[0], center[1], r0, r1, a0, a1);
        shape = shape.fill(poly.clone(), fill);
        shape.stroke_with(poly, true, stroke_w, LineCap::Round, stroke_c)
    }
}

fn hit_rose_category(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    inner_ratio: f32,
    outer_factor: f32,
    n_cats: usize,
) -> Option<usize> {
    if n_cats == 0 {
        return None;
    }
    let dx = x - w * 0.5;
    let dy = y - h * 0.5;
    let outer_r = w.min(h).max(80.0) * outer_factor;
    let inner_r = outer_r * inner_ratio;
    let r = dx.hypot(dy);
    if r >= inner_r && r <= outer_r + 14.0 {
        let mut a = dy.atan2(dx) + FRAC_PI_2;
        if a < 0.0 {
            a += TAU;
        }
        let cat_sweep = TAU / n_cats as f32;
        Some(((a / cat_sweep).floor() as usize).min(n_cats - 1))
    } else {
        None
    }
}

/// Nightingale Rose polar chart (`@ant-design/plots` `Rose`) with grouped/stacked support
/// and optional compass wind-rose direction ring (`N/NE/E/SE/S/SW/W/NW`).
pub struct RoseChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    series: Vec<RoseSeries>,
    size: f32,
    inner_ratio: f32,
    wind_rose: bool,
    mode: Option<RoseLayoutMode>,
    default_mode: RoseLayoutMode,
    show_mode_toggle: bool,
    show_legend: bool,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    on_select: Option<RoseSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<RosePart>,
}

impl RoseChart {
    pub fn new(key: impl Into<String>, categories: Vec<String>, series: Vec<RoseSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            categories,
            series,
            size: 224.0,
            inner_ratio: 0.18,
            wind_rose: false,
            mode: None,
            default_mode: RoseLayoutMode::Grouped,
            show_mode_toggle: false,
            show_legend: true,
            decimals: 0,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::sector_in(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(140.0, 380.0);
        self
    }

    pub fn inner_ratio(mut self, ratio: f32) -> Self {
        self.inner_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 0.55)
        } else {
            0.18
        };
        self
    }

    /// Renders an outer compass direction ring (`N / NE / E / SE / S / SW / W / NW`) with ticks.
    pub fn wind_rose(mut self, enabled: bool) -> Self {
        self.wind_rose = enabled;
        self
    }

    pub fn mode(mut self, mode: RoseLayoutMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: RoseLayoutMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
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

    pub fn default_selected(mut self, key: impl Into<String>) -> Self {
        self.default_selected = Some(key.into());
        self
    }

    pub fn default_tooltip(mut self, index: usize) -> Self {
        self.default_tooltip = Some(index);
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
        f: impl Fn(&mut S, RoseSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RosePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<RoseUiState>(&scope, &self.key)
            .unwrap_or_default();

        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                ui.selected_cat = self
                    .categories
                    .iter()
                    .enumerate()
                    .find(|(i, c)| *c == def_sel || i.to_string() == *def_sel)
                    .map(|(i, _)| i);
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }

        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let pull_anim = ChartAnimate::fade_in()
            .enabled(self.animate.enabled)
            .update_duration_ms(220)
            .respect_reduced_motion(self.animate.respect_reduced_motion);
        let hl_mode = self.interaction.effective_highlight();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_mode = self.mode.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let focused = ui.hovered_series_id.as_deref();

        let n_cats = self.categories.len().max(1);
        let vis_series: Vec<(usize, RoseSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&s.id))
            .map(|(i, s)| (i, s.clone(), s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let single_series = self.series.len() == 1;

        let max_v = match active_mode {
            RoseLayoutMode::Grouped => vis_series
                .iter()
                .flat_map(|(_, s, _)| s.values.iter().copied())
                .filter(|v| v.is_finite())
                .fold(0.0_f64, f64::max)
                .max(1.0),
            RoseLayoutMode::Stacked => (0..n_cats)
                .map(|ci| {
                    vis_series
                        .iter()
                        .filter_map(|(_, s, _)| s.values.get(ci).copied())
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .sum::<f64>()
                })
                .fold(0.0_f64, f64::max)
                .max(1.0),
        };

        let is_wind = self.wind_rose;
        let canvas_sz = self.size + if is_wind { 76.0 } else { 48.0 };
        let outer_factor = if is_wind { 0.35 } else { 0.41 };
        let center = canvas_sz * 0.5;
        let outer_r = canvas_sz * outer_factor;
        let inner_r_ratio = self.inner_ratio;
        let cat_sweep = TAU / n_cats as f32;
        let hover_cat = ui.hover_cat.filter(|&i| i < self.categories.len());
        let selected_cat = ui.selected_cat.filter(|&i| i < self.categories.len());
        let has_hover = hover_cat.is_some();
        let has_sel = selected_cat.is_some();
        let active_cat = hover_cat.or(selected_cat);

        let split_c = theme.color_split;
        let compass_major_c = sec_fg;
        let sel_outline_c = theme.primary.base;
        let focus_owned = ui.hovered_series_id.clone();

        let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let cx_p = cw * 0.5;
            let cy_p = ch * 0.5;
            let r_out = cw.min(ch).max(80.0) * outer_factor;
            let r_in = r_out * inner_r_ratio;
            let mut shape = Shape::with_capacity(if is_wind { 36 } else { 4 });
            for k in 1..=3 {
                let rr = r_in + (r_out - r_in) * (k as f32 / 3.0);
                shape = paint_ring_stroke(shape, cx_p, cy_p, rr, 1.0, split_c);
            }
            if is_wind {
                let ring_r = r_out + 6.0;
                shape = paint_ring_stroke(shape, cx_p, cy_p, ring_r, 1.2, compass_major_c);
                for k in 0..16 {
                    let a = -FRAC_PI_2 + TAU * (k as f32 / 16.0);
                    let is_cardinal = k % 4 == 0;
                    let is_major = k % 2 == 0;
                    if is_cardinal {
                        shape = shape.segment(
                            [cx_p + a.cos() * r_in, cy_p + a.sin() * r_in],
                            [cx_p + a.cos() * r_out, cy_p + a.sin() * r_out],
                            1.0,
                            LineCap::Butt,
                            scale_alpha(compass_major_c, 0.35),
                        );
                    }
                    let tick_len = if is_cardinal {
                        7.0
                    } else if is_major {
                        5.0
                    } else {
                        3.0
                    };
                    shape = shape.segment(
                        [cx_p + a.cos() * ring_r, cy_p + a.sin() * ring_r],
                        [cx_p + a.cos() * (ring_r + tick_len), cy_p + a.sin() * (ring_r + tick_len)],
                        if is_major { 1.4 } else { 1.0 },
                        LineCap::Round,
                        if is_major { compass_major_c } else { split_c },
                    );
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let mut visual_layer = el()
            .key(format!("{}/visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        for ci in 0..self.categories.len() {
            let a0 = -FRAC_PI_2 + ci as f32 * cat_sweep;
            let mid_rad = a0 + cat_sweep * 0.5;
            let is_hov_cat = hover_cat == Some(ci);
            let is_sel_cat = selected_cat == Some(ci);
            let pull = if is_sel_cat && is_hov_cat {
                8.5_f32
            } else if is_sel_cat || is_hov_cat {
                6.0_f32
            } else {
                0.0_f32
            };
            let pull_off = sync_chart_live_vec2(
                cx,
                &format!("{}/cat-pull-{ci}", self.key),
                [mid_rad.cos() * pull, mid_rad.sin() * pull],
                &pull_anim,
            );
            let cat_tok = resolve_state_token(is_sel_cat, has_sel, is_hov_cat, has_hover, hl_mode);
            let cat_op = cat_tok.opacity(&self.interaction.state_style);
            let cat_series = vis_series.clone();
            let focus_c = focus_owned.clone();
            let cat_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let cx_p = cw * 0.5;
                let cy_p = ch * 0.5;
                let r_out = cw.min(ch).max(80.0) * outer_factor;
                let r_in = r_out * inner_r_ratio;
                let mut shape = Shape::with_capacity(cat_series.len() * 2 + 2);
                match active_mode {
                    RoseLayoutMode::Grouped => {
                        let ns = cat_series.len().max(1);
                        let sub_sweep = cat_sweep / ns as f32;
                        for (si, (_, s, sc)) in cat_series.iter().enumerate() {
                            let raw_v = s.values.get(ci).copied().unwrap_or(0.0);
                            let v = if raw_v.is_finite() { raw_v.max(0.0) } else { 0.0 };
                            let r1 = r_in + (r_out - r_in) * ((v / max_v).clamp(0.0, 1.0) as f32);
                            let c = if single_series { palette[ci % palette.len()] } else { *sc };
                            let s_dim = focus_c.as_deref().is_some_and(|fid| fid != s.id);
                            let alpha = (if s_dim { 0.30 } else { 0.92 }) * cat_op;
                            let sa0 = a0 + si as f32 * sub_sweep;
                            let sa1 = sa0 + sub_sweep;
                            shape = paint_rose_wedge(
                                shape,
                                [cx_p, cy_p],
                                r_in,
                                r1,
                                sa0,
                                sa1,
                                scale_alpha(c, alpha),
                                if is_sel_cat { 2.0 } else { 1.5 },
                                if is_sel_cat { sel_outline_c } else { bg },
                            );
                        }
                    }
                    RoseLayoutMode::Stacked => {
                        let mut acc = 0.0_f64;
                        for (_, s, sc) in &cat_series {
                            let raw_v = s.values.get(ci).copied().unwrap_or(0.0);
                            let v = if raw_v.is_finite() { raw_v.max(0.0) } else { 0.0 };
                            let r0 = r_in + (r_out - r_in) * ((acc / max_v).clamp(0.0, 1.0) as f32);
                            acc += v;
                            let r1 = r_in + (r_out - r_in) * ((acc / max_v).clamp(0.0, 1.0) as f32);
                            if r1 - r0 < 0.5 {
                                continue;
                            }
                            let c = if single_series { palette[ci % palette.len()] } else { *sc };
                            let s_dim = focus_c.as_deref().is_some_and(|fid| fid != s.id);
                            let alpha = (if s_dim { 0.30 } else { 0.92 }) * cat_op;
                            shape = paint_rose_wedge(
                                shape,
                                [cx_p, cy_p],
                                r0,
                                r1,
                                a0,
                                a0 + cat_sweep,
                                scale_alpha(c, alpha),
                                if is_sel_cat { 2.0 } else { 1.5 },
                                if is_sel_cat { sel_outline_c } else { bg },
                            );
                        }
                    }
                }
                shape
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .live_offset(pull_off)
            .inert();
            visual_layer = visual_layer.child(cat_canvas);
        }

        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let cats_mv = self.categories.clone();
        let cats_dn = self.categories.clone();
        let series_dn = vis_series.clone();
        let on_sel_cb = self.on_select;
        let on_hov_mv = self.on_hover.clone();
        let enable_select = self.interaction.element_select;

        // Keep compass and category labels in a sibling layer outside the sweep mask.
        let mut labels_layer = el()
            .key(format!("{}/labels", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if is_wind {
            const COMPASS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
            for (di, dir_lbl) in COMPASS.iter().enumerate() {
                let ang = -FRAC_PI_2 + TAU * (di as f32 / 8.0);
                let is_cardinal = di % 2 == 0;
                let lr = outer_r + 24.0;
                let lx = center + ang.cos() * lr - 16.0;
                let ly = center + ang.sin() * lr - 7.5;
                labels_layer = labels_layer.child(
                    el().key(format!("{}/compass-{dir_lbl}", self.key))
                        .pin(
                            Some(lx.clamp(2.0, (canvas_sz - 34.0).max(2.0))),
                            Some(ly.clamp(2.0, (canvas_sz - 16.0).max(2.0))),
                            None,
                            None,
                        )
                        .w(32.0)
                        .h(15.0)
                        .center()
                        .inert()
                        .child(
                            text(*dir_lbl)
                                .font(theme.font_tabular(if is_cardinal { 10.5 } else { 9.0 }).lh(12.0))
                                .color(if is_cardinal {
                                    theme.color_text
                                } else {
                                    sec_fg
                                }),
                        ),
                );
            }
        }
        let skip_dup_labels = is_wind
            && self.categories.len() == 8
            && self.categories.first().is_some_and(|c| c.eq_ignore_ascii_case("N"));
        if !skip_dup_labels {
            for (ci, lbl) in self.categories.iter().enumerate() {
                let mid = -FRAC_PI_2 + (ci as f32 + 0.5) * cat_sweep;
                let lbl_r = if is_wind { outer_r - 12.0 } else { outer_r + 16.0 };
                let lx = center + mid.cos() * lbl_r - 24.0;
                let ly = center + mid.sin() * lbl_r - 7.0;
                labels_layer = labels_layer.child(
                    el().pin(
                        Some(lx.clamp(2.0, (canvas_sz - 50.0).max(2.0))),
                        Some(ly.clamp(2.0, (canvas_sz - 16.0).max(2.0))),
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
                            .color(if active_cat == Some(ci) {
                                theme.color_text
                            } else {
                                sec_fg
                            })
                            .truncate(),
                    ),
                );
            }
        }

        let plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .size(canvas_sz, canvas_sz)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .cursor(Cursor::Pointer)
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let next =
                        hit_rose_category(ev.x, ev.y, ev.w, ev.h, inner_r_ratio, outer_factor, n_cats);
                    let cur = st_mv
                        .get::<RoseUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed = cur.hover_cat != next;
                    let moved = next.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if changed || moved {
                        st_mv.update(&sc_mv, &k_mv, RoseUiState::default, |u| {
                            u.hover_cat = next;
                            u.tooltip_dismissed = true;
                            u.hover_pos = [ev.x, ev.y];
                        });
                        if changed && let Some(ref cb) = on_hov_mv {
                            let ev_out = next.map(|ci| ChartHoverEvent {
                                chart_key: k_mv.clone(),
                                series_id: None,
                                category: cats_mv.get(ci).cloned().unwrap_or_default(),
                                index: ci,
                                value: None,
                            });
                            cb(sa, ev_out, tx);
                        }
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<RoseUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_cat;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, RoseUiState::default, |u| {
                            u.hover_cat = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                if !enable_select {
                    return;
                }
                if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 {
                    let hit = hit_rose_category(
                        d.x,
                        d.y,
                        d.w,
                        d.h,
                        inner_r_ratio,
                        outer_factor,
                        n_cats,
                    );
                    st_dn.update(&sc_dn, &k_dn, RoseUiState::default, |u| {
                        u.selected_cat = if u.selected_cat == hit { None } else { hit };
                    });
                    if let (Some(cb), Some(ci)) = (&on_sel_cb, hit) {
                        let cat_lbl = cats_dn.get(ci).cloned().unwrap_or_default();
                        let val: f64 = series_dn
                            .iter()
                            .filter_map(|(_, s, _)| s.values.get(ci).copied())
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .sum();
                        let sid = series_dn.first().map(|(_, s, _)| s.id.clone());
                        cb(
                            sa,
                            RoseSelectEvent {
                                series_id: sid,
                                category: cat_lbl,
                                category_index: ci,
                                value: val,
                            },
                            tx,
                        );
                    }
                }
            }))
            .child(grid_canvas)
            .child(enter.wrap_sector_plot(
                cx,
                &self.key,
                visual_layer,
                bg,
                -FRAC_PI_2,
                TAU,
            ))
            .child(labels_layer);

        let tip_idx = hover_cat.or_else(|| {
            if !ui.tooltip_dismissed {
                self.default_tooltip.filter(|&i| i < self.categories.len())
            } else {
                None
            }
        });
        let tip_content = tip_idx.map(|hi| {
            let title = self
                .categories
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let rows: Vec<ChartTooltipRow> = vis_series
                .iter()
                .filter_map(|(_, s, sc)| {
                    s.values.get(hi).map(|&v| {
                        let c = if single_series { palette[hi % palette.len()] } else { *sc };
                        ChartTooltipRow::new(s.label.clone(), format_chart_number(v, self.decimals), Some(c))
                    })
                })
                .collect();
            let anchor = if hover_cat.is_some() {
                ui.hover_pos
            } else {
                let mid = -FRAC_PI_2 + (hi as f32 + 0.5) * cat_sweep;
                [center + mid.cos() * outer_r * 0.55, center + mid.sin() * outer_r * 0.55]
            };
            (title, rows, anchor)
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [canvas_sz, canvas_sz]);
        let tip = self.parts.apply_part(RosePart::Tooltip, tip, theme);
        let plot_host = el()
            .size(canvas_sz, canvas_sz)
            .shrink_by(0.0)
            .child(plot_clipped)
            .child(tip);

        let plot = self.parts.apply_part(RosePart::Plot, plot_host, theme);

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
        if self.show_mode_toggle && !single_series {
            let mut mr = row().gap(4.0).center_y();
            for (m, lbl) in [
                (RoseLayoutMode::Grouped, loc.mode_grouped.as_str()),
                (RoseLayoutMode::Stacked, loc.mode_stacked.as_str()),
            ] {
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                mr = mr.child(build_chip_button(
                    format!("{}/mode-{m:?}", self.key),
                    lbl,
                    active_mode == m,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_mode {
                            st_m.update(&sc_m, &k_m, RoseUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }
                    }),
                ));
            }
            header = header.child(mr);
        }
        let header = self.parts.apply_part(RosePart::Header, header, theme);

        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());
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
                st_esc.update(&sc_esc, &k_esc, RoseUiState::default, |u| {
                    u.selected_cat = None;
                });
            }))
            .child(header)
            .child(row().w_full().center().child(plot));

        if self.show_legend && !single_series {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| ChartLegendEntry {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: s.visible && !ui.hidden_ids.contains(&s.id),
                    focused: focused == Some(s.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                    suffix: None,
                    marker: LegendMarkerKind::Square,
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let legend = build_interactive_legend(
                &self.key,
                entries,
                theme,
                Rc::new(move |_, id, next_vis, _| {
                    st_t.update(&sc_t, &k_t, RoseUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<RoseUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(RosePart::Legend, legend, theme));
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
    fn rose_hit_test_and_builds_light_dark() {
        assert_eq!(hit_rose_category(140.0, 60.0, 280.0, 280.0, 0.2, 0.41, 4), Some(0));
        assert_eq!(hit_rose_category(140.0, 140.0, 280.0, 280.0, 0.2, 0.41, 4), None);
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = RoseChart::new(
                "rs-t",
                vec!["A".into(), "B".into(), "C".into()],
                vec![
                    RoseSeries::new("s1", "One", vec![10.0, 20.0, 30.0]),
                    RoseSeries::new("s2", "Two", vec![5.0, 15.0, 25.0]),
                ],
            )
            .inner_ratio(0.28)
            .show_mode_toggle(true)
            .build(&cx);
            let _ = RoseChart::new(
                "rs-wind",
                vec!["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                vec![RoseSeries::new("s1", "Speed", vec![12.0, 8.0, 15.0, 6.0, 9.0, 14.0, 11.0, 7.0])],
            )
            .wind_rose(true)
            .mode(RoseLayoutMode::Stacked)
            .inner_ratio(0.22)
            .build(&cx);
            let _ = RoseChart::new("rs-empty", vec![], vec![]).build(&cx);
        }
    }
}
