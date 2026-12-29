//! Hierarchical concentric ring [`SunburstChart`] (`@ant-design/plots` `Sunburst`) rendered
//! 1:1 via `canvas_with` (true circular arcs with 1px background dividers, zero aspect stretch),
//! supporting branch-inherited colors modulated by depth for Light & Dark themes, click-to-drilldown
//! with center return ring & breadcrumb trail, `Esc` pop-up navigation, full ancestor-to-descendant
//! hover highlighting, non-overlapping adaptive sector labels, and opaque path tooltips.
//! Strict `0-FPS` idle.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{hex, mix};
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, paint_annular_sector, paint_disc, paint_ring_stroke,
};
use super::plot_kit::{
    ChartAnimate, chart_enter_progress, render_gliding_tooltip,
};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};

const FULL_RING_EPS: f32 = 1e-3;
const LABEL_FONT_SIZE: f32 = 10.5;
const LABEL_LINE_H: f32 = 13.0;

#[inline]
fn sanitize_value(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

/// Recursive hierarchy node for [`SunburstChart`].
#[derive(Clone, Debug)]
pub struct SunburstNode {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
    pub children: Vec<SunburstNode>,
}

impl SunburstNode {
    /// Creates a leaf node, sanitizing negative or non-finite values to `0.0`.
    pub fn leaf(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: sanitize_value(value),
            color: None,
            children: Vec::new(),
        }
    }

    /// Creates a parent group node whose value is the sum of its positive finite descendants.
    pub fn group(
        id: impl Into<String>,
        label: impl Into<String>,
        children: Vec<SunburstNode>,
    ) -> Self {
        let sum = children
            .iter()
            .map(Self::total_value)
            .fold(0.0_f64, |acc, v| sanitize_value(acc + v));
        Self {
            id: id.into(),
            label: label.into(),
            value: sum,
            color: None,
            children,
        }
    }

    /// Overrides the branch base color inherited by descendants of this node.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns the sanitized total positive finite value represented by this subtree.
    pub fn total_value(&self) -> f64 {
        if self.children.is_empty() {
            sanitize_value(self.value)
        } else {
            self.children
                .iter()
                .map(Self::total_value)
                .fold(0.0_f64, |acc, v| sanitize_value(acc + v))
        }
    }
}

/// Semantic sub-parts exposed by [`SunburstChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SunburstPart {
    Root,
    Header,
    Breadcrumb,
    Plot,
    Tooltip,
}

/// Payload emitted when a sector is clicked inside [`SunburstChart`].
#[derive(Clone, Debug)]
pub struct SunburstSelectEvent {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub path: Vec<String>,
    pub is_group: bool,
}

/// Type-erased selection handler for [`SunburstChart`].
pub type SunburstSelectFn = Rc<dyn Fn(StateAccess<'_>, SunburstSelectEvent, &mut Tx)>;

#[derive(Clone, Debug)]
struct SunburstUiState {
    drill_path: Vec<String>,
    hover_path: Option<Vec<String>>,
    selected_path: Option<Vec<String>>,
    hover_center: bool,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for SunburstUiState {
    fn default() -> Self {
        Self {
            drill_path: Vec::new(),
            hover_path: None,
            selected_path: None,
            hover_center: false,
            hover_pos: [0.0, 0.0],
            measured_w: 520.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct AngleSpan {
    start: f32,
    end: f32,
}

#[derive(Clone, Copy, Debug)]
struct ArcBounds {
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
}

struct PathPrefix<'a> {
    ids: &'a [String],
    labels: &'a [String],
}

#[derive(Clone, Copy)]
struct SunburstStyle<'a> {
    palette: &'a [Color; 10],
    bg: Color,
    dark: bool,
    max_depth: Option<usize>,
    inner_ratio: f32,
}

#[derive(Clone, Debug)]
struct SunburstSector {
    path_ids: Vec<String>,
    path_labels: Vec<String>,
    label: String,
    depth: usize,
    has_children: bool,
    value: f64,
    parent_value: f64,
    grand_total: f64,
    a0: f32,
    a1: f32,
    color: Color,
}

#[derive(Clone, Debug)]
struct SunburstLayout {
    sectors: Vec<SunburstSector>,
    crumbs: Vec<(Vec<String>, String)>,
    active_drill: Vec<String>,
    drilled_label: Option<String>,
    drilled_color: Option<Color>,
    drill_total: f64,
    #[cfg(test)]
    grand_total: f64,
    max_ring_depth: usize,
    inner_ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SunburstHit {
    None,
    Center,
    Sector(usize),
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

fn modulate_depth_color(base: Color, depth: usize, bg: Color, dark: bool) -> Color {
    let step = depth.saturating_sub(1).min(4) as f32;
    if step <= 0.0 {
        return base;
    }
    if dark {
        mix(bg, base, (0.15 * step).min(0.46))
    } else {
        mix(Color::WHITE, base, (0.17 * step).min(0.50))
    }
}

struct LayoutCollectCtx<'a> {
    palette: &'a [Color; 10],
    bg: Color,
    dark: bool,
    grand_total: f64,
    max_depth: Option<usize>,
    sectors: &'a mut Vec<SunburstSector>,
}

fn collect_sunburst_level(
    nodes: &[SunburstNode],
    span: AngleSpan,
    depth: usize,
    prefix: PathPrefix<'_>,
    inherited_color: Option<Color>,
    ctx: &mut LayoutCollectCtx<'_>,
) {
    if let Some(cap) = ctx.max_depth
        && depth > cap
    {
        return;
    }
    let total_span = span.end - span.start;
    if !total_span.is_finite() || total_span <= 1e-5 {
        return;
    }

    let positive: Vec<(usize, f64)> = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let v = n.total_value();
            if v > 0.0 && v.is_finite() {
                Some((i, v))
            } else {
                None
            }
        })
        .collect();
    if positive.is_empty() {
        return;
    }

    let parent_total: f64 = positive.iter().map(|(_, v)| *v).sum();
    if !parent_total.is_finite() || parent_total <= 0.0 {
        return;
    }

    let mut cur_a = span.start;
    let last_pos = positive.len() - 1;
    for (pos_idx, &(orig_idx, val)) in positive.iter().enumerate() {
        let node = &nodes[orig_idx];
        let next_a = if pos_idx == last_pos {
            span.end
        } else {
            let frac = (val / parent_total).clamp(0.0, 1.0) as f32;
            (cur_a + total_span * frac).min(span.end)
        };
        let sweep = next_a - cur_a;
        if sweep <= 1e-5 {
            cur_a = next_a;
            continue;
        }

        let base_color = if depth == 1 {
            node.color.unwrap_or(ctx.palette[pos_idx % ctx.palette.len()])
        } else {
            node.color
                .unwrap_or_else(|| inherited_color.unwrap_or(ctx.palette[pos_idx % ctx.palette.len()]))
        };
        let fill = modulate_depth_color(base_color, depth, ctx.bg, ctx.dark);

        let mut path_ids = Vec::with_capacity(prefix.ids.len() + 1);
        path_ids.extend_from_slice(prefix.ids);
        path_ids.push(node.id.clone());

        let mut path_labels = Vec::with_capacity(prefix.labels.len() + 1);
        path_labels.extend_from_slice(prefix.labels);
        path_labels.push(node.label.clone());

        let has_children = node.children.iter().any(|c| c.total_value() > 0.0);
        ctx.sectors.push(SunburstSector {
            path_ids: path_ids.clone(),
            path_labels: path_labels.clone(),
            label: node.label.clone(),
            depth,
            has_children,
            value: val,
            parent_value: parent_total,
            grand_total: ctx.grand_total,
            a0: cur_a,
            a1: next_a,
            color: fill,
        });

        if has_children {
            collect_sunburst_level(
                &node.children,
                AngleSpan { start: cur_a, end: next_a },
                depth + 1,
                PathPrefix {
                    ids: &path_ids,
                    labels: &path_labels,
                },
                Some(base_color),
                ctx,
            );
        }
        cur_a = next_a;
    }
}

fn compute_sunburst_layout(
    nodes: &[SunburstNode],
    drill_path: &[String],
    root_label: &str,
    style: SunburstStyle<'_>,
) -> SunburstLayout {
    let grand_total: f64 = nodes
        .iter()
        .map(SunburstNode::total_value)
        .fold(0.0_f64, |acc, v| sanitize_value(acc + v));

    let mut cur_slice: &[SunburstNode] = nodes;
    let mut crumbs: Vec<(Vec<String>, String)> = vec![(Vec::new(), root_label.to_owned())];
    let mut active_drill: Vec<String> = Vec::new();
    let mut prefix_labels: Vec<String> = Vec::new();
    let mut drilled_label: Option<String> = None;
    let mut drilled_color: Option<Color> = None;

    for step_id in drill_path {
        let found = cur_slice
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == *step_id && n.children.iter().any(|c| c.total_value() > 0.0));
        if let Some((idx, node)) = found {
            active_drill.push(node.id.clone());
            prefix_labels.push(node.label.clone());
            drilled_label = Some(node.label.clone());
            drilled_color = Some(node.color.unwrap_or(style.palette[idx % style.palette.len()]));
            crumbs.push((active_drill.clone(), node.label.clone()));
            cur_slice = &node.children;
        } else {
            break;
        }
    }

    let drill_total: f64 = cur_slice
        .iter()
        .map(SunburstNode::total_value)
        .fold(0.0_f64, |acc, v| sanitize_value(acc + v));

    let mut sectors = Vec::new();
    if drill_total > 0.0 {
        let mut collect = LayoutCollectCtx {
            palette: style.palette,
            bg: style.bg,
            dark: style.dark,
            grand_total: grand_total.max(drill_total),
            max_depth: style.max_depth,
            sectors: &mut sectors,
        };
        collect_sunburst_level(
            cur_slice,
            AngleSpan {
                start: -FRAC_PI_2,
                end: -FRAC_PI_2 + TAU,
            },
            1,
            PathPrefix {
                ids: &active_drill,
                labels: &prefix_labels,
            },
            drilled_color,
            &mut collect,
        );
    }

    let max_ring_depth = sectors.iter().map(|s| s.depth).max().unwrap_or(1).max(1);
    SunburstLayout {
        sectors,
        crumbs,
        active_drill,
        drilled_label,
        drilled_color,
        drill_total,
        #[cfg(test)]
        grand_total,
        max_ring_depth,
        inner_ratio: style.inner_ratio,
    }
}

#[inline]
fn ring_bounds(cw: f32, ch: f32) -> ([f32; 2], f32) {
    let min_dim = cw.min(ch).max(40.0);
    let pad = (min_dim * 0.055).clamp(10.0, 20.0);
    let outer_r = (min_dim * 0.5 - pad).max(20.0);
    ([cw * 0.5, ch * 0.5], outer_r)
}

#[inline]
fn inner_radius(outer_r: f32, inner_ratio: f32) -> f32 {
    if outer_r < 34.0 {
        outer_r * 0.28
    } else {
        (outer_r * inner_ratio).clamp(18.0, (outer_r - 16.0).max(18.0))
    }
}

#[inline]
fn sector_radii(outer_r: f32, inner_ratio: f32, max_depth: usize, depth: usize) -> (f32, f32) {
    let in_r = inner_radius(outer_r, inner_ratio);
    let ring_w = ((outer_r - in_r) / max_depth.max(1) as f32).max(1.0);
    let d0 = depth.saturating_sub(1) as f32;
    (in_r + d0 * ring_w, in_r + depth as f32 * ring_w)
}

fn is_path_related(sector_path: &[String], hover_path: &[String]) -> bool {
    sector_path.starts_with(hover_path) || hover_path.starts_with(sector_path)
}

fn normalize_angle_from_top(rad: f32) -> f32 {
    let mut a = rad;
    while a < -FRAC_PI_2 {
        a += TAU;
    }
    while a >= -FRAC_PI_2 + TAU {
        a -= TAU;
    }
    a
}

fn hit_test_sunburst(pt: [f32; 2], cw: f32, ch: f32, layout: &SunburstLayout) -> SunburstHit {
    if layout.sectors.is_empty() {
        return SunburstHit::None;
    }
    let ([cx, cy], outer_r) = ring_bounds(cw, ch);
    let in_r = inner_radius(outer_r, layout.inner_ratio);
    let dx = pt[0] - cx;
    let dy = pt[1] - cy;
    let r = dx.hypot(dy);
    if !r.is_finite() {
        return SunburstHit::None;
    }
    if r < in_r {
        return SunburstHit::Center;
    }
    if r > outer_r {
        return SunburstHit::None;
    }
    let ring_w = ((outer_r - in_r) / layout.max_ring_depth.max(1) as f32).max(1.0);
    let depth = (((r - in_r) / ring_w).floor() as usize + 1).clamp(1, layout.max_ring_depth);
    let ang = normalize_angle_from_top(dy.atan2(dx));
    for (idx, s) in layout.sectors.iter().enumerate() {
        if s.depth == depth && ang >= s.a0 - 1e-4 && ang <= s.a1 + 1e-4 {
            return SunburstHit::Sector(idx);
        }
    }
    SunburstHit::None
}

fn paint_annular_sector_arc(
    shape: Shape,
    center: [f32; 2],
    arc: ArcBounds,
    color: Color,
) -> Shape {
    paint_annular_sector(shape, center, arc.r0, arc.r1, arc.a0, arc.a1, color)
}

fn paint_sector_outline(
    mut shape: Shape,
    center: [f32; 2],
    b: ArcBounds,
    width: f32,
    color: Color,
) -> Shape {
    let sweep = (b.a1 - b.a0).abs();
    if sweep >= TAU - FULL_RING_EPS {
        shape = paint_ring_stroke(shape, center[0], center[1], b.r1 - width * 0.5, width, color);
        paint_ring_stroke(shape, center[0], center[1], b.r0 + width * 0.5, width, color)
    } else {
        let steps = ((sweep / 0.055).ceil() as usize).clamp(6, 72);
        let outer_arc: Vec<[f32; 2]> = (0..=steps)
            .map(|i| {
                let a = b.a0 + (b.a1 - b.a0) * (i as f32 / steps as f32);
                [center[0] + a.cos() * b.r1, center[1] + a.sin() * b.r1]
            })
            .collect();
        let inner_arc: Vec<[f32; 2]> = (0..=steps)
            .map(|i| {
                let a = b.a0 + (b.a1 - b.a0) * (i as f32 / steps as f32);
                [center[0] + a.cos() * b.r0, center[1] + a.sin() * b.r0]
            })
            .collect();
        shape = shape.stroke_with(outer_arc, false, width, LineCap::Round, color);
        shape = shape.stroke_with(inner_arc, false, width, LineCap::Round, color);
        shape = shape.segment(
            [center[0] + b.a0.cos() * b.r0, center[1] + b.a0.sin() * b.r0],
            [center[0] + b.a0.cos() * b.r1, center[1] + b.a0.sin() * b.r1],
            width,
            LineCap::Round,
            color,
        );
        shape.segment(
            [center[0] + b.a1.cos() * b.r0, center[1] + b.a1.sin() * b.r0],
            [center[0] + b.a1.cos() * b.r1, center[1] + b.a1.sin() * b.r1],
            width,
            LineCap::Round,
            color,
        )
    }
}

fn estimate_label_width(label: &str, font_size: f32) -> f32 {
    label
        .chars()
        .map(|c| {
            if c > '\u{2E7F}' {
                font_size * 1.02
            } else {
                font_size * 0.58
            }
        })
        .sum::<f32>()
        + 2.0
}

fn box_fits_sector(mid: [f32; 2], size: [f32; 2], b: ArcBounds) -> bool {
    let r_min = b.r0 + 2.5;
    let r_max = b.r1 - 2.5;
    if r_max <= r_min {
        return false;
    }
    let sweep = b.a1 - b.a0;
    let full = sweep >= TAU - FULL_RING_EPS;
    let hw = size[0] * 0.5;
    let hh = size[1] * 0.5;
    let samples = [
        [mid[0] - hw, mid[1] - hh],
        [mid[0], mid[1] - hh],
        [mid[0] + hw, mid[1] - hh],
        [mid[0] - hw, mid[1] + hh],
        [mid[0], mid[1] + hh],
        [mid[0] + hw, mid[1] + hh],
    ];
    let ang_pad = 0.025_f32.min(sweep * 0.12);
    for [px, py] in samples {
        let r = px.hypot(py);
        if r < r_min || r > r_max {
            return false;
        }
        if !full {
            let mut rel = py.atan2(px) - b.a0;
            while rel < 0.0 {
                rel += TAU;
            }
            while rel >= TAU {
                rel -= TAU;
            }
            if rel < ang_pad || rel > sweep - ang_pad {
                return false;
            }
        }
    }
    true
}

fn choose_sector_label(label: &str, b: ArcBounds) -> Option<(String, f32, f32, f32)> {
    let sweep = b.a1 - b.a0;
    let ring_w = b.r1 - b.r0;
    if ring_w < LABEL_LINE_H + 4.0 || sweep < 0.14 || label.trim().is_empty() {
        return None;
    }
    let full = sweep >= TAU - FULL_RING_EPS;
    let r_mid = (b.r0 + b.r1) * 0.5;
    let arc_len = r_mid * sweep;
    let est_w = estimate_label_width(label, LABEL_FONT_SIZE);
    let est_h = LABEL_LINE_H;
    // Strictly hide any label that does not cleanly fit its slice arc length & thickness.
    if arc_len < est_w + 8.0 || ring_w < est_h + 4.0 {
        return None;
    }
    let mid_a = if full { -FRAC_PI_2 } else { (b.a0 + b.a1) * 0.5 };
    let mid = [mid_a.cos() * r_mid, mid_a.sin() * r_mid];
    if box_fits_sector(mid, [est_w, est_h], b) {
        Some((label.to_owned(), mid[0], mid[1], est_w))
    } else {
        None
    }
}

fn place_clamped_tooltip(
    anchor: [f32; 2],
    plot_w: f32,
    plot_h: f32,
    tip_w: f32,
    tip_h: f32,
) -> (f32, f32) {
    let tx = if anchor[0] > plot_w * 0.58 {
        anchor[0] - tip_w - 12.0
    } else {
        anchor[0] + 12.0
    };
    let ty = if anchor[1] > plot_h * 0.62 {
        anchor[1] - tip_h - 10.0
    } else {
        anchor[1] + 10.0
    };
    (
        tx.clamp(4.0, (plot_w - tip_w - 4.0).max(4.0)),
        ty.clamp(4.0, (plot_h - tip_h - 4.0).max(4.0)),
    )
}

fn sunburst_center_bg(theme: &AntTheme, is_drilled: bool, bg: Color, rec: Color) -> Color {
    if is_drilled {
        if theme.dark {
            hex(0x181B22)
        } else {
            rec
        }
    } else {
        bg
    }
}

fn sunburst_center_inks(theme: &AntTheme, is_drilled: bool, center_bg: Color) -> (Color, Color, Color) {
    if is_drilled && theme.dark {
        let fg = ensure_chart_aa_contrast(Color::WHITE, center_bg, true);
        let back_fg = ensure_chart_aa_contrast(theme.primary.hover, center_bg, true);
        (fg, fg, back_fg)
    } else {
        (
            ensure_chart_aa_contrast(theme.color_text_secondary, center_bg, theme.dark),
            ensure_chart_aa_contrast(theme.color_text, center_bg, theme.dark),
            ensure_chart_aa_contrast(theme.primary.text, center_bg, theme.dark),
        )
    }
}

fn hash_drill_replay_token(base: u64, active_drill: &[String]) -> u64 {
    let mut h = base.wrapping_add(0xcbf2_9ce4_8422_2325);
    for seg in active_drill {
        for b in seg.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Interactive multi-level concentric [`SunburstChart`] with drilldown, center return disc,
/// breadcrumbs, `Esc` pop-up navigation, ancestor-to-descendant hover highlight, and tooltips.
pub struct SunburstChart {
    key: String,
    title: Option<String>,
    nodes: Vec<SunburstNode>,
    height: f32,
    unit: String,
    decimals: usize,
    inner_ratio: f32,
    max_depth: Option<usize>,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<SunburstSelectFn>,
    parts: PartModifiers<SunburstPart>,
}

impl SunburstChart {
    /// Creates a new [`SunburstChart`] from top-level hierarchy nodes.
    pub fn new(key: impl Into<String>, nodes: Vec<SunburstNode>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            height: 320.0,
            unit: String::new(),
            decimals: 0,
            inner_ratio: 0.28,
            max_depth: None,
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(180.0);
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

    /// Sets the center hole radius ratio relative to outer radius (`0.14..=0.45`).
    pub fn inner_ratio(mut self, ratio: f32) -> Self {
        self.inner_ratio = if ratio.is_finite() {
            ratio.clamp(0.14, 0.45)
        } else {
            0.24
        };
        self
    }

    /// Caps visible concentric ring depth relative to the active drill root.
    pub fn max_depth(mut self, depth: usize) -> Self {
        self.max_depth = Some(depth.max(1));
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
        f: impl Fn(&mut S, SunburstSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SunburstPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let root_label = if is_zh { "全部" } else { "Root" };
        let empty_label = if is_zh { "暂无数据" } else { "No data" };
        let back_hint = if is_zh { "点击返回上级" } else { "Click to go up" };
        let drill_hint = if is_zh { "点击下钻" } else { "Click to drill down" };

        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<SunburstUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let layout = compute_sunburst_layout(
            &self.nodes,
            &ui.drill_path,
            root_label,
            SunburstStyle {
                palette: &palette,
                bg,
                dark: theme.dark,
                max_depth: self.max_depth,
                inner_ratio: self.inner_ratio,
            },
        );

        let plot_w = ui.measured_w.max(180.0);
        let plot_h = self.height;
        let active_hover_path = ui
            .hover_path
            .as_deref()
            .filter(|hp| layout.sectors.iter().any(|s| s.path_ids.as_slice() == *hp))
            .or_else(|| {
                ui.selected_path
                    .as_deref()
                    .filter(|sp| layout.sectors.iter().any(|s| s.path_ids.as_slice() == *sp))
            });
        let hover_sector_idx = active_hover_path.and_then(|hp| {
            layout
                .sectors
                .iter()
                .position(|s| s.path_ids.as_slice() == hp)
        });
        let is_drilled = !layout.active_drill.is_empty();
        let effective_replay = hash_drill_replay_token(self.replay_token, &layout.active_drill);
        let enter = chart_enter_progress(cx, &self.key, self.animate, effective_replay);
        let center_bg_resolved = sunburst_center_bg(theme, is_drilled, bg, rec);
        let (center_title_fg, center_val_fg, center_back_fg) =
            sunburst_center_inks(theme, is_drilled, center_bg_resolved);

        // Build breadcrumb bar
        let mut bc = row().min_w(0.0).gap(4.0).flex_wrap().center_y();
        for (i, (crumb_path, lbl)) in layout.crumbs.iter().enumerate() {
            let is_last = i + 1 == layout.crumbs.len();
            let target_path = crumb_path.clone();
            let st_b = store.clone();
            let sc_b = scope.clone();
            let k_b = self.key.clone();
            let fg = if is_last {
                ensure_chart_aa_contrast(theme.color_text, rec, theme.dark)
            } else {
                ensure_chart_aa_contrast(theme.primary.text, rec, theme.dark)
            };
            bc = bc.child(
                el().key(format!("{}/crumb-{i}", self.key))
                    .role("button")
                    .label(lbl.clone())
                    .px(7.0)
                    .h(20.0)
                    .radius(4.0)
                    .fill(rec)
                    .border(
                        1.0,
                        if is_last {
                            theme.color_border_secondary
                        } else {
                            theme.primary.border
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_b.update(&sc_b, &k_b, SunburstUiState::default, |u| {
                            u.drill_path = target_path.clone();
                            u.hover_path = None;
                            u.selected_path = None;
                            u.hover_center = false;
                        });
                    }))
                    .child(
                        text(lbl.clone())
                            .font(TextStyle::new(10.5, 500.0).lh(13.0))
                            .color(fg)
                            .truncate(),
                    ),
            );
            if !is_last {
                bc = bc.child(
                    text("/")
                        .font(TextStyle::new(10.5, 400.0).lh(13.0))
                        .color(sec_fg),
                );
            }
        }
        let bc = self.parts.apply_part(SunburstPart::Breadcrumb, bc, theme);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = self.title.clone() {
            header = header.child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut trail_row = row().gap(6.0).flex_wrap().center_y().child(bc);
        if is_drilled {
            let st_up = store.clone();
            let sc_up = scope.clone();
            let k_up = self.key.clone();
            trail_row = trail_row.child(
                el().key(format!("{}/back-btn", self.key))
                    .role("button")
                    .label(back_hint)
                    .px(7.0)
                    .h(20.0)
                    .radius(4.0)
                    .fill(rec)
                    .border(1.0, theme.primary.border)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_up.update(&sc_up, &k_up, SunburstUiState::default, |u| {
                            u.drill_path.pop();
                            u.hover_path = None;
                            u.selected_path = None;
                            u.hover_center = false;
                        });
                    }))
                    .child(
                        text(if is_zh { "← 返回上级" } else { "← Up" })
                            .font(TextStyle::new(10.5, 500.0).lh(13.0))
                            .color(ensure_chart_aa_contrast(theme.primary.text, rec, theme.dark)),
                    ),
            );
        }
        header = header.child(trail_row);
        let header = self.parts.apply_part(SunburstPart::Header, header, theme);

        // Empty state when there are no positive finite values
        let plot = if layout.sectors.is_empty() {
            let empty_plot = el()
                .key(format!("{}/plot", self.key))
                .w_full()
                .min_w(0.0)
                .h(plot_h)
                .radius(theme.border_radius)
                .fill(rec)
                .center()
                .clip_x()
                .clip_y()
                .child(
                    text(empty_label)
                        .font(TextStyle::new(12.5, 400.0).lh(16.0))
                        .color(ensure_chart_aa_contrast(
                            theme.color_text_secondary,
                            rec,
                            theme.dark,
                        )),
                );
            self.parts.apply_part(SunburstPart::Plot, empty_plot, theme)
        } else {
            let draw_sectors = layout.sectors.clone();
            let draw_max_d = layout.max_ring_depth;
            let draw_in_ratio = layout.inner_ratio;
            let draw_hover = active_hover_path.map(<[String]>::to_vec);
            let draw_outline_c = theme.primary.base;
            let draw_drilled_c = layout.drilled_color;
            let draw_bg = bg;
            let draw_center_bg = center_bg_resolved;
            let draw_dark = theme.dark;

            let ring_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let ([cx_p, cy_p], outer_r) = ring_bounds(cw, ch);
                let in_r = inner_radius(outer_r, draw_in_ratio);

                let mut shape = Shape::with_capacity(draw_sectors.len() * 2 + draw_max_d + 4);

                // 1. Fill concentric annular sectors via single-primitive seamless polygons / compound rings
                for s in &draw_sectors {
                    let (r0, r1) = sector_radii(outer_r, draw_in_ratio, draw_max_d, s.depth);
                    let related = draw_hover
                        .as_deref()
                        .is_none_or(|hp| is_path_related(&s.path_ids, hp));
                    let fill = if related { s.color } else { scale_alpha(s.color, 0.32) };
                    shape = paint_annular_sector_arc(
                        shape,
                        [cx_p, cy_p],
                        ArcBounds {
                            r0,
                            r1,
                            a0: s.a0,
                            a1: s.a1,
                        },
                        fill,
                    );
                }

                // 2. Crisp 1.5px background dividers between rings and sibling sectors
                for d in 0..=draw_max_d {
                    let r = if d == 0 {
                        in_r
                    } else {
                        sector_radii(outer_r, draw_in_ratio, draw_max_d, d).1
                    };
                    shape = paint_ring_stroke(shape, cx_p, cy_p, r, 1.5, draw_bg);
                }
                let angles_match = |a: f32, b: f32| {
                    let d = (a - b).rem_euclid(TAU);
                    d < 1e-3 || d > TAU - 1e-3
                };
                for s in &draw_sectors {
                    if s.a1 - s.a0 < TAU - FULL_RING_EPS {
                        let (r0, r1) = sector_radii(outer_r, draw_in_ratio, draw_max_d, s.depth);
                        let dx0 = s.a0.cos();
                        let dy0 = s.a0.sin();
                        shape = shape.segment(
                            [cx_p + dx0 * r0, cy_p + dy0 * r0],
                            [cx_p + dx0 * r1, cy_p + dy0 * r1],
                            1.5,
                            LineCap::Butt,
                            draw_bg,
                        );
                        let has_adjacent_next = draw_sectors
                            .iter()
                            .any(|other| other.depth == s.depth && angles_match(other.a0, s.a1));
                        if !has_adjacent_next {
                            let dx1 = s.a1.cos();
                            let dy1 = s.a1.sin();
                            shape = shape.segment(
                                [cx_p + dx1 * r0, cy_p + dy1 * r0],
                                [cx_p + dx1 * r1, cy_p + dy1 * r1],
                                1.5,
                                LineCap::Butt,
                                draw_bg,
                            );
                        }
                    }
                }

                // 3. Center return disc
                shape = paint_disc(shape, cx_p, cy_p, (in_r - 1.0).max(4.0), draw_center_bg);
                if let Some(dc) = draw_drilled_c {
                    shape = paint_ring_stroke(
                        shape,
                        cx_p,
                        cy_p,
                        (in_r - 2.0).max(4.0),
                        1.75,
                        scale_alpha(dc, if draw_dark { 0.96 } else { 0.82 }),
                    );
                }

                // 4. Crisp brand highlight outline on the exact hovered sector
                if let Some(hp) = draw_hover.as_deref()
                    && let Some(hs) = draw_sectors.iter().find(|s| s.path_ids.as_slice() == hp)
                {
                    let (r0, r1) = sector_radii(outer_r, draw_in_ratio, draw_max_d, hs.depth);
                    shape = paint_sector_outline(
                        shape,
                        [cx_p, cy_p],
                        ArcBounds {
                            r0,
                            r1,
                            a0: hs.a0,
                            a1: hs.a1,
                        },
                        2.0,
                        draw_outline_c,
                    );
                }

                shape
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert();

            let layout_mv = layout.clone();
            let layout_dr = layout.clone();
            let st_lay = store.clone();
            let sc_lay = scope.clone();
            let k_lay = self.key.clone();
            let st_mv = store.clone();
            let sc_mv = scope.clone();
            let k_mv = self.key.clone();
            let st_ex = store.clone();
            let sc_ex = scope.clone();
            let k_ex = self.key.clone();
            let st_dr = store.clone();
            let sc_dr = scope.clone();
            let k_dr = self.key.clone();

            // Center the ring canvas, sector labels, and center readout inside a shared
            // square stage so Frame 0 matches exact drawn coordinates with zero `measured_w` lag.
            let stage_sz = plot_h.min(plot_w).max(80.0);
            let ([cx_p, cy_p], outer_r) = ring_bounds(stage_sz, stage_sz);
            let mut stage = el()
                .key(format!("{}/stage", self.key))
                .size(stage_sz, stage_sz)
                .shrink_by(0.0)
                .inert();
            let mut ring_visual = el()
                .key(format!("{}/ring-visual", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(ring_canvas);

            // Adaptive non-overlapping horizontal sector labels (only where 6-point check fits inside sector)
            for (idx, s) in layout.sectors.iter().enumerate() {
                let related = active_hover_path.is_none_or(|hp| is_path_related(&s.path_ids, hp));
                if active_hover_path.is_some() && !related {
                    continue;
                }
                let (r0, r1) = sector_radii(outer_r, layout.inner_ratio, layout.max_ring_depth, s.depth);
                if let Some((txt, rx, ry, bw)) = choose_sector_label(
                    &s.label,
                    ArcBounds {
                        r0,
                        r1,
                        a0: s.a0,
                        a1: s.a1,
                    },
                ) {
                    let ink = best_contrast_ink(s.color);
                    let lx = (cx_p + rx - bw * 0.5).clamp(2.0, (stage_sz - bw - 2.0).max(2.0));
                    let ly = (cy_p + ry - LABEL_LINE_H * 0.5)
                        .clamp(2.0, (stage_sz - LABEL_LINE_H - 2.0).max(2.0));
                    ring_visual = ring_visual.child(
                        el().key(format!("{}/lbl-{idx}", self.key))
                            .pin(Some(lx), Some(ly), None, None)
                            .w(bw)
                            .h(LABEL_LINE_H)
                            .clip_x()
                            .center()
                            .inert()
                            .child(
                                text(txt)
                                    .font(TextStyle::new(LABEL_FONT_SIZE, 500.0).lh(LABEL_LINE_H))
                                    .color(ink)
                                    .truncate(),
                            ),
                    );
                }
            }

            stage = stage.child(enter.wrap_sector_plot(
                cx,
                &self.key,
                ring_visual,
                bg,
                -FRAC_PI_2,
                TAU,
            ));

            // Center readout / return indicator (kept upright and crisp above sweep mask)
            let in_r = inner_radius(outer_r, layout.inner_ratio);
            let hole_d = (in_r * 1.72).max(28.0);
            let center_title = if let Some(hi) = hover_sector_idx {
                layout.sectors[hi].label.clone()
            } else {
                layout
                    .drilled_label
                    .clone()
                    .unwrap_or_else(|| root_label.to_owned())
            };
            let center_val = if let Some(hi) = hover_sector_idx {
                format!(
                    "{}{}",
                    format_chart_number(layout.sectors[hi].value, self.decimals),
                    self.unit
                )
            } else {
                format!(
                    "{}{}",
                    format_chart_number(layout.drill_total, self.decimals),
                    self.unit
                )
            };
            let mut center_col = col()
                .key(format!("{}/center", self.key))
                .pin(
                    Some(cx_p - hole_d * 0.5),
                    Some(cy_p - hole_d * 0.5),
                    None,
                    None,
                )
                .size(hole_d, hole_d)
                .center()
                .gap(1.0)
                .clip_x()
                .clip_y()
                .inert()
                .child(
                    text(center_title)
                        .font(TextStyle::new(10.0, 500.0).lh(13.0))
                        .color(center_title_fg)
                        .truncate(),
                )
                .child(
                    text(center_val)
                        .font(theme.font_tabular((in_r * 0.25).clamp(11.0, 15.0)).lh(17.0))
                        .color(center_val_fg)
                        .truncate(),
                );
            if is_drilled && hole_d >= 54.0 {
                center_col = center_col.child(
                    text(if is_zh { "← 返回" } else { "← Back" })
                        .font(TextStyle::new(9.5, 500.0).lh(12.0))
                        .color(center_back_fg)
                        .truncate(),
                );
            }
            stage = stage.child(center_col);

            let a11y_label = self
                .title
                .clone()
                .unwrap_or_else(|| if is_zh { "旭日图".into() } else { "Sunburst chart".into() });
            let on_sel_cb = self.on_select.clone();
            let mut plot = el()
                .key(format!("{}/plot", self.key))
                .role("region")
                .label(a11y_label)
                .w_full()
                .min_w(160.0)
                .h(plot_h)
                .focusable(true)
                .keyboard_focus_only()
                .clip_x()
                .clip_y()
                .cursor(
                    if hover_sector_idx.is_some()
                        || (is_drilled && ui.hover_center)
                    {
                        Cursor::Pointer
                    } else {
                        Cursor::Default
                    },
                )
                .on_layout_any(move |rect, _| {
                    let prev = st_lay
                        .get::<SunburstUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default()
                        .measured_w;
                    if rect[2] > 160.0 && (rect[2] - prev).abs() > 1.0 {
                        st_lay.update(&sc_lay, &k_lay, SunburstUiState::default, |u| {
                            u.measured_w = rect[2];
                        });
                    }
                })
                .on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |_, ev: PointerEvent, _| {
                        let cw = ev.w.max(1.0);
                        let ch = ev.h.max(1.0);
                        let (next_path, next_center) =
                            match hit_test_sunburst([ev.x, ev.y], cw, ch, &layout_mv) {
                                SunburstHit::Sector(idx) => {
                                    (Some(layout_mv.sectors[idx].path_ids.clone()), false)
                                }
                                SunburstHit::Center => (None, true),
                                SunburstHit::None => (None, false),
                            };
                        let cur = st_mv
                            .get::<SunburstUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default();
                        let pos_moved = next_path.is_some()
                            && ((ev.x - cur.hover_pos[0]).abs() > 1.5
                                || (ev.y - cur.hover_pos[1]).abs() > 1.5);
                        if cur.hover_path != next_path
                            || cur.hover_center != next_center
                            || pos_moved
                        {
                            st_mv.update(&sc_mv, &k_mv, SunburstUiState::default, |u| {
                                u.hover_path = next_path;
                                u.hover_center = next_center;
                                u.hover_pos = [ev.x, ev.y];
                            });
                        }
                    },
                ))
                .on_hover_change_any(move |inside, _| {
                    if !inside {
                        let cur = st_ex
                            .get::<SunburstUiState>(&sc_ex, &k_ex)
                            .unwrap_or_default();
                        if cur.hover_path.is_some() || cur.hover_center {
                            st_ex.update(&sc_ex, &k_ex, SunburstUiState::default, |u| {
                                u.hover_path = None;
                                u.hover_center = false;
                            });
                        }
                    }
                })
                .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                    if d.phase != Phase::Up || d.cancelled() || d.dx.hypot(d.dy) > 4.0 {
                        return;
                    }
                    let cw = d.w.max(1.0);
                    let ch = d.h.max(1.0);
                    match hit_test_sunburst([d.x, d.y], cw, ch, &layout_dr) {
                        SunburstHit::Sector(idx) => {
                            let s = &layout_dr.sectors[idx];
                            let next = s.path_ids.clone();
                            if s.has_children {
                                st_dr.update(&sc_dr, &k_dr, SunburstUiState::default, |u| {
                                    u.drill_path = next.clone();
                                    u.hover_path = None;
                                    u.selected_path = None;
                                    u.hover_center = false;
                                });
                            } else {
                                st_dr.update(&sc_dr, &k_dr, SunburstUiState::default, |u| {
                                    u.selected_path = if u.selected_path.as_deref() == Some(next.as_slice()) {
                                        None
                                    } else {
                                        Some(next.clone())
                                    };
                                });
                            }
                            if let Some(cb) = &on_sel_cb {
                                cb(
                                    sa,
                                    SunburstSelectEvent {
                                        id: s.path_ids.last().cloned().unwrap_or_default(),
                                        label: s.label.clone(),
                                        value: s.value,
                                        path: next,
                                        is_group: s.has_children,
                                    },
                                    tx,
                                );
                            }
                        }
                        SunburstHit::Center => {
                            if !layout_dr.active_drill.is_empty() {
                                st_dr.update(&sc_dr, &k_dr, SunburstUiState::default, |u| {
                                    u.drill_path.pop();
                                    u.hover_path = None;
                                    u.selected_path = None;
                                    u.hover_center = false;
                                });
                            }
                        }
                        SunburstHit::None => {}
                    }
                }))
                .child(
                    row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .center()
                        .inert()
                        .child(stage),
                );

            // Gliding opaque hover tooltip clamped inside canvas bounds
            let tip_content = hover_sector_idx.map(|hi| {
                let hs = &layout.sectors[hi];
                let parent_pct = if hs.parent_value > 0.0 {
                    (hs.value / hs.parent_value) * 100.0
                } else {
                    0.0
                };
                let total_pct = if hs.grand_total > 0.0 {
                    (hs.value / hs.grand_total) * 100.0
                } else {
                    0.0
                };
                let mut rows = vec![
                    ChartTooltipRow::new(
                        if is_zh { "数值" } else { "Value" },
                        format!("{}{}", format_chart_number(hs.value, self.decimals), self.unit),
                        Some(hs.color),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占父级" } else { "of Parent" },
                        format!("{parent_pct:.1}%"),
                        None,
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占总计" } else { "of Total" },
                        format!("{total_pct:.1}%"),
                        None,
                    ),
                ];
                if hs.has_children {
                    rows.push(ChartTooltipRow::new(
                        if is_zh { "交互" } else { "Action" },
                        drill_hint,
                        None,
                    ));
                } else if is_drilled {
                    rows.push(ChartTooltipRow::new(
                        if is_zh { "返回" } else { "Up" },
                        back_hint,
                        None,
                    ));
                }
                let tip_w = 224.0_f32.min((plot_w - 8.0).max(120.0));
                let tip_h = 34.0 + rows.len() as f32 * 18.0;
                let (tx, ty) = place_clamped_tooltip(ui.hover_pos, plot_w, plot_h, tip_w, tip_h);
                (hs.path_labels.join(" / "), rows, [tx, ty])
            });
            if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
                let tip_w = 224.0_f32.min((plot_w - 8.0).max(120.0));
                let tip = self
                    .parts
                    .apply_part(SunburstPart::Tooltip, tip.max_w(tip_w).clip_x(), theme);
                plot = plot.child(tip);
            }

            self.parts.apply_part(SunburstPart::Plot, plot, theme)
        };

        let st_esc = store;
        let sc_esc = scope;
        let k_esc = self.key.clone();
        let root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                let cur = st_esc
                    .get::<SunburstUiState>(&sc_esc, &k_esc)
                    .unwrap_or_default();
                if !cur.drill_path.is_empty()
                    || cur.hover_path.is_some()
                    || cur.selected_path.is_some()
                    || cur.hover_center
                {
                    st_esc.update(&sc_esc, &k_esc, SunburstUiState::default, |u| {
                        u.hover_path = None;
                        u.hover_center = false;
                        if u.selected_path.is_some() {
                            u.selected_path = None;
                        } else {
                            u.drill_path.pop();
                        }
                    });
                }
            }))
            .child(header)
            .child(plot);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;
    use antd_tokens::types::contrast_ratio;

    use super::*;

    fn sample_tree() -> Vec<SunburstNode> {
        vec![
            SunburstNode::group(
                "eng",
                "Engineering",
                vec![
                    SunburstNode::group(
                        "be",
                        "Backend",
                        vec![
                            SunburstNode::leaf("api", "API", 120.0),
                            SunburstNode::leaf("db", "Storage", 80.0),
                        ],
                    ),
                    SunburstNode::leaf("fe", "Frontend", 100.0),
                ],
            ),
            SunburstNode::group(
                "ops",
                "Cloud Ops",
                vec![
                    SunburstNode::leaf("compute", "Compute", 150.0),
                    SunburstNode::leaf("cdn", "Edge CDN", 50.0),
                ],
            ),
        ]
    }

    #[test]
    fn sunburst_angular_spans_partition_tau_without_nan() {
        let theme = AntTheme::light();
        let bg = chart_surface(&theme);
        let pal = chart_palette_10(&theme);
        let style = SunburstStyle {
            palette: &pal,
            bg,
            dark: false,
            max_depth: None,
            inner_ratio: 0.28,
        };
        let layout = compute_sunburst_layout(&sample_tree(), &[], "Root", style);
        assert!(!layout.sectors.is_empty());
        assert!((layout.grand_total - 500.0).abs() < 1e-6);

        let depth1_sum: f32 = layout
            .sectors
            .iter()
            .filter(|s| s.depth == 1)
            .map(|s| s.a1 - s.a0)
            .sum();
        assert!((depth1_sum - TAU).abs() < 1e-4, "depth1={depth1_sum}");

        for s in &layout.sectors {
            assert!(s.a0.is_finite() && s.a1.is_finite() && s.a1 > s.a0);
            assert!(s.value.is_finite() && s.value > 0.0);
            let ink = best_contrast_ink(s.color);
            assert!(contrast_ratio(ink, s.color) >= 4.5);
        }

        // Depth 2 children sum exactly to their depth 1 parent span
        let eng = layout.sectors.iter().find(|s| s.path_ids == ["eng"]).unwrap();
        let eng_kids: f32 = layout
            .sectors
            .iter()
            .filter(|s| s.depth == 2 && s.path_ids[0] == "eng")
            .map(|s| s.a1 - s.a0)
            .sum();
        assert!((eng_kids - (eng.a1 - eng.a0)).abs() < 1e-4);
    }

    #[test]
    fn sunburst_path_relationship_matches_ancestors_and_descendants() {
        let target = vec!["eng".to_owned(), "be".to_owned()];
        assert!(is_path_related(&["eng".to_owned()], &target));
        assert!(is_path_related(&["eng".to_owned(), "be".to_owned()], &target));
        assert!(is_path_related(
            &["eng".to_owned(), "be".to_owned(), "api".to_owned()],
            &target
        ));
        assert!(!is_path_related(&["eng".to_owned(), "fe".to_owned()], &target));
        assert!(!is_path_related(&["ops".to_owned()], &target));
    }

    #[test]
    fn sunburst_handles_edge_cases_and_drilldown() {
        let theme = AntTheme::dark();
        let bg = chart_surface(&theme);
        let pal = chart_palette_10(&theme);

        let base_style = SunburstStyle {
            palette: &pal,
            bg,
            dark: true,
            max_depth: None,
            inner_ratio: 0.28,
        };

        // Empty tree
        let empty = compute_sunburst_layout(&[], &[], "Root", base_style);
        assert!(empty.sectors.is_empty());
        assert_eq!(hit_test_sunburst([100.0, 100.0], 200.0, 200.0, &empty), SunburstHit::None);

        // Single leaf node spans full TAU
        let single = vec![SunburstNode::leaf("only", "Solo", 42.0)];
        let single_l = compute_sunburst_layout(&single, &[], "Root", base_style);
        assert_eq!(single_l.sectors.len(), 1);
        assert!(((single_l.sectors[0].a1 - single_l.sectors[0].a0) - TAU).abs() < 1e-4);

        // Negative, zero, NaN, Inf values sanitized cleanly
        let messy = vec![
            SunburstNode::leaf("neg", "Neg", -10.0),
            SunburstNode::leaf("zero", "Zero", 0.0),
            SunburstNode::leaf("nan", "NaN", f64::NAN),
            SunburstNode::leaf("inf", "Inf", f64::INFINITY),
            SunburstNode::leaf("ok", "Valid", 15.0),
        ];
        let messy_l = compute_sunburst_layout(&messy, &[], "Root", base_style);
        assert_eq!(messy_l.sectors.len(), 1);
        assert!((messy_l.grand_total - 15.0).abs() < 1e-6);

        // Drilldown & stale drill path graceful recovery
        let drilled = compute_sunburst_layout(
            &sample_tree(),
            &["eng".to_owned(), "missing".to_owned()],
            "Root",
            SunburstStyle {
                max_depth: Some(2),
                ..base_style
            },
        );
        assert_eq!(drilled.active_drill, vec!["eng".to_owned()]);
        assert!((drilled.drill_total - 300.0).abs() < 1e-6);
        assert!((drilled.grand_total - 500.0).abs() < 1e-6);
        assert_eq!(drilled.max_ring_depth, 2);

        // Hit-test center vs sector vs outside
        let ([cx, cy], outer_r) = ring_bounds(320.0, 320.0);
        let in_r = inner_radius(outer_r, drilled.inner_ratio);
        assert_eq!(hit_test_sunburst([cx, cy], 320.0, 320.0, &drilled), SunburstHit::Center);
        assert_eq!(
            hit_test_sunburst([cx + outer_r + 12.0, cy], 320.0, 320.0, &drilled),
            SunburstHit::None
        );
        assert!(matches!(
            hit_test_sunburst([cx, cy - (in_r + 6.0)], 320.0, 320.0, &drilled),
            SunburstHit::Sector(_)
        ));
    }

    #[test]
    fn sunburst_renders_light_dark_and_zh() {
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = SunburstChart::new("sb-test", sample_tree())
                .title("Spend")
                .unit("M")
                .decimals(1)
                .height(300.0)
                .build(&cx);

            let _ = SunburstChart::new("sb-empty", vec![]).build(&cx);
            let _ = SunburstChart::new("sb-solo", vec![SunburstNode::leaf("a", "A", 10.0)])
                .build(&cx);
        }
    }

    #[test]
    fn drilldown_normalizes_depth1_to_full_tau_and_hides_overflowing_labels() {
        let theme = AntTheme::light();
        let bg = chart_surface(&theme);
        let pal = chart_palette_10(&theme);
        let style = SunburstStyle {
            palette: &pal,
            bg,
            dark: false,
            max_depth: None,
            inner_ratio: 0.28,
        };
        let tree = vec![
            SunburstNode::group(
                "multi",
                "Multi",
                vec![
                    SunburstNode::leaf("m1", "Alpha", 18.0),
                    SunburstNode::leaf("m2", "Beta", 7.0),
                    SunburstNode::leaf("m3", "Kubernetes", 5.0),
                ],
            ),
            SunburstNode::group(
                "single",
                "Single",
                vec![SunburstNode::group(
                    "only_child",
                    "Only Child",
                    vec![
                        SunburstNode::leaf("c1", "Sub A", 12.0),
                        SunburstNode::leaf("c2", "Sub B", 8.0),
                    ],
                )],
            ),
            SunburstNode::leaf("other", "Other", 50.0),
        ];

        for drill in [
            vec!["multi".to_owned()],
            vec!["single".to_owned()],
            vec!["single".to_owned(), "only_child".to_owned()],
        ] {
            let l = compute_sunburst_layout(&tree, &drill, "Root", style);
            let sum_d1: f32 = l
                .sectors
                .iter()
                .filter(|s| s.depth == 1)
                .map(|s| s.a1 - s.a0)
                .sum();
            assert!(
                (sum_d1 - TAU).abs() < 1e-3,
                "drill={drill:?} depth1 span={sum_d1} expected TAU={TAU}"
            );
            assert!(l.drilled_label.is_some());
        }

        // Long label in a narrow slice must be hidden completely (never truncated with '…').
        let narrow = ArcBounds {
            r0: 80.0,
            r1: 112.0,
            a0: 0.0,
            a1: 0.45,
        };
        assert_eq!(choose_sector_label("Kubernetes", narrow), None);
        // Short label in a roomy slice renders intact.
        let wide = ArcBounds {
            r0: 70.0,
            r1: 120.0,
            a0: 0.0,
            a1: 1.8,
        };
        let shown = choose_sector_label("Core", wide).expect("short label must fit wide sector");
        assert_eq!(shown.0, "Core");
        assert!(!shown.0.contains('…'));
        // Thin ring hides label even for wide angular sweep.
        let thin = ArcBounds {
            r0: 100.0,
            r1: 114.0,
            a0: 0.0,
            a1: 2.5,
        };
        assert_eq!(choose_sector_label("API", thin), None);
    }

    #[test]
    fn sunburst_large_sectors_render_seamlessly_without_radial_striping() {
        use rune::render::{KIND_SEGMENT, KIND_TRIANGLE, cpu_boot};
        use rune::{Cx, Env, Runtime, canvas};

        let center = [160.0_f32, 160.0_f32];
        let r0 = 40.0_f32;
        let r1 = 142.0_f32;
        let a0 = -FRAC_PI_2;
        let a_240 = a0 + TAU * (2.0 / 3.0);
        let a_360 = a0 + TAU;
        let sector_color = antd_tokens::types::hex(0x1677FF);
        let dimmed_color = scale_alpha(sector_color, 0.24);

        let shape_240 = paint_annular_sector_arc(
            Shape::new(),
            center,
            ArcBounds { r0, r1, a0, a1: a_240 },
            sector_color,
        );
        assert_eq!(shape_240.ops.len(), 1);
        assert!(
            format!("{:?}", shape_240.ops[0]).starts_with("Fill {"),
            "240deg sector must use single Fill op, got {:?}",
            shape_240.ops[0]
        );

        let shape_240_dim = paint_annular_sector_arc(
            Shape::new(),
            center,
            ArcBounds { r0, r1, a0, a1: a_240 },
            dimmed_color,
        );
        assert_eq!(shape_240_dim.ops.len(), 1);
        assert!(format!("{:?}", shape_240_dim.ops[0]).starts_with("Fill {"));

        let shape_360 = paint_annular_sector_arc(
            Shape::new(),
            center,
            ArcBounds { r0, r1, a0, a1: a_360 },
            sector_color,
        );
        assert_eq!(shape_360.ops.len(), 1);
        assert!(
            format!("{:?}", shape_360.ops[0]).starts_with("FillCompound {"),
            "360deg ring must use single FillCompound op, got {:?}",
            shape_360.ops[0]
        );

        let px_at = |buf: &[u8], x: u32, y: u32| -> [u8; 4] {
            let i = ((y * 320 + x) * 4) as usize;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };

        let render_and_check = |shape: Shape, start_a: f32, end_a: f32, is_full: bool, tag: &str| {
            let mut rt = Runtime::new(
                shape,
                |sh: &Shape, _: &mut Cx<Shape>| {
                    el().size(320.0, 320.0)
                        .fill(Color::WHITE)
                        .child(canvas(sh.clone()).size(320.0, 320.0))
                },
                (320.0, 320.0),
                Env::new(true, 1.0),
            );
            rt.frame(0.0);

            let seg_count = rt
                .instances
                .iter()
                .filter(|inst| inst.params[1] == KIND_SEGMENT)
                .count();
            let tri_count = rt
                .instances
                .iter()
                .filter(|inst| inst.params[1] == KIND_TRIANGLE)
                .count();
            assert_eq!(seg_count, 0, "{tag}: must emit zero KIND_SEGMENT quads");
            assert!(tri_count > 0, "{tag}: must emit KIND_TRIANGLE mesh instances");

            let scene = cpu_boot::Scene::new(
                &rt.instances,
                &rt.text.atlas,
                &rt.images,
                (320, 320),
                [0.0; 4],
            );
            let mut buf = vec![0u8; 320 * 320 * 4];
            cpu_boot::paint(&scene, &mut cpu_boot::Target::new(&mut buf, 320, 320), 1)
                .expect("cpu_boot paints seamless annular sector");

            let radii = [48.0_f32, 72.0, 96.0, 118.0, 134.0];
            let (deg_start, deg_end) = if is_full {
                (0usize, 720usize)
            } else {
                let sweep_deg = (end_a - start_a).to_degrees();
                let s = 6usize; // +3.0 deg in 0.5 deg steps
                let e = ((sweep_deg - 3.0) * 2.0).floor() as usize;
                (s, e)
            };
            let mut expected: Option<[u8; 4]> = None;
            for step in deg_start..=deg_end {
                let ang = start_a + (step as f32 * 0.5).to_radians();
                for &rad in &radii {
                    let x = (center[0] + ang.cos() * rad).round() as u32;
                    let y = (center[1] + ang.sin() * rad).round() as u32;
                    let sample = px_at(&buf, x, y);
                    match expected {
                        None => {
                            assert_ne!(
                                sample,
                                [255, 255, 255, 255],
                                "{tag}: interior pixel must not match white backdrop"
                            );
                            expected = Some(sample);
                        }
                        Some(exp) => assert_eq!(
                            sample, exp,
                            "{tag}: radial striping or seam at deg={} r={rad} ({x},{y}): {sample:?} != {exp:?}",
                            step as f32 * 0.5
                        ),
                    }
                }
            }
            if is_full {
                assert_eq!(
                    px_at(&buf, 160, 160),
                    [255, 255, 255, 255],
                    "{tag}: center hole must stay pure white backdrop"
                );
            }
        };

        render_and_check(shape_240, a0, a_240, false, "opaque-240deg");
        render_and_check(shape_240_dim, a0, a_240, false, "dimmed-24pct-240deg");
        render_and_check(shape_360, a0, a_360, true, "opaque-360deg");
    }

    #[test]
    fn dark_mode_drilled_center_hole_meets_wcag_aa_contrast() {
        let dark = AntTheme::dark();
        let bg = chart_surface(&dark);
        let rec = chart_recessed(&dark);
        let center_bg = sunburst_center_bg(&dark, true, bg, rec);
        assert_eq!(center_bg, hex(0x181B22));
        let (title_fg, val_fg, back_fg) = sunburst_center_inks(&dark, true, center_bg);
        assert!(contrast_ratio(title_fg, center_bg) >= 4.5, "title contrast failed");
        assert!(contrast_ratio(val_fg, center_bg) >= 4.5, "value contrast failed");
        assert!(contrast_ratio(back_fg, center_bg) >= 4.5, "back link contrast failed");
        assert_eq!(sunburst_center_bg(&dark, false, bg, rec), bg);
    }

    #[test]
    fn drill_replay_token_hash_is_deterministic_and_distinct() {
        let h_root = hash_drill_replay_token(0, &[]);
        let h_a = hash_drill_replay_token(0, &["eng".into()]);
        let h_ab = hash_drill_replay_token(0, &["eng".into(), "be".into()]);
        let h_b = hash_drill_replay_token(0, &["ops".into()]);
        assert_eq!(h_a, hash_drill_replay_token(0, &["eng".into()]));
        assert_ne!(h_root, h_a);
        assert_ne!(h_a, h_ab);
        assert_ne!(h_a, h_b);
    }
}
