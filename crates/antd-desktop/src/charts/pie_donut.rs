//! GPU-antialiased [`PieDonutChart`] reusing `antd_primitives::circular_arc::build_circular_arc_ctx`
//! (4× RGSS WGSL `sd_arc` shader + automatic `ShaderStatus::Pending | Failed` CPU fallback),
//! configurable `start_angle` / `end_angle` (radians; `.semi_circle()` / `.quarter_circle()`),
//! optional rounded donut `corner_radius`, cross-chart `link_group` sync, crisp 1px
//! background-colored radial dividers, anti-collision 2-segment Spider/Callout Leader Lines,
//! outward slice pull-out (`offset_pullout`), `element_select` + `on_select`, positioned legend
//! (`ChartLegendPosition`), and always-mounted unclipped gliding tooltips.

use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, paint_disc};
use super::plot_kit::{
    ChartAnimate, ChartHoverEvent, ChartHoverFn, ChartInteraction, ChartLegendPosition,
    ChartLinkFocus, ChartLinkGroup, ChartSelectEvent, ChartSelectFn, HighlightMode,
    chart_enter_progress, chart_hover_cb, chart_select_cb, render_gliding_tooltip_placed,
    resolve_state_token, sync_chart_live_vec2, wrap_chart_with_legend,
};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Label rendering mode for [`PieDonutChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PieLabelMode {
    None,
    #[default]
    Spider,
    Inside,
}

/// One wedge/slice displayed in [`PieDonutChart`].
#[derive(Clone, Debug)]
pub struct PieSlice {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
    pub visible: bool,
}

impl PieSlice {
    pub fn new(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.max(0.0),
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

#[derive(Clone, Debug, Default)]
struct PieUiState {
    hidden_ids: HashSet<String>,
    hovered_id: Option<String>,
    selected_id: Option<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    hover_pos: [f32; 2],
}

/// Semantic sub-parts exposed by [`PieDonutChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieDonutChartPart {
    Root,
    Header,
    Ring,
    Center,
    Legend,
}

pub type PieSliceToggleFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;

#[derive(Clone, Debug)]
struct SliceGeom {
    index: usize,
    id: String,
    label: String,
    value: f64,
    pct: f64,
    color: Color,
    start_rad: f32,
    sweep_rad: f32,
    mid_rad: f32,
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

/// Builds a smooth rounded-corner annular sector (or rounded pie wedge when `r0 <= 1.0`).
fn rounded_annular_sector_poly(
    cx: f32,
    cy: f32,
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
    corner_r: f32,
) -> Vec<[f32; 2]> {
    let sweep = (a1 - a0).abs();
    if sweep <= 1e-4 || r1 <= r0 + 0.5 {
        return Vec::new();
    }
    let thick = r1 - r0;
    let cr = corner_r
        .min(thick * 0.44)
        .min(r0.max(8.0) * sweep * 0.36)
        .max(0.0);
    let quad_bez = |out: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], p2: [f32; 2]| {
        for s in 1..=4 {
            let t = s as f32 / 4.0;
            let mt = 1.0 - t;
            out.push([
                mt * mt * p0[0] + 2.0 * mt * t * p1[0] + t * t * p2[0],
                mt * mt * p0[1] + 2.0 * mt * t * p1[1] + t * t * p2[1],
            ]);
        }
    };
    let polar = |rad: f32, ang: f32| [cx + ang.cos() * rad, cy + ang.sin() * rad];
    let da_out = (cr / r1.max(1.0)).min(sweep * 0.42);
    let out_steps = (((sweep - da_out * 2.0).max(0.0) / 0.08).ceil() as usize).clamp(3, 48);
    let mut pts = Vec::with_capacity(out_steps * 2 + 20);

    if r0 <= 1.0 {
        pts.push([cx, cy]);
        let start_edge = polar(r1 - cr, a0);
        pts.push(start_edge);
        quad_bez(&mut pts, start_edge, polar(r1, a0), polar(r1, a0 + da_out));
        for i in 1..=out_steps {
            let a = a0 + da_out + (sweep - da_out * 2.0).max(0.0) * (i as f32 / out_steps as f32);
            pts.push(polar(r1, a));
        }
        quad_bez(&mut pts, polar(r1, a1 - da_out), polar(r1, a1), polar(r1 - cr, a1));
        return pts;
    }

    let da_in = (cr / r0.max(1.0)).min(sweep * 0.42);
    let in_steps = (((sweep - da_in * 2.0).max(0.0) / 0.08).ceil() as usize).clamp(3, 48);
    let p_out_start = polar(r1, a0 + da_out);
    pts.push(p_out_start);
    for i in 1..=out_steps {
        let a = a0 + da_out + (sweep - da_out * 2.0).max(0.0) * (i as f32 / out_steps as f32);
        pts.push(polar(r1, a));
    }
    quad_bez(&mut pts, polar(r1, a1 - da_out), polar(r1, a1), polar(r1 - cr, a1));
    pts.push(polar(r0 + cr, a1));
    quad_bez(&mut pts, polar(r0 + cr, a1), polar(r0, a1), polar(r0, a1 - da_in));
    for i in 1..=in_steps {
        let a = a1 - da_in - (sweep - da_in * 2.0).max(0.0) * (i as f32 / in_steps as f32);
        pts.push(polar(r0, a));
    }
    quad_bez(&mut pts, polar(r0, a0 + da_in), polar(r0, a0), polar(r0 + cr, a0));
    pts.push(polar(r1 - cr, a0));
    quad_bez(&mut pts, polar(r1 - cr, a0), polar(r1, a0), p_out_start);
    pts
}

/// Hit-tests `(x, y)` inside a `w × h` ring box using exact `.rem_euclid(TAU)` clockwise angles
/// relative to `base_start_rad` (default `-FRAC_PI_2` at 12 o'clock).
#[allow(clippy::too_many_arguments)]
fn hit_slice_at(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hit_inner: f32,
    hit_outer: f32,
    list: &[SliceGeom],
    active_pull_id: Option<&str>,
    pullout: f32,
    base_start_rad: f32,
) -> Option<usize> {
    let cx = w * 0.5;
    let cy = h * 0.5;
    // Check currently pulled-out slice first under its shifted center so hover never flickers.
    if pullout > 0.0
        && let Some(pid) = active_pull_id
        && let Some((idx, g)) = list.iter().enumerate().find(|(_, g)| g.id == pid)
    {
        let dx = x - (cx + g.mid_rad.cos() * pullout);
        let dy = y - (cy + g.mid_rad.sin() * pullout);
        let r = dx.hypot(dy);
        if r >= hit_inner && r <= hit_outer {
            let rel = (dy.atan2(dx) - base_start_rad).rem_euclid(TAU);
            let s0 = (g.start_rad - base_start_rad).rem_euclid(TAU);
            let d_ang = (rel - s0).rem_euclid(TAU);
            if d_ang <= g.sweep_rad + 1e-4 || g.sweep_rad >= TAU - 1e-3 {
                return Some(idx);
            }
        }
    }
    let dx = x - cx;
    let dy = y - cy;
    let r = dx.hypot(dy);
    if r < hit_inner || r > hit_outer {
        return None;
    }
    let rel = (dy.atan2(dx) - base_start_rad).rem_euclid(TAU);
    for (idx, g) in list.iter().enumerate() {
        if g.sweep_rad >= TAU - 1e-3 {
            return Some(idx);
        }
        let s0 = (g.start_rad - base_start_rad).rem_euclid(TAU);
        let d_ang = (rel - s0).rem_euclid(TAU);
        if d_ang <= g.sweep_rad + 1e-4 {
            return Some(idx);
        }
    }
    None
}

/// Resolves the center label `(top_label, formatted_value, subtitle_pct)` for the active slice
/// (hovered takes precedence over selected), falling back to total when none is active.
fn resolve_center_summary(
    geoms: &[SliceGeom],
    active_id: Option<&str>,
    default_label: &str,
    active_total: f64,
    decimals: usize,
    empty_hint: &str,
) -> (String, String, String) {
    if let Some(hg) = active_id.and_then(|id| geoms.iter().find(|g| g.id == id)) {
        (
            hg.label.clone(),
            format_chart_number(hg.value, decimals),
            format!("{:.1}%", hg.pct),
        )
    } else {
        (
            default_label.to_owned(),
            if geoms.is_empty() {
                "0".into()
            } else {
                format_chart_number(active_total, decimals)
            },
            if geoms.is_empty() {
                empty_hint.to_owned()
            } else {
                String::new()
            },
        )
    }
}

/// Exact rendered `[inner_r, outer_r]` of the WGSL circular arc (zero overshoot past `outer_r`).
fn arc_radial_bounds(sz: f32, stroke_w: f32, is_solid_pie: bool) -> (f32, f32) {
    let margin = if sz >= 28.0 { 1.0 } else { 0.75 };
    let sw = stroke_w.clamp(1.0, sz * 0.45);
    let rad_pt = (sz * 0.5 - sw * 0.5 - margin).max(2.0);
    let actual_outer = (rad_pt + sw * 0.5).min(sz * 0.5 - margin);
    let actual_inner = if is_solid_pie {
        0.0
    } else {
        (rad_pt - sw * 0.5).max(0.0)
    };
    (actual_inner, actual_outer)
}

/// Returns `true` iff an axis-aligned inner label box `(lbl_w × lbl_h)` centered at
/// `(mid_r, mid_rad)` fits strictly inside `[actual_inner, actual_outer]` AND the slice chord.
#[allow(clippy::too_many_arguments)]
fn inner_label_box_fits(
    actual_inner: f32,
    actual_outer: f32,
    is_donut: bool,
    mid_r: f32,
    sweep_rad: f32,
    mid_rad: f32,
    lbl_w: f32,
    lbl_h: f32,
) -> bool {
    if is_donut && (actual_outer - actual_inner) < lbl_h + 6.0 {
        return false;
    }
    let chord_w = 2.0 * mid_r * (sweep_rad * 0.5).min(FRAC_PI_2).sin();
    if chord_w < lbl_w + 4.0 {
        return false;
    }
    let cx = mid_rad.cos() * mid_r;
    let cy = mid_rad.sin() * mid_r;
    let hw = lbl_w * 0.5;
    let hh = lbl_h * 0.5;
    let max_r = (actual_outer - 1.5).max(0.0);
    let min_r = if is_donut { actual_inner + 1.0 } else { 0.0 };
    for (sx, sy) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] {
        let r = (cx + sx).hypot(cy + sy);
        if r > max_r || r < min_r {
            return false;
        }
    }
    true
}

/// Relaxes vertical label Y coordinates so adjacent labels keep at least `min_gap` px separation
/// without escaping `[min_y, max_y]`.
fn relax_label_ys(items: &mut [(usize, f32)], min_y: f32, max_y: f32, min_gap: f32) {
    items.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = items.len();
    if n == 0 {
        return;
    }
    let gap = if n > 1 {
        min_gap.min(((max_y - min_y) / (n - 1) as f32).max(1.0))
    } else {
        min_gap
    };
    for i in 0..n {
        items[i].1 = items[i].1.clamp(min_y, max_y);
        if i > 0 && items[i].1 < items[i - 1].1 + gap {
            items[i].1 = items[i - 1].1 + gap;
        }
    }
    if items[n - 1].1 > max_y {
        items[n - 1].1 = max_y;
        for i in (0..(n - 1)).rev() {
            if items[i].1 > items[i + 1].1 - gap {
                items[i].1 = (items[i + 1].1 - gap).max(min_y);
            }
        }
    }
}

/// Pie / Donut chart built on `circular_arc::build_circular_arc_ctx` with crisp 1px background
/// separators, 2-segment anti-collision Spider / Leader-Line labels, outward slice pull-out,
/// selection callbacks, positioned legend, and legend visibility toggling.
pub struct PieDonutChart {
    key: String,
    title: Option<String>,
    slices: Vec<PieSlice>,
    size: f32,
    inner_ratio: f32,
    start_angle: f32,
    end_angle: f32,
    corner_radius: f32,
    offset_pullout: f32,
    center_label: Option<String>,
    decimals: usize,
    show_legend: bool,
    legend_position: ChartLegendPosition,
    label_mode: PieLabelMode,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_toggle_slice: Option<PieSliceToggleFn>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<PieDonutChartPart>,
}

impl PieDonutChart {
    pub fn new(key: impl Into<String>, slices: Vec<PieSlice>) -> Self {
        Self {
            key: key.into(),
            title: None,
            slices,
            size: 196.0,
            inner_ratio: 0.58,
            start_angle: -FRAC_PI_2,
            end_angle: -FRAC_PI_2 + TAU,
            corner_radius: 0.0,
            offset_pullout: 7.0,
            center_label: None,
            decimals: 0,
            show_legend: true,
            legend_position: ChartLegendPosition::Right,
            label_mode: PieLabelMode::Spider,
            interaction: ChartInteraction::default().element_select(true),
            animate: ChartAnimate::sector_in(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_toggle_slice: None,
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
        self.size = size.clamp(112.0, 320.0);
        self
    }

    /// Ratio of inner hole diameter to outer diameter (`0.0` = solid Pie, `0.45..0.78` = Donut).
    pub fn inner_ratio(mut self, ratio: f32) -> Self {
        self.inner_ratio = ratio.clamp(0.0, 0.82);
        self
    }

    /// Radial pull-out distance (px) applied to hovered or selected slices.
    pub fn offset_pullout(mut self, px: f32) -> Self {
        self.offset_pullout = px.clamp(0.0, 20.0);
        self
    }

    /// Sets the start angle in radians (`-FRAC_PI_2` = 12 o'clock, clockwise positive).
    pub fn start_angle(mut self, rad: f32) -> Self {
        if rad.is_finite() {
            self.start_angle = rad;
        }
        self
    }

    /// Sets the end angle in radians (`start_angle + TAU` = full circle, clockwise positive).
    pub fn end_angle(mut self, rad: f32) -> Self {
        if rad.is_finite() {
            self.end_angle = rad;
        }
        self
    }

    /// Configures a top semi-circle arc (`[-PI, 0]`).
    pub fn semi_circle(mut self) -> Self {
        self.start_angle = -PI;
        self.end_angle = 0.0;
        self
    }

    /// Configures a top-right quarter-circle arc (`[-FRAC_PI_2, 0]`).
    pub fn quarter_circle(mut self) -> Self {
        self.start_angle = -FRAC_PI_2;
        self.end_angle = 0.0;
        self
    }

    /// Sets corner rounding (px) for Rounded Donut / Pie sectors (`0.0` uses crisp GPU arcs).
    pub fn corner_radius(mut self, px: f32) -> Self {
        self.corner_radius = if px.is_finite() {
            px.clamp(0.0, 24.0)
        } else {
            0.0
        };
        self
    }

    /// Connects this chart to a [`ChartLinkGroup`] for synchronized dual-pie hover & tooltip.
    pub fn link_group(mut self, group: ChartLinkGroup) -> Self {
        self.link_group = Some(group);
        self
    }

    pub fn donut(mut self) -> Self {
        if self.inner_ratio < 0.2 {
            self.inner_ratio = 0.58;
        }
        self
    }

    pub fn pie(mut self) -> Self {
        self.inner_ratio = 0.0;
        self
    }

    pub fn center_label(mut self, label: impl Into<String>) -> Self {
        self.center_label = Some(label.into());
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

    pub fn legend_position(mut self, position: ChartLegendPosition) -> Self {
        self.legend_position = position;
        self
    }

    pub fn label_mode(mut self, mode: PieLabelMode) -> Self {
        self.label_mode = mode;
        self
    }

    pub fn show_spider_labels(mut self, show: bool) -> Self {
        self.label_mode = if show {
            PieLabelMode::Spider
        } else {
            PieLabelMode::None
        };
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
        f: impl Fn(&mut S, ChartSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(chart_select_cb(f));
        self
    }

    pub fn on_select_rc(mut self, cb: ChartSelectFn) -> Self {
        self.on_select = Some(cb);
        self
    }

    pub fn on_toggle_slice<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle_slice = Some(Rc::new(move |sa, id, vis, tx| {
            f(sa.downcast::<S>(), id, vis, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PieDonutChartPart>) -> Self {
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
            .get::<PieUiState>(&scope, &self.key)
            .unwrap_or_default();

        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                let matched = self
                    .slices
                    .iter()
                    .enumerate()
                    .find(|(i, s)| {
                        s.id == *def_sel || s.label == *def_sel || i.to_string() == *def_sel
                    })
                    .map(|(_, s)| s.id.clone());
                ui.selected_id = matched;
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
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_toggle = self.on_toggle_slice.is_some();

        let active_total: f64 = self
            .slices
            .iter()
            .filter(|s| {
                let vis = if ctrl_toggle {
                    s.visible
                } else {
                    s.visible && !ui.hidden_ids.contains(&s.id)
                };
                vis && s.value > 0.0
            })
            .map(|s| s.value)
            .sum();

        let base_start_rad = self.start_angle;
        let total_sweep = (self.end_angle - self.start_angle).clamp(0.05, TAU);
        let is_partial = total_sweep < TAU - 1e-3;

        let mut geoms: Vec<SliceGeom> = Vec::new();
        let mut cursor = base_start_rad;
        for (i, s) in self.slices.iter().enumerate() {
            let vis = if ctrl_toggle {
                s.visible
            } else {
                s.visible && !ui.hidden_ids.contains(&s.id)
            };
            if !vis || s.value <= 0.0 || active_total <= 0.0 {
                continue;
            }
            let frac = (s.value / active_total).clamp(0.0, 1.0);
            let sweep = (frac as f32) * total_sweep;
            let color = s.color.unwrap_or(palette[i % palette.len()]);
            geoms.push(SliceGeom {
                index: i,
                id: s.id.clone(),
                label: s.label.clone(),
                value: s.value,
                pct: frac * 100.0,
                color,
                start_rad: cursor,
                sweep_rad: sweep,
                mid_rad: cursor + sweep * 0.5,
            });
            cursor += sweep;
        }
        let is_rounded = self.corner_radius > 0.1 && (geoms.len() > 1 || is_partial);

        let linked_focus = self.link_group.as_ref().and_then(|lg| lg.get());
        let linked_id = linked_focus
            .as_ref()
            .filter(|f| f.source_chart != self.key)
            .and_then(|f| {
                if let Some(ref sid) = f.series_id
                    && let Some(g) = geoms.iter().find(|g| g.id == *sid)
                {
                    return Some(g.id.clone());
                }
                if !f.category.is_empty()
                    && let Some(g) = geoms.iter().find(|g| g.label == f.category)
                {
                    return Some(g.id.clone());
                }
                geoms.get(f.index).map(|g| g.id.clone())
            });

        let sz = self.size;
        let show_spider = self.label_mode == PieLabelMode::Spider && !geoms.is_empty();
        let side_w = if show_spider { 104.0_f32 } else { 0.0 };
        let pad_x = if show_spider { 16.0_f32 } else { 12.0 };
        let pad_y = if show_spider { 22.0_f32 } else { 12.0 };
        let box_w = sz + pad_x * 2.0 + side_w * 2.0;
        let box_h = sz + pad_y * 2.0;
        let origin_x = side_w + pad_x;
        let origin_y = pad_y;
        let cx_p = box_w * 0.5;
        let cy_p = box_h * 0.5;
        let outer_r = sz * 0.5;
        let inner_r = if self.inner_ratio > 0.01 {
            (outer_r * self.inner_ratio).max(16.0)
        } else {
            0.0
        };
        let stroke_w = (outer_r - inner_r).max(8.0).min(sz * 0.44);

        let local_hovered_id = ui
            .hovered_id
            .as_deref()
            .filter(|id| geoms.iter().any(|g| g.id == *id));
        let hovered_id_valid = local_hovered_id.or(linked_id.as_deref());
        let selected_id_valid = ui
            .selected_id
            .as_deref()
            .filter(|id| geoms.iter().any(|g| g.id == *id));
        let has_hover = hovered_id_valid.is_some();
        let has_selection = selected_id_valid.is_some();
        let active_id_ref = hovered_id_valid.or(selected_id_valid);
        let pullout_for = |id: &str| -> f32 {
            let is_hov = hovered_id_valid == Some(id);
            let is_sel = selected_id_valid == Some(id);
            if is_sel && is_hov {
                (self.offset_pullout * 1.25).min(20.0)
            } else if is_sel || is_hov {
                self.offset_pullout
            } else {
                0.0
            }
        };

        let mut ring_box = el()
            .key(format!("{}/ring", self.key))
            .size(box_w, box_h)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| self.key.clone()))
            .cursor(Cursor::Pointer);

        let mut visual_layer = el()
            .key(format!("{}/visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

        let is_solid_pie = self.inner_ratio <= 0.01;
        let (actual_inner, actual_outer) = arc_radial_bounds(sz, stroke_w, is_solid_pie);
        if geoms.is_empty() {
            let empty_arc = build_circular_arc_ctx(
                cx,
                CircularArcSpec {
                    size: sz,
                    stroke_width: stroke_w.min(sz * 0.25),
                    start_rad: -FRAC_PI_2,
                    sweep_rad: TAU,
                    frac: 0.0,
                    success_frac: None,
                    cap: ArcCap::Butt,
                    steps: None,
                    trail_color: theme.color_fill_secondary,
                    active_color: theme.color_fill_secondary,
                    success_color: theme.success.base,
                    gradient_stops: None,
                },
            );
            visual_layer = visual_layer.child(
                el().pin(Some(origin_x), Some(origin_y), None, None)
                    .child(empty_arc),
            );
        } else {
            let cr = self.corner_radius;
            let gap_rad = if is_rounded && geoms.len() > 1 {
                (2.0 / outer_r.max(12.0)).min(0.05)
            } else {
                0.0
            };
            for g in &geoms {
                let is_hov = hovered_id_valid == Some(g.id.as_str());
                let is_sel = selected_id_valid == Some(g.id.as_str());
                let explode = pullout_for(&g.id);
                let ox = g.mid_rad.cos() * explode;
                let oy = g.mid_rad.sin() * explode;
                let tok = resolve_state_token(is_sel, has_selection, is_hov, has_hover, hl_mode);
                let alpha = tok.opacity(&self.interaction.state_style);
                let slice_color = scale_alpha(g.color, alpha);
                let pull_off = sync_chart_live_vec2(
                    cx,
                    &format!("{}/slice-pull-{}", self.key, g.id),
                    [ox, oy],
                    &pull_anim,
                );
                let mut holder = el()
                    .key(format!("{}/slice-{}", self.key, g.id))
                    .pin(Some(origin_x), Some(origin_y), None, None)
                    .size(sz, sz)
                    .live_offset(pull_off)
                    .inert();
                if is_rounded {
                    let s0 = g.start_rad + gap_rad * 0.5;
                    let s1 = (g.start_rad + g.sweep_rad - gap_rad * 0.5).max(s0 + 0.01);
                    let r_in_draw = if is_solid_pie { 0.0 } else { inner_r };
                    let rounded_canvas = canvas_with(move |csz: [f32; 2], _sc: f32| {
                        let c = csz[0].min(csz[1]) * 0.5;
                        let poly = rounded_annular_sector_poly(c, c, r_in_draw, outer_r, s0, s1, cr);
                        Shape::with_capacity(1).fill(poly, slice_color)
                    })
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert();
                    holder = holder.child(rounded_canvas);
                } else {
                    let arc_el = build_circular_arc_ctx(
                        cx,
                        CircularArcSpec {
                            size: sz,
                            stroke_width: stroke_w,
                            start_rad: g.start_rad,
                            sweep_rad: g.sweep_rad,
                            frac: 1.0,
                            success_frac: None,
                            cap: ArcCap::Butt,
                            steps: None,
                            trail_color: Color::TRANSPARENT,
                            active_color: slice_color,
                            success_color: theme.success.base,
                            gradient_stops: None,
                        },
                    );
                    holder = holder.child(arc_el);
                    if is_solid_pie {
                        let c = sz * 0.5;
                        let fan_r = (sz * 0.5 - stroke_w + 4.0).max(4.0);
                        let steps = ((g.sweep_rad / 0.14).ceil() as usize).clamp(3, 28);
                        let mut pts = Vec::with_capacity(steps + 2);
                        pts.push([c, c]);
                        for k in 0..=steps {
                            let a = g.start_rad + g.sweep_rad * (k as f32 / steps as f32);
                            pts.push([c + a.cos() * fan_r, c + a.sin() * fan_r]);
                        }
                        holder = holder.child(
                            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .inert()
                                .shape(Shape::with_capacity(1).view_box(sz, sz).fill(pts, slice_color)),
                        );
                    }
                }
                visual_layer = visual_layer.child(holder);
            }

            if geoms.len() > 1 && !is_rounded {
                let mut div_shape = Shape::with_capacity(geoms.len() + 1).view_box(box_w, box_h);
                let (r_in, r_out) = (actual_inner, actual_outer);
                for g in &geoms {
                    let dx = g.start_rad.cos();
                    let dy = g.start_rad.sin();
                    div_shape = div_shape.segment(
                        [cx_p + dx * r_in, cy_p + dy * r_in],
                        [cx_p + dx * r_out, cy_p + dy * r_out],
                        2.0,
                        LineCap::Butt,
                        bg,
                    );
                }
                if is_partial {
                    let end_a = base_start_rad + total_sweep;
                    let dx = end_a.cos();
                    let dy = end_a.sin();
                    div_shape = div_shape.segment(
                        [cx_p + dx * r_in, cy_p + dy * r_in],
                        [cx_p + dx * r_out, cy_p + dy * r_out],
                        2.0,
                        LineCap::Butt,
                        bg,
                    );
                }
                visual_layer = visual_layer.child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .shape(div_shape),
                );
            }
        }

        // Keep callout/inside labels in a sibling layer outside the sweep mask so text is never sliced.
        let mut labels_layer = el()
            .key(format!("{}/labels", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            labels_layer = labels_layer.live_opacity(tw);
        }

        // Upgraded 2-segment anti-collision Spider / Callout Leader Lines
        if show_spider {
            let mut right_items: Vec<(usize, f32)> = Vec::new();
            let mut left_items: Vec<(usize, f32)> = Vec::new();
            for (i, g) in geoms.iter().enumerate() {
                if g.pct < 1.2 {
                    continue;
                }
                let ey = cy_p + g.mid_rad.sin() * (outer_r + 14.0);
                if g.mid_rad.cos() >= 0.0 {
                    right_items.push((i, ey));
                } else {
                    left_items.push((i, ey));
                }
            }
            let min_y = 10.0_f32;
            let max_y = (box_h - 14.0).max(min_y + 18.0);
            relax_label_ys(&mut right_items, min_y, max_y, 20.0);
            relax_label_ys(&mut left_items, min_y, max_y, 20.0);

            let mut spider_shape = Shape::with_capacity(geoms.len() * 3).view_box(box_w, box_h);
            for (side_is_right, list) in [(true, right_items), (false, left_items)] {
                for (gi, lbl_y) in list {
                    let g = &geoms[gi];
                    let is_active = active_id_ref == Some(g.id.as_str());
                    let explode = pullout_for(&g.id);
                    // Smooth 2-segment spider leader: radial stub outward -> clean horizontal shelf.
                    let p0 = [
                        cx_p + g.mid_rad.cos() * (outer_r + explode + 1.0),
                        cy_p + g.mid_rad.sin() * (outer_r + explode + 1.0),
                    ];
                    let elbow_r = outer_r + self.offset_pullout.max(6.0) + 10.0;
                    let raw_ex = cx_p + g.mid_rad.cos() * elbow_r;
                    let elbow_x = if side_is_right {
                        raw_ex.clamp(cx_p + 6.0, box_w - side_w + 4.0)
                    } else {
                        raw_ex.clamp(side_w - 4.0, cx_p - 6.0)
                    };
                    let shelf_y = lbl_y;
                    let shelf_x = if side_is_right {
                        box_w - side_w + 10.0
                    } else {
                        side_w - 10.0
                    };
                    let is_dim_leader = has_selection && selected_id_valid != Some(g.id.as_str())
                        || (hl_mode != HighlightMode::None && has_hover && !is_active);
                    let lc = scale_alpha(g.color, if is_dim_leader { 0.30 } else { 0.88 });
                    // Anchor dot + crisp radial-to-horizontal leader line
                    spider_shape = paint_disc(spider_shape, p0[0], p0[1], 2.2, lc);
                    spider_shape = spider_shape.stroke_with(
                        vec![p0, [elbow_x, shelf_y], [shelf_x, shelf_y]],
                        false,
                        if is_active { 1.4 } else { 1.0 },
                        LineCap::Round,
                        lc,
                    );
                    let lbl_txt = format!("{} {:.1}%", g.label, g.pct);
                    let lbl_fg = ensure_chart_aa_contrast(
                        if is_active { g.color } else { theme.color_text },
                        bg,
                        theme.dark,
                    );
                    let (lx, align_right) = if side_is_right {
                        (shelf_x + 4.0, false)
                    } else {
                        (2.0, true)
                    };
                    let lbl_el = el()
                        .key(format!("{}/spider-{}", self.key, g.id))
                        .pin(
                            Some(lx),
                            Some((lbl_y - 8.0).clamp(0.0, (box_h - 16.0).max(0.0))),
                            None,
                            None,
                        )
                        .w((side_w - 16.0).max(56.0))
                        .h(16.0)
                        .center_y()
                        .inert();
                    let lbl_el = if align_right {
                        lbl_el.justify_end()
                    } else {
                        lbl_el.justify_start()
                    };
                    labels_layer = labels_layer.child(
                        lbl_el.child(
                            text(lbl_txt)
                                .font(theme.font_tabular(10.0).lh(13.0))
                                .color(lbl_fg)
                                .truncate(),
                        ),
                    );
                }
            }
            labels_layer = labels_layer.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(spider_shape),
            );
        } else if self.label_mode == PieLabelMode::Inside {
            let is_donut = !is_solid_pie;
            let mid_r = if is_donut {
                (actual_inner + actual_outer) * 0.5
            } else {
                actual_outer * 0.62
            };
            for g in &geoms {
                if g.pct < 7.0 {
                    continue;
                }
                let lbl = format!("{:.0}%", g.pct);
                let lbl_w = (lbl.len() as f32 * 6.0 + 4.0).clamp(18.0, 30.0);
                let lbl_h = 12.0_f32;
                if !inner_label_box_fits(
                    actual_inner,
                    actual_outer,
                    is_donut,
                    mid_r,
                    g.sweep_rad,
                    g.mid_rad,
                    lbl_w,
                    lbl_h,
                ) {
                    continue;
                }
                let explode = pullout_for(&g.id);
                let pull_off = sync_chart_live_vec2(
                    cx,
                    &format!("{}/inlbl-pull-{}", self.key, g.id),
                    [g.mid_rad.cos() * explode, g.mid_rad.sin() * explode],
                    &pull_anim,
                );
                let tx = cx_p + g.mid_rad.cos() * mid_r - lbl_w * 0.5;
                let ty = cy_p + g.mid_rad.sin() * mid_r - lbl_h * 0.5;
                let mut lbl_font = theme.font_tabular(9.5).lh(11.0);
                lbl_font.weight = 600.0;
                labels_layer = labels_layer.child(
                    el().key(format!("{}/inlbl-{}", self.key, g.id))
                        .pin(Some(tx), Some(ty), None, None)
                        .w(lbl_w)
                        .h(lbl_h)
                        .live_offset(pull_off)
                        .center()
                        .inert()
                        .child(
                            text(lbl)
                                .font(lbl_font)
                                .color(best_contrast_ink(g.color)),
                        ),
                );
            }
        }

        ring_box = ring_box
            .child(enter.wrap_sector_plot(
                cx,
                &self.key,
                visual_layer,
                bg,
                base_start_rad,
                total_sweep,
            ))
            .child(labels_layer);

        // Donut center label (kept upright and crisp above the sweep mask)
        if self.inner_ratio > 0.01 {
            let default_lbl = self
                .center_label
                .clone()
                .unwrap_or_else(|| loc.total.clone());
            let (top_lbl, big_val, sub_lbl) = resolve_center_summary(
                &geoms,
                active_id_ref,
                &default_lbl,
                active_total,
                self.decimals,
                &loc.hidden_series_hint,
            );
            let hole_d = inner_r * 1.9;
            let semi_shift_y = if is_partial && total_sweep <= PI + 0.05 && base_start_rad < -0.5 {
                -inner_r * 0.28
            } else {
                0.0
            };
            let mut center_col = col()
                .key(format!("{}/center", self.key))
                .pin(
                    Some(cx_p - hole_d * 0.5),
                    Some((cy_p - hole_d * 0.5 + semi_shift_y).max(2.0)),
                    None,
                    None,
                )
                .size(hole_d, hole_d)
                .center()
                .gap(1.0)
                .inert()
                .child(
                    text(top_lbl)
                        .font(TextStyle::new(11.0, 500.0).lh(14.0))
                        .color(sec_fg)
                        .truncate(),
                )
                .child(
                    text(big_val)
                        .font(theme.font_tabular((sz * 0.115).clamp(15.0, 22.0)).lh(26.0))
                        .color(theme.color_text),
                );
            if !sub_lbl.is_empty() {
                center_col = center_col.child(
                    text(sub_lbl)
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(sec_fg),
                );
            }
            ring_box = ring_box.child(
                self.parts
                    .apply_part(PieDonutChartPart::Center, center_col, theme),
            );
        }

        // Gliding .g2-tooltip on slice hover or active default_tooltip.
        let tip_slice = hovered_id_valid
            .and_then(|hid| geoms.iter().find(|g| g.id == hid).map(|g| (g, local_hovered_id == Some(hid))))
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip
                        .and_then(|idx| geoms.iter().find(|g| g.index == idx).or_else(|| geoms.get(idx)))
                        .map(|g| (g, false))
                } else {
                    None
                }
            });
        let tip_content = tip_slice.map(|(hg, is_local_hov)| {
            let tip_rows = vec![ChartTooltipRow::new(
                hg.label.clone(),
                format!(
                    "{} ({:.1}%)",
                    format_chart_number(hg.value, self.decimals),
                    hg.pct
                ),
                Some(hg.color),
            )];
            let anchor = if is_local_hov {
                ui.hover_pos
            } else {
                let mr = if self.inner_ratio > 0.01 {
                    (inner_r + outer_r) * 0.5
                } else {
                    outer_r * 0.65
                };
                [cx_p + hg.mid_rad.cos() * mr, cy_p + hg.mid_rad.sin() * mr]
            };
            (
                self.title.clone().unwrap_or_else(|| loc.total.clone()),
                tip_rows,
                anchor,
            )
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [box_w, box_h]);

        // Polar hover & click-to-select hit-testing
        let hit_inner = (inner_r - 4.0).max(0.0);
        let hit_outer = outer_r + self.offset_pullout + 6.0;
        let pullout_val = self.offset_pullout;
        let geoms_hit = geoms.clone();
        let geoms_click = geoms.clone();
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let enable_select = self.interaction.element_select;
        let on_sel = self.on_select.clone();
        let on_hov_mv = self.on_hover.clone();

        ring_box = ring_box
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let cur = st_mv
                        .get::<PieUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let active_pull = cur.hovered_id.as_deref().or(cur.selected_id.as_deref());
                    let hit_idx = hit_slice_at(
                        ev.x,
                        ev.y,
                        ev.w,
                        ev.h,
                        hit_inner,
                        hit_outer,
                        &geoms_hit,
                        active_pull,
                        pullout_val,
                        base_start_rad,
                    );
                    let next_id = hit_idx.map(|idx| geoms_hit[idx].id.clone());
                    let changed = cur.hovered_id != next_id;
                    let moved = next_id.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if changed || moved {
                        st_mv.update(&sc_mv, &k_mv, PieUiState::default, |u| {
                            u.hovered_id = next_id.clone();
                            u.tooltip_dismissed = true;
                            u.hover_pos = [ev.x, ev.y];
                        });
                        if changed {
                            if let Some(ref lg) = lg_mv {
                                if let Some(idx) = hit_idx {
                                    let g = &geoms_hit[idx];
                                    lg.set(Some(ChartLinkFocus {
                                        source_chart: k_mv.clone(),
                                        index: g.index,
                                        category: g.label.clone(),
                                        series_id: Some(g.id.clone()),
                                        value: Some(g.value),
                                    }));
                                } else {
                                    lg.clear_from(&k_mv);
                                }
                            }
                            if let Some(ref cb) = on_hov_mv {
                                let ev_out = hit_idx.map(|idx| {
                                    let g = &geoms_hit[idx];
                                    ChartHoverEvent {
                                        chart_key: k_mv.clone(),
                                        series_id: Some(g.id.clone()),
                                        category: g.label.clone(),
                                        index: g.index,
                                        value: Some(g.value),
                                    }
                                });
                                cb(sa, ev_out, tx);
                            }
                        }
                    }
                },
            ))
            .on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    if !enable_select || d.phase != Phase::Down {
                        return;
                    }
                    let cur = st_dn
                        .get::<PieUiState>(&sc_dn, &k_dn)
                        .unwrap_or_default();
                    let active_pull = cur.hovered_id.as_deref().or(cur.selected_id.as_deref());
                    if let Some(idx) = hit_slice_at(
                        d.x,
                        d.y,
                        d.w,
                        d.h,
                        hit_inner,
                        hit_outer,
                        &geoms_click,
                        active_pull,
                        pullout_val,
                        base_start_rad,
                    ) {
                        let g = geoms_click[idx].clone();
                        st_dn.update(&sc_dn, &k_dn, PieUiState::default, |u| {
                            if u.selected_id.as_deref() == Some(g.id.as_str()) {
                                u.selected_id = None;
                            } else {
                                u.selected_id = Some(g.id.clone());
                            }
                        });
                        if let Some(ref cb) = on_sel {
                            cb(sa, ChartSelectEvent::new(g.id, g.label, g.index, g.value), tx);
                        }
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<PieUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hovered_id;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, PieUiState::default, |u| {
                            u.hovered_id = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if let Some(ref lg) = lg_ex {
                        lg.clear_from(&k_ex);
                    }
                }
            });
        let ring_host = el()
            .size(box_w, box_h)
            .shrink_by(0.0)
            .child(ring_box)
            .child(tip);
        let ring_box = self.parts.apply_part(PieDonutChartPart::Ring, ring_host, theme);

        let header = self.title.map(|t| {
            let hdr = row().w_full().justify_between().center_y().child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
            self.parts.apply_part(PieDonutChartPart::Header, hdr, theme)
        });

        let legend_el = if self.show_legend {
            let is_horiz_leg = matches!(
                self.legend_position,
                ChartLegendPosition::Top | ChartLegendPosition::Bottom
            );
            let mut legend = if is_horiz_leg {
                row()
                    .w_full()
                    .min_w(0.0)
                    .flex_wrap()
                    .justify_center()
                    .items_center()
                    .gap(6.0)
                    .shrink_by(0.0)
            } else {
                col().w(208.0).shrink_by(0.0).min_w(0.0).gap(6.0)
            };
            for (i, s) in self.slices.iter().enumerate() {
                let is_vis = if ctrl_toggle {
                    s.visible
                } else {
                    s.visible && !ui.hidden_ids.contains(&s.id)
                };
                let slice_color = s.color.unwrap_or(palette[i % palette.len()]);
                let pct = if is_vis && active_total > 0.0 {
                    (s.value / active_total) * 100.0
                } else {
                    0.0
                };
                let is_active = active_id_ref == Some(s.id.as_str());
                let sid = s.id.clone();
                let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
                let cb_t = self.on_toggle_slice.clone();
                let (st_lh, sc_lh, k_lh) = (store.clone(), scope.clone(), self.key.clone());
                let sid_lh = s.id.clone();

                let pill_fill = if is_active { rec } else { Color::TRANSPARENT };
                let mut row_el = row()
                    .key(format!("{}/legend-{}", self.key, s.id))
                    .role("button")
                    .label(format!(
                        "{} {} ({:.1}%)",
                        s.label,
                        format_chart_number(s.value, self.decimals),
                        pct
                    ))
                    .checked(is_vis)
                    .radius(theme.border_radius_sm)
                    .fill(pill_fill)
                    .border(
                        1.0,
                        if is_active {
                            scale_alpha(slice_color, 0.6)
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .opacity(if is_vis { 1.0 } else { 0.5 })
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_hover_change_any(move |inside, _tx| {
                        let cur = st_lh
                            .get::<PieUiState>(&sc_lh, &k_lh)
                            .unwrap_or_default()
                            .hovered_id;
                        if inside && cur.as_deref() != Some(sid_lh.as_str()) {
                            st_lh.update(&sc_lh, &k_lh, PieUiState::default, |u| {
                                u.hovered_id = Some(sid_lh.clone());
                            });
                        } else if !inside && cur.as_deref() == Some(sid_lh.as_str()) {
                            st_lh.update(&sc_lh, &k_lh, PieUiState::default, |u| {
                                u.hovered_id = None;
                            });
                        }
                    })
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let next_vis = !is_vis;
                        if !ctrl_toggle {
                            st_t.update(&sc_t, &k_t, PieUiState::default, |u| {
                                if next_vis {
                                    u.hidden_ids.remove(&sid);
                                } else {
                                    u.hidden_ids.insert(sid.clone());
                                    if u.hovered_id.as_deref() == Some(sid.as_str()) {
                                        u.hovered_id = None;
                                    }
                                    if u.selected_id.as_deref() == Some(sid.as_str()) {
                                        u.selected_id = None;
                                    }
                                }
                            });
                        }
                        if let Some(f) = &cb_t {
                            f(sa, &sid, next_vis, tx);
                        }
                    }))
                    .child(
                        el().size(9.0, 9.0)
                            .radius(4.5)
                            .shrink_by(0.0)
                            .fill(if is_vis {
                                slice_color
                            } else {
                                theme.color_text_quaternary
                            }),
                    )
                    .child(
                        text(s.label.clone())
                            .font(TextStyle::new(12.0, 500.0).lh(16.0))
                            .color(theme.color_text)
                            .truncate(),
                    )
                    .child(
                        text(format_chart_number(s.value, self.decimals))
                            .shrink_by(0.0)
                            .font(theme.font_tabular(11.5).lh(15.0))
                            .color(sec_fg),
                    );
                let pct_txt = text(format!("{pct:.1}%"))
                    .shrink_by(0.0)
                    .font(theme.font_tabular(11.0).lh(15.0))
                    .color(theme.color_text);
                if is_horiz_leg {
                    row_el = row_el
                        .px(6.0)
                        .py(2.0)
                        .min_h(22.0)
                        .gap(5.0)
                        .shrink_by(0.0)
                        .child(pct_txt);
                } else {
                    row_el = row_el
                        .w_full()
                        .px(8.0)
                        .h(26.0)
                        .gap(8.0)
                        .child(pct_txt.w(42.0));
                }
                legend = legend.child(row_el);
            }
            Some(self.parts.apply_part(PieDonutChartPart::Legend, legend, theme))
        } else {
            None
        };

        let plot_holder = row().w_full().min_w(0.0).shrink_by(0.0).center().child(ring_box);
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
                plot_holder,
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
    fn relax_label_ys_separates_crowded_labels() {
        let mut items = vec![(0, 50.0), (1, 51.0), (2, 52.0), (3, 53.0)];
        relax_label_ys(&mut items, 10.0, 180.0, 20.0);
        for win in items.windows(2) {
            assert!(win[1].1 - win[0].1 >= 19.9);
        }
        assert!(items.iter().all(|&(_, y)| (10.0..=180.0).contains(&y)));
    }

    #[test]
    fn builds_pullout_and_legend_positions() {
        let slices = vec![
            PieSlice::new("p1", "Core", 45.0),
            PieSlice::new("p2", "Ext", 35.0),
            PieSlice::new("p3", "Ops", 20.0),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = PieDonutChart::new("pd-t", slices.clone())
                .offset_pullout(10.0)
                .legend_position(ChartLegendPosition::Bottom)
                .element_select(true)
                .build(&cx);
        }
    }

    #[test]
    fn hit_slice_midpoint_matches_center_label_all_quadrants() {
        let items = [
            ("q1", "Q1 TopRight", 25.0_f64),
            ("q2", "Q2 BotRight", 25.0_f64),
            ("q3", "Q3 BotLeft", 25.0_f64),
            ("q4", "Q4 TopLeft", 25.0_f64),
        ];
        let total = 100.0;
        let mut cursor = -FRAC_PI_2;
        let geoms: Vec<SliceGeom> = items
            .iter()
            .enumerate()
            .map(|(i, &(id, lbl, val))| {
                let sweep = ((val / total) as f32) * TAU;
                let g = SliceGeom {
                    index: i,
                    id: id.into(),
                    label: lbl.into(),
                    value: val,
                    pct: val / total * 100.0,
                    color: Color::WHITE,
                    start_rad: cursor,
                    sweep_rad: sweep,
                    mid_rad: cursor + sweep * 0.5,
                };
                cursor += sweep;
                g
            })
            .collect();

        let (w, h) = (320.0_f32, 240.0_f32);
        let r_mid = 76.0_f32;
        for g in &geoms {
            let px = w * 0.5 + g.mid_rad.cos() * r_mid;
            let py = h * 0.5 + g.mid_rad.sin() * r_mid;
            let hit = hit_slice_at(px, py, w, h, 50.0, 100.0, &geoms, None, 0.0, -FRAC_PI_2)
                .expect("slice midpoint must hit");
            assert_eq!(geoms[hit].id, g.id);
            let (lbl, val, pct) =
                resolve_center_summary(&geoms, Some(&geoms[hit].id), "Total", total, 0, "Empty");
            assert_eq!(lbl, g.label);
            assert_eq!(val, format_chart_number(g.value, 0));
            assert_eq!(pct, format!("{:.1}%", g.pct));
        }

        // Unhovered falls back to total.
        let (lbl, val, pct) = resolve_center_summary(&geoms, None, "Total", total, 0, "Empty");
        assert_eq!(lbl, "Total");
        assert_eq!(val, "100");
        assert!(pct.is_empty());
    }

    #[test]
    fn builds_semi_quarter_rounded_and_linked_pies() {
        let slices = vec![
            PieSlice::new("s1", "A", 40.0),
            PieSlice::new("s2", "B", 35.0),
            PieSlice::new("s3", "C", 25.0),
        ];
        let link = ChartLinkGroup::new("dual-pie");
        let rounded = rounded_annular_sector_poly(100.0, 100.0, 40.0, 80.0, -PI, -FRAC_PI_2, 8.0);
        assert!(rounded.len() >= 12);
        assert!(rounded.iter().all(|p| p[0].is_finite() && p[1].is_finite()));

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = PieDonutChart::new("pd-semi", slices.clone())
                .semi_circle()
                .corner_radius(6.0)
                .link_group(link.clone())
                .build(&cx);
            let _ = PieDonutChart::new("pd-qtr", slices.clone())
                .quarter_circle()
                .pie()
                .corner_radius(4.0)
                .link_group(link.clone())
                .build(&cx);
        }
    }

    #[test]
    fn arc_bounds_clamp_dividers_and_inner_labels_fit_safely() {
        // Replay Bench donut: size=144, inner_ratio=0.58.
        let sz = 144.0_f32;
        let outer_r = sz * 0.5;
        let inner_r = (outer_r * 0.58).max(16.0);
        let stroke_w = (outer_r - inner_r).max(8.0).min(sz * 0.44);
        let (r_in, r_out) = arc_radial_bounds(sz, stroke_w, false);
        assert!(r_in > 0.0 && r_out < outer_r, "donut bounds [{r_in}, {r_out}] must stay inside outer_r={outer_r}");

        let (pie_in, pie_out) = arc_radial_bounds(sz, stroke_w, true);
        assert_eq!(pie_in, 0.0);
        assert!(pie_out < outer_r, "solid pie bounds must stay inside outer_r={outer_r}");

        // Replay Bench slices (44%, 32%, 24%) fit cleanly inside the 144px donut band.
        let mid_r = (r_in + r_out) * 0.5;
        let mut cursor = -FRAC_PI_2;
        for pct in [44.0_f32, 32.0, 24.0] {
            let sweep = pct / 100.0 * TAU;
            let mid = cursor + sweep * 0.5;
            let lbl = format!("{pct:.0}%");
            let lbl_w = (lbl.len() as f32 * 6.0 + 4.0).clamp(18.0, 30.0);
            assert!(
                inner_label_box_fits(r_in, r_out, true, mid_r, sweep, mid, lbl_w, 12.0),
                "expected {lbl} to fit in 144px Replay Bench donut"
            );
            cursor += sweep;
        }

        // Thin ring (size=112, inner_ratio=0.78) suppresses inner labels.
        let thin_outer = 56.0_f32;
        let thin_inner = thin_outer * 0.78;
        let thin_sw = (thin_outer - thin_inner).max(8.0);
        let (tr_in, tr_out) = arc_radial_bounds(112.0, thin_sw, false);
        assert!(!inner_label_box_fits(
            tr_in,
            tr_out,
            true,
            (tr_in + tr_out) * 0.5,
            TAU * 0.44,
            0.0,
            22.0,
            12.0
        ));

        // Tiny chord (3% slice) suppresses inner labels.
        assert!(!inner_label_box_fits(
            r_in,
            r_out,
            true,
            mid_r,
            TAU * 0.03,
            0.0,
            18.0,
            12.0
        ));
    }
}
