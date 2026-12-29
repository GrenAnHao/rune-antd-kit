//! Proportional 2-set and 3-set Venn diagram ([`VennChart`]) drawn 1:1 via `canvas_with` with
//! analytically positioned true circles (never stretched ovals), translucent layered fills,
//! exact ray-cast intersection lens highlights, centroid counts, interactive legend, hover/click
//! tooltips with Jaccard & share %, and `Esc` selection clearing. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::f64::consts::PI;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, paint_disc, paint_ring_stroke, update_hover_series,
};
use super::plot_kit::{
    ChartAnimate, ChartInteraction, HighlightMode, chart_enter_progress,
    render_gliding_tooltip_placed,
};
use super::theme::{chart_palette_10, chart_surface, ensure_chart_aa_contrast, format_chart_number};

/// Computes Jaccard similarity `|A ∩ B| / |A ∪ B|` in `0.0..=1.0`.
pub fn compute_jaccard(size_a: f64, size_b: f64, inter: f64) -> Option<f64> {
    if !size_a.is_finite() || !size_b.is_finite() || !inter.is_finite() {
        return None;
    }
    let a = size_a.max(0.0);
    let b = size_b.max(0.0);
    let ab = inter.max(0.0).min(a.min(b));
    let union = (a + b - ab).max(ab);
    if union <= 1e-9 {
        return None;
    }
    Some((ab / union).clamp(0.0, 1.0))
}

/// Payload emitted when a set or intersection region is selected inside [`VennChart`].
#[derive(Clone, Debug)]
pub struct VennSelectEvent {
    pub mask: u8,
    pub sets: Vec<String>,
    pub size: f64,
    pub jaccard: Option<f64>,
}

/// Type-erased selection handler for [`VennChart`].
pub type VennSelectFn = Rc<dyn Fn(StateAccess<'_>, VennSelectEvent, &mut Tx)>;

/// One set rendered as a true geometric circle in [`VennChart`].
#[derive(Clone, Debug)]
pub struct VennSet {
    pub id: String,
    pub label: String,
    pub size: f64,
    pub color: Option<Color>,
}

impl VennSet {
    pub fn new(id: impl Into<String>, label: impl Into<String>, size: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size,
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Intersection datum between 2 or 3 sets in [`VennChart`].
#[derive(Clone, Debug)]
pub struct VennIntersection {
    pub sets: Vec<String>,
    pub size: f64,
    pub label: Option<String>,
    pub color: Option<Color>,
}

impl VennIntersection {
    pub fn new(sets: Vec<String>, size: f64) -> Self {
        Self {
            sets,
            size,
            label: None,
            color: None,
        }
    }

    pub fn pair(a: impl Into<String>, b: impl Into<String>, size: f64) -> Self {
        Self::new(vec![a.into(), b.into()], size)
    }

    pub fn triple(
        a: impl Into<String>,
        b: impl Into<String>,
        c: impl Into<String>,
        size: f64,
    ) -> Self {
        Self::new(vec![a.into(), b.into(), c.into()], size)
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Semantic sub-parts exposed by [`VennChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VennPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

#[derive(Clone, Debug)]
struct VennUiState {
    hidden_ids: HashSet<String>,
    hovered_legend_id: Option<String>,
    hover_mask: u8,
    selected_mask: u8,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for VennUiState {
    fn default() -> Self {
        Self {
            hidden_ids: HashSet::new(),
            hovered_legend_id: None,
            hover_mask: 0,
            selected_mask: 0,
            hover_pos: [0.0, 0.0],
            measured_w: 440.0,
        }
    }
}

#[derive(Clone, Debug)]
struct CircleGeom {
    id: String,
    label: String,
    size: f64,
    color: Color,
    cx: f32,
    cy: f32,
    r: f32,
}

/// Exact circle-circle intersection area for radii `r1`, `r2` separated by distance `d`.
fn circle_overlap_area(r1: f64, r2: f64, d: f64) -> f64 {
    if r1 <= 0.0 || r2 <= 0.0 || d >= r1 + r2 {
        return 0.0;
    }
    let min_r = r1.min(r2);
    if d <= (r1 - r2).abs() {
        return PI * min_r * min_r;
    }
    let r1_sq = r1 * r1;
    let r2_sq = r2 * r2;
    let d_sq = d * d;
    let c1 = ((d_sq + r1_sq - r2_sq) / (2.0 * d * r1)).clamp(-1.0, 1.0);
    let c2 = ((d_sq + r2_sq - r1_sq) / (2.0 * d * r2)).clamp(-1.0, 1.0);
    let part = (-d + r1 + r2) * (d + r1 - r2) * (d - r1 + r2) * (d + r1 + r2);
    r1_sq * c1.acos() + r2_sq * c2.acos() - 0.5 * part.max(0.0).sqrt()
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

/// Solves center distance `d` matching target intersection area `overlap` with visual legibility.
fn solve_pair_distance(r1: f64, r2: f64, overlap: f64) -> f64 {
    let min_r = r1.min(r2);
    let min_a = PI * min_r * min_r;
    if overlap <= 1e-9 || min_a <= 1e-9 {
        return r1 + r2 + min_r * 0.16;
    }
    let target = overlap.clamp(0.0, min_a);
    let mut lo = (r1 - r2).abs();
    let mut hi = r1 + r2;
    for _ in 0..32 {
        let mid = (lo + hi) * 0.5;
        if circle_overlap_area(r1, r2, mid) > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let solved = (lo + hi) * 0.5;
    // Keep partial intersections clearly readable with generous exclusive & overlap regions.
    let min_vis = (r1 - r2).abs() + min_r * 0.28;
    let max_vis = r1 + r2 - min_r * 0.42;
    if target < min_a * 0.99 && max_vis > min_vis {
        solved.clamp(min_vis, max_vis)
    } else {
        solved
    }
}

fn lookup_pair_size(inters: &[VennIntersection], a: &str, b: &str) -> f64 {
    let mut best = 0.0_f64;
    for inter in inters {
        if !inter.size.is_finite() || inter.size <= 0.0 {
            continue;
        }
        let has_a = inter.sets.iter().any(|s| s == a);
        let has_b = inter.sets.iter().any(|s| s == b);
        if has_a && has_b && inter.sets.len() == 2 {
            best = best.max(inter.size);
        }
    }
    // Fall back to triple intersection if no explicit pairwise record exists.
    if best == 0.0 {
        for inter in inters {
            if !inter.size.is_finite() || inter.size <= 0.0 {
                continue;
            }
            if inter.sets.len() == 3
                && inter.sets.iter().any(|s| s == a)
                && inter.sets.iter().any(|s| s == b)
            {
                best = best.max(inter.size);
            }
        }
    }
    best
}

fn lookup_exact_inter<'a>(
    inters: &'a [VennIntersection],
    circles: &[CircleGeom],
    mask: u8,
) -> Option<&'a VennIntersection> {
    let want: Vec<&str> = circles
        .iter()
        .enumerate()
        .filter(|(i, _)| (mask & (1u8 << i)) != 0)
        .map(|(_, c)| c.id.as_str())
        .collect();
    if want.len() < 2 {
        return None;
    }
    inters.iter().find(|inter| {
        if inter.sets.len() != want.len() {
            return false;
        }
        want.iter()
            .all(|w| inter.sets.iter().any(|s| s.as_str() == *w))
    })
}

fn compute_circle_layout(
    sets: &[(&VennSet, Color)],
    inters: &[VennIntersection],
    cw: f32,
    ch: f32,
) -> Vec<CircleGeom> {
    let n = sets.len().min(3);
    if n == 0 {
        return Vec::new();
    }
    let w = cw.max(1.0) as f64;
    let h = ch.max(1.0) as f64;
    let pad = 28.0_f64;
    let avail_w = (w - pad * 2.0).max(24.0);
    let avail_h = (h - pad * 2.0).max(24.0);

    let max_size = sets[..n]
        .iter()
        .map(|(s, _)| s.size.max(0.0))
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let raw_r: Vec<f64> = sets[..n]
        .iter()
        .map(|(s, _)| {
            // Area-proportional sqrt radius with mild floor so small valid sets stay clickable.
            let ratio = (s.size.max(0.0) / max_size).clamp(0.0, 1.0);
            (ratio.sqrt()).max(0.32)
        })
        .collect();
    let unit_area = |r: f64| PI * r * r;
    let scale_area = |a_val: f64| a_val * (unit_area(1.0) / max_size);

    let mut pos: Vec<(f64, f64)> = Vec::with_capacity(n);
    if n == 1 {
        pos.push((0.0, 0.0));
    } else if n == 2 {
        let i01 = lookup_pair_size(inters, &sets[0].0.id, &sets[1].0.id);
        let d = solve_pair_distance(raw_r[0], raw_r[1], scale_area(i01));
        pos.push((-d * 0.5, 0.0));
        pos.push((d * 0.5, 0.0));
    } else {
        let i01 = lookup_pair_size(inters, &sets[0].0.id, &sets[1].0.id);
        let i02 = lookup_pair_size(inters, &sets[0].0.id, &sets[2].0.id);
        let i12 = lookup_pair_size(inters, &sets[1].0.id, &sets[2].0.id);
        let mut d01 = solve_pair_distance(raw_r[0], raw_r[1], scale_area(i01)).max(0.18);
        let mut d02 = solve_pair_distance(raw_r[0], raw_r[2], scale_area(i02)).max(0.18);
        let mut d12 = solve_pair_distance(raw_r[1], raw_r[2], scale_area(i12)).max(0.18);

        // Enforce triangle inequality so p2 always forms a clean upright triangle.
        let eps = 0.14;
        if d01 + d02 < d12 + eps {
            d12 = (d01 + d02 - eps).max(0.18);
        }
        if d01 + d12 < d02 + eps {
            d02 = (d01 + d12 - eps).max(0.18);
        }
        if d02 + d12 < d01 + eps {
            d01 = (d02 + d12 - eps).max(0.18);
        }
        let x2 = (d01 * d01 + d02 * d02 - d12 * d12) / (2.0 * d01);
        let y2 = (d02 * d02 - x2 * x2).max(0.04).sqrt();
        // Top-left (0), top-right (1), bottom center (2).
        pos.push((0.0, 0.0));
        pos.push((d01, 0.0));
        pos.push((x2, y2));
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for i in 0..n {
        min_x = min_x.min(pos[i].0 - raw_r[i]);
        max_x = max_x.max(pos[i].0 + raw_r[i]);
        min_y = min_y.min(pos[i].1 - raw_r[i]);
        max_y = max_y.max(pos[i].1 + raw_r[i]);
    }
    let bw = (max_x - min_x).max(1e-6);
    let bh = (max_y - min_y).max(1e-6);
    let s = (avail_w / bw).min(avail_h / bh);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;

    (0..n)
        .map(|i| CircleGeom {
            id: sets[i].0.id.clone(),
            label: sets[i].0.label.clone(),
            size: sets[i].0.size.max(0.0),
            color: sets[i].1,
            cx: (w * 0.5 + (pos[i].0 - mid_x) * s) as f32,
            cy: (h * 0.5 + (pos[i].1 - mid_y) * s) as f32,
            r: (raw_r[i] * s).max(12.0) as f32,
        })
        .collect()
}

/// Computes an interior seed point for the active `mask` intersection using deterministic sampling.
fn find_region_seed(circles: &[CircleGeom], mask: u8) -> Option<[f32; 2]> {
    if mask == 0 || circles.is_empty() {
        return None;
    }
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut sum_cx = 0.0_f32;
    let mut sum_cy = 0.0_f32;
    let mut n_mask = 0usize;
    for (i, c) in circles.iter().enumerate() {
        if (mask & (1u8 << i)) != 0 {
            min_x = min_x.min(c.cx - c.r);
            max_x = max_x.max(c.cx + c.r);
            min_y = min_y.min(c.cy - c.r);
            max_y = max_y.max(c.cy + c.r);
            sum_cx += c.cx;
            sum_cy += c.cy;
            n_mask += 1;
        }
    }
    if !min_x.is_finite() || n_mask == 0 {
        return None;
    }
    let steps = 20usize;
    let mut best: Option<([f32; 2], f32)> = None;
    let mut sum_x = 0.0_f32;
    let mut sum_y = 0.0_f32;
    let mut count = 0usize;
    let mean_pt = [sum_cx / n_mask as f32, sum_cy / n_mask as f32];
    if circles.iter().enumerate().all(|(i, c)| {
        (mask & (1u8 << i)) == 0 || (mean_pt[0] - c.cx).hypot(mean_pt[1] - c.cy) < c.r
    }) {
        best = Some((mean_pt, 0.0));
    }
    for iy in 0..=steps {
        let py = min_y + (max_y - min_y) * (iy as f32 / steps as f32);
        for ix in 0..=steps {
            let px = min_x + (max_x - min_x) * (ix as f32 / steps as f32);
            let mut inside_all = true;
            let mut min_margin = f32::INFINITY;
            for (i, c) in circles.iter().enumerate() {
                if (mask & (1u8 << i)) != 0 {
                    let margin = c.r - (px - c.cx).hypot(py - c.cy);
                    if margin < 0.0 {
                        inside_all = false;
                        break;
                    }
                    min_margin = min_margin.min(margin);
                }
            }
            if inside_all {
                sum_x += px;
                sum_y += py;
                count += 1;
                if best.is_none_or(|(_, m)| min_margin > m) {
                    best = Some(([px, py], min_margin));
                }
            }
        }
    }
    if count > 0 {
        let avg = [sum_x / count as f32, sum_y / count as f32];
        let avg_ok = circles.iter().enumerate().all(|(i, c)| {
            (mask & (1u8 << i)) == 0 || (avg[0] - c.cx).hypot(avg[1] - c.cy) < c.r
        });
        if avg_ok {
            return Some(avg);
        }
    }
    best.map(|(p, _)| p)
}

/// Computes an exact smooth convex intersection polygon by ray-casting from an interior point.
fn intersection_lens_polygon(circles: &[CircleGeom], mask: u8) -> Option<Vec<[f32; 2]>> {
    let seed = find_region_seed(circles, mask)?;
    let segs = 64usize;
    let mut poly = Vec::with_capacity(segs);
    for k in 0..segs {
        let a = std::f32::consts::TAU * (k as f32 / segs as f32);
        let dx = a.cos();
        let dy = a.sin();
        let mut best_t = f32::INFINITY;
        for (i, c) in circles.iter().enumerate() {
            if (mask & (1u8 << i)) == 0 {
                continue;
            }
            let ox = seed[0] - c.cx;
            let oy = seed[1] - c.cy;
            let b = ox * dx + oy * dy;
            let disc = b * b - (ox * ox + oy * oy - c.r * c.r);
            if disc >= 0.0 {
                let t = -b + disc.sqrt();
                if t >= 0.0 {
                    best_t = best_t.min(t);
                }
            }
        }
        if best_t.is_finite() {
            poly.push([seed[0] + dx * best_t, seed[1] + dy * best_t]);
        }
    }
    (poly.len() >= 6).then_some(poly)
}

/// Computes the pole-of-inaccessibility centroid strictly inside every circle in `include_mask`
/// and strictly outside every circle NOT in `include_mask`.
fn find_exact_region_centroid(circles: &[CircleGeom], include_mask: u8) -> Option<[f32; 2]> {
    if include_mask == 0 || circles.is_empty() {
        return None;
    }
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (i, c) in circles.iter().enumerate() {
        if (include_mask & (1u8 << i)) != 0 {
            min_x = min_x.min(c.cx - c.r);
            max_x = max_x.max(c.cx + c.r);
            min_y = min_y.min(c.cy - c.r);
            max_y = max_y.max(c.cy + c.r);
        }
    }
    if !min_x.is_finite() {
        return None;
    }
    let steps = 28usize;
    let mut best: Option<([f32; 2], f32)> = None;
    for iy in 1..steps {
        let py = min_y + (max_y - min_y) * (iy as f32 / steps as f32);
        for ix in 1..steps {
            let px = min_x + (max_x - min_x) * (ix as f32 / steps as f32);
            let mut min_clearance = f32::INFINITY;
            let mut ok = true;
            for (i, c) in circles.iter().enumerate() {
                let d = (px - c.cx).hypot(py - c.cy);
                let clearance = if (include_mask & (1u8 << i)) != 0 {
                    c.r - d
                } else {
                    d - c.r
                };
                if clearance <= 0.0 {
                    ok = false;
                    break;
                }
                min_clearance = min_clearance.min(clearance);
            }
            if ok && best.is_none_or(|(_, bc)| min_clearance > bc) {
                best = Some(([px, py], min_clearance));
            }
        }
    }
    best.map(|(p, _)| p)
}

/// Computes non-overlapping exclusive region centroids strictly inside each set's exclusive
/// region (maximizing clearance from all circle strokes).
fn exclusive_label_anchor(circles: &[CircleGeom], idx: usize) -> [f32; 2] {
    let bit = 1u8 << idx;
    if let Some(pt) = find_exact_region_centroid(circles, bit) {
        return pt;
    }
    let c = &circles[idx];
    if circles.len() == 1 {
        return [c.cx, c.cy];
    }
    let mut rx = 0.0_f32;
    let mut ry = 0.0_f32;
    for (j, o) in circles.iter().enumerate() {
        if j == idx {
            continue;
        }
        let vx = c.cx - o.cx;
        let vy = c.cy - o.cy;
        let len = vx.hypot(vy).max(1e-3);
        rx += vx / len;
        ry += vy / len;
    }
    let rl = rx.hypot(ry);
    if rl < 1e-3 {
        return [c.cx, c.cy];
    }
    let shift = c.r * 0.44;
    [c.cx + (rx / rl) * shift, c.cy + (ry / rl) * shift]
}

fn separate_label_anchors(anchors: &mut [(u8, [f32; 2])], min_sep: f32) {
    let n = anchors.len();
    for _ in 0..16 {
        let mut moved = false;
        for i in 0..n {
            for j in (i + 1)..n {
                let dx = anchors[j].1[0] - anchors[i].1[0];
                let dy = anchors[j].1[1] - anchors[i].1[1];
                let d = dx.hypot(dy);
                if d < min_sep {
                    let push = (min_sep - d) * 0.5 + 0.25;
                    let (ux, uy) = if d > 1e-4 {
                        (dx / d, dy / d)
                    } else {
                        (1.0, 0.0)
                    };
                    // Move single-set exclusive labels preferentially so intersection badges stay centered.
                    let w_i = if anchors[i].0.count_ones() == 1 { 0.7 } else { 0.3 };
                    let w_j = 1.0 - w_i;
                    anchors[i].1[0] -= ux * push * w_i * 2.0 * 0.5;
                    anchors[i].1[1] -= uy * push * w_i * 2.0 * 0.5;
                    anchors[j].1[0] += ux * push * w_j * 2.0 * 0.5;
                    anchors[j].1[1] += uy * push * w_j * 2.0 * 0.5;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

fn hit_test_mask(circles: &[CircleGeom], px: f32, py: f32) -> u8 {
    let mut mask = 0u8;
    for (i, c) in circles.iter().enumerate() {
        if (px - c.cx).hypot(py - c.cy) <= c.r {
            mask |= 1u8 << i;
        }
    }
    mask
}

fn mask_title(circles: &[CircleGeom], mask: u8) -> String {
    let parts: Vec<&str> = circles
        .iter()
        .enumerate()
        .filter(|(i, _)| (mask & (1u8 << i)) != 0)
        .map(|(_, c)| c.label.as_str())
        .collect();
    parts.join(" ∩ ")
}

fn estimate_union_size(circles: &[CircleGeom], inters: &[VennIntersection]) -> f64 {
    let sum_sets: f64 = circles.iter().map(|c| c.size).sum();
    if circles.len() <= 1 {
        return sum_sets;
    }
    if circles.len() == 2 {
        let i01 = lookup_pair_size(inters, &circles[0].id, &circles[1].id);
        return (sum_sets - i01).max(circles[0].size.max(circles[1].size));
    }
    let i01 = lookup_pair_size(inters, &circles[0].id, &circles[1].id);
    let i02 = lookup_pair_size(inters, &circles[0].id, &circles[2].id);
    let i12 = lookup_pair_size(inters, &circles[1].id, &circles[2].id);
    let i012 = lookup_exact_inter(inters, circles, 0b111)
        .map_or(0.0, |x| x.size.max(0.0));
    let raw = sum_sets - i01 - i02 - i12 + i012;
    let max_single = circles.iter().map(|c| c.size).fold(0.0_f64, f64::max);
    raw.max(max_single)
}

/// Interactive 2-set / 3-set proportional Venn diagram (`@ant-design/plots` `Venn`).
pub struct VennChart {
    key: String,
    title: Option<String>,
    sets: Vec<VennSet>,
    intersections: Vec<VennIntersection>,
    height: f32,
    unit: String,
    decimals: usize,
    show_legend: bool,
    show_jaccard_breakdown: bool,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<VennSelectFn>,
    parts: PartModifiers<VennPart>,
}

impl VennChart {
    pub fn new(
        key: impl Into<String>,
        sets: Vec<VennSet>,
        intersections: Vec<VennIntersection>,
    ) -> Self {
        Self {
            key: key.into(),
            title: None,
            sets,
            intersections,
            height: 260.0,
            unit: String::new(),
            decimals: 0,
            show_legend: true,
            show_jaccard_breakdown: true,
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(170.0);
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

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_jaccard_breakdown(mut self, show: bool) -> Self {
        self.show_jaccard_breakdown = show;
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
        f: impl Fn(&mut S, VennSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<VennPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<VennUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let enable_select = self.interaction.element_select;

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);

        let all_sets: Vec<(&VennSet, Color)> = self
            .sets
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, s)| (s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let visible_sets: Vec<(&VennSet, Color)> = all_sets
            .iter()
            .copied()
            .filter(|(s, _)| {
                !ui.hidden_ids.contains(&s.id) && s.size.is_finite() && s.size > 0.0
            })
            .collect();

        let plot_h = self.height;
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            440.0
        };

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = &self.title {
            header = header.child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let header = self.parts.apply_part(VennPart::Header, header, theme);

        let (st_esc_r, sc_esc_r, k_esc_r) = (store.clone(), scope.clone(), self.key.clone());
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
                st_esc_r.update(&sc_esc_r, &k_esc_r, VennUiState::default, |u| {
                    u.selected_mask = 0;
                    u.hover_mask = 0;
                });
            }))
            .child(header);

        if visible_sets.is_empty() {
            let empty = el()
                .key(format!("{}/empty", self.key))
                .w_full()
                .h(plot_h)
                .center()
                .child(
                    text(if is_zh { "暂无数据" } else { "No data" })
                        .font(TextStyle::new(12.0, 500.0).lh(16.0))
                        .color(sec_fg),
                );
            root = root.child(self.parts.apply_part(VennPart::Plot, empty, theme));
            if self.show_legend && !all_sets.is_empty() {
                root = root.child(self.build_legend(&all_sets, &ui, theme, &store, &scope));
            }
            return self.parts.apply_root(root, theme);
        }

        let circles = compute_circle_layout(&visible_sets, &self.intersections, plot_w, plot_h);
        let legend_mask = ui
            .hovered_legend_id
            .as_deref()
            .and_then(|hid| circles.iter().position(|c| c.id == hid))
            .map_or(0u8, |idx| 1u8 << idx);
        let valid_sel = ui.selected_mask & ((1u8 << circles.len()) - 1);
        let active_mask = if ui.hover_mask != 0 {
            ui.hover_mask
        } else if legend_mask != 0 {
            legend_mask
        } else {
            valid_sel
        };

        let draw_sets: Vec<(VennSet, Color)> =
            visible_sets.iter().map(|(s, c)| ((*s).clone(), *c)).collect();
        let draw_inters = self.intersections.clone();
        let draw_outline_c = theme.primary.base;
        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let refs: Vec<(&VennSet, Color)> = draw_sets.iter().map(|(s, c)| (s, *c)).collect();
            let cs = compute_circle_layout(&refs, &draw_inters, cw, ch);
            let mut shape = Shape::with_capacity(cs.len() * 6 + 6);
            let focus_single = active_mask.count_ones() == 1;
            for (i, c) in cs.iter().enumerate() {
                let bit = 1u8 << i;
                let is_in_active = (active_mask & bit) != 0;
                let fill_alpha = if active_mask == 0 {
                    0.28
                } else if focus_single && is_in_active {
                    0.44
                } else if is_in_active {
                    0.26
                } else {
                    0.08
                };
                shape = paint_disc(shape, c.cx, c.cy, c.r, scale_alpha(c.color, fill_alpha));
            }
            // Resting custom intersection colors (when specified via `VennIntersection::color`).
            let max_m = (1u8 << cs.len()).saturating_sub(1);
            for m in 1u8..=max_m {
                if m.count_ones() >= 2
                    && m != active_mask
                    && let Some(custom_c) = lookup_exact_inter(&draw_inters, &cs, m).and_then(|x| x.color)
                    && let Some(poly) = intersection_lens_polygon(&cs, m)
                {
                    let a = if active_mask == 0 { 0.36 } else { 0.14 };
                    shape = shape.fill(poly, scale_alpha(custom_c, a));
                }
            }
            if active_mask.count_ones() >= 2
                && let Some(poly) = intersection_lens_polygon(&cs, active_mask)
            {
                let blend = if let Some(custom_c) =
                    lookup_exact_inter(&draw_inters, &cs, active_mask).and_then(|x| x.color)
                {
                    custom_c
                } else {
                    let mut b = Color::WHITE;
                    let mut first = true;
                    for (i, c) in cs.iter().enumerate() {
                        if (active_mask & (1u8 << i)) != 0 {
                            b = if first {
                                first = false;
                                c.color
                            } else {
                                mix(c.color, b, 0.5)
                            };
                        }
                    }
                    b
                };
                shape = shape.fill(poly.clone(), scale_alpha(blend, 0.52));
                shape = shape.stroke_with(poly, true, 2.0, LineCap::Round, draw_outline_c);
            }
            for (i, c) in cs.iter().enumerate() {
                let bit = 1u8 << i;
                let is_active = focus_single && (active_mask & bit) != 0;
                let stroke_a = if active_mask == 0 || (active_mask & bit) != 0 {
                    0.90
                } else {
                    0.26
                };
                shape = paint_ring_stroke(
                    shape,
                    c.cx,
                    c.cy,
                    c.r,
                    if is_active { 2.6 } else { 1.6 },
                    scale_alpha(c.color, stroke_a),
                );
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let sets_for_hit = visible_sets
            .iter()
            .map(|(s, c)| ((*s).clone(), *c))
            .collect::<Vec<_>>();
        let sets_for_dn = sets_for_hit.clone();
        let inters_mv = self.intersections.clone();
        let inters_dn = self.intersections.clone();
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .role("img")
            .label(self.title.clone().unwrap_or_else(|| {
                if is_zh { "韦恩图" } else { "Venn Diagram" }.into()
            }))
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, VennUiState::default, |u| {
                    u.selected_mask = 0;
                    u.hover_mask = 0;
                });
            }))
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<VennUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, VennUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let refs: Vec<(&VennSet, Color)> =
                        sets_for_hit.iter().map(|(s, c)| (s, *c)).collect();
                    let cs = compute_circle_layout(&refs, &inters_mv, ev.w.max(1.0), ev.h.max(1.0));
                    let mask = hit_test_mask(&cs, ev.x, ev.y);
                    let cur = st_mv
                        .get::<VennUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = mask != 0
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if cur.hover_mask != mask || moved {
                        st_mv.update(&sc_mv, &k_mv, VennUiState::default, |u| {
                            u.hover_mask = mask;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<VennUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_mask != 0 {
                        st_ex.update(&sc_ex, &k_ex, VennUiState::default, |u| {
                            u.hover_mask = 0;
                        });
                    }
                }
            })
            .on_drag_handler({
                let on_sel_cb = self.on_select.clone();
                let inters_ev = self.intersections.clone();
                DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                    if !enable_select {
                        return;
                    }
                    if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 {
                        let refs: Vec<(&VennSet, Color)> =
                            sets_for_dn.iter().map(|(s, c)| (s, *c)).collect();
                        let cs = compute_circle_layout(&refs, &inters_dn, d.w.max(1.0), d.h.max(1.0));
                        let hit = hit_test_mask(&cs, d.x, d.y);
                        st_dn.update(&sc_dn, &k_dn, VennUiState::default, |u| {
                            u.selected_mask = if u.selected_mask == hit { 0 } else { hit };
                        });
                        if let Some(cb) = &on_sel_cb
                            && hit != 0
                        {
                            let chosen: Vec<&CircleGeom> = cs
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| (hit & (1u8 << i)) != 0)
                                .map(|(_, c)| c)
                                .collect();
                            let (sz, jac) = if chosen.len() == 1 {
                                (chosen[0].size, None)
                            } else {
                                let iv = lookup_exact_inter(&inters_ev, &cs, hit)
                                    .map_or(0.0, |x| x.size.max(0.0));
                                let j = if chosen.len() == 2 {
                                    compute_jaccard(chosen[0].size, chosen[1].size, iv)
                                } else {
                                    None
                                };
                                (iv, j)
                            };
                            cb(
                                sa,
                                VennSelectEvent {
                                    mask: hit,
                                    sets: chosen.iter().map(|c| c.id.clone()).collect(),
                                    size: sz,
                                    jaccard: jac,
                                },
                                tx,
                            );
                        }
                    }
                })
            });
        let mut visual_layer = el()
            .key(format!("{}/visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(canvas_el);

        // Compute exact non-overlapping anchors for all exclusive regions and intersections.
        let mut all_anchors: Vec<(u8, [f32; 2])> = Vec::new();
        for i in 0..circles.len() {
            all_anchors.push((1u8 << i, exclusive_label_anchor(&circles, i)));
        }
        let max_mask = (1u8 << circles.len()) - 1;
        let mut inter_badges: Vec<(u8, String)> = Vec::new();
        for m in 1u8..=max_mask {
            if m.count_ones() < 2 {
                continue;
            }
            let Some(inter) = lookup_exact_inter(&self.intersections, &circles, m) else {
                continue;
            };
            if !inter.size.is_finite() || inter.size <= 0.0 {
                continue;
            }
            if let Some(pt) = find_exact_region_centroid(&circles, m)
                .or_else(|| find_region_seed(&circles, m))
            {
                let badge = inter.label.clone().unwrap_or_else(|| {
                    format!("{}{}", format_chart_number(inter.size, self.decimals), self.unit)
                });
                all_anchors.push((m, pt));
                inter_badges.push((m, badge));
            }
        }
        separate_label_anchors(&mut all_anchors, 30.0);

        // Set exclusive region labels + values.
        for (i, c) in circles.iter().enumerate() {
            let [lx, ly] = all_anchors
                .iter()
                .find(|(m, _)| *m == (1u8 << i))
                .map_or_else(|| exclusive_label_anchor(&circles, i), |(_, p)| *p);
            let tinted_bg = Color {
                a: 1.0,
                ..alpha_over(scale_alpha(c.color, 0.28), bg)
            };
            let fg = ensure_chart_aa_contrast(theme.color_text, tinted_bg, theme.dark);
            let lw = (c.r * 0.96).clamp(46.0, 96.0);
            visual_layer = visual_layer.child(
                col()
                    .key(format!("{}/lbl-{i}", self.key))
                    .w(lw)
                    .items_center()
                    .gap(1.0)
                    .pin(
                        Some((lx - lw * 0.5).clamp(2.0, (plot_w - lw - 2.0).max(2.0))),
                        Some((ly - 14.0).clamp(2.0, (plot_h - 30.0).max(2.0))),
                        None,
                        None,
                    )
                    .inert()
                    .child(
                        text(c.label.clone())
                            .font(TextStyle::new(10.5, 600.0).lh(13.0))
                            .color(fg)
                            .truncate(),
                    )
                    .child(
                        text(format!("{}{}", format_chart_number(c.size, self.decimals), self.unit))
                            .font(theme.font_tabular(10.0).lh(12.5))
                            .color(fg)
                            .truncate(),
                    ),
            );
        }

        // Intersection centroid labels rendered directly over the blended overlap (zero pill box).
        for (m, badge) in inter_badges {
            if let Some((_, [ix, iy])) = all_anchors.iter().find(|(am, _)| *am == m) {
                let mut overlap_bg = bg;
                for (i, c) in circles.iter().enumerate() {
                    if (m & (1u8 << i)) != 0 {
                        overlap_bg = Color {
                            a: 1.0,
                            ..alpha_over(scale_alpha(c.color, 0.28), overlap_bg)
                        };
                    }
                }
                let lbl_fg = ensure_chart_aa_contrast(theme.color_text, overlap_bg, theme.dark);
                let halo = if contrast_ratio(lbl_fg, Color::BLACK)
                    < contrast_ratio(lbl_fg, Color::WHITE)
                {
                    Color::WHITE.alpha(0.75)
                } else {
                    hex(0x0A0E14).alpha(0.68)
                };
                let bw = (badge.chars().count() as f32 * 6.5 + 4.0).max(24.0);
                visual_layer = visual_layer.child(
                    el().key(format!("{}/inter-{m}", self.key))
                        .w(bw)
                        .h(16.0)
                        .center()
                        .pin(
                            Some((ix - bw * 0.5).clamp(2.0, (plot_w - bw - 2.0).max(2.0))),
                            Some((iy - 8.0).clamp(2.0, (plot_h - 18.0).max(2.0))),
                            None,
                            None,
                        )
                        .inert()
                        .child(
                            text(badge)
                                .font(theme.font_tabular(9.5).lh(12.0))
                                .color(lbl_fg)
                                .text_stroke(0.7, halo)
                                .truncate(),
                        ),
                );
            }
        }

        plot = plot.child(enter.wrap_plot(&self.key, visual_layer));

        // Gliding opaque tooltip card for hovered or selected set / intersection.
        let tip_content = (active_mask != 0).then(|| {
            let union_total = estimate_union_size(&circles, &self.intersections).max(1e-9);
            let title = mask_title(&circles, active_mask);
            let mut rows = Vec::new();
            if active_mask.count_ones() == 1 {
                let idx = active_mask.trailing_zeros() as usize;
                let c = &circles[idx];
                rows.push(ChartTooltipRow::new(
                    if is_zh { "集合规模" } else { "Set Size" },
                    format!("{}{}", format_chart_number(c.size, self.decimals), self.unit),
                    Some(c.color),
                ));
                rows.push(ChartTooltipRow::new(
                    if is_zh { "占并集" } else { "Union Share" },
                    format!("{:.1}%", (c.size / union_total * 100.0).clamp(0.0, 100.0)),
                    None,
                ));
            } else {
                let inter_val = lookup_exact_inter(&self.intersections, &circles, active_mask)
                    .map_or(0.0, |x| x.size.max(0.0));
                let mut pair_union = 0.0_f64;
                for (i, c) in circles.iter().enumerate() {
                    if (active_mask & (1u8 << i)) != 0 {
                        pair_union += c.size;
                        rows.push(ChartTooltipRow::new(
                            c.label.clone(),
                            format!("{}{}", format_chart_number(c.size, self.decimals), self.unit),
                            Some(c.color),
                        ));
                    }
                }
                let denom = (pair_union - inter_val).max(inter_val).max(1e-9);
                let jaccard = (inter_val / denom * 100.0).clamp(0.0, 100.0);
                rows.push(ChartTooltipRow::new(
                    if is_zh { "交集规模" } else { "Intersection" },
                    format!("{}{}", format_chart_number(inter_val, self.decimals), self.unit),
                    None,
                ));
                rows.push(ChartTooltipRow::new(
                    "Jaccard",
                    format!("{jaccard:.1}%"),
                    None,
                ));
            }
            let anchor = if ui.hover_mask != 0 {
                ui.hover_pos
            } else {
                find_exact_region_centroid(&circles, active_mask)
                    .or_else(|| find_region_seed(&circles, active_mask))
                    .unwrap_or([plot_w * 0.5, 24.0])
            };
            (title, rows, anchor)
        });
        let tip = self.parts.apply_part(
            VennPart::Tooltip,
            render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]),
            theme,
        );
        let plot = self.parts.apply_part(VennPart::Plot, plot, theme);
        let plot_wrap = el()
            .key(format!("{}/plot-wrap", self.key))
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .child(plot)
            .child(tip);
        root = root.child(plot_wrap);

        if self.show_jaccard_breakdown && circles.len() >= 2 {
            let mut jac_row = row().w_full().flex_wrap().gap(6.0).center_y();
            jac_row = jac_row.child(
                text(if is_zh { "Jaccard 相似度:" } else { "Jaccard:" })
                    .font(TextStyle::new(10.5, 500.0).lh(14.0))
                    .color(sec_fg),
            );
            for i in 0..circles.len() {
                for j in (i + 1)..circles.len() {
                    let pair_mask = (1u8 << i) | (1u8 << j);
                    let iv = lookup_pair_size(&self.intersections, &circles[i].id, &circles[j].id);
                    if let Some(jac) = compute_jaccard(circles[i].size, circles[j].size, iv) {
                        let lbl = format!(
                            "{} ∩ {}: {:.1}%",
                            circles[i].label,
                            circles[j].label,
                            jac * 100.0
                        );
                        let (st_j, sc_j, k_j) = (store.clone(), scope.clone(), self.key.clone());
                        jac_row = jac_row.child(build_chip_button(
                            format!("{}/jac-{i}-{j}", self.key),
                            &lbl,
                            active_mask == pair_mask,
                            theme,
                            TxHandler::from_erased(move |_, _| {
                                st_j.update(&sc_j, &k_j, VennUiState::default, |u| {
                                    u.selected_mask = if u.selected_mask == pair_mask {
                                        0
                                    } else {
                                        pair_mask
                                    };
                                });
                            }),
                        ));
                    }
                }
            }
            root = root.child(jac_row);
        }

        if self.show_legend {
            root = root.child(self.build_legend(&all_sets, &ui, theme, &store, &scope));
        }

        self.parts.apply_root(root, theme)
    }

    fn build_legend(
        &self,
        all_sets: &[(&VennSet, Color)],
        ui: &VennUiState,
        theme: &antd_tokens::theme::AntTheme,
        store: &antd_primitives::store::WidgetStore,
        scope: &str,
    ) -> El {
        let focused = ui.hovered_legend_id.as_deref();
        let entries: Vec<ChartLegendEntry> = all_sets
            .iter()
            .map(|(s, c)| ChartLegendEntry {
                id: s.id.clone(),
                label: s.label.clone(),
                color: *c,
                visible: !ui.hidden_ids.contains(&s.id),
                focused: focused == Some(s.id.as_str()),
                dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                suffix: Some(format!(
                    "{}{}",
                    format_chart_number(s.size, self.decimals),
                    self.unit
                )),
                marker: LegendMarkerKind::Circle,
            })
            .collect();
        let (st_t, sc_t, k_t) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_h, sc_h, k_h) = (store.clone(), scope.to_owned(), self.key.clone());
        let legend = build_interactive_legend(
            &self.key,
            entries,
            theme,
            Rc::new(move |_, id, next_vis, _| {
                st_t.update(&sc_t, &k_t, VennUiState::default, |u| {
                    if next_vis {
                        u.hidden_ids.remove(&id);
                    } else {
                        u.hidden_ids.insert(id);
                    }
                    u.selected_mask = 0;
                    u.hover_mask = 0;
                });
            }),
            Rc::new(move |next_hov| {
                update_hover_series::<VennUiState>(
                    &st_h,
                    &sc_h,
                    &k_h,
                    next_hov,
                    |u| &u.hovered_legend_id,
                    |u, v| u.hovered_legend_id = v,
                );
            }),
        );
        self.parts.apply_part(VennPart::Legend, legend, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn jaccard_similarity_is_exact_and_safe() {
        assert!((compute_jaccard(100.0, 80.0, 20.0).unwrap() - 0.125).abs() < 1e-9);
        assert_eq!(compute_jaccard(0.0, 0.0, 0.0), None);
        assert_eq!(compute_jaccard(f64::NAN, 10.0, 2.0), None);
        assert!((compute_jaccard(10.0, 10.0, 25.0).unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn circle_overlap_area_and_solver_match_bounds() {
        let a_sep = circle_overlap_area(1.0, 1.0, 3.0);
        assert_eq!(a_sep, 0.0);
        let a_con = circle_overlap_area(2.0, 1.0, 0.5);
        assert!((a_con - PI).abs() < 1e-6);

        let d = solve_pair_distance(1.0, 1.0, PI * 0.4);
        let actual = circle_overlap_area(1.0, 1.0, d);
        assert!((actual - PI * 0.4).abs() < 0.05);
    }

    #[test]
    fn layouts_stay_finite_and_inside_viewport() {
        let sets = [
            VennSet::new("a", "Web", 120.0),
            VennSet::new("b", "Mobile", 90.0),
            VennSet::new("c", "Desktop", 60.0),
        ];
        let inters = vec![
            VennIntersection::pair("a", "b", 35.0),
            VennIntersection::pair("a", "c", 22.0),
            VennIntersection::pair("b", "c", 18.0),
            VennIntersection::triple("a", "b", "c", 10.0),
        ];
        let theme = AntTheme::light();
        let pal = chart_palette_10(&theme);
        let refs: Vec<(&VennSet, Color)> = sets
            .iter()
            .enumerate()
            .map(|(i, s)| (s, pal[i]))
            .collect();
        let cs = compute_circle_layout(&refs, &inters, 420.0, 260.0);
        assert_eq!(cs.len(), 3);
        for c in &cs {
            assert!(c.cx.is_finite() && c.cy.is_finite() && c.r.is_finite() && c.r > 0.0);
            assert!(c.cx - c.r >= 0.0 && c.cx + c.r <= 420.0);
            assert!(c.cy - c.r >= 0.0 && c.cy + c.r <= 260.0);
        }
        assert!(intersection_lens_polygon(&cs, 0b111).is_some());
    }

    #[test]
    fn exclusive_region_centroids_are_distinct_inside_and_separated() {
        let theme = AntTheme::light();
        let pal = chart_palette_10(&theme);

        // 2-set Venn
        let sets2 = [
            VennSet::new("a", "Web", 120.0),
            VennSet::new("b", "Mobile", 100.0),
        ];
        let inters2 = vec![VennIntersection::pair("a", "b", 32.0)];
        let refs2: Vec<(&VennSet, Color)> = sets2.iter().enumerate().map(|(i, s)| (s, pal[i])).collect();
        let cs2 = compute_circle_layout(&refs2, &inters2, 420.0, 260.0);
        let mut anchors2 = vec![
            (0b01u8, exclusive_label_anchor(&cs2, 0)),
            (0b10u8, exclusive_label_anchor(&cs2, 1)),
            (0b11u8, find_exact_region_centroid(&cs2, 0b11).expect("2-set intersection")),
        ];
        for &(mask, pt) in &anchors2 {
            assert_eq!(
                hit_test_mask(&cs2, pt[0], pt[1]),
                mask,
                "2-set centroid {pt:?} must lie strictly inside mask {mask:#b}"
            );
        }
        separate_label_anchors(&mut anchors2, 30.0);
        for i in 0..anchors2.len() {
            for j in (i + 1)..anchors2.len() {
                let d = (anchors2[i].1[0] - anchors2[j].1[0]).hypot(anchors2[i].1[1] - anchors2[j].1[1]);
                assert!(d >= 29.5, "2-set labels collide: dist={d}");
            }
        }

        // 3-set Venn
        let sets3 = [
            VennSet::new("a", "Organic", 860.0),
            VennSet::new("b", "Direct", 720.0),
            VennSet::new("c", "Referral", 540.0),
        ];
        let inters3 = vec![
            VennIntersection::pair("a", "b", 240.0),
            VennIntersection::pair("a", "c", 180.0),
            VennIntersection::pair("b", "c", 150.0),
            VennIntersection::triple("a", "b", "c", 95.0),
        ];
        let refs3: Vec<(&VennSet, Color)> = sets3.iter().enumerate().map(|(i, s)| (s, pal[i])).collect();
        let cs3 = compute_circle_layout(&refs3, &inters3, 440.0, 264.0);
        let mut anchors3 = Vec::new();
        for m in 1u8..=0b111 {
            let pt = find_exact_region_centroid(&cs3, m).expect("every 3-set region must have centroid");
            assert_eq!(
                hit_test_mask(&cs3, pt[0], pt[1]),
                m,
                "3-set centroid {pt:?} must lie strictly inside exclusive mask {m:#b}"
            );
            anchors3.push((m, pt));
        }
        separate_label_anchors(&mut anchors3, 30.0);
        for i in 0..anchors3.len() {
            for j in (i + 1)..anchors3.len() {
                let d = (anchors3[i].1[0] - anchors3[j].1[0]).hypot(anchors3[i].1[1] - anchors3[j].1[1]);
                assert!(d >= 29.5, "3-set labels {i}/{j} collide: dist={d}");
            }
        }
    }

    #[test]
    fn builds_empty_single_zero_negative_nan_light_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = VennChart::new("v-empty", vec![], vec![]).build(&cx);
            let _ = VennChart::new(
                "v-single",
                vec![VennSet::new("a", "Only", 50.0)],
                vec![],
            )
            .build(&cx);
            let _ = VennChart::new(
                "v-bad",
                vec![
                    VennSet::new("a", "Zero", 0.0),
                    VennSet::new("b", "Neg", -10.0),
                    VennSet::new("c", "NaN", f64::NAN),
                ],
                vec![],
            )
            .build(&cx);
            let _ = VennChart::new(
                "v-two",
                vec![VennSet::new("a", "A", 100.0), VennSet::new("b", "B", 80.0)],
                vec![VennIntersection::pair("a", "b", 28.0).color(antd_tokens::types::hex(0x722ED1))],
            )
            .build(&cx);
        }
        let custom = VennIntersection::pair("a", "b", 12.0).color(antd_tokens::types::hex(0xFF4D4F));
        assert!(custom.color.is_some());
    }
}
