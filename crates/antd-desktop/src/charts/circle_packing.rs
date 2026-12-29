//! Hierarchical recursive Circle Packing chart ([`CirclePackingChart`]) computed with a
//! deterministic front-chain packing algorithm in pure Rust and rendered 1:1 via `canvas_with`
//! as true geometric circles (never stretched). Sibling circles never overlap and children sit
//! strictly inside their enclosing parent circle. Supports click-to-drilldown navigation with
//! breadcrumb return, `Esc` pop-up one level, hover tooltip, and adaptive centered labels.

use std::f64::consts::TAU;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, place_tooltip_x};
use super::plot_kit::{
    ChartAnimate, ChartInteraction, HighlightMode, chart_enter_progress, render_gliding_tooltip,
};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};

/// Recursive hierarchy node for [`CirclePackingChart`].
#[derive(Clone, Debug)]
pub struct CirclePackingNode {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub color: Option<Color>,
    pub children: Vec<CirclePackingNode>,
}

impl CirclePackingNode {
    pub fn leaf(id: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: if value.is_finite() { value.max(0.0) } else { 0.0 },
            color: None,
            children: Vec::new(),
        }
    }

    pub fn group(
        id: impl Into<String>,
        label: impl Into<String>,
        children: Vec<CirclePackingNode>,
    ) -> Self {
        let sum = children.iter().map(Self::total_value).sum();
        Self {
            id: id.into(),
            label: label.into(),
            value: sum,
            color: None,
            children,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn total_value(&self) -> f64 {
        if self.children.is_empty() {
            if self.value.is_finite() {
                self.value.max(0.0)
            } else {
                0.0
            }
        } else {
            self.children.iter().map(Self::total_value).sum()
        }
    }
}

/// One positioned circle produced by [`compute_circle_packing`].
#[derive(Clone, Debug)]
pub struct PackedCircle {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub depth: usize,
    pub is_group: bool,
    pub child_count: usize,
    pub color: Option<Color>,
    pub parent_id: Option<String>,
    pub path: Vec<String>,
}

/// Semantic sub-parts exposed by [`CirclePackingChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CirclePackingPart {
    Root,
    Header,
    Breadcrumb,
    Plot,
    Tooltip,
}

/// Payload emitted when a circle is clicked inside [`CirclePackingChart`].
#[derive(Clone, Debug)]
pub struct CirclePackingSelectEvent {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub path: Vec<String>,
    pub is_group: bool,
}

/// Type-erased selection handler for [`CirclePackingChart`].
pub type CirclePackingSelectFn = Rc<dyn Fn(StateAccess<'_>, CirclePackingSelectEvent, &mut Tx)>;

#[derive(Clone, Debug)]
struct PackingUiState {
    drill_path: Vec<String>,
    hover_path: Option<Vec<String>>,
    selected_path: Option<Vec<String>>,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for PackingUiState {
    fn default() -> Self {
        Self {
            drill_path: Vec::new(),
            hover_path: None,
            selected_path: None,
            hover_pos: [0.0, 0.0],
            measured_w: 500.0,
        }
    }
}

fn is_path_related(circle_path: &[String], active_path: &[String]) -> bool {
    circle_path.starts_with(active_path) || active_path.starts_with(circle_path)
}

#[derive(Clone, Debug)]
struct LocalCircle {
    id: String,
    label: String,
    value: f64,
    x: f64,
    y: f64,
    r: f64,
    is_group: bool,
    child_count: usize,
    color: Option<Color>,
    children: Vec<LocalCircle>,
}

fn candidate_touches(a: (f64, f64, f64), b: (f64, f64, f64), ri: f64) -> Vec<(f64, f64)> {
    let (ax, ay, ar) = a;
    let (bx, by, br) = b;
    let r1 = ar + ri;
    let r2 = br + ri;
    let dx = bx - ax;
    let dy = by - ay;
    let d = dx.hypot(dy);
    if d < 1e-9 || d > r1 + r2 + 1e-9 {
        return Vec::new();
    }
    let chord = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h_sq = (r1 * r1 - chord * chord).max(0.0);
    let h = h_sq.sqrt();
    let xm = ax + chord * dx / d;
    let ym = ay + chord * dy / d;
    let rx = -dy * h / d;
    let ry = dx * h / d;
    if h < 1e-9 {
        vec![(xm, ym)]
    } else {
        vec![(xm + rx, ym + ry), (xm - rx, ym - ry)]
    }
}

fn encloses_center_and_radius(placed: &[(f64, f64, f64)]) -> (f64, f64, f64) {
    if placed.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let (mut cx, mut cy) = (0.0_f64, 0.0_f64);
    let mut w_sum = 0.0_f64;
    for &(x, y, r) in placed {
        let w = r.max(1e-6);
        cx += x * w;
        cy += y * w;
        w_sum += w;
    }
    cx /= w_sum.max(1e-9);
    cy /= w_sum.max(1e-9);

    // Subgradient refinement pulls (cx, cy) toward the farthest disk edge to tighten R tightly.
    let mut step = 0.5_f64;
    for _ in 0..24 {
        let mut max_d = 0.0_f64;
        let mut far = (cx, cy);
        for &(x, y, r) in placed {
            let d = (x - cx).hypot(y - cy) + r;
            if d > max_d {
                max_d = d;
                far = (x, y);
            }
        }
        let dist = (far.0 - cx).hypot(far.1 - cy);
        if dist > 1e-9 {
            cx += (far.0 - cx) * (step * 0.35);
            cy += (far.1 - cy) * (step * 0.35);
        }
        step *= 0.88;
    }
    let r = placed
        .iter()
        .map(|&(x, y, ri)| (x - cx).hypot(y - cy) + ri)
        .fold(0.0_f64, f64::max);
    (cx, cy, r)
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

fn estimate_label_width(label: &str, font_size: f32) -> f32 {
    label
        .chars()
        .map(|c| {
            if c > '\u{2E7F}' {
                font_size * 1.04
            } else if matches!(c, 'W' | 'M' | 'm' | 'w') {
                font_size * 0.72
            } else {
                font_size * 0.58
            }
        })
        .sum::<f32>()
        + 2.0
}

fn resolve_sibling_overlaps(placed: &mut [(f64, f64, f64)], radii: &[f64], order: &[usize], pad: f64) {
    let n = placed.len();
    if n < 2 {
        return;
    }
    for _iter in 0..32 {
        let mut moved = false;
        for i in 0..n {
            for j in (i + 1)..n {
                let min_d = radii[order[i]] + radii[order[j]] + pad;
                let dx = placed[j].0 - placed[i].0;
                let dy = placed[j].1 - placed[i].1;
                let dist = dx.hypot(dy);
                if dist < min_d {
                    let push = (min_d - dist) * 0.5 + 1e-6;
                    let (ux, uy) = if dist > 1e-9 {
                        (dx / dist, dy / dist)
                    } else {
                        let a = (i as f64 + 1.0) * std::f64::consts::GOLDEN_RATIO;
                        (a.cos(), a.sin())
                    };
                    placed[i].0 -= ux * push;
                    placed[i].1 -= uy * push;
                    placed[j].0 += ux * push;
                    placed[j].1 += uy * push;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// Deterministically packs sibling radii `(r_i)` with clearance `pad`, returning centered `(x, y)`
/// offsets and a strictly enclosing radius `R`.
fn pack_siblings(radii: &[f64], pad: f64) -> (Vec<(f64, f64)>, f64) {
    let n = radii.len();
    if n == 0 {
        return (Vec::new(), 0.0);
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| radii[b].total_cmp(&radii[a]).then_with(|| a.cmp(&b)));

    if n == 1 {
        return (vec![(0.0, 0.0)], radii[0] + pad);
    }
    if n == 2 {
        let r0 = radii[order[0]];
        let r1 = radii[order[1]];
        let d = r0 + r1 + pad;
        let enclosing = (r0 + r1 + d) * 0.5;
        let mut out = vec![(0.0, 0.0); 2];
        out[order[0]] = (-enclosing + r0, 0.0);
        out[order[1]] = (enclosing - r1, 0.0);
        return (out, enclosing + pad * 0.6);
    }

    let mut placed: Vec<(f64, f64, f64)> = Vec::with_capacity(n); // (x, y, r_eff)
    let r0_eff = radii[order[0]] + pad * 0.5;
    let r1_eff = radii[order[1]] + pad * 0.5;
    placed.push((0.0, 0.0, r0_eff));
    placed.push((r0_eff + r1_eff, 0.0, r1_eff));

    for &idx in &order[2..] {
        let ri = radii[idx] + pad * 0.5;
        let (ecx, ecy, _) = encloses_center_and_radius(&placed);
        let mut best: Option<(f64, f64, f64)> = None; // (score, x, y)
        let lim = placed.len();
        // Check tangent candidates against pairs of existing placed disks.
        for a in 0..lim {
            for b in (a + 1)..lim {
                let pa = placed[a];
                let pb = placed[b];
                for (tx, ty) in candidate_touches(pa, pb, ri) {
                    let clear = placed.iter().all(|&(px, py, pr)| {
                        (tx - px).hypot(ty - py) >= pr + ri - 1e-6
                    });
                    if clear {
                        let score = (tx - ecx).hypot(ty - ecy) + ri * 0.1;
                        if best.is_none_or(|(bs, _, _)| score < bs) {
                            best = Some((score, tx, ty));
                        }
                    }
                }
            }
        }
        let (px, py) = match best {
            Some((_, x, y)) => (x, y),
            None => {
                // Guaranteed non-overlapping golden-angle radial fallback.
                let base_r = placed
                    .iter()
                    .map(|&(x, y, pr)| (x - ecx).hypot(y - ecy) + pr)
                    .fold(0.0_f64, f64::max)
                    + ri;
                let mut found = (ecx + base_r, ecy);
                for k in 0..32usize {
                    let ang = TAU * (k as f64 / 32.0);
                    let cx = ecx + ang.cos() * base_r;
                    let cy = ecy + ang.sin() * base_r;
                    if placed
                        .iter()
                        .all(|&(qx, qy, qr)| (cx - qx).hypot(cy - qy) >= qr + ri - 1e-6)
                    {
                        found = (cx, cy);
                        break;
                    }
                }
                found
            }
        };
        placed.push((px, py, ri));
    }

    // Deterministic separation pass guarantees strict dist(i, j) >= r_i + r_j + pad.
    resolve_sibling_overlaps(&mut placed, radii, &order, pad);

    let orig_disks: Vec<(f64, f64, f64)> = placed
        .iter()
        .enumerate()
        .map(|(k, &(x, y, _))| (x, y, radii[order[k]]))
        .collect();
    let (ecx, ecy, enclosing) = encloses_center_and_radius(&orig_disks);
    let mut out = vec![(0.0, 0.0); n];
    for (k, &orig_idx) in order.iter().enumerate() {
        out[orig_idx] = (placed[k].0 - ecx, placed[k].1 - ecy);
    }
    (out, enclosing + pad * 0.65)
}

fn build_local_node(node: &CirclePackingNode) -> Option<LocalCircle> {
    if node.children.is_empty() {
        let v = node.total_value();
        if !v.is_finite() || v <= 0.0 {
            return None;
        }
        return Some(LocalCircle {
            id: node.id.clone(),
            label: node.label.clone(),
            value: v,
            x: 0.0,
            y: 0.0,
            r: v.sqrt(),
            is_group: false,
            child_count: 0,
            color: node.color,
            children: Vec::new(),
        });
    }
    let mut kids: Vec<LocalCircle> = node.children.iter().filter_map(build_local_node).collect();
    if kids.is_empty() {
        return None;
    }
    let radii: Vec<f64> = kids.iter().map(|c| c.r).collect();
    let max_r = radii.iter().copied().fold(0.0_f64, f64::max).max(1e-6);
    let pad = max_r * 0.12;
    let (offsets, enclosing_r) = pack_siblings(&radii, pad);
    for (kid, (ox, oy)) in kids.iter_mut().zip(offsets) {
        kid.x += ox;
        kid.y += oy;
    }
    let total_v: f64 = kids.iter().map(|c| c.value).sum();
    Some(LocalCircle {
        id: node.id.clone(),
        label: node.label.clone(),
        value: total_v,
        x: 0.0,
        y: 0.0,
        r: enclosing_r,
        is_group: true,
        child_count: kids.len(),
        color: node.color,
        children: kids,
    })
}

struct FlattenCtx<'a> {
    cx: f64,
    cy: f64,
    scale: f64,
    depth: usize,
    parent_id: Option<&'a str>,
    parent_path: &'a [String],
}

fn flatten_circle(node: &LocalCircle, ctx: FlattenCtx<'_>, out: &mut Vec<PackedCircle>) {
    let px = ctx.cx + node.x * ctx.scale;
    let py = ctx.cy + node.y * ctx.scale;
    let pr = node.r * ctx.scale;
    let mut path = ctx.parent_path.to_vec();
    path.push(node.id.clone());
    out.push(PackedCircle {
        id: node.id.clone(),
        label: node.label.clone(),
        value: node.value,
        x: px as f32,
        y: py as f32,
        r: pr as f32,
        depth: ctx.depth,
        is_group: node.is_group,
        child_count: node.child_count,
        color: node.color,
        parent_id: ctx.parent_id.map(str::to_owned),
        path: path.clone(),
    });
    for kid in &node.children {
        flatten_circle(
            kid,
            FlattenCtx {
                cx: px,
                cy: py,
                scale: ctx.scale,
                depth: ctx.depth + 1,
                parent_id: Some(&node.id),
                parent_path: &path,
            },
            out,
        );
    }
}

/// Computes deterministic recursive circle packing scaled 1:1 into `width × height`.
pub fn compute_circle_packing(
    nodes: &[CirclePackingNode],
    width: f32,
    height: f32,
) -> Vec<PackedCircle> {
    if nodes.is_empty() || width < 40.0 || height < 40.0 || !width.is_finite() || !height.is_finite() {
        return Vec::new();
    }
    let mut top_kids: Vec<LocalCircle> = nodes.iter().filter_map(build_local_node).collect();
    if top_kids.is_empty() {
        return Vec::new();
    }
    let radii: Vec<f64> = top_kids.iter().map(|c| c.r).collect();
    let max_r = radii.iter().copied().fold(0.0_f64, f64::max).max(1e-6);
    let pad = max_r * 0.12;
    let (offsets, enclosing_r) = pack_siblings(&radii, pad);
    for (kid, (ox, oy)) in top_kids.iter_mut().zip(offsets) {
        kid.x += ox;
        kid.y += oy;
    }
    let fit_r = (f64::from(width.min(height)) * 0.45).max(12.0);
    let scale = fit_r / enclosing_r.max(1e-9);
    let cx = f64::from(width) * 0.5;
    let cy = f64::from(height) * 0.5;
    let mut out = Vec::new();
    for kid in &top_kids {
        flatten_circle(
            kid,
            FlattenCtx {
                cx,
                cy,
                scale,
                depth: 0,
                parent_id: None,
                parent_path: &[],
            },
            &mut out,
        );
    }
    out
}

fn paint_smooth_circle(shape: Shape, cx: f32, cy: f32, r: f32, color: Color) -> Shape {
    let segs = if r >= 72.0 {
        72usize
    } else if r >= 28.0 {
        48usize
    } else {
        24usize
    };
    let mut poly = Vec::with_capacity(segs);
    for k in 0..segs {
        let a = std::f32::consts::TAU * (k as f32 / segs as f32);
        poly.push([cx + a.cos() * r, cy + a.sin() * r]);
    }
    shape.fill(poly, color)
}

fn paint_smooth_ring(
    shape: Shape,
    cx: f32,
    cy: f32,
    r: f32,
    width: f32,
    color: Color,
) -> Shape {
    let segs = if r >= 72.0 {
        72usize
    } else if r >= 28.0 {
        48usize
    } else {
        24usize
    };
    let mut poly = Vec::with_capacity(segs);
    for k in 0..segs {
        let a = std::f32::consts::TAU * (k as f32 / segs as f32);
        poly.push([cx + a.cos() * r, cy + a.sin() * r]);
    }
    shape.stroke_with(poly, true, width, LineCap::Round, color)
}

fn resolve_slice<'a>(
    roots: &'a [CirclePackingNode],
    drill_path: &[String],
    is_zh: bool,
) -> (&'a [CirclePackingNode], Vec<(Vec<String>, String)>) {
    let mut cur = roots;
    let mut crumbs: Vec<(Vec<String>, String)> = vec![(
        Vec::new(),
        if is_zh { "全部" } else { "All" }.into(),
    )];
    let mut walked = Vec::new();
    for id in drill_path {
        if let Some(found) = cur.iter().find(|n| n.id == *id && !n.children.is_empty()) {
            walked.push(found.id.clone());
            crumbs.push((walked.clone(), found.label.clone()));
            cur = &found.children;
        } else {
            break;
        }
    }
    (cur, crumbs)
}

fn hit_test_deepest(packed: &[PackedCircle], px: f32, py: f32) -> Option<usize> {
    let mut best: Option<(usize, usize, f32)> = None; // (depth, idx, r)
    for (i, c) in packed.iter().enumerate() {
        if (px - c.x).hypot(py - c.y) <= c.r {
            let better = match best {
                None => true,
                Some((bd, _, br)) => c.depth > bd || (c.depth == bd && c.r < br),
            };
            if better {
                best = Some((c.depth, i, c.r));
            }
        }
    }
    best.map(|(_, i, _)| i)
}

fn root_color_index(packed: &[PackedCircle], circle: &PackedCircle) -> usize {
    let root_id = circle.path.first().map(String::as_str).unwrap_or(&circle.id);
    packed
        .iter()
        .filter(|c| c.depth == 0)
        .position(|c| c.id == root_id)
        .unwrap_or(0)
}

/// Interactive drillable Circle Packing chart (`@ant-design/plots` `CirclePacking`).
pub struct CirclePackingChart {
    key: String,
    title: Option<String>,
    nodes: Vec<CirclePackingNode>,
    height: f32,
    unit: String,
    decimals: usize,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    on_select: Option<CirclePackingSelectFn>,
    parts: PartModifiers<CirclePackingPart>,
}

impl CirclePackingChart {
    pub fn new(key: impl Into<String>, nodes: Vec<CirclePackingNode>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            height: 300.0,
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(180.0);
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
        f: impl Fn(&mut S, CirclePackingSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, ev, tx| {
            f(sa.downcast::<S>(), ev, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<CirclePackingPart>) -> Self {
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
            .get::<PackingUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let enable_select = self.interaction.element_select;

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);

        let (cur_slice, crumbs) = resolve_slice(&self.nodes, &ui.drill_path, is_zh);
        let active_drill = crumbs.last().map_or_else(Vec::new, |(p, _)| p.clone());

        // Breadcrumb bar.
        let mut bc = row().gap(4.0).flex_wrap().center_y();
        for (i, (target_path, lbl)) in crumbs.iter().enumerate() {
            let is_last = i + 1 == crumbs.len();
            let tp = target_path.clone();
            let (st_b, sc_b, k_b) = (store.clone(), scope.clone(), self.key.clone());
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
                        st_b.update(&sc_b, &k_b, PackingUiState::default, |u| {
                            u.drill_path = tp.clone();
                            u.hover_path = None;
                            u.selected_path = None;
                        });
                    }))
                    .child(text(lbl.clone()).font(TextStyle::new(10.5, 500.0).lh(13.0)).color(fg)),
            );
            if !is_last {
                bc = bc.child(
                    text("/")
                        .font(TextStyle::new(10.5, 400.0).lh(13.0))
                        .color(sec_fg),
                );
            }
        }
        if !active_drill.is_empty() {
            let (st_up, sc_up, k_up) = (store.clone(), scope.clone(), self.key.clone());
            bc = bc.child(build_chip_button(
                format!("{}/up", self.key),
                if is_zh { "← 返回上级" } else { "← Up" },
                false,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_up.update(&sc_up, &k_up, PackingUiState::default, |u| {
                        u.drill_path.pop();
                        u.hover_path = None;
                        u.selected_path = None;
                    });
                }),
            ));
        }
        let bc = self.parts.apply_part(CirclePackingPart::Breadcrumb, bc, theme);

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
        header = header.child(bc);
        let header = self.parts.apply_part(CirclePackingPart::Header, header, theme);

        let plot_h = self.height;
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            500.0
        };
        let packed = compute_circle_packing(cur_slice, plot_w, plot_h);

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
            .clip_x()
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc_r.update(&sc_esc_r, &k_esc_r, PackingUiState::default, |u| {
                    if u.selected_path.is_some() {
                        u.selected_path = None;
                    } else {
                        u.drill_path.pop();
                    }
                    u.hover_path = None;
                });
            }))
            .child(header);

        if packed.is_empty() {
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
            root = root.child(self.parts.apply_part(CirclePackingPart::Plot, empty, theme));
            return self.parts.apply_root(root, theme);
        }

        let draw_nodes = cur_slice.to_vec();
        let active_path_opt = ui.hover_path.clone().or_else(|| ui.selected_path.clone());
        let draw_hover = active_path_opt.clone();
        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let list = compute_circle_packing(&draw_nodes, cw, ch);
            let mut shape = Shape::with_capacity(list.len() * 2 + 8);
            for c in &list {
                let pal_c = c
                    .color
                    .unwrap_or(palette[root_color_index(&list, c) % palette.len()]);
                let is_exact = draw_hover.as_deref() == Some(c.path.as_slice());
                let is_related = draw_hover
                    .as_deref()
                    .is_none_or(|hp| is_path_related(&c.path, hp));
                let dim_mul = if is_related { 1.0 } else { 0.24 };
                let fill = if c.is_group {
                    let base_a = (0.12 + (c.depth as f32 * 0.045)).clamp(0.12, 0.26);
                    scale_alpha(
                        pal_c,
                        if is_exact { (base_a + 0.09).min(0.40) } else { base_a } * dim_mul,
                    )
                } else {
                    let t = if is_exact { 0.88 } else { 0.72 };
                    Color {
                        a: dim_mul,
                        ..mix(pal_c, bg, t)
                    }
                };
                shape = paint_smooth_circle(shape, c.x, c.y, c.r, fill);
                let ring_c = if is_exact {
                    scale_alpha(pal_c, 0.98)
                } else if !is_related {
                    scale_alpha(pal_c, 0.18)
                } else if c.is_group {
                    scale_alpha(pal_c, 0.62)
                } else {
                    bg
                };
                shape = paint_smooth_ring(
                    shape,
                    c.x,
                    c.y,
                    c.r,
                    if is_exact { 2.2 } else { 1.4 },
                    ring_c,
                );
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let mv_nodes = cur_slice.to_vec();
        let dn_nodes = cur_slice.to_vec();
        let dn_drill = active_drill.clone();
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let (st_esc, sc_esc, k_esc) = (store.clone(), scope.clone(), self.key.clone());

        let mut plot = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .role("group")
            .label(self.title.clone().unwrap_or_else(|| {
                if is_zh { "圆填充图" } else { "Circle Packing" }.into()
            }))
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .on_escape_handler(TxHandler::from_erased(move |_, _| {
                st_esc.update(&sc_esc, &k_esc, PackingUiState::default, |u| {
                    if u.selected_path.is_some() {
                        u.selected_path = None;
                    } else {
                        u.drill_path.pop();
                    }
                    u.hover_path = None;
                });
            }))
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<PackingUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, PackingUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let list = compute_circle_packing(&mv_nodes, ev.w.max(1.0), ev.h.max(1.0));
                    let next = hit_test_deepest(&list, ev.x, ev.y).map(|i| list[i].path.clone());
                    let cur = st_mv
                        .get::<PackingUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = next.is_some()
                        && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                            || (ev.y - cur.hover_pos[1]).abs() > 2.0);
                    if cur.hover_path != next || moved {
                        st_mv.update(&sc_mv, &k_mv, PackingUiState::default, |u| {
                            u.hover_path = next;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<PackingUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_path.is_some() {
                        st_ex.update(&sc_ex, &k_ex, PackingUiState::default, |u| {
                            u.hover_path = None;
                        });
                    }
                }
            })
            .on_drag_handler({
                let on_sel_cb = self.on_select.clone();
                DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
                    if !enable_select {
                        return;
                    }
                    if d.phase == Phase::Up && !d.cancelled() && d.dx.hypot(d.dy) <= 4.0 {
                        let list = compute_circle_packing(&dn_nodes, d.w.max(1.0), d.h.max(1.0));
                        if let Some(i) = hit_test_deepest(&list, d.x, d.y) {
                            let hit = &list[i];
                            let mut next_path = dn_drill.clone();
                            next_path.extend(hit.path.iter().cloned());
                            if hit.is_group {
                                st_dn.update(&sc_dn, &k_dn, PackingUiState::default, |u| {
                                    u.drill_path = next_path.clone();
                                    u.hover_path = None;
                                    u.selected_path = None;
                                });
                            } else {
                                let local_path = hit.path.clone();
                                st_dn.update(&sc_dn, &k_dn, PackingUiState::default, |u| {
                                    u.selected_path = if u.selected_path.as_deref() == Some(local_path.as_slice()) {
                                        None
                                    } else {
                                        Some(local_path)
                                    };
                                });
                            }
                            if let Some(cb) = &on_sel_cb {
                                cb(
                                    sa,
                                    CirclePackingSelectEvent {
                                        id: hit.id.clone(),
                                        label: hit.label.clone(),
                                        value: hit.value,
                                        path: next_path,
                                        is_group: hit.is_group,
                                    },
                                    tx,
                                );
                            }
                        } else if !dn_drill.is_empty() {
                            // Clicking empty center/outer background pops one drill level up.
                            st_dn.update(&sc_dn, &k_dn, PackingUiState::default, |u| {
                                u.drill_path.pop();
                                u.hover_path = None;
                                u.selected_path = None;
                            });
                        }
                    }
                })
            });
        let mut visual_layer = el()
            .key(format!("{}/visual", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(canvas_el);

        // Adaptive centered labels ONLY inside circles with sufficient inner diameter & zero collisions.
        let mut placed_lbl_boxes: Vec<[f32; 4]> = Vec::new();
        for (i, c) in packed.iter().enumerate() {
            let pal_c = c
                .color
                .unwrap_or(palette[root_color_index(&packed, c) % palette.len()]);
            if !c.is_group && c.r >= 14.0 {
                let fs = (c.r * 0.28).clamp(9.0, 14.0);
                let text_w = estimate_label_width(&c.label, fs);
                if 2.0 * c.r < text_w + 10.0 {
                    continue;
                }
                let val_str = format!("{}{}", format_chart_number(c.value, self.decimals), self.unit);
                let val_w = estimate_label_width(&val_str, (fs * 0.85).max(8.5));
                let show_val = c.r >= 28.0 && 2.0 * c.r >= val_w + 14.0;
                let lw = (text_w.max(if show_val { val_w } else { 0.0 }) + 4.0)
                    .min(c.r * 1.82);
                let lh = if show_val { fs * 1.2 + 13.0 } else { fs * 1.25 };
                let lx = (c.x - lw * 0.5).clamp(2.0, (plot_w - lw - 2.0).max(2.0));
                let ly = (c.y - lh * 0.5).clamp(2.0, (plot_h - lh - 2.0).max(2.0));
                let box_r = [lx, ly, lw, lh];
                let collides = placed_lbl_boxes.iter().any(|b| {
                    box_r[0] < b[0] + b[2] + 3.0
                        && box_r[0] + box_r[2] + 3.0 > b[0]
                        && box_r[1] < b[1] + b[3] + 3.0
                        && box_r[1] + box_r[3] + 3.0 > b[1]
                });
                if collides {
                    continue;
                }
                placed_lbl_boxes.push(box_r);
                let leaf_bg = Color {
                    a: 1.0,
                    ..mix(pal_c, bg, 0.72)
                };
                let fg = best_contrast_ink(leaf_bg);
                let mut inner = col()
                    .w(lw)
                    .items_center()
                    .gap(1.0)
                    .inert()
                    .child(
                        text(c.label.clone())
                            .font(TextStyle::new(fs, 600.0).lh((fs * 1.15).ceil()))
                            .color(fg),
                    );
                if show_val {
                    inner = inner.child(
                        text(val_str)
                            .font(theme.font_tabular((fs * 0.85).max(8.5)).lh(11.5))
                            .color(fg),
                    );
                }
                visual_layer = visual_layer.child(inner.pin(Some(lx), Some(ly), None, None));
            } else if c.is_group && c.depth == 0 && c.r >= 52.0 {
                let grp_lbl = format!("{} ▸", c.label);
                let est_pw = estimate_label_width(&grp_lbl, 9.5) + 12.0;
                let pill_w = est_pw.min(c.r * 1.25).max(44.0);
                let lx = (c.x - pill_w * 0.5).clamp(2.0, (plot_w - pill_w - 2.0).max(2.0));
                let ly = (c.y - c.r + 4.0).clamp(2.0, (plot_h - 18.0).max(2.0));
                let box_r = [lx, ly, pill_w, 16.0];
                let collides = placed_lbl_boxes.iter().any(|b| {
                    box_r[0] < b[0] + b[2] + 3.0
                        && box_r[0] + box_r[2] + 3.0 > b[0]
                        && box_r[1] < b[1] + b[3] + 3.0
                        && box_r[1] + box_r[3] + 3.0 > b[1]
                });
                if collides {
                    continue;
                }
                placed_lbl_boxes.push(box_r);
                let fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);
                visual_layer = visual_layer.child(
                    el().key(format!("{}/glbl-{i}", self.key))
                        .w(pill_w)
                        .h(16.0)
                        .radius(8.0)
                        .fill(bg)
                        .border(1.0, scale_alpha(pal_c, 0.65))
                        .center()
                        .pin(Some(lx), Some(ly), None, None)
                        .inert()
                        .child(
                            text(grp_lbl)
                                .font(TextStyle::new(9.5, 600.0).lh(12.0))
                                .color(fg)
                                .truncate(),
                        ),
                );
            }
        }

        plot = plot.child(enter.wrap_plot(&self.key, visual_layer));

        // Gliding opaque tooltip card for deepest hovered circle.
        let slice_total: f64 = cur_slice
            .iter()
            .map(CirclePackingNode::total_value)
            .sum::<f64>()
            .max(1e-9);
        let tip_content = active_path_opt
            .as_deref()
            .and_then(|hp| packed.iter().find(|x| x.path.as_slice() == hp))
            .map(|c| {
                let pal_c = c
                    .color
                    .unwrap_or(palette[root_color_index(&packed, c) % palette.len()]);
                let rows = vec![
                    ChartTooltipRow::new(
                        if is_zh { "数值" } else { "Value" },
                        format!("{}{}", format_chart_number(c.value, self.decimals), self.unit),
                        Some(pal_c),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "占比" } else { "Share" },
                        format!("{:.1}%", (c.value / slice_total * 100.0).clamp(0.0, 100.0)),
                        None,
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "子项数" } else { "Children" },
                        if c.is_group {
                            if is_zh {
                                format!("{} 项（点击下钻）", c.child_count)
                            } else {
                                format!("{} (click to drill)", c.child_count)
                            }
                        } else if is_zh {
                            "叶子节点".into()
                        } else {
                            "Leaf".into()
                        },
                        None,
                    ),
                ];
                let tip_w = 186.0_f32;
                let tx_px = if ui.hover_pos[0] >= plot_w * 0.5 {
                    (ui.hover_pos[0] - tip_w - 18.0).max(4.0)
                } else {
                    (ui.hover_pos[0] + 18.0).min((plot_w - tip_w - 4.0).max(4.0))
                };
                let tx_px = if (tx_px + tip_w * 0.5 - plot_w * 0.5).abs() < 60.0 {
                    place_tooltip_x(plot_w * 0.5 + 1.0, plot_w, tip_w)
                } else {
                    tx_px
                };
                let ty_px = if ui.hover_pos[1] > plot_h * 0.58 {
                    (ui.hover_pos[1] - 88.0).max(4.0)
                } else {
                    (ui.hover_pos[1] + 14.0).min((plot_h - 86.0).max(4.0))
                };
                (c.label.clone(), rows, [tx_px, ty_px])
            });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(CirclePackingPart::Tooltip, tip, theme);
            plot = plot.child(tip);
        }

        let plot = self.parts.apply_part(CirclePackingPart::Plot, plot, theme);
        root = root.child(plot);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::theme::AntTheme;

    fn sample_tree() -> Vec<CirclePackingNode> {
        vec![
            CirclePackingNode::group(
                "core",
                "Core",
                vec![
                    CirclePackingNode::leaf("tokens", "Tokens", 45.0),
                    CirclePackingNode::leaf("prim", "Primitives", 80.0),
                    CirclePackingNode::leaf("widgets", "Widgets", 160.0),
                ],
            ),
            CirclePackingNode::group(
                "desktop",
                "Desktop",
                vec![
                    CirclePackingNode::group(
                        "charts",
                        "Charts",
                        vec![
                            CirclePackingNode::leaf("gauge", "Gauge", 36.0),
                            CirclePackingNode::leaf("venn", "Venn", 28.0),
                            CirclePackingNode::leaf("pack", "Packing", 42.0),
                        ],
                    ),
                    CirclePackingNode::leaf("grid", "DataGrid", 110.0),
                ],
            ),
            CirclePackingNode::leaf("pro", "ProKit", 68.0),
        ]
    }

    #[test]
    fn path_relationship_matches_ancestors_and_descendants() {
        let p = vec!["desktop".to_owned(), "charts".to_owned()];
        assert!(is_path_related(&["desktop".to_owned()], &p));
        assert!(is_path_related(&["desktop".to_owned(), "charts".to_owned()], &p));
        assert!(is_path_related(
            &["desktop".to_owned(), "charts".to_owned(), "gauge".to_owned()],
            &p
        ));
        assert!(!is_path_related(&["core".to_owned()], &p));
    }

    #[test]
    fn siblings_never_overlap_and_children_stay_strictly_inside_parent() {
        let tree = sample_tree();
        let packed = compute_circle_packing(&tree, 500.0, 300.0);
        assert!(packed.len() >= 10);

        for c in &packed {
            assert!(c.x.is_finite() && c.y.is_finite() && c.r.is_finite() && c.r > 0.0);
            assert!(c.x - c.r >= 0.0 && c.x + c.r <= 500.0);
            assert!(c.y - c.r >= 0.0 && c.y + c.r <= 300.0);
            if c.path.len() >= 2 {
                let parent_path = &c.path[..c.path.len() - 1];
                let parent = packed
                    .iter()
                    .find(|p| p.path.as_slice() == parent_path)
                    .expect("parent circle must exist");
                let dist = (c.x - parent.x).hypot(c.y - parent.y);
                assert!(
                    dist + c.r <= parent.r + 0.05,
                    "child '{}' overflows parent '{}': dist={} r={} parent_r={}",
                    c.id,
                    parent.id,
                    dist,
                    c.r,
                    parent.r
                );
            }
        }

        // Check every pair of siblings with identical parent_id has strict positive clearance.
        let mut min_gap = f32::INFINITY;
        for i in 0..packed.len() {
            for j in (i + 1)..packed.len() {
                if packed[i].parent_id == packed[j].parent_id {
                    let a = &packed[i];
                    let b = &packed[j];
                    let dist = (a.x - b.x).hypot(a.y - b.y);
                    let gap = dist - (a.r + b.r);
                    min_gap = min_gap.min(gap);
                    assert!(
                        gap > 0.0,
                        "siblings '{}' and '{}' overlap/touch: dist={} r_sum={}",
                        a.id,
                        b.id,
                        dist,
                        a.r + b.r
                    );
                }
            }
        }
        assert!(min_gap > 0.5, "expected positive sibling padding, got min_gap={min_gap}");

        // Verify outer root circles fill >= 84% of plot height.
        let top_disks: Vec<(f64, f64, f64)> = packed
            .iter()
            .filter(|c| c.depth == 0)
            .map(|c| (f64::from(c.x), f64::from(c.y), f64::from(c.r)))
            .collect();
        let (_, _, root_r) = encloses_center_and_radius(&top_disks);
        let fill_ratio = (2.0 * root_r) / 300.0;
        assert!(
            fill_ratio >= 0.84,
            "root fill ratio {fill_ratio:.3} must be >= 0.84"
        );
    }

    #[test]
    fn builds_edge_cases_light_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = CirclePackingChart::new("cp-empty", vec![]).build(&cx);
            let _ = CirclePackingChart::new(
                "cp-bad",
                vec![
                    CirclePackingNode::leaf("z", "Zero", 0.0),
                    CirclePackingNode::leaf("n", "Neg", -5.0),
                    CirclePackingNode::leaf("nan", "NaN", f64::NAN),
                ],
            )
            .build(&cx);
            let _ = CirclePackingChart::new(
                "cp-one",
                vec![CirclePackingNode::leaf("only", "Only", 50.0)],
            )
            .build(&cx);
            let _ = CirclePackingChart::new("cp-tree", sample_tree())
                .title("Architecture")
                .unit(" KB")
                .build(&cx);
        }
    }
}
