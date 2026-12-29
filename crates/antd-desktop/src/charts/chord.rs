//! Circular flow [`ChordChart`] (`@ant-design/plots` `Chord`) rendered 1:1 via `canvas_with`
//! (zero oval aspect stretch), connecting proportional outer node arcs with quadratic Bezier
//! ribbons toward the circle center. Supports symmetric and directed flows, self-loops, hover
//! node/ribbon path highlighting (unrelated ribbons dimmed to ~12% alpha), click-to-lock node
//! selection with `Esc` unlock, non-overlapping clamped outer labels, and opaque tooltips.
//! Strict `0-FPS` idle.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, build_chip_button, paint_annular_sector, paint_disc, paint_ring_stroke,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast, format_chart_number};

const FULL_RING_EPS: f32 = 1e-3;
const DIM_RIBBON_ALPHA: f32 = 0.14;
const REST_RIBBON_ALPHA: f32 = 0.42;
const ACTIVE_RIBBON_ALPHA: f32 = 0.78;
const DIM_ARC_ALPHA: f32 = 0.32;
const LABEL_FONT_SIZE: f32 = 10.5;
const LABEL_LINE_H: f32 = 15.0;

#[inline]
fn sanitize_value(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { 0.0 }
}

/// One node arc in [`ChordChart`].
#[derive(Clone, Debug)]
pub struct ChordNode {
    pub id: String,
    pub label: String,
    pub color: Option<Color>,
}

impl ChordNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// One weighted flow link in [`ChordChart`].
#[derive(Clone, Debug)]
pub struct ChordLink {
    pub source: String,
    pub target: String,
    pub value: f64,
}

impl ChordLink {
    /// Creates a weighted link, sanitizing negative or non-finite values to `0.0`.
    pub fn new(source: impl Into<String>, target: impl Into<String>, value: f64) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            value: sanitize_value(value),
        }
    }
}

/// Semantic sub-parts exposed by [`ChordChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordPart {
    Root,
    Header,
    Plot,
    Tooltip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ChordHoverTarget {
    Node(String),
    Ribbon(String, String),
}

/// Payload emitted when a node arc or ribbon link is clicked inside [`ChordChart`].
#[derive(Clone, Debug)]
pub struct ChordSelectEvent {
    pub node_id: Option<String>,
    pub source: Option<String>,
    pub target: Option<String>,
    pub value: f64,
}

/// Type-erased selection handler for [`ChordChart`].
pub type ChordSelectFn = Rc<dyn Fn(StateAccess<'_>, ChordSelectEvent, &mut Tx)>;

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[derive(Clone, Debug)]
struct ChordUiState {
    hover: Option<ChordHoverTarget>,
    selected_node: Option<String>,
    selected_ribbon: Option<(String, String)>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for ChordUiState {
    fn default() -> Self {
        Self {
            hover: None,
            selected_node: None,
            selected_ribbon: None,
            hover_pos: [0.0, 0.0],
            measured_w: 580.0,
        }
    }
}

#[derive(Clone, Debug)]
struct ActiveNodeGeom {
    id: String,
    label: String,
    color: Color,
    arc_total: f64,
    out_total: f64,
    in_total: f64,
    self_total: f64,
    a0: f32,
    a1: f32,
}

#[derive(Clone, Debug)]
struct RibbonGeom {
    src: usize,
    dst: usize,
    value: f64,
    color: Color,
    s0: f32,
    s1: f32,
    t0: f32,
    t1: f32,
}

#[derive(Clone, Debug)]
struct ChordLayout {
    nodes: Vec<ActiveNodeGeom>,
    ribbons: Vec<RibbonGeom>,
    directed: bool,
    #[cfg(test)]
    pad_rad: f32,
}

#[derive(Clone, Copy, Debug)]
struct RingGeom {
    cx: f32,
    cy: f32,
    outer_r: f32,
    inner_r: f32,
}

#[inline]
fn ring_geom(cw: f32, ch: f32) -> RingGeom {
    let margin_x = (cw * 0.20).clamp(68.0, 128.0);
    let margin_y = 28.0_f32;
    let max_d = (cw - margin_x * 2.0).min(ch - margin_y * 2.0).max(76.0);
    let outer_r = max_d * 0.5;
    let thick = (outer_r * 0.115).clamp(9.0, 18.0);
    let inner_r = (outer_r - thick).max(16.0);
    RingGeom {
        cx: cw * 0.5,
        cy: ch * 0.5,
        outer_r,
        inner_r,
    }
}

fn cyclic_dist(from: usize, to: usize, n: usize) -> usize {
    if n == 0 {
        0
    } else {
        (to + n - from) % n
    }
}

fn compute_chord_layout(
    nodes: &[ChordNode],
    links: &[ChordLink],
    directed: bool,
    pad_angle: f32,
    palette: &[Color; 10],
) -> ChordLayout {
    let mut id_to_orig: HashMap<&str, usize> = HashMap::new();
    let mut unique_nodes: Vec<&ChordNode> = Vec::new();
    for n in nodes {
        if !id_to_orig.contains_key(n.id.as_str()) {
            id_to_orig.insert(n.id.as_str(), unique_nodes.len());
            unique_nodes.push(n);
        }
    }

    let mut agg: HashMap<(usize, usize), f64> = HashMap::new();
    for l in links {
        let v = sanitize_value(l.value);
        if v <= 0.0 {
            continue;
        }
        if let (Some(&s), Some(&t)) = (
            id_to_orig.get(l.source.as_str()),
            id_to_orig.get(l.target.as_str()),
        ) {
            let key = if directed || s == t {
                (s, t)
            } else {
                (s.min(t), s.max(t))
            };
            *agg.entry(key).or_insert(0.0) += v;
        }
    }

    let n_u = unique_nodes.len();
    let mut out_raw = vec![0.0_f64; n_u];
    let mut in_raw = vec![0.0_f64; n_u];
    let mut self_raw = vec![0.0_f64; n_u];
    let mut arc_raw = vec![0.0_f64; n_u];

    for (&(s, t), &val) in &agg {
        if !val.is_finite() || val <= 0.0 {
            continue;
        }
        if s == t {
            self_raw[s] += val;
            arc_raw[s] += val;
        } else if directed {
            out_raw[s] += val;
            in_raw[t] += val;
            arc_raw[s] += val;
            arc_raw[t] += val;
        } else {
            out_raw[s] += val;
            out_raw[t] += val;
            arc_raw[s] += val;
            arc_raw[t] += val;
        }
    }

    // Drop isolated zero-flow nodes so arcs never collapse to 0/0 NaNs.
    let mut orig_to_act: Vec<Option<usize>> = vec![None; n_u];
    let mut active_orig: Vec<usize> = Vec::new();
    for (orig_idx, &tot) in arc_raw.iter().enumerate() {
        if tot > 0.0 && tot.is_finite() {
            orig_to_act[orig_idx] = Some(active_orig.len());
            active_orig.push(orig_idx);
        }
    }

    let n = active_orig.len();
    if n == 0 {
        return ChordLayout {
            nodes: Vec::new(),
            ribbons: Vec::new(),
            directed,
            #[cfg(test)]
            pad_rad: 0.0,
        };
    }

    let grand_sum: f64 = active_orig.iter().map(|&oi| arc_raw[oi]).sum();
    let eff_pad = if n <= 1 {
        0.0
    } else {
        pad_angle
            .clamp(0.0, 0.20)
            .min(TAU * 0.45 / n as f32)
    };
    let avail_rad = (TAU - eff_pad * n as f32).max(0.01);

    let mut act_nodes = Vec::with_capacity(n);
    let mut cur_a = -FRAC_PI_2;
    for (k, &oi) in active_orig.iter().enumerate() {
        let orig = unique_nodes[oi];
        let sweep = if k + 1 == n {
            ((-FRAC_PI_2 + TAU - eff_pad) - cur_a).max(0.0)
        } else {
            ((arc_raw[oi] / grand_sum.max(1e-9)).clamp(0.0, 1.0) as f32) * avail_rad
        };
        let color = orig.color.unwrap_or(palette[k % palette.len()]);
        act_nodes.push(ActiveNodeGeom {
            id: orig.id.clone(),
            label: orig.label.clone(),
            color,
            arc_total: arc_raw[oi],
            out_total: out_raw[oi],
            in_total: in_raw[oi],
            self_total: self_raw[oi],
            a0: cur_a,
            a1: cur_a + sweep,
        });
        cur_a += sweep + eff_pad;
    }

    // Build stable sorted ribbon list
    let mut pairs: Vec<(usize, usize, f64)> = agg
        .into_iter()
        .filter_map(|((os, ot), val)| {
            if !val.is_finite() || val <= 0.0 {
                return None;
            }
            if let (Some(s), Some(t)) = (orig_to_act[os], orig_to_act[ot]) {
                Some((s, t, val))
            } else {
                None
            }
        })
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut ribbons: Vec<RibbonGeom> = pairs
        .into_iter()
        .map(|(src, dst, value)| RibbonGeom {
            src,
            dst,
            value,
            color: act_nodes[src].color,
            s0: 0.0,
            s1: 0.0,
            t0: 0.0,
            t1: 0.0,
        })
        .collect();

    // Assign proportional non-overlapping sub-arcs within each node arc.
    // Slot tuple: (group_rank, cyclic_partner_dist, ribbon_idx, is_source_end)
    let mut slots_per_node: Vec<Vec<(u8, usize, usize, bool)>> = vec![Vec::new(); n];
    for (ri, r) in ribbons.iter().enumerate() {
        if r.src == r.dst {
            slots_per_node[r.src].push((1, 0, ri, true));
        } else if directed {
            slots_per_node[r.src].push((0, cyclic_dist(r.src, r.dst, n), ri, true));
            slots_per_node[r.dst].push((2, cyclic_dist(r.dst, r.src, n), ri, false));
        } else {
            slots_per_node[r.src].push((0, cyclic_dist(r.src, r.dst, n), ri, true));
            slots_per_node[r.dst].push((0, cyclic_dist(r.dst, r.src, n), ri, false));
        }
    }

    for (ni, slots) in slots_per_node.iter_mut().enumerate() {
        slots.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let node = &act_nodes[ni];
        let arc_span = (node.a1 - node.a0).max(0.0);
        let mut cursor = node.a0;
        let last = slots.len().saturating_sub(1);
        for (idx, &(_, _, ri, is_src)) in slots.iter().enumerate() {
            let val = ribbons[ri].value;
            let next_a = if idx == last {
                node.a1
            } else {
                (cursor + arc_span * (val / node.arc_total.max(1e-9)).clamp(0.0, 1.0) as f32)
                    .min(node.a1)
            };
            if ribbons[ri].src == ribbons[ri].dst {
                ribbons[ri].s0 = cursor;
                ribbons[ri].s1 = next_a;
                ribbons[ri].t0 = cursor;
                ribbons[ri].t1 = next_a;
            } else if is_src {
                ribbons[ri].s0 = cursor;
                ribbons[ri].s1 = next_a;
            } else {
                ribbons[ri].t0 = cursor;
                ribbons[ri].t1 = next_a;
            }
            cursor = next_a;
        }
    }

    ChordLayout {
        nodes: act_nodes,
        ribbons,
        directed,
        #[cfg(test)]
        pad_rad: eff_pad,
    }
}

#[inline]
fn polar(cx: f32, cy: f32, r: f32, a: f32) -> [f32; 2] {
    [cx + a.cos() * r, cy + a.sin() * r]
}

fn push_arc_points(out: &mut Vec<[f32; 2]>, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
    let steps = (((a1 - a0).abs() / 0.08).ceil() as usize).clamp(2, 32);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        out.push(polar(cx, cy, r, a));
    }
}

fn push_quad_points(
    out: &mut Vec<[f32; 2]>,
    p0: [f32; 2],
    ctrl: [f32; 2],
    p2: [f32; 2],
    steps: usize,
) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        out.push([
            mt * mt * p0[0] + 2.0 * mt * t * ctrl[0] + t * t * p2[0],
            mt * mt * p0[1] + 2.0 * mt * t * ctrl[1] + t * t * p2[1],
        ]);
    }
}

fn push_cubic_points(
    out: &mut Vec<[f32; 2]>,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    steps: usize,
) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let c0 = mt * mt * mt;
        let c1 = 3.0 * mt * mt * t;
        let c2 = 3.0 * mt * t * t;
        let c3 = t * t * t;
        out.push([
            c0 * p0[0] + c1 * p1[0] + c2 * p2[0] + c3 * p3[0],
            c0 * p0[1] + c1 * p1[1] + c2 * p2[1] + c3 * p3[1],
        ]);
    }
}

fn build_ribbon_polygon(r: &RibbonGeom, g: RingGeom, directed: bool) -> Option<Vec<[f32; 2]>> {
    let r_s = (g.inner_r - 1.0).max(8.0);
    let r_t = if directed {
        (g.inner_r - 4.5).max(8.0)
    } else {
        r_s
    };

    if r.src == r.dst {
        let sweep = (r.s1 - r.s0).abs();
        if sweep >= TAU - FULL_RING_EPS {
            return None;
        }
        let mut pts = Vec::with_capacity(44);
        push_arc_points(&mut pts, g.cx, g.cy, r_s, r.s0, r.s1);
        let r_ctrl = r_s * (0.34 - sweep.min(0.9) * 0.08);
        let p_end = polar(g.cx, g.cy, r_s, r.s1);
        let p_start = polar(g.cx, g.cy, r_s, r.s0);
        push_cubic_points(
            &mut pts,
            p_end,
            polar(g.cx, g.cy, r_ctrl, r.s1),
            polar(g.cx, g.cy, r_ctrl, r.s0),
            p_start,
            20,
        );
        return Some(pts);
    }

    let mut pts = Vec::with_capacity(72);
    push_arc_points(&mut pts, g.cx, g.cy, r_s, r.s0, r.s1);
    push_quad_points(
        &mut pts,
        polar(g.cx, g.cy, r_s, r.s1),
        [g.cx, g.cy],
        polar(g.cx, g.cy, r_t, r.t0),
        18,
    );
    push_arc_points(&mut pts, g.cx, g.cy, r_t, r.t0, r.t1);
    push_quad_points(
        &mut pts,
        polar(g.cx, g.cy, r_t, r.t1),
        [g.cx, g.cy],
        polar(g.cx, g.cy, r_s, r.s0),
        18,
    );
    Some(pts)
}

fn annular_sector_polygon(cx: f32, cy: f32, r0: f32, r1: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let sweep = (a1 - a0).abs();
    let steps = ((sweep / 0.045).ceil() as usize).clamp(6, 120);
    let mut pts = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(polar(cx, cy, r1, a));
    }
    for i in (0..=steps).rev() {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(polar(cx, cy, r0, a));
    }
    pts
}

fn paint_full_annulus(shape: Shape, cx: f32, cy: f32, r0: f32, r1: f32, color: Color) -> Shape {
    paint_annular_sector(shape, [cx, cy], r0, r1, -FRAC_PI_2, -FRAC_PI_2 + TAU, color)
}

fn point_in_polygon(pt: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        let intersects = (pi[1] > pt[1]) != (pj[1] > pt[1])
            && pt[0] < (pj[0] - pi[0]) * (pt[1] - pi[1]) / (pj[1] - pi[1]) + pi[0];
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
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

fn hit_test_chord(pt: [f32; 2], cw: f32, ch: f32, layout: &ChordLayout) -> Option<ChordHoverTarget> {
    if layout.nodes.is_empty() {
        return None;
    }
    let g = ring_geom(cw, ch);
    let dx = pt[0] - g.cx;
    let dy = pt[1] - g.cy;
    let r = dx.hypot(dy);
    if !r.is_finite() {
        return None;
    }
    if r >= g.inner_r - 3.0 && r <= g.outer_r + 6.0 {
        let ang = normalize_angle_from_top(dy.atan2(dx));
        for n in &layout.nodes {
            if ang >= n.a0 - 1e-3 && ang <= n.a1 + 1e-3 {
                return Some(ChordHoverTarget::Node(n.id.clone()));
            }
        }
        return None;
    }
    if r < g.inner_r - 3.0 {
        // Test smaller ribbons first so narrow ribbons overlapping wide ribbons stay hoverable.
        let mut order: Vec<usize> = (0..layout.ribbons.len()).collect();
        order.sort_by(|&a, &b| layout.ribbons[a].value.total_cmp(&layout.ribbons[b].value));
        for ri in order {
            let rb = &layout.ribbons[ri];
            match build_ribbon_polygon(rb, g, layout.directed) {
                Some(poly) if point_in_polygon(pt, &poly) => {
                    return Some(ChordHoverTarget::Ribbon(
                        layout.nodes[rb.src].id.clone(),
                        layout.nodes[rb.dst].id.clone(),
                    ));
                }
                None if rb.src == rb.dst && r < (g.inner_r * 0.72) => {
                    return Some(ChordHoverTarget::Ribbon(
                        layout.nodes[rb.src].id.clone(),
                        layout.nodes[rb.dst].id.clone(),
                    ));
                }
                _ => {}
            }
        }
    }
    None
}

fn relax_label_ys(items: &mut [(usize, f32)], min_y: f32, max_y: f32, min_gap: f32) {
    items.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = items.len();
    if n == 0 {
        return;
    }
    for i in 0..n {
        items[i].1 = items[i].1.clamp(min_y, max_y);
        if i > 0 && items[i].1 < items[i - 1].1 + min_gap {
            items[i].1 = items[i - 1].1 + min_gap;
        }
    }
    if items[n - 1].1 > max_y {
        items[n - 1].1 = max_y;
        for i in (0..(n - 1)).rev() {
            if items[i].1 > items[i + 1].1 - min_gap {
                items[i].1 = (items[i + 1].1 - min_gap).max(min_y);
            }
        }
    }
}

#[derive(Clone, Debug)]
struct PlacedNodeLabel {
    node_idx: usize,
    tick_start: [f32; 2],
    tick_elbow: [f32; 2],
    tick_end: [f32; 2],
    lx: f32,
    ly: f32,
    lw: f32,
    align_right: bool,
}

fn compute_label_placements(layout: &ChordLayout, cw: f32, ch: f32) -> Vec<PlacedNodeLabel> {
    let g = ring_geom(cw, ch);
    let mut right: Vec<(usize, f32)> = Vec::new();
    let mut left: Vec<(usize, f32)> = Vec::new();

    for (i, n) in layout.nodes.iter().enumerate() {
        let mid_a = (n.a0 + n.a1) * 0.5;
        let ey = g.cy + mid_a.sin() * (g.outer_r + 12.0);
        if mid_a.cos() >= 0.0 {
            right.push((i, ey));
        } else {
            left.push((i, ey));
        }
    }
    let min_y = 12.0_f32;
    let max_y = (ch - 14.0).max(min_y + 18.0);
    relax_label_ys(&mut right, min_y, max_y, 18.0);
    relax_label_ys(&mut left, min_y, max_y, 18.0);

    let mut out = Vec::with_capacity(layout.nodes.len());
    for (is_right, list) in [(true, right), (false, left)] {
        for (ni, lbl_y) in list {
            let n = &layout.nodes[ni];
            let mid_a = (n.a0 + n.a1) * 0.5;
            let tick_start = polar(g.cx, g.cy, g.outer_r + 2.0, mid_a);
            let tick_elbow = [g.cx + mid_a.cos() * (g.outer_r + 10.0), lbl_y];
            let shelf_x = if is_right {
                (g.cx + g.outer_r + 14.0).min((cw - 44.0).max(g.cx + g.outer_r + 6.0))
            } else {
                (g.cx - g.outer_r - 14.0).max(44.0_f32.min(g.cx - g.outer_r - 6.0))
            };
            let tick_end = [shelf_x, lbl_y];
            let avail_w = if is_right {
                (cw - shelf_x - 8.0).clamp(32.0, 118.0)
            } else {
                (shelf_x - 8.0).clamp(32.0, 118.0)
            };
            let lx = if is_right {
                (shelf_x + 4.0).clamp(4.0, (cw - avail_w - 4.0).max(4.0))
            } else {
                (shelf_x - 4.0 - avail_w).clamp(4.0, (cw - avail_w - 4.0).max(4.0))
            };
            let ly = (lbl_y - LABEL_LINE_H * 0.5).clamp(2.0, (ch - LABEL_LINE_H - 2.0).max(2.0));
            out.push(PlacedNodeLabel {
                node_idx: ni,
                tick_start,
                tick_elbow,
                tick_end,
                lx,
                ly,
                lw: avail_w,
                align_right: !is_right,
            });
        }
    }
    out
}

fn place_clamped_tooltip(
    anchor: [f32; 2],
    plot_w: f32,
    plot_h: f32,
    tip_w: f32,
    tip_h: f32,
) -> (f32, f32) {
    let tx = if anchor[0] > plot_w * 0.56 {
        anchor[0] - tip_w - 14.0
    } else {
        anchor[0] + 14.0
    };
    let ty = if anchor[1] > plot_h * 0.60 {
        anchor[1] - tip_h - 10.0
    } else {
        anchor[1] + 10.0
    };
    (
        tx.clamp(4.0, (plot_w - tip_w - 4.0).max(4.0)),
        ty.clamp(4.0, (plot_h - tip_h - 4.0).max(4.0)),
    )
}

/// Interactive circular [`ChordChart`] displaying symmetric or directed flow ribbons between
/// proportional outer node arcs, with hover dimming, click-to-lock selection, `Esc` reset,
/// non-overlapping clamped labels, and opaque tooltips.
pub struct ChordChart {
    key: String,
    title: Option<String>,
    nodes: Vec<ChordNode>,
    links: Vec<ChordLink>,
    height: f32,
    unit: String,
    decimals: usize,
    directed: bool,
    pad_angle: f32,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<ChordSelectFn>,
    parts: PartModifiers<ChordPart>,
}

impl ChordChart {
    pub fn new(key: impl Into<String>, nodes: Vec<ChordNode>, links: Vec<ChordLink>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            links,
            height: 340.0,
            unit: String::new(),
            decimals: 0,
            directed: true,
            pad_angle: 0.045,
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
        self.height = height.max(200.0);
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

    /// Configures directed (`true`, default) vs symmetric (`false`) flow aggregation & rendering.
    pub fn directed(mut self, directed: bool) -> Self {
        self.directed = directed;
        self
    }

    /// Sets angular gap (in radians) between neighboring node arcs (`0.0..=0.20`).
    pub fn pad_angle(mut self, rad: f32) -> Self {
        self.pad_angle = if rad.is_finite() {
            rad.clamp(0.0, 0.20)
        } else {
            0.045
        };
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
        f: impl Fn(&mut S, ChordSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ChordPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let empty_label = if is_zh { "暂无数据" } else { "No data" };
        let mode_badge = match (self.directed, is_zh) {
            (true, true) => "有向流",
            (true, false) => "Directed",
            (false, true) => "对称流",
            (false, false) => "Symmetric",
        };

        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<ChordUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let layout = compute_chord_layout(
            &self.nodes,
            &self.links,
            self.directed,
            self.pad_angle,
            &palette,
        );

        let plot_w = ui.measured_w.max(180.0);
        let plot_h = self.height;

        // Resolve valid locked selection and active hover target
        let selected_idx = ui
            .selected_node
            .as_deref()
            .and_then(|id| layout.nodes.iter().position(|n| n.id == id));
        let selected_ribbon_idx = ui.selected_ribbon.as_ref().and_then(|(s, d)| {
            layout.ribbons.iter().position(|r| {
                layout.nodes[r.src].id == *s && layout.nodes[r.dst].id == *d
            })
        });
        let hover_target = ui.hover.as_ref().filter(|h| match h {
            ChordHoverTarget::Node(id) => layout.nodes.iter().any(|n| n.id == *id),
            ChordHoverTarget::Ribbon(s, d) => layout.ribbons.iter().any(|r| {
                layout.nodes[r.src].id == *s && layout.nodes[r.dst].id == *d
            }),
        });

        let active_ribbon_idx = match hover_target {
            Some(ChordHoverTarget::Ribbon(s, d)) => layout.ribbons.iter().position(|r| {
                layout.nodes[r.src].id == *s && layout.nodes[r.dst].id == *d
            }),
            Some(ChordHoverTarget::Node(_)) => None,
            None => selected_ribbon_idx,
        };
        let active_node_idx = match hover_target {
            Some(ChordHoverTarget::Node(id)) => layout.nodes.iter().position(|n| n.id == *id),
            Some(ChordHoverTarget::Ribbon(_, _)) => None,
            None if selected_ribbon_idx.is_none() => selected_idx,
            None => None,
        };
        let has_focus = active_ribbon_idx.is_some() || active_node_idx.is_some();

        // Build header row
        let mut header_right = row().gap(6.0).center_y();
        header_right = header_right.child(
            el().px(7.0)
                .h(20.0)
                .radius(4.0)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(mode_badge)
                        .font(TextStyle::new(10.5, 500.0).lh(13.0))
                        .color(ensure_chart_aa_contrast(
                            theme.color_text_secondary,
                            rec,
                            theme.dark,
                        )),
                ),
        );
        if selected_idx.is_some() || selected_ribbon_idx.is_some() {
            let st_clr = store.clone();
            let sc_clr = scope.clone();
            let k_clr = self.key.clone();
            header_right = header_right.child(build_chip_button(
                format!("{}/clear-sel", self.key),
                if is_zh { "清除选中" } else { "Clear" },
                true,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_clr.update(&sc_clr, &k_clr, ChordUiState::default, |u| {
                        u.selected_node = None;
                        u.selected_ribbon = None;
                    });
                }),
            ));
        }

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
        header = header.child(header_right);
        let header = self.parts.apply_part(ChordPart::Header, header, theme);

        let plot = if layout.nodes.is_empty() {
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
            self.parts.apply_part(ChordPart::Plot, empty_plot, theme)
        } else {
            let draw_layout = layout.clone();
            let draw_outline_c = theme.primary.base;
            let draw_tick_c = theme.color_border;
            let draw_active_ribbon = active_ribbon_idx;
            let draw_active_node = active_node_idx;
            let draw_sel_node = selected_idx;

            let chord_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                let cw = sz[0].max(1.0);
                let ch = sz[1].max(1.0);
                let g = ring_geom(cw, ch);

                let mut shape = Shape::with_capacity(
                    draw_layout.ribbons.len() * 2 + draw_layout.nodes.len() * 3 + 4,
                );

                // Classify ribbons so dimmed ribbons paint beneath active ribbons
                let mut ribbon_draw_order: Vec<(usize, bool)> = draw_layout
                    .ribbons
                    .iter()
                    .enumerate()
                    .map(|(i, rb)| {
                        let active = if let Some(ri) = draw_active_ribbon {
                            i == ri
                        } else if let Some(ni) = draw_active_node {
                            rb.src == ni || rb.dst == ni
                        } else {
                            false
                        };
                        (i, active)
                    })
                    .collect();
                ribbon_draw_order.sort_by_key(|&(_, active)| active);

                for (i, is_active) in ribbon_draw_order {
                    let rb = &draw_layout.ribbons[i];
                    let alpha = if is_active {
                        ACTIVE_RIBBON_ALPHA
                    } else if has_focus {
                        DIM_RIBBON_ALPHA
                    } else {
                        REST_RIBBON_ALPHA
                    };
                    if let Some(poly) = build_ribbon_polygon(rb, g, draw_layout.directed) {
                        shape = shape.fill(poly.clone(), scale_alpha(rb.color, alpha));
                        if is_active {
                            shape = shape.stroke_with(
                                poly,
                                true,
                                0.85,
                                LineCap::Round,
                                scale_alpha(rb.color, 0.95),
                            );
                        }
                    } else if rb.src == rb.dst {
                        // Single node occupying 100% of ring with self-loop
                        shape = paint_disc(
                            shape,
                            g.cx,
                            g.cy,
                            (g.inner_r * 0.68).max(8.0),
                            rb.color.alpha(alpha),
                        );
                    }
                }

                // Draw outer proportional node arcs
                for (i, n) in draw_layout.nodes.iter().enumerate() {
                    let is_primary = draw_active_node == Some(i) || draw_sel_node == Some(i);
                    let connected = if let Some(ri) = draw_active_ribbon {
                        let rb = &draw_layout.ribbons[ri];
                        rb.src == i || rb.dst == i
                    } else if let Some(ni) = draw_active_node {
                        i == ni
                            || draw_layout
                                .ribbons
                                .iter()
                                .any(|rb| (rb.src == ni && rb.dst == i) || (rb.dst == ni && rb.src == i))
                    } else {
                        true
                    };
                    let arc_c = if is_primary || !has_focus {
                        n.color
                    } else if connected {
                        scale_alpha(n.color, 0.84)
                    } else {
                        scale_alpha(n.color, DIM_ARC_ALPHA)
                    };
                    let sweep = n.a1 - n.a0;
                    if sweep >= TAU - FULL_RING_EPS {
                        shape = paint_full_annulus(shape, g.cx, g.cy, g.inner_r, g.outer_r, arc_c);
                        if is_primary {
                            shape = paint_ring_stroke(
                                shape,
                                g.cx,
                                g.cy,
                                g.outer_r + 1.5,
                                1.6,
                                draw_outline_c,
                            );
                        }
                    } else {
                        shape = shape.fill(
                            annular_sector_polygon(g.cx, g.cy, g.inner_r, g.outer_r, n.a0, n.a1),
                            arc_c,
                        );
                        if is_primary {
                            let outline = annular_sector_polygon(
                                g.cx,
                                g.cy,
                                g.inner_r,
                                g.outer_r + 1.5,
                                n.a0,
                                n.a1,
                            );
                            shape = shape.stroke_with(
                                outline,
                                true,
                                1.6,
                                LineCap::Round,
                                draw_outline_c,
                            );
                        }
                    }
                }

                // Draw radial leader ticks synced to label placements
                for pl in compute_label_placements(&draw_layout, cw, ch) {
                    let is_connected = if let Some(ri) = draw_active_ribbon {
                        let rb = &draw_layout.ribbons[ri];
                        rb.src == pl.node_idx || rb.dst == pl.node_idx
                    } else if let Some(ni) = draw_active_node {
                        pl.node_idx == ni
                            || draw_layout.ribbons.iter().any(|rb| {
                                (rb.src == ni && rb.dst == pl.node_idx)
                                    || (rb.dst == ni && rb.src == pl.node_idx)
                            })
                    } else {
                        true
                    };
                    let tc = if is_connected {
                        draw_tick_c
                    } else {
                        scale_alpha(draw_tick_c, 0.32)
                    };
                    shape = shape.stroke_with(
                        vec![pl.tick_start, pl.tick_elbow, pl.tick_end],
                        false,
                        1.0,
                        LineCap::Round,
                        tc,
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

            let a11y_label = self
                .title
                .clone()
                .unwrap_or_else(|| if is_zh { "和弦图".into() } else { "Chord diagram".into() });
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
                .cursor(if hover_target.is_some() {
                    Cursor::Pointer
                } else {
                    Cursor::Default
                })
                .on_layout_any(move |rect, _| {
                    let prev = st_lay
                        .get::<ChordUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default()
                        .measured_w;
                    if rect[2] > 160.0 && (rect[2] - prev).abs() > 1.0 {
                        st_lay.update(&sc_lay, &k_lay, ChordUiState::default, |u| {
                            u.measured_w = rect[2];
                        });
                    }
                })
                .on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |_, ev: PointerEvent, _| {
                        let cw = ev.w.max(1.0);
                        let ch = ev.h.max(1.0);
                        let next_hover = hit_test_chord([ev.x, ev.y], cw, ch, &layout_mv);
                        let cur = st_mv
                            .get::<ChordUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default();
                        let pos_moved = next_hover.is_some()
                            && ((ev.x - cur.hover_pos[0]).abs() > 1.5
                                || (ev.y - cur.hover_pos[1]).abs() > 1.5);
                        if cur.hover != next_hover || pos_moved {
                            st_mv.update(&sc_mv, &k_mv, ChordUiState::default, |u| {
                                u.hover = next_hover;
                                u.hover_pos = [ev.x, ev.y];
                            });
                        }
                    },
                ))
                .on_hover_change_any(move |inside, _| {
                    if !inside {
                        let cur = st_ex
                            .get::<ChordUiState>(&sc_ex, &k_ex)
                            .unwrap_or_default();
                        if cur.hover.is_some() {
                            st_ex.update(&sc_ex, &k_ex, ChordUiState::default, |u| {
                                u.hover = None;
                            });
                        }
                    }
                })
                .on_drag_handler({
                    let on_sel_cb = self.on_select.clone();
                    DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                        if d.phase != Phase::Up || d.cancelled() || d.dx.hypot(d.dy) > 4.0 {
                            return;
                        }
                        let cw = d.w.max(1.0);
                        let ch = d.h.max(1.0);
                        match hit_test_chord([d.x, d.y], cw, ch, &layout_dr) {
                            Some(ChordHoverTarget::Node(id)) => {
                                let val = layout_dr
                                    .nodes
                                    .iter()
                                    .find(|n| n.id == id)
                                    .map_or(0.0, |n| n.arc_total);
                                st_dr.update(&sc_dr, &k_dr, ChordUiState::default, |u| {
                                    u.selected_ribbon = None;
                                    if u.selected_node.as_deref() == Some(id.as_str()) {
                                        u.selected_node = None;
                                    } else {
                                        u.selected_node = Some(id.clone());
                                    }
                                });
                                if let Some(cb) = &on_sel_cb {
                                    cb(
                                        sa,
                                        ChordSelectEvent {
                                            node_id: Some(id),
                                            source: None,
                                            target: None,
                                            value: val,
                                        },
                                        tx,
                                    );
                                }
                            }
                            Some(ChordHoverTarget::Ribbon(s, t)) => {
                                let val = layout_dr
                                    .ribbons
                                    .iter()
                                    .find(|r| {
                                        layout_dr.nodes[r.src].id == s && layout_dr.nodes[r.dst].id == t
                                    })
                                    .map_or(0.0, |r| r.value);
                                let pair = (s.clone(), t.clone());
                                st_dr.update(&sc_dr, &k_dr, ChordUiState::default, |u| {
                                    u.selected_node = None;
                                    if u.selected_ribbon.as_ref() == Some(&pair) {
                                        u.selected_ribbon = None;
                                    } else {
                                        u.selected_ribbon = Some(pair);
                                    }
                                });
                                if let Some(cb) = &on_sel_cb {
                                    cb(
                                        sa,
                                        ChordSelectEvent {
                                            node_id: None,
                                            source: Some(s),
                                            target: Some(t),
                                            value: val,
                                        },
                                        tx,
                                    );
                                }
                            }
                            None => {
                                st_dr.update(&sc_dr, &k_dr, ChordUiState::default, |u| {
                                    u.selected_node = None;
                                    u.selected_ribbon = None;
                                });
                            }
                        }
                    })
                });
            let mut visual_layer = el()
                .key(format!("{}/visual", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(chord_canvas);

            // Non-overlapping clamped outer radial node labels
            for pl in compute_label_placements(&layout, plot_w, plot_h) {
                let n = &layout.nodes[pl.node_idx];
                let is_primary = active_node_idx == Some(pl.node_idx)
                    || selected_idx == Some(pl.node_idx);
                let connected = if let Some(ri) = active_ribbon_idx {
                    let rb = &layout.ribbons[ri];
                    rb.src == pl.node_idx || rb.dst == pl.node_idx
                } else if let Some(ni) = active_node_idx {
                    pl.node_idx == ni
                        || layout.ribbons.iter().any(|rb| {
                            (rb.src == ni && rb.dst == pl.node_idx)
                                || (rb.dst == ni && rb.src == pl.node_idx)
                        })
                } else {
                    true
                };
                let fg = if is_primary {
                    ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)
                } else if connected {
                    sec_fg
                } else {
                    ensure_chart_aa_contrast(theme.color_text_tertiary, bg, theme.dark)
                };
                let lbl_el = row()
                    .key(format!("{}/lbl-{}", self.key, n.id))
                    .pin(Some(pl.lx), Some(pl.ly), None, None)
                    .w(pl.lw)
                    .h(LABEL_LINE_H)
                    .opacity(if connected { 1.0 } else { 0.40 })
                    .center_y()
                    .inert();
                let lbl_el = if pl.align_right {
                    lbl_el.justify_end()
                } else {
                    lbl_el.justify_start()
                };
                visual_layer = visual_layer.child(
                    lbl_el.child(
                        text(n.label.clone())
                            .font(TextStyle::new(
                                LABEL_FONT_SIZE,
                                if is_primary { 600.0 } else { 500.0 },
                            ).lh(LABEL_LINE_H))
                            .color(fg)
                            .truncate(),
                    ),
                );
            }

            plot = plot.child(enter.wrap_sector_plot(
                cx,
                &self.key,
                visual_layer,
                bg,
                -FRAC_PI_2,
                TAU,
            ));

            // Gliding opaque tooltip card for hovered ribbon or hovered/locked node
            let tip_max_w = 230.0_f32.min((plot_w - 8.0).max(120.0));
            let tip_content = if let Some(ri) = active_ribbon_idx {
                let rb = &layout.ribbons[ri];
                let src = &layout.nodes[rb.src];
                let dst = &layout.nodes[rb.dst];
                let title = if rb.src == rb.dst {
                    format!("{} ↻", src.label)
                } else if layout.directed {
                    format!("{} → {}", src.label, dst.label)
                } else {
                    format!("{} ↔ {}", src.label, dst.label)
                };
                let mut rows = vec![
                    ChartTooltipRow::new(
                        if is_zh { "流量" } else { "Flow" },
                        format!("{}{}", format_chart_number(rb.value, self.decimals), self.unit),
                        Some(rb.color),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占源节点" } else { "of Source" },
                        format!("{:.1}%", (rb.value / src.arc_total.max(1e-9)) * 100.0),
                        None,
                    ),
                ];
                if rb.src != rb.dst {
                    rows.push(ChartTooltipRow::new(
                        if is_zh { "占目标节点" } else { "of Target" },
                        format!("{:.1}%", (rb.value / dst.arc_total.max(1e-9)) * 100.0),
                        None,
                    ));
                }
                let tip_w = 224.0_f32.min((plot_w - 8.0).max(120.0));
                let tip_h = 34.0 + rows.len() as f32 * 18.0;
                let (tx, ty) = place_clamped_tooltip(ui.hover_pos, plot_w, plot_h, tip_w, tip_h);
                Some((title, rows, [tx, ty]))
            } else {
                active_node_idx.map(|ni| {
                    let n = &layout.nodes[ni];
                    let locked = selected_idx == Some(ni) && hover_target.is_none();
                    let title = if locked {
                        if is_zh {
                            format!("{} (已锁定)", n.label)
                        } else {
                            format!("{} (Locked)", n.label)
                        }
                    } else {
                        n.label.clone()
                    };
                    let mut rows = vec![ChartTooltipRow::new(
                        if is_zh { "总流量" } else { "Total Flow" },
                        format!("{}{}", format_chart_number(n.arc_total, self.decimals), self.unit),
                        Some(n.color),
                    )];
                    if layout.directed {
                        let net = n.out_total - n.in_total;
                        rows.push(ChartTooltipRow::new(
                            if is_zh { "总流出 / 流入" } else { "Out / In" },
                            format!(
                                "{}{} / {}{}",
                                format_chart_number(n.out_total, self.decimals),
                                self.unit,
                                format_chart_number(n.in_total, self.decimals),
                                self.unit
                            ),
                            None,
                        ));
                        rows.push(ChartTooltipRow::new(
                            if is_zh { "净流量" } else { "Net" },
                            format!(
                                "{}{}",
                                format_chart_number(net, self.decimals),
                                self.unit
                            ),
                            None,
                        ));
                    }

                    let mut outflows: Vec<(usize, f64)> = layout
                        .ribbons
                        .iter()
                        .filter_map(|rb| {
                            if rb.src == ni && rb.dst != ni {
                                Some((rb.dst, rb.value))
                            } else if !layout.directed && rb.dst == ni && rb.src != ni {
                                Some((rb.src, rb.value))
                            } else {
                                None
                            }
                        })
                        .collect();
                    outflows.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let arrow_out = if layout.directed { "→" } else { "↔" };
                    for (peer, val) in outflows.into_iter().take(4) {
                        rows.push(ChartTooltipRow::new(
                            format!("{arrow_out} {}", layout.nodes[peer].label),
                            format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                            Some(layout.nodes[peer].color),
                        ));
                    }

                    if layout.directed {
                        let mut inflows: Vec<(usize, f64)> = layout
                            .ribbons
                            .iter()
                            .filter_map(|rb| {
                                if rb.dst == ni && rb.src != ni {
                                    Some((rb.src, rb.value))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        inflows.sort_by(|a, b| b.1.total_cmp(&a.1));
                        for (peer, val) in inflows.into_iter().take(4) {
                            rows.push(ChartTooltipRow::new(
                                format!("← {}", layout.nodes[peer].label),
                                format!("{}{}", format_chart_number(val, self.decimals), self.unit),
                                Some(layout.nodes[peer].color),
                            ));
                        }
                    }

                    if n.self_total > 0.0 {
                        rows.push(ChartTooltipRow::new(
                            format!("↻ {}", n.label),
                            format!(
                                "{}{}",
                                format_chart_number(n.self_total, self.decimals),
                                self.unit
                            ),
                            Some(n.color),
                        ));
                    }

                    let tip_h = 34.0 + rows.len() as f32 * 18.0;
                    let (tx, ty) = if locked {
                        (8.0, 8.0)
                    } else {
                        place_clamped_tooltip(ui.hover_pos, plot_w, plot_h, tip_max_w, tip_h)
                    };
                    (title, rows, [tx, ty])
                })
            };
            if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
                let tip = self
                    .parts
                    .apply_part(ChordPart::Tooltip, tip.max_w(tip_max_w).clip_x(), theme);
                plot = plot.child(tip);
            }

            self.parts.apply_part(ChordPart::Plot, plot, theme)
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
                    .get::<ChordUiState>(&sc_esc, &k_esc)
                    .unwrap_or_default();
                if cur.selected_node.is_some() || cur.selected_ribbon.is_some() || cur.hover.is_some() {
                    st_esc.update(&sc_esc, &k_esc, ChordUiState::default, |u| {
                        u.selected_node = None;
                        u.selected_ribbon = None;
                        u.hover = None;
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

    use super::*;

    fn sample_nodes() -> Vec<ChordNode> {
        vec![
            ChordNode::new("east", "East"),
            ChordNode::new("north", "North"),
            ChordNode::new("south", "South"),
            ChordNode::new("edge", "Edge"),
        ]
    }

    fn sample_links() -> Vec<ChordLink> {
        vec![
            ChordLink::new("east", "north", 40.0),
            ChordLink::new("north", "east", 25.0),
            ChordLink::new("east", "south", 30.0),
            ChordLink::new("south", "edge", 20.0),
            ChordLink::new("edge", "edge", 12.0),
            ChordLink::new("ghost", "east", 99.0),
            ChordLink::new("east", "bad", f64::NAN),
            ChordLink::new("north", "south", -5.0),
        ]
    }

    #[test]
    fn chord_directed_and_symmetric_spans_sum_to_tau() {
        let pal = chart_palette_10(&AntTheme::light());
        for directed in [true, false] {
            let layout = compute_chord_layout(&sample_nodes(), &sample_links(), directed, 0.05, &pal);
            assert_eq!(layout.nodes.len(), 4);
            let arc_sum: f32 = layout.nodes.iter().map(|n| n.a1 - n.a0).sum();
            let total = arc_sum + layout.pad_rad * layout.nodes.len() as f32;
            assert!((total - TAU).abs() < 1e-4, "directed={directed} total={total}");

            for n in &layout.nodes {
                assert!(n.a0.is_finite() && n.a1.is_finite() && n.a1 > n.a0);
                assert!(n.arc_total.is_finite() && n.arc_total > 0.0);
            }
            for r in &layout.ribbons {
                assert!(r.s0.is_finite() && r.s1.is_finite() && r.s1 > r.s0);
                assert!(r.t0.is_finite() && r.t1.is_finite() && r.t1 > r.t0);
                assert!(r.value.is_finite() && r.value > 0.0);
            }

            // Verify every ribbon polygon has strictly finite points
            let g = ring_geom(560.0, 340.0);
            for r in &layout.ribbons {
                let poly = build_ribbon_polygon(r, g, directed).expect("multi-node polygon");
                assert!(poly.len() >= 10);
                assert!(poly.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
            }
        }
    }

    #[test]
    fn chord_ignores_unknown_negative_zero_and_nan_links() {
        let pal = chart_palette_10(&AntTheme::dark());
        let layout = compute_chord_layout(&sample_nodes(), &sample_links(), true, 0.04, &pal);
        // Unknown ("ghost", "bad"), negative (-5), and NaN links must be dropped.
        assert_eq!(layout.ribbons.len(), 5);

        // Self-loop edge -> edge accounted once on Edge arc total
        let edge = layout.nodes.iter().find(|n| n.id == "edge").unwrap();
        assert!((edge.self_total - 12.0).abs() < 1e-6);
        assert!((edge.in_total - 20.0).abs() < 1e-6);
        assert!((edge.arc_total - 32.0).abs() < 1e-6);

        // Symmetric mode merges east->north (40) + north->east (25) = 65
        let sym = compute_chord_layout(&sample_nodes(), &sample_links(), false, 0.04, &pal);
        assert_eq!(sym.ribbons.len(), 4);
        let en = sym
            .ribbons
            .iter()
            .find(|r| {
                let s = &sym.nodes[r.src].id;
                let t = &sym.nodes[r.dst].id;
                (s == "east" && t == "north") || (s == "north" && t == "east")
            })
            .unwrap();
        assert!((en.value - 65.0).abs() < 1e-6);
    }

    #[test]
    fn chord_handles_empty_and_single_self_loop() {
        let pal = chart_palette_10(&AntTheme::light());
        let empty = compute_chord_layout(&[], &[], true, 0.04, &pal);
        assert!(empty.nodes.is_empty());
        assert!(empty.ribbons.is_empty());
        assert_eq!(hit_test_chord([100.0, 100.0], 200.0, 200.0, &empty), None);

        let all_zero = compute_chord_layout(
            &sample_nodes(),
            &[ChordLink::new("east", "north", 0.0)],
            true,
            0.04,
            &pal,
        );
        assert!(all_zero.nodes.is_empty());

        let single = compute_chord_layout(
            &[ChordNode::new("a", "Solo")],
            &[ChordLink::new("a", "a", 18.0)],
            true,
            0.05,
            &pal,
        );
        assert_eq!(single.nodes.len(), 1);
        assert!(((single.nodes[0].a1 - single.nodes[0].a0) - TAU).abs() < 1e-4);
        assert_eq!(single.pad_rad, 0.0);
        // Full-circle self-loop returns None for polygon and renders inset disc safely
        assert!(build_ribbon_polygon(&single.ribbons[0], ring_geom(400.0, 320.0), true).is_none());
        let ring_shape = paint_full_annulus(Shape::new(), 200.0, 160.0, 110.0, 128.0, Color::WHITE);
        assert_eq!(ring_shape.ops.len(), 1);
        assert!(
            format!("{:?}", ring_shape.ops[0]).starts_with("FillCompound {"),
            "full chord ring must use FillCompound op, got {:?}",
            ring_shape.ops[0]
        );
    }

    #[test]
    fn chord_labels_stay_clamped_and_non_overlapping() {
        let pal = chart_palette_10(&AntTheme::light());
        let layout = compute_chord_layout(&sample_nodes(), &sample_links(), true, 0.04, &pal);
        for (cw, ch) in [(480.0, 280.0), (680.0, 360.0)] {
            let placed = compute_label_placements(&layout, cw, ch);
            assert_eq!(placed.len(), layout.nodes.len());
            for p in &placed {
                assert!(p.lx >= 3.9 && p.lx + p.lw <= cw - 3.9);
                assert!(p.ly >= 1.9 && p.ly + LABEL_LINE_H <= ch - 1.9);
            }
            for align_right in [false, true] {
                let mut side: Vec<f32> = placed
                    .iter()
                    .filter(|p| p.align_right == align_right)
                    .map(|p| p.ly)
                    .collect();
                side.sort_by(f32::total_cmp);
                for pair in side.windows(2) {
                    assert!(pair[1] - pair[0] >= LABEL_LINE_H, "overlap on side={align_right}");
                }
            }
        }
    }

    #[test]
    fn chord_renders_light_dark_and_zh() {
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = ChordChart::new("ch-dir", sample_nodes(), sample_links())
                .title("Service Traffic")
                .unit(" Gbps")
                .directed(true)
                .build(&cx);
            let _ = ChordChart::new("ch-sym", sample_nodes(), sample_links())
                .directed(false)
                .build(&cx);
            let _ = ChordChart::new("ch-empty", vec![], vec![]).build(&cx);
        }
    }
}
