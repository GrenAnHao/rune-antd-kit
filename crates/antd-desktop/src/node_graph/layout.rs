//! Group-aware auto-layout suite (11 deterministic, zero-overlap algorithms across Layered/Sugiyama,
//! Tidy Tree, Radial, Force-Directed, Circular, Grid, and Swimlane) with SubFlow compound container
//! auto-fit, sibling collision push-out, non-overlapping placement, and magnetic alignment guides.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::edges::{compute_floating_edge_params, sample_edge_path};
use super::model::{
    EdgeType, GraphDocument, GraphViewport, HandlePosition, LayoutDirection, rects_intersect,
    snap_to_grid,
};

/// Minimum top padding reserved inside a SubFlow group container for its header bar + margin.
pub const GROUP_HEADER_PAD_TOP: f32 = 56.0;
/// Minimum horizontal inner padding inside a SubFlow group container.
pub const GROUP_PAD_X: f32 = 28.0;
/// Minimum bottom inner padding inside a SubFlow group container.
pub const GROUP_PAD_BOTTOM: f32 = 24.0;

/// Category grouping shown in the toolbar auto-layout dropdown menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphLayoutCategory {
    Layered,
    Tree,
    Relational,
    Structured,
}

/// All 11 deterministic, zero-overlap compound-safe automatic graph layout algorithms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GraphLayoutKind {
    #[default]
    LayeredLR,
    LayeredTB,
    LayeredRL,
    LayeredBT,
    TreeLR,
    TreeTB,
    Radial,
    Force,
    Circular,
    Grid,
    Swimlane,
}

impl GraphLayoutKind {
    /// All 11 supported layout algorithms in menu display order.
    pub const fn all() -> [Self; 11] {
        [
            Self::LayeredLR,
            Self::LayeredTB,
            Self::LayeredRL,
            Self::LayeredBT,
            Self::TreeLR,
            Self::TreeTB,
            Self::Radial,
            Self::Force,
            Self::Circular,
            Self::Grid,
            Self::Swimlane,
        ]
    }

    pub const fn category(self) -> GraphLayoutCategory {
        match self {
            Self::LayeredLR | Self::LayeredTB | Self::LayeredRL | Self::LayeredBT => {
                GraphLayoutCategory::Layered
            }
            Self::TreeLR | Self::TreeTB => GraphLayoutCategory::Tree,
            Self::Radial | Self::Force | Self::Circular => GraphLayoutCategory::Relational,
            Self::Grid | Self::Swimlane => GraphLayoutCategory::Structured,
        }
    }

    /// Exact UI element ID used in the toolbar dropdown popup.
    pub const fn item_id(self) -> &'static str {
        match self {
            Self::LayeredLR => "ng-layout-lr",
            Self::LayeredTB => "ng-layout-tb",
            Self::LayeredRL => "ng-layout-rl",
            Self::LayeredBT => "ng-layout-bt",
            Self::TreeLR => "ng-layout-tree-lr",
            Self::TreeTB => "ng-layout-tree-tb",
            Self::Radial => "ng-layout-radial",
            Self::Force => "ng-layout-force",
            Self::Circular => "ng-layout-circular",
            Self::Grid => "ng-layout-grid",
            Self::Swimlane => "ng-layout-swimlane",
        }
    }

    pub const fn menu_label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::LayeredLR, true) => "层级 · 从左到右",
            (Self::LayeredTB, true) => "层级 · 从上到下",
            (Self::LayeredRL, true) => "层级 · 从右到左",
            (Self::LayeredBT, true) => "层级 · 从下到上",
            (Self::TreeLR, true) => "紧凑树 · 横向",
            (Self::TreeTB, true) => "紧凑树 · 纵向",
            (Self::Radial, true) => "径向辐射",
            (Self::Force, true) => "力导向",
            (Self::Circular, true) => "环形排布",
            (Self::Grid, true) => "整齐网格",
            (Self::Swimlane, true) => "分组泳道",
            (Self::LayeredLR, false) => "Layered · Left to Right",
            (Self::LayeredTB, false) => "Layered · Top to Bottom",
            (Self::LayeredRL, false) => "Layered · Right to Left",
            (Self::LayeredBT, false) => "Layered · Bottom to Top",
            (Self::TreeLR, false) => "Tidy Tree · Horizontal",
            (Self::TreeTB, false) => "Tidy Tree · Vertical",
            (Self::Radial, false) => "Radial",
            (Self::Force, false) => "Force-Directed",
            (Self::Circular, false) => "Circular",
            (Self::Grid, false) => "Structured Grid",
            (Self::Swimlane, false) => "Group Swimlane",
        }
    }

    pub const fn short_label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::LayeredLR, true) => "层级LR",
            (Self::LayeredTB, true) => "层级TB",
            (Self::LayeredRL, true) => "层级RL",
            (Self::LayeredBT, true) => "层级BT",
            (Self::TreeLR, true) => "树·横向",
            (Self::TreeTB, true) => "树·纵向",
            (Self::Radial, true) => "径向",
            (Self::Force, true) => "力导向",
            (Self::Circular, true) => "环形",
            (Self::Grid, true) => "网格",
            (Self::Swimlane, true) => "泳道",
            (Self::LayeredLR, false) => "LR",
            (Self::LayeredTB, false) => "TB",
            (Self::LayeredRL, false) => "RL",
            (Self::LayeredBT, false) => "BT",
            (Self::TreeLR, false) => "Tree LR",
            (Self::TreeTB, false) => "Tree TB",
            (Self::Radial, false) => "Radial",
            (Self::Force, false) => "Force",
            (Self::Circular, false) => "Circle",
            (Self::Grid, false) => "Grid",
            (Self::Swimlane, false) => "Lanes",
        }
    }

    pub const fn as_legacy_direction(self) -> Option<LayoutDirection> {
        match self {
            Self::LayeredLR => Some(LayoutDirection::LeftToRight),
            Self::LayeredTB => Some(LayoutDirection::TopToBottom),
            _ => None,
        }
    }
}

fn floor_to_grid(v: f32, grid: f32) -> f32 {
    if grid <= 1.0 {
        v
    } else {
        (v / grid).floor() * grid
    }
}

fn ceil_to_grid(v: f32, grid: f32) -> f32 {
    if grid <= 1.0 {
        v
    } else {
        (v / grid).ceil() * grid
    }
}

/// Magnetic alignment guideline emitted while dragging node(s), in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlignmentGuide {
    Vertical { x: f32, y0: f32, y1: f32 },
    Horizontal { y: f32, x0: f32, x1: f32 },
}

/// Backward-compatible horizontal layered auto-layout (`LR`).
pub fn auto_layout_lr(doc: &mut GraphDocument) {
    apply_graph_layout(doc, GraphLayoutKind::LayeredLR);
}

/// Backward-compatible vertical layered auto-layout (`TB`).
pub fn auto_layout_tb(doc: &mut GraphDocument) {
    apply_graph_layout(doc, GraphLayoutKind::LayeredTB);
}

/// Computes a clean two-level group-aware layered topological layout (`LR` or `TB`), updating
/// handle sides to match flow direction and refitting every SubFlow `Group` container.
pub fn auto_layout_document(doc: &mut GraphDocument, direction: LayoutDirection) {
    let kind = match direction {
        LayoutDirection::LeftToRight => GraphLayoutKind::LayeredLR,
        LayoutDirection::TopToBottom => GraphLayoutKind::LayeredTB,
    };
    apply_graph_layout(doc, kind);
}

/// Applies any of the 11 deterministic, compound-safe, zero-overlap layouts in [`GraphLayoutKind`].
pub fn apply_graph_layout(doc: &mut GraphDocument, kind: GraphLayoutKind) {
    apply_graph_layout_with_focus(doc, kind, None);
}

/// Applies any of the 11 layouts using an optional `focus_node_id` (used as the center node for
/// [`GraphLayoutKind::Radial`] when present).
pub fn apply_graph_layout_with_focus(
    doc: &mut GraphDocument,
    kind: GraphLayoutKind,
    focus_node_id: Option<&str>,
) {
    if doc.nodes.is_empty() {
        return;
    }

    // 0. Synchronize port sides with flow orientation BEFORE measuring node dimensions so heights
    //    reflect the target port placement (`RL`/`BT` flip naturally; `LR`/`TB` restore defaults).
    let (in_side, out_side) = match kind {
        GraphLayoutKind::LayeredRL => (HandlePosition::Right, HandlePosition::Left),
        GraphLayoutKind::LayeredBT => (HandlePosition::Bottom, HandlePosition::Top),
        GraphLayoutKind::LayeredTB | GraphLayoutKind::TreeTB => {
            (HandlePosition::Top, HandlePosition::Bottom)
        }
        GraphLayoutKind::LayeredLR
        | GraphLayoutKind::TreeLR
        | GraphLayoutKind::Radial
        | GraphLayoutKind::Force
        | GraphLayoutKind::Circular
        | GraphLayoutKind::Grid
        | GraphLayoutKind::Swimlane => (HandlePosition::Left, HandlePosition::Right),
    };
    for node in &mut doc.nodes {
        if node.is_group() {
            continue;
        }
        for p in &mut node.inputs {
            p.position = Some(in_side);
        }
        for p in &mut node.outputs {
            p.position = Some(out_side);
        }
    }

    let group_ids: Vec<String> = doc
        .nodes
        .iter()
        .filter(|n| n.is_group())
        .map(|n| n.id.clone())
        .collect();
    let has_groups = !group_ids.is_empty();
    let depth_map = compute_group_depths(doc);
    let mut ordered_groups = group_ids;
    ordered_groups.sort_by(|a, b| {
        let da = depth_map.get(a).copied().unwrap_or(0);
        let db = depth_map.get(b).copied().unwrap_or(0);
        db.cmp(&da).then_with(|| a.cmp(b))
    });
    let group_set: HashSet<&str> = ordered_groups.iter().map(String::as_str).collect();

    // 1. Lay out direct children inside each compound group bottom-up and refit the parent frame.
    for gid in &ordered_groups {
        let child_ids: Vec<String> = doc
            .nodes
            .iter()
            .filter(|n| n.parent_id.as_deref() == Some(gid.as_str()))
            .map(|n| n.id.clone())
            .collect();
        if child_ids.is_empty() {
            continue;
        }
        let sub_edges = collect_subset_edges(doc, &child_ids, None);
        let dims = collect_unit_dims(doc, &child_ids);
        let child_focus =
            focus_node_id.filter(|fid| child_ids.iter().any(|cid| cid.as_str() == *fid));
        let inner_kind = if kind == GraphLayoutKind::Swimlane {
            GraphLayoutKind::LayeredTB
        } else {
            kind
        };
        let mut coords = layout_subset(
            doc,
            &child_ids,
            &sub_edges,
            &dims,
            inner_kind,
            true,
            has_groups,
            child_focus,
        );
        separate_aabbs_deterministic(&child_ids, &dims, &mut coords, 20.0, 24);
        normalize_coords(&mut coords, 40.0, 60.0);
        move_units_to_coords(doc, &child_ids, &coords);
        refit_single_group(doc, gid);
    }

    // 2. Lay out top-level macro units (standalone nodes + sized Group containers).
    let top_ids: Vec<String> = doc
        .nodes
        .iter()
        .filter(|n| n.parent_id.as_deref().is_none_or(|pid| !group_set.contains(pid)))
        .map(|n| n.id.clone())
        .collect();
    if !top_ids.is_empty() {
        let owner_map = build_top_owner_map(doc, &top_ids);
        let macro_edges = collect_subset_edges(doc, &top_ids, Some(&owner_map));
        let dims = collect_unit_dims(doc, &top_ids);
        let lifted_focus = focus_node_id
            .and_then(|fid| owner_map.get(fid).map(String::as_str))
            .filter(|oid| top_ids.iter().any(|tid| tid.as_str() == *oid));
        let mut coords = if kind == GraphLayoutKind::Swimlane {
            layout_swimlane_macro(doc, &top_ids, &macro_edges, &dims)
        } else {
            layout_subset(
                doc,
                &top_ids,
                &macro_edges,
                &dims,
                kind,
                false,
                has_groups,
                lifted_focus,
            )
        };
        separate_aabbs_deterministic(&top_ids, &dims, &mut coords, 24.0, 32);
        normalize_coords(&mut coords, 40.0, 60.0);
        move_units_to_coords(doc, &top_ids, &coords);
    }

    // 3. Flip intra-rank sibling edges inside the same scope for Layered* layouts so curves run
    //    cleanly between neighbors rather than crossing node bodies.
    if matches!(
        kind,
        GraphLayoutKind::LayeredLR
            | GraphLayoutKind::LayeredRL
            | GraphLayoutKind::LayeredTB
            | GraphLayoutKind::LayeredBT
    ) {
        let horizontal = matches!(kind, GraphLayoutKind::LayeredLR | GraphLayoutKind::LayeredRL);
        let node_snapshot: HashMap<String, (Option<String>, f32, f32)> = doc
            .nodes
            .iter()
            .map(|n| {
                let [tlx, tly] = n.top_left_world();
                (n.id.clone(), (n.parent_id.clone(), tlx, tly))
            })
            .collect();
        let mut port_overrides: Vec<(String, String, HandlePosition)> = Vec::new();
        for e in &doc.edges {
            let (Some((fp, fx, fy)), Some((tp, tx, ty))) =
                (node_snapshot.get(&e.from_node), node_snapshot.get(&e.to_node))
            else {
                continue;
            };
            if fp != tp {
                continue;
            }
            if horizontal {
                if (fx - tx).abs() < 40.0 && (fy - ty).abs() >= 20.0 {
                    let (out_s, in_s) = if ty > fy {
                        (HandlePosition::Bottom, HandlePosition::Top)
                    } else {
                        (HandlePosition::Top, HandlePosition::Bottom)
                    };
                    port_overrides.push((e.from_node.clone(), e.from_port.clone(), out_s));
                    port_overrides.push((e.to_node.clone(), e.to_port.clone(), in_s));
                }
            } else if (fy - ty).abs() < 40.0 && (fx - tx).abs() >= 20.0 {
                let (out_s, in_s) = if tx > fx {
                    (HandlePosition::Right, HandlePosition::Left)
                } else {
                    (HandlePosition::Left, HandlePosition::Right)
                };
                port_overrides.push((e.from_node.clone(), e.from_port.clone(), out_s));
                port_overrides.push((e.to_node.clone(), e.to_port.clone(), in_s));
            }
        }
        for (nid, pid, side) in port_overrides {
            if let Some(node) = doc.nodes.iter_mut().find(|n| n.id == nid)
                && let Some(p) = node
                    .inputs
                    .iter_mut()
                    .chain(node.outputs.iter_mut())
                    .find(|p| p.id == pid)
            {
                p.position = Some(side);
            }
        }
    }

    // 4. Final outward refit guarantees header and side clearance after any port height change,
    //    followed by a quick top-level overlap guard in case a refitted group grew slightly.
    refit_group_containers(doc);
    if !top_ids.is_empty() && has_groups {
        let dims = collect_unit_dims(doc, &top_ids);
        let mut cur_coords: HashMap<String, (f32, f32)> = top_ids
            .iter()
            .filter_map(|id| {
                doc.nodes
                    .iter()
                    .find(|n| &n.id == id)
                    .map(|n| {
                        let [tlx, tly] = n.top_left_world();
                        (id.clone(), (tlx, tly))
                    })
            })
            .collect();
        if separate_aabbs_deterministic(&top_ids, &dims, &mut cur_coords, 20.0, 24) {
            normalize_coords(&mut cur_coords, 40.0, 60.0);
            move_units_to_coords(doc, &top_ids, &cur_coords);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_subset(
    doc: &GraphDocument,
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
    kind: GraphLayoutKind,
    in_group: bool,
    has_groups: bool,
    focus_id: Option<&str>,
) -> HashMap<String, (f32, f32)> {
    if unit_ids.is_empty() {
        return HashMap::new();
    }
    match kind {
        GraphLayoutKind::LayeredLR => {
            let (lg, ng) = if in_group { (96.0, 56.0) } else { (104.0, 52.0) };
            layout_subset_layered_dir(unit_ids, edges, dims, true, false, lg, ng, in_group, in_group, has_groups)
        }
        GraphLayoutKind::LayeredRL => {
            let (lg, ng) = if in_group { (96.0, 56.0) } else { (104.0, 52.0) };
            layout_subset_layered_dir(unit_ids, edges, dims, true, true, lg, ng, in_group, in_group, has_groups)
        }
        GraphLayoutKind::LayeredTB => {
            let (lg, ng) = if in_group { (52.0, 72.0) } else { (48.0, 52.0) };
            layout_subset_layered_dir(unit_ids, edges, dims, false, false, lg, ng, in_group, in_group, has_groups)
        }
        GraphLayoutKind::LayeredBT => {
            let (lg, ng) = if in_group { (52.0, 72.0) } else { (48.0, 52.0) };
            layout_subset_layered_dir(unit_ids, edges, dims, false, true, lg, ng, in_group, in_group, has_groups)
        }
        GraphLayoutKind::TreeLR => layout_subset_tree(unit_ids, edges, dims, true, in_group),
        GraphLayoutKind::TreeTB => layout_subset_tree(unit_ids, edges, dims, false, in_group),
        GraphLayoutKind::Radial => layout_subset_radial(unit_ids, edges, dims, focus_id),
        GraphLayoutKind::Force => layout_subset_force(unit_ids, edges, dims),
        GraphLayoutKind::Circular => layout_subset_circular(unit_ids, edges, dims),
        GraphLayoutKind::Grid => layout_subset_grid(doc, unit_ids, edges, dims),
        GraphLayoutKind::Swimlane => layout_swimlane_macro(doc, unit_ids, edges, dims),
    }
}

fn compute_group_depths(doc: &GraphDocument) -> HashMap<String, usize> {
    let parent_map: HashMap<&str, Option<&str>> = doc
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.parent_id.as_deref()))
        .collect();
    let mut depths = HashMap::new();
    for n in &doc.nodes {
        if !n.is_group() {
            continue;
        }
        let mut d = 0usize;
        let mut cur = n.parent_id.as_deref();
        let mut seen = HashSet::new();
        while let Some(pid) = cur {
            if !seen.insert(pid) {
                break;
            }
            d += 1;
            cur = parent_map.get(pid).copied().flatten();
        }
        depths.insert(n.id.clone(), d);
    }
    depths
}

fn build_top_owner_map(doc: &GraphDocument, top_ids: &[String]) -> HashMap<String, String> {
    let top_set: HashSet<&str> = top_ids.iter().map(String::as_str).collect();
    let parent_map: HashMap<&str, Option<&str>> = doc
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.parent_id.as_deref()))
        .collect();
    let mut owners = HashMap::new();
    for n in &doc.nodes {
        let mut cur = n.id.as_str();
        let mut seen = HashSet::new();
        while !top_set.contains(cur) {
            if !seen.insert(cur) {
                break;
            }
            let Some(pid) = parent_map.get(cur).copied().flatten() else {
                break;
            };
            cur = pid;
        }
        if top_set.contains(cur) {
            owners.insert(n.id.clone(), cur.to_owned());
        }
    }
    owners
}

fn collect_subset_edges(
    doc: &GraphDocument,
    unit_ids: &[String],
    owner_map: Option<&HashMap<String, String>>,
) -> Vec<(String, String)> {
    let unit_set: HashSet<&str> = unit_ids.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for e in &doc.edges {
        let u = owner_map
            .and_then(|m| m.get(&e.from_node))
            .map(String::as_str)
            .unwrap_or(e.from_node.as_str());
        let v = owner_map
            .and_then(|m| m.get(&e.to_node))
            .map(String::as_str)
            .unwrap_or(e.to_node.as_str());
        if u != v && unit_set.contains(u) && unit_set.contains(v) {
            out.push((u.to_owned(), v.to_owned()));
        }
    }
    out
}

fn collect_unit_dims(doc: &GraphDocument, unit_ids: &[String]) -> HashMap<String, (f32, f32)> {
    unit_ids
        .iter()
        .filter_map(|id| {
            doc.nodes
                .iter()
                .find(|n| &n.id == id)
                .map(|n| (id.clone(), (n.width(), n.height())))
        })
        .collect()
}

fn move_units_to_coords(
    doc: &mut GraphDocument,
    unit_ids: &[String],
    coords: &HashMap<String, (f32, f32)>,
) {
    for uid in unit_ids {
        let Some(&(tx, ty)) = coords.get(uid) else {
            continue;
        };
        let Some(([cx, cy], is_group)) = doc
            .nodes
            .iter()
            .find(|n| &n.id == uid)
            .map(|n| (n.top_left_world(), n.is_group()))
        else {
            continue;
        };
        let dx = tx - cx;
        let dy = ty - cy;
        if is_group {
            let moved = doc.descendant_node_ids(std::slice::from_ref(uid));
            for n in &mut doc.nodes {
                if moved.iter().any(|id| id == &n.id) {
                    n.x += dx;
                    n.y += dy;
                }
            }
        } else if let Some(n) = doc.nodes.iter_mut().find(|n| &n.id == uid) {
            n.x += dx;
            n.y += dy;
        }
    }
}

fn normalize_coords(coords: &mut HashMap<String, (f32, f32)>, origin_x: f32, origin_y: f32) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    for &(x, y) in coords.values() {
        if x.is_finite() {
            min_x = min_x.min(x);
        }
        if y.is_finite() {
            min_y = min_y.min(y);
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        for v in coords.values_mut() {
            *v = (origin_x, origin_y);
        }
        return;
    }
    let sx = origin_x - min_x;
    let sy = origin_y - min_y;
    for v in coords.values_mut() {
        v.0 = if v.0.is_finite() { (v.0 + sx).round() } else { origin_x };
        v.1 = if v.1.is_finite() { (v.1 + sy).round() } else { origin_y };
    }
}

/// Deterministic iterative AABB collision separator guaranteeing strictly zero sibling overlap.
/// Returns `true` if any box was shifted.
fn separate_aabbs_deterministic(
    unit_ids: &[String],
    dims: &HashMap<String, (f32, f32)>,
    coords: &mut HashMap<String, (f32, f32)>,
    pad: f32,
    max_passes: usize,
) -> bool {
    let mut ids = unit_ids.to_vec();
    ids.sort();
    let n = ids.len();
    if n < 2 {
        return false;
    }
    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);
    let mut ws = Vec::with_capacity(n);
    let mut hs = Vec::with_capacity(n);
    for id in &ids {
        let (x, y) = coords.get(id).copied().unwrap_or((40.0, 60.0));
        let (w, h) = dims.get(id).copied().unwrap_or((166.0, 96.0));
        xs.push(if x.is_finite() { x } else { 40.0 });
        ys.push(if y.is_finite() { y } else { 60.0 });
        ws.push(w.max(1.0));
        hs.push(h.max(1.0));
    }

    let mut ever_moved = false;
    for _ in 0..max_passes {
        let mut moved = false;
        for i in 0..n {
            for j in (i + 1)..n {
                let cxi = xs[i] + ws[i] * 0.5;
                let cyi = ys[i] + hs[i] * 0.5;
                let cxj = xs[j] + ws[j] * 0.5;
                let cyj = ys[j] + hs[j] * 0.5;
                let dx = cxj - cxi;
                let dy = cyj - cyi;
                let need_x = (ws[i] + ws[j]) * 0.5 + pad;
                let need_y = (hs[i] + hs[j]) * 0.5 + pad;
                let ox = need_x - dx.abs();
                let oy = need_y - dy.abs();
                if ox > 0.0 && oy > 0.0 {
                    if ox <= oy {
                        let sign = if dx >= 0.0 { 1.0 } else { -1.0 };
                        let push = (ox + 1.0) * 0.5 * sign;
                        xs[i] -= push;
                        xs[j] += push;
                    } else {
                        let sign = if dy >= 0.0 { 1.0 } else { -1.0 };
                        let push = (oy + 1.0) * 0.5 * sign;
                        ys[i] -= push;
                        ys[j] += push;
                    }
                    moved = true;
                    ever_moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    if ever_moved {
        for (i, id) in ids.into_iter().enumerate() {
            coords.insert(id, (xs[i].round(), ys[i].round()));
        }
    }
    ever_moved
}

struct GraphIndex {
    ids: Vec<String>,
    adj: Vec<Vec<usize>>,
    preds: Vec<Vec<usize>>,
    in_deg: Vec<usize>,
}

/// Builds sorted canonical unit IDs plus directed/in-degree adjacency arrays.
fn build_graph_index(unit_ids: &[String], edges: &[(String, String)]) -> GraphIndex {
    let mut ids = unit_ids.to_vec();
    ids.sort();
    let id_to_idx: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let n = ids.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg: Vec<usize> = vec![0; n];
    for (from, to) in edges {
        let (Some(&u), Some(&v)) = (id_to_idx.get(from.as_str()), id_to_idx.get(to.as_str()))
        else {
            continue;
        };
        if u == v || adj[u].contains(&v) {
            continue;
        }
        adj[u].push(v);
        preds[v].push(u);
        in_deg[v] += 1;
    }
    GraphIndex { ids, adj, preds, in_deg }
}

fn compute_topo_layers(
    ids: &[String],
    adj: &[Vec<usize>],
    preds: &[Vec<usize>],
    mut in_deg: Vec<usize>,
) -> Vec<usize> {
    let n_count = ids.len();
    let mut layer = vec![0usize; n_count];
    let mut placed = vec![false; n_count];
    let mut queue = VecDeque::new();
    for (i, &deg) in in_deg.iter().enumerate() {
        if deg == 0 {
            queue.push_back(i);
        }
    }
    let mut remaining = n_count;
    while remaining > 0 {
        while let Some(u) = queue.pop_front() {
            if placed[u] {
                continue;
            }
            placed[u] = true;
            remaining -= 1;
            for &v in &adj[u] {
                layer[v] = layer[v].max(layer[u] + 1);
                in_deg[v] = in_deg[v].saturating_sub(1);
                if in_deg[v] == 0 && !placed[v] {
                    queue.push_back(v);
                }
            }
        }
        if remaining > 0
            && let Some((next_u, _)) = ids
                .iter()
                .enumerate()
                .filter(|(i, _)| !placed[*i])
                .min_by(|a, b| a.1.cmp(b.1))
        {
            let max_p = preds[next_u]
                .iter()
                .filter(|&&p| placed[p])
                .map(|&p| layer[p] + 1)
                .max()
                .unwrap_or(0);
            layer[next_u] = layer[next_u].max(max_p);
            queue.push_back(next_u);
        }
    }
    layer
}

#[allow(clippy::too_many_arguments)]
fn layout_subset_layered_dir(
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
    horizontal: bool,
    reversed: bool,
    layer_gap: f32,
    node_gap: f32,
    fold_triangles: bool,
    in_group: bool,
    has_groups: bool,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg } = build_graph_index(unit_ids, edges);
    let n_count = ids.len();
    let mut layer = compute_topo_layers(&ids, &adj, &preds, in_deg);

    // Inside groups, fold transitive triangles (u -> m, m -> v, u -> v) so `m` and `v` share a
    // compact rank with an intra-rank connector instead of flattening the group into 3 ranks.
    if fold_triangles {
        for v in 0..n_count {
            if !adj[v].is_empty() || preds[v].len() < 2 {
                continue;
            }
            let lv = layer[v];
            let mut fold_target: Option<usize> = None;
            for &m in &preds[v] {
                if layer[m] + 1 != lv {
                    continue;
                }
                let has_shared_parent = preds[m].iter().any(|u| preds[v].contains(u));
                if has_shared_parent {
                    let all_other_preds_before = preds[v]
                        .iter()
                        .all(|&p| p == m || layer[p] < layer[m]);
                    if all_other_preds_before {
                        fold_target = Some(layer[m]);
                        break;
                    }
                }
            }
            if let Some(new_l) = fold_target {
                layer[v] = new_l;
            }
        }
    }

    let has_skip = (0..n_count).any(|u| adj[u].iter().any(|&v| layer[v] > layer[u] + 1));
    let eff_layer_gap = if !in_group && has_skip && !has_groups {
        layer_gap + if horizontal { 12.0 } else { 8.0 }
    } else {
        layer_gap
    };

    let mut layers_map: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &l) in layer.iter().enumerate() {
        layers_map.entry(l).or_default().push(i);
    }
    let mut layers: Vec<Vec<usize>> = layers_map.into_values().collect();
    for lv in &mut layers {
        lv.sort_by(|&a, &b| ids[a].cmp(&ids[b]));
    }

    // Two forward + backward barycenter sweeps to reduce edge crossings.
    for _ in 0..2 {
        for li in 1..layers.len() {
            let prev_pos: HashMap<usize, f32> = layers[li - 1]
                .iter()
                .enumerate()
                .map(|(p, &nid)| (nid, p as f32))
                .collect();
            let curr = &mut layers[li];
            curr.sort_by(|&a, &b| {
                let ba = barycenter(&preds[a], &prev_pos);
                let bb = barycenter(&preds[b], &prev_pos);
                ba.total_cmp(&bb).then_with(|| ids[a].cmp(&ids[b]))
            });
        }
        if layers.len() >= 2 {
            for li in (0..(layers.len() - 1)).rev() {
                let next_pos: HashMap<usize, f32> = layers[li + 1]
                    .iter()
                    .enumerate()
                    .map(|(p, &nid)| (nid, p as f32))
                    .collect();
                let curr = &mut layers[li];
                curr.sort_by(|&a, &b| {
                    let ba = barycenter(&adj[a], &next_pos);
                    let bb = barycenter(&adj[b], &next_pos);
                    ba.total_cmp(&bb).then_with(|| ids[a].cmp(&ids[b]))
                });
            }
        }
    }

    // Respect intra-rank edge direction (`u -> v` on the same rank places `u` before `v`).
    for lv in &mut layers {
        if lv.len() < 2 {
            continue;
        }
        let len = lv.len();
        for _ in 0..len {
            let mut swapped = false;
            for i in 0..len {
                for j in (i + 1)..len {
                    let a = lv[i];
                    let b = lv[j];
                    if adj[b].contains(&a) && !adj[a].contains(&b) {
                        lv.swap(i, j);
                        swapped = true;
                    }
                }
            }
            if !swapped {
                break;
            }
        }
    }

    if reversed {
        layers.reverse();
    }

    let origin_x = 40.0_f32;
    let origin_y = 60.0_f32;
    let unit_dim = |idx: usize| -> (f32, f32) {
        dims.get(&ids[idx]).copied().unwrap_or((166.0, 96.0))
    };
    let mut coords: HashMap<String, (f32, f32)> = HashMap::with_capacity(n_count);

    if horizontal {
        let col_widths: Vec<f32> = layers
            .iter()
            .map(|lv| lv.iter().map(|&i| unit_dim(i).0).fold(1.0_f32, f32::max))
            .collect();
        let col_heights: Vec<f32> = layers
            .iter()
            .map(|lv| {
                let sum: f32 = lv.iter().map(|&i| unit_dim(i).1).sum();
                sum + node_gap * lv.len().saturating_sub(1) as f32
            })
            .collect();
        let max_h = col_heights.iter().copied().fold(0.0_f32, f32::max);
        let mut x = origin_x;
        for (li, lv) in layers.iter().enumerate() {
            let mut y = origin_y + (max_h - col_heights[li]) * 0.5;
            for &idx in lv {
                let (w, h) = unit_dim(idx);
                let cx = x + (col_widths[li] - w) * 0.5;
                coords.insert(ids[idx].clone(), (cx.round(), y.round()));
                y += h + node_gap;
            }
            x += col_widths[li] + eff_layer_gap;
        }
    } else {
        // Strict centered symmetry on a single vertical centerline (zero zig-zag stagger).
        let row_heights: Vec<f32> = layers
            .iter()
            .map(|lv| lv.iter().map(|&i| unit_dim(i).1).fold(1.0_f32, f32::max))
            .collect();
        let row_widths: Vec<f32> = layers
            .iter()
            .map(|lv| {
                let sum: f32 = lv.iter().map(|&i| unit_dim(i).0).sum();
                sum + node_gap * lv.len().saturating_sub(1) as f32
            })
            .collect();
        let max_w = row_widths.iter().copied().fold(0.0_f32, f32::max);
        let mut y = origin_y;
        for (li, lv) in layers.iter().enumerate() {
            let mut x = origin_x + (max_w - row_widths[li]) * 0.5;
            for &idx in lv {
                let (w, h) = unit_dim(idx);
                let cy = y + (row_heights[li] - h) * 0.5;
                coords.insert(ids[idx].clone(), (x.round(), cy.round()));
                x += w + node_gap;
            }
            y += row_heights[li] + eff_layer_gap;
        }
    }

    coords
}

/// Reingold-Tilford-inspired compact spanning-forest tree layout (`TreeLR` / `TreeTB`).
fn layout_subset_tree(
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
    horizontal: bool,
    in_group: bool,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds: _preds, in_deg } = build_graph_index(unit_ids, edges);
    let n = ids.len();
    let mut visited = vec![false; n];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots: Vec<usize> = Vec::new();
    let mut depth = vec![0usize; n];

    let mut root_candidates: Vec<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
    root_candidates.sort_by(|&a, &b| adj[b].len().cmp(&adj[a].len()).then_with(|| ids[a].cmp(&ids[b])));

    let bfs_from = |root: usize, roots: &mut Vec<usize>, visited: &mut [bool], children: &mut [Vec<usize>], depth: &mut [usize]| {
        if visited[root] {
            return;
        }
        visited[root] = true;
        roots.push(root);
        let mut q = VecDeque::new();
        q.push_back(root);
        while let Some(u) = q.pop_front() {
            let mut nexts = adj[u].clone();
            nexts.sort_by(|&a, &b| ids[a].cmp(&ids[b]));
            for v in nexts {
                if !visited[v] {
                    visited[v] = true;
                    depth[v] = depth[u] + 1;
                    children[u].push(v);
                    q.push_back(v);
                }
            }
        }
    };

    for rc in root_candidates {
        bfs_from(rc, &mut roots, &mut visited, &mut children, &mut depth);
    }
    while let Some(next_root) = (0..n)
        .filter(|&i| !visited[i])
        .max_by(|&a, &b| adj[a].len().cmp(&adj[b].len()).then_with(|| ids[b].cmp(&ids[a])))
    {
        bfs_from(next_root, &mut roots, &mut visited, &mut children, &mut depth);
    }

    let unit_dim = |i: usize| dims.get(&ids[i]).copied().unwrap_or((166.0, 96.0));
    let sibling_gap = if in_group { 28.0_f32 } else { 36.0_f32 };
    let level_gap = if horizontal { 88.0_f32 } else { 64.0_f32 };
    let comp_gap = 64.0_f32;

    let max_depth = depth.iter().copied().max().unwrap_or(0);
    let mut level_max = vec![0.0_f32; max_depth + 1];
    for i in 0..n {
        let (w, h) = unit_dim(i);
        let primary = if horizontal { w } else { h };
        level_max[depth[i]] = level_max[depth[i]].max(primary);
    }
    let mut level_off = vec![0.0_f32; max_depth + 1];
    let mut acc = if horizontal { 40.0_f32 } else { 60.0_f32 };
    for d in 0..=max_depth {
        level_off[d] = acc;
        acc += level_max[d] + level_gap;
    }

    let mut span = vec![0.0_f32; n];
    fn compute_span(
        u: usize,
        children: &[Vec<usize>],
        dims: &HashMap<String, (f32, f32)>,
        ids: &[String],
        horizontal: bool,
        sibling_gap: f32,
        span: &mut [f32],
    ) -> f32 {
        let (w, h) = dims.get(&ids[u]).copied().unwrap_or((166.0, 96.0));
        let self_orth = if horizontal { h } else { w };
        if children[u].is_empty() {
            span[u] = self_orth;
            return self_orth;
        }
        let mut total = 0.0_f32;
        for (ci, &ch) in children[u].iter().enumerate() {
            if ci > 0 {
                total += sibling_gap;
            }
            total += compute_span(ch, children, dims, ids, horizontal, sibling_gap, span);
        }
        span[u] = self_orth.max(total);
        span[u]
    }
    for &r in &roots {
        compute_span(r, &children, dims, &ids, horizontal, sibling_gap, &mut span);
    }

    let mut coords: HashMap<String, (f32, f32)> = HashMap::with_capacity(n);
    #[allow(clippy::too_many_arguments)]
    fn place_tree(
        u: usize,
        orth_start: f32,
        children: &[Vec<usize>],
        depth: &[usize],
        level_off: &[f32],
        level_max: &[f32],
        span: &[f32],
        dims: &HashMap<String, (f32, f32)>,
        ids: &[String],
        horizontal: bool,
        sibling_gap: f32,
        coords: &mut HashMap<String, (f32, f32)>,
    ) -> f32 {
        let (w, h) = dims.get(&ids[u]).copied().unwrap_or((166.0, 96.0));
        let self_orth = if horizontal { h } else { w };
        let self_pri = if horizontal { w } else { h };
        let center_orth = if children[u].is_empty() {
            orth_start + span[u] * 0.5
        } else {
            let children_sum: f32 = children[u].iter().map(|&c| span[c]).sum::<f32>()
                + sibling_gap * children[u].len().saturating_sub(1) as f32;
            let mut cur = orth_start + (span[u] - children_sum) * 0.5;
            let mut first_c = 0.0_f32;
            let mut last_c = 0.0_f32;
            for (ci, &ch) in children[u].iter().enumerate() {
                let cc = place_tree(
                    ch, cur, children, depth, level_off, level_max, span, dims, ids, horizontal,
                    sibling_gap, coords,
                );
                if ci == 0 {
                    first_c = cc;
                }
                last_c = cc;
                cur += span[ch] + sibling_gap;
            }
            (first_c + last_c) * 0.5
        };
        let d = depth[u];
        let pri = level_off[d] + (level_max[d] - self_pri) * 0.5;
        let orth = center_orth - self_orth * 0.5;
        let xy = if horizontal {
            (pri.round(), orth.round())
        } else {
            (orth.round(), pri.round())
        };
        coords.insert(ids[u].clone(), xy);
        center_orth
    }

    let mut cur_orth = if horizontal { 60.0_f32 } else { 40.0_f32 };
    for &r in &roots {
        place_tree(
            r, cur_orth, &children, &depth, &level_off, &level_max, &span, dims, &ids, horizontal,
            sibling_gap, &mut coords,
        );
        cur_orth += span[r] + comp_gap;
    }
    coords
}

fn build_undirected_adj(n: usize, adj: &[Vec<usize>], preds: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut uadj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for u in 0..n {
        for &v in adj[u].iter().chain(preds[u].iter()) {
            if u != v && !uadj[u].contains(&v) {
                uadj[u].push(v);
            }
        }
    }
    uadj
}

/// Minimum radial distance required so two axis-aligned boxes positioned along unit directions
/// `(c0, s0)` and `(c1, s1)` clear each other by at least `gap` along X or Y.
fn min_sep_radius_between(
    dim0: (f32, f32),
    dir0: (f32, f32),
    dim1: (f32, f32),
    dir1: (f32, f32),
    gap: f32,
) -> f32 {
    let dc = (dir1.0 - dir0.0).abs();
    let ds = (dir1.1 - dir0.1).abs();
    let need_x = (dim0.0 + dim1.0) * 0.5 + gap;
    let need_y = (dim0.1 + dim1.1) * 0.5 + gap;
    let rx = if dc > 1e-4 { need_x / dc } else { f32::INFINITY };
    let ry = if ds > 1e-4 { need_y / ds } else { f32::INFINITY };
    let r = rx.min(ry);
    if r.is_finite() { r } else { 0.0 }
}

fn preferred_pair_order(
    ids: &[String],
    edges: &[(String, String)],
    focus_id: Option<&str>,
) -> (usize, usize) {
    if focus_id == Some(ids[0].as_str()) {
        return (0, 1);
    }
    if focus_id == Some(ids[1].as_str()) {
        return (1, 0);
    }
    let c01 = edges
        .iter()
        .filter(|(u, v)| u == &ids[0] && v == &ids[1])
        .count();
    let c10 = edges
        .iter()
        .filter(|(u, v)| u == &ids[1] && v == &ids[0])
        .count();
    if c10 > c01 { (1, 0) } else { (0, 1) }
}

/// Concentric radial layout centered on `focus_id` or the highest-centrality node.
fn layout_subset_radial(
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
    focus_id: Option<&str>,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg: _ } = build_graph_index(unit_ids, edges);
    let n = ids.len();
    let uadj = build_undirected_adj(n, &adj, &preds);
    let unit_dim = |i: usize| dims.get(&ids[i]).copied().unwrap_or((166.0, 96.0));
    let rho: Vec<f32> = (0..n)
        .map(|i| {
            let (w, h) = unit_dim(i);
            0.5 * w.hypot(h)
        })
        .collect();

    if n == 1 {
        let mut c = HashMap::new();
        c.insert(ids[0].clone(), (40.0, 60.0));
        return c;
    }

    if n == 2 {
        let (left, right) = preferred_pair_order(&ids, edges, focus_id);
        let (wl, hl) = unit_dim(left);
        let (_, hr) = unit_dim(right);
        let gap = 48.0_f32;
        let mut c = HashMap::with_capacity(2);
        c.insert(ids[left].clone(), ((-wl - gap * 0.5).round(), (-hl * 0.5).round()));
        c.insert(ids[right].clone(), ((gap * 0.5).round(), (-hr * 0.5).round()));
        return c;
    }

    let center = focus_id
        .and_then(|fid| ids.iter().position(|id| id == fid))
        .unwrap_or_else(|| {
            (0..n)
                .max_by(|&a, &b| {
                    uadj[a]
                        .len()
                        .cmp(&uadj[b].len())
                        .then_with(|| adj[a].len().cmp(&adj[b].len()))
                        .then_with(|| ids[b].cmp(&ids[a]))
                })
                .unwrap_or(0)
        });

    let tau = std::f32::consts::TAU;
    let frac_pi_2 = std::f32::consts::FRAC_PI_2;
    let frac_pi_4 = std::f32::consts::FRAC_PI_4;
    let frac_pi_6 = std::f32::consts::FRAC_PI_6;

    if n == 3 {
        let mut others: Vec<usize> = (0..n).filter(|&i| i != center).collect();
        others.sort_by(|&a, &b| {
            let a_adj = uadj[center].contains(&a);
            let b_adj = uadj[center].contains(&b);
            b_adj.cmp(&a_adj).then_with(|| ids[a].cmp(&ids[b]))
        });
        let order = [center, others[0], others[1]];
        let thetas = [-frac_pi_2, frac_pi_6, 5.0 * frac_pi_6];
        let mut r = 0.0_f32;
        for i in 0..3 {
            let dim_i = unit_dim(order[i]);
            let dir_i = (thetas[i].cos(), thetas[i].sin());
            for j in (i + 1)..3 {
                let dim_j = unit_dim(order[j]);
                let dir_j = (thetas[j].cos(), thetas[j].sin());
                r = r.max(min_sep_radius_between(dim_i, dir_i, dim_j, dir_j, 32.0));
            }
        }
        let mut coords = HashMap::with_capacity(3);
        for i in 0..3 {
            let u = order[i];
            let (w, h) = unit_dim(u);
            coords.insert(
                ids[u].clone(),
                ((r * thetas[i].cos() - w * 0.5).round(), (r * thetas[i].sin() - h * 0.5).round()),
            );
        }
        return coords;
    }

    if (4..=6).contains(&n) {
        let mut visited = vec![false; n];
        let mut rim: Vec<usize> = Vec::with_capacity(n - 1);
        visited[center] = true;
        let mut stack: Vec<usize> = Vec::new();
        let mut start_nbrs = uadj[center].clone();
        start_nbrs.sort_by(|&a, &b| ids[b].cmp(&ids[a]));
        stack.extend(start_nbrs);
        while let Some(u) = stack.pop() {
            if visited[u] {
                continue;
            }
            visited[u] = true;
            rim.push(u);
            let mut nbrs = uadj[u].clone();
            nbrs.sort_by(|&a, &b| ids[b].cmp(&ids[a]));
            stack.extend(nbrs);
        }
        let mut rest: Vec<usize> = (0..n).filter(|&i| !visited[i]).collect();
        rest.sort_by(|&a, &b| ids[a].cmp(&ids[b]));
        rim.extend(rest);

        let m = rim.len();
        let start_angle = if m == 4 { -3.0 * frac_pi_4 } else { -frac_pi_2 };
        let thetas: Vec<f32> = (0..m).map(|k| start_angle + tau * (k as f32 / m as f32)).collect();
        let dim_c = unit_dim(center);
        let mut r = 0.0_f32;
        for (k, &u) in rim.iter().enumerate() {
            let dim_u = unit_dim(u);
            let dir_u = (thetas[k].cos(), thetas[k].sin());
            r = r.max(min_sep_radius_between(dim_c, (0.0, 0.0), dim_u, dir_u, 30.0));
        }
        for i in 0..m {
            let dim_a = unit_dim(rim[i]);
            let dir_a = (thetas[i].cos(), thetas[i].sin());
            for j in (i + 1)..m {
                let dim_b = unit_dim(rim[j]);
                let dir_b = (thetas[j].cos(), thetas[j].sin());
                r = r.max(min_sep_radius_between(dim_a, dir_a, dim_b, dir_b, 30.0));
            }
        }
        let mut coords = HashMap::with_capacity(n);
        coords.insert(ids[center].clone(), ((-dim_c.0 * 0.5).round(), (-dim_c.1 * 0.5).round()));
        for (k, &u) in rim.iter().enumerate() {
            let (w, h) = unit_dim(u);
            coords.insert(
                ids[u].clone(),
                ((r * thetas[k].cos() - w * 0.5).round(), (r * thetas[k].sin() - h * 0.5).round()),
            );
        }
        return coords;
    }

    let mut ring = vec![usize::MAX; n];
    ring[center] = 0;
    let mut q = VecDeque::new();
    q.push_back(center);
    while let Some(u) = q.pop_front() {
        let mut nbrs = uadj[u].clone();
        nbrs.sort_by(|&a, &b| ids[a].cmp(&ids[b]));
        for v in nbrs {
            if ring[v] == usize::MAX {
                ring[v] = ring[u] + 1;
                q.push_back(v);
            }
        }
    }
    let max_connected_ring = ring
        .iter()
        .copied()
        .filter(|&r| r != usize::MAX)
        .max()
        .unwrap_or(0);
    for r in &mut ring {
        if *r == usize::MAX {
            *r = max_connected_ring + 1;
        }
    }

    let mut rings_map: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &r) in ring.iter().enumerate() {
        rings_map.entry(r).or_default().push(i);
    }
    let mut rings: Vec<Vec<usize>> = rings_map.into_values().collect();
    let mut angles = vec![0.0_f32; n];
    let mut radii = vec![0.0_f32; rings.len()];
    let mut coords = HashMap::with_capacity(n);

    const GOLDEN_ANGLE: f32 = 2.399_963_2_f32;
    let pad = 32.0_f32;
    for ri in 0..rings.len() {
        if ri == 0 {
            let u = rings[0][0];
            let (w, h) = unit_dim(u);
            coords.insert(ids[u].clone(), ((-w * 0.5).round(), (-h * 0.5).round()));
            radii[0] = 0.0;
            continue;
        }
        let parent_angle = |node: usize| -> Option<f32> {
            let mut sx = 0.0_f32;
            let mut sy = 0.0_f32;
            let mut cnt = 0usize;
            for &nb in &uadj[node] {
                if ring[nb] < ring[node] {
                    sx += angles[nb].cos();
                    sy += angles[nb].sin();
                    cnt += 1;
                }
            }
            (cnt > 0).then(|| sy.atan2(sx))
        };
        let m = rings[ri].len();
        let base_phase = if m == 1 {
            0.0
        } else if m == 2 {
            ((ri - 1) as f32) * frac_pi_4
        } else if ri == 1 && m == 4 {
            -3.0 * frac_pi_4
        } else if ri % 2 == 0 {
            -frac_pi_2 + 0.5 * tau / m as f32
        } else {
            -frac_pi_2
        };
        if m >= 2 && ri > 1 {
            rings[ri].sort_by(|&a, &b| {
                let pa = parent_angle(a).map_or(f32::MAX, |ang| (ang - base_phase).rem_euclid(tau));
                let pb = parent_angle(b).map_or(f32::MAX, |ang| (ang - base_phase).rem_euclid(tau));
                pa.total_cmp(&pb).then_with(|| ids[a].cmp(&ids[b]))
            });
        } else {
            rings[ri].sort_by(|&a, &b| ids[a].cmp(&ids[b]));
        }
        let max_prev_rho = rings[ri - 1].iter().map(|&i| rho[i]).fold(0.0_f32, f32::max);
        let max_cur_rho = rings[ri].iter().map(|&i| rho[i]).fold(0.0_f32, f32::max);
        let min_step_r = radii[ri - 1] + max_prev_rho + max_cur_rho + pad;
        let circum: f32 = rings[ri].iter().map(|&i| rho[i] * 2.0 + pad).sum();
        let mut r = min_step_r.max(circum / tau);
        if m >= 2 {
            let dtheta = tau / m as f32;
            let chord_sin = (dtheta * 0.5).sin().max(0.05);
            for k in 0..m {
                let a = rings[ri][k];
                let b = rings[ri][(k + 1) % m];
                r = r.max((rho[a] + rho[b] + 20.0) / (2.0 * chord_sin));
            }
        }
        radii[ri] = r;
        if m == 1 {
            let u = rings[ri][0];
            let theta = if ri == 1 {
                0.0
            } else if let Some(pa) = parent_angle(u) {
                pa + 0.52
            } else {
                (ri as f32) * GOLDEN_ANGLE
            };
            angles[u] = theta;
            let (w, h) = unit_dim(u);
            coords.insert(
                ids[u].clone(),
                ((r * theta.cos() - w * 0.5).round(), (r * theta.sin() - h * 0.5).round()),
            );
        } else {
            for (k, &u) in rings[ri].iter().enumerate() {
                let theta = base_phase + tau * (k as f32 / m as f32);
                angles[u] = theta;
                let (w, h) = unit_dim(u);
                coords.insert(
                    ids[u].clone(),
                    ((r * theta.cos() - w * 0.5).round(), (r * theta.sin() - h * 0.5).round()),
                );
            }
        }
    }
    coords
}

/// Deterministic fixed-seed Fruchterman-Reingold force-directed layout with bounded iterations,
/// strong harmonic central gravity for disconnected/small groups, and compact zero-overlap AABB
/// separation.
fn layout_subset_force(
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg: _ } = build_graph_index(unit_ids, edges);
    let n = ids.len();
    if n == 1 {
        let mut c = HashMap::new();
        c.insert(ids[0].clone(), (40.0, 60.0));
        return c;
    }

    let mut ws = Vec::with_capacity(n);
    let mut hs = Vec::with_capacity(n);
    for id in &ids {
        let (w, h) = dims.get(id).copied().unwrap_or((166.0, 96.0));
        ws.push(w);
        hs.push(h);
    }
    let avg_w = ws.iter().sum::<f32>() / n as f32;
    let avg_h = hs.iter().sum::<f32>() / n as f32;
    let avg_diag = avg_w.hypot(avg_h).max(40.0);
    let k = (avg_diag * 0.90).max(160.0);
    let k_sq = k * k;

    let uadj = build_undirected_adj(n, &adj, &preds);
    let udeg: Vec<usize> = uadj.iter().map(Vec::len).collect();
    let mut edge_pairs: Vec<(usize, usize)> = Vec::new();
    for (u, nbrs) in uadj.iter().enumerate() {
        for &v in nbrs {
            if u < v {
                edge_pairs.push((u, v));
            }
        }
    }

    let mut comp_size = vec![0usize; n];
    let mut seen = vec![false; n];
    let mut q = VecDeque::new();
    let mut comp_nodes = Vec::new();
    for start in 0..n {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        q.push_back(start);
        comp_nodes.clear();
        while let Some(u) = q.pop_front() {
            comp_nodes.push(u);
            for &v in &uadj[u] {
                if !seen[v] {
                    seen[v] = true;
                    q.push_back(v);
                }
            }
        }
        let sz = comp_nodes.len();
        for &u in &comp_nodes {
            comp_size[u] = sz;
        }
    }

    let grav: Vec<f32> = (0..n)
        .map(|i| {
            if udeg[i] == 0 {
                0.24
            } else if comp_size[i] < n {
                0.20
            } else {
                0.16
            }
        })
        .collect();

    // Deterministic compact initialization (zero RNG jitter).
    let mut px = Vec::with_capacity(n);
    let mut py = Vec::with_capacity(n);
    if n == 2 {
        let (left, right) = preferred_pair_order(&ids, edges, None);
        px.resize(2, 0.0);
        py.resize(2, 0.0);
        px[left] = -k * 0.45;
        px[right] = k * 0.45;
    } else {
        let golden = 2.399_963_2_f32;
        for i in 0..n {
            let r = avg_diag * 0.55 * ((i as f32) + 0.5).sqrt();
            let theta = i as f32 * golden;
            px.push(r * theta.cos());
            py.push(r * theta.sin());
        }
    }

    let rep_scale = 0.12_f32;
    let att_scale = 0.12_f32;
    let iters = if n > 60 { 130usize } else { 160usize };
    let max_step0 = (k * 0.45).min(120.0);
    let mut fx = vec![0.0_f32; n];
    let mut fy = vec![0.0_f32; n];

    for it in 0..iters {
        fx.fill(0.0);
        fy.fill(0.0);
        // Pairwise repulsion + light box overlap cushion.
        for i in 0..n {
            let pxi = px[i];
            let pyi = py[i];
            for j in (i + 1)..n {
                let mut dx = pxi - px[j];
                let mut dy = pyi - py[j];
                let dist_sq = dx * dx + dy * dy;
                if dist_sq < 1e-4 {
                    dx = 1.0;
                    dy = 0.0;
                }
                let dist = (dx * dx + dy * dy).sqrt().max(12.0);
                let mut rep = rep_scale * (k_sq / dist);
                let ox = (ws[i] + ws[j]) * 0.5 + 20.0 - dx.abs();
                let oy = (hs[i] + hs[j]) * 0.5 + 20.0 - dy.abs();
                if ox > 0.0 && oy > 0.0 {
                    rep += ox.min(oy) * 0.45;
                }
                let ux = (dx / dist) * rep;
                let uy = (dy / dist) * rep;
                fx[i] += ux;
                fy[i] += uy;
                fx[j] -= ux;
                fy[j] -= uy;
            }
        }
        // Spring attraction along edges (clamped to prevent explosion on long skip links).
        for &(u, v) in &edge_pairs {
            let dx = px[v] - px[u];
            let dy = py[v] - py[u];
            let dist = dx.hypot(dy).max(1.0);
            let att = (att_scale * (dist * dist) / k).min(k * 1.5);
            let ux = (dx / dist) * att;
            let uy = (dy / dist) * att;
            fx[u] += ux;
            fy[u] += uy;
            fx[v] -= ux;
            fy[v] -= uy;
        }
        // Harmonic central gravity keeps small/disconnected groups compact around the centroid.
        let mean_x = px.iter().sum::<f32>() / n as f32;
        let mean_y = py.iter().sum::<f32>() / n as f32;
        for i in 0..n {
            fx[i] -= (px[i] - mean_x) * grav[i];
            fy[i] -= (py[i] - mean_y) * grav[i];
        }
        let temp = max_step0 * (1.0 - it as f32 / iters as f32).max(0.04);
        for i in 0..n {
            let mag = fx[i].hypot(fy[i]);
            if mag > 1e-4 {
                let step = mag.min(temp);
                px[i] += (fx[i] / mag) * step;
                py[i] += (fy[i] / mag) * step;
            }
        }
        // Periodic AABB separation during cooling keeps boxes cleanly untangled.
        if (it + 1) % 30 == 0 {
            for i in 0..n {
                for j in (i + 1)..n {
                    let dx = px[j] - px[i];
                    let dy = py[j] - py[i];
                    let ox = (ws[i] + ws[j]) * 0.5 + 36.0 - dx.abs();
                    let oy = (hs[i] + hs[j]) * 0.5 + 36.0 - dy.abs();
                    if ox > 0.0 && oy > 0.0 {
                        if ox <= oy {
                            let s = if dx >= 0.0 { 1.0 } else { -1.0 };
                            let push = (ox + 1.0) * 0.5 * s;
                            px[i] -= push;
                            px[j] += push;
                        } else {
                            let s = if dy >= 0.0 { 1.0 } else { -1.0 };
                            let push = (oy + 1.0) * 0.5 * s;
                            py[i] -= push;
                            py[j] += push;
                        }
                    }
                }
            }
        }
    }

    let mut coords = HashMap::with_capacity(n);
    for (i, id) in ids.iter().enumerate() {
        coords.insert(id.clone(), ((px[i] - ws[i] * 0.5).round(), (py[i] - hs[i] * 0.5).round()));
    }
    separate_aabbs_deterministic(&ids, dims, &mut coords, 56.0, 32);
    coords
}

/// Crossing-reducing circular layout sized from actual node bounding-box diagonals.
fn layout_subset_circular(
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg: _ } = build_graph_index(unit_ids, edges);
    let n = ids.len();
    let unit_dim = |i: usize| dims.get(&ids[i]).copied().unwrap_or((166.0, 96.0));
    if n == 1 {
        let mut c = HashMap::new();
        c.insert(ids[0].clone(), (40.0, 60.0));
        return c;
    }
    if n == 2 {
        let (w0, _) = unit_dim(0);
        let mut c = HashMap::new();
        c.insert(ids[0].clone(), (40.0, 60.0));
        c.insert(ids[1].clone(), (40.0 + w0 + 64.0, 60.0));
        return c;
    }

    let uadj = build_undirected_adj(n, &adj, &preds);
    let mut visited = vec![false; n];
    let mut order: Vec<usize> = Vec::with_capacity(n);
    while order.len() < n {
        let seed = (0..n)
            .filter(|&i| !visited[i])
            .max_by(|&a, &b| uadj[a].len().cmp(&uadj[b].len()).then_with(|| ids[b].cmp(&ids[a])))
            .unwrap();
        visited[seed] = true;
        let mut q = VecDeque::new();
        q.push_back(seed);
        while let Some(u) = q.pop_front() {
            order.push(u);
            let mut nbrs = uadj[u].clone();
            nbrs.sort_by(|&a, &b| uadj[b].len().cmp(&uadj[a].len()).then_with(|| ids[a].cmp(&ids[b])));
            for v in nbrs {
                if !visited[v] {
                    visited[v] = true;
                    q.push_back(v);
                }
            }
        }
    }

    let rho: Vec<f32> = (0..n)
        .map(|i| {
            let (w, h) = unit_dim(i);
            0.5 * w.hypot(h)
        })
        .collect();
    let gap = 28.0_f32;
    let arcs: Vec<f32> = order.iter().map(|&i| rho[i] * 2.0 + gap).collect();
    let total_arc: f32 = arcs.iter().sum();
    let tau = std::f32::consts::TAU;
    let mut radius = (total_arc / tau).max(120.0);
    for k in 0..n {
        let a = order[k];
        let b = order[(k + 1) % n];
        let dtheta = tau * ((arcs[k] + arcs[(k + 1) % n]) * 0.5 / total_arc);
        let sin_h = (dtheta * 0.5).sin().max(0.05);
        radius = radius.max((rho[a] + rho[b] + 20.0) / (2.0 * sin_h));
    }

    let mut coords = HashMap::with_capacity(n);
    let mut acc_arc = 0.0_f32;
    for (k, &u) in order.iter().enumerate() {
        let mid_arc = acc_arc + arcs[k] * 0.5;
        let theta = -std::f32::consts::FRAC_PI_2 + tau * (mid_arc / total_arc);
        let (w, h) = unit_dim(u);
        coords.insert(
            ids[u].clone(),
            ((radius * theta.cos() - w * 0.5).round(), (radius * theta.sin() - h * 0.5).round()),
        );
        acc_arc += arcs[k];
    }
    coords
}

/// Balanced `ceil(sqrt(N))`-column structured grid sorted by `(category, topo_layer, id)`.
fn layout_subset_grid(
    doc: &GraphDocument,
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg } = build_graph_index(unit_ids, edges);
    let layer = compute_topo_layers(&ids, &adj, &preds, in_deg);
    let cat_map: HashMap<&str, &str> = doc
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.category.as_str()))
        .collect();
    let mut order: Vec<usize> = (0..ids.len()).collect();
    order.sort_by(|&a, &b| {
        let ca = cat_map.get(ids[a].as_str()).copied().unwrap_or("");
        let cb = cat_map.get(ids[b].as_str()).copied().unwrap_or("");
        ca.cmp(cb)
            .then_with(|| layer[a].cmp(&layer[b]))
            .then_with(|| ids[a].cmp(&ids[b]))
    });

    let n = order.len();
    let cols = (n as f32).sqrt().ceil().max(1.0) as usize;
    let rows = n.div_ceil(cols);
    let unit_dim = |i: usize| dims.get(&ids[i]).copied().unwrap_or((166.0, 96.0));
    let mut col_w = vec![0.0_f32; cols];
    let mut row_h = vec![0.0_f32; rows];
    for (pos, &idx) in order.iter().enumerate() {
        let r = pos / cols;
        let c = pos % cols;
        let (w, h) = unit_dim(idx);
        col_w[c] = col_w[c].max(w);
        row_h[r] = row_h[r].max(h);
    }

    let gx = 48.0_f32;
    let gy = 44.0_f32;
    let mut col_x = vec![0.0_f32; cols];
    let mut row_y = vec![0.0_f32; rows];
    let mut acc_x = 40.0_f32;
    for c in 0..cols {
        col_x[c] = acc_x;
        acc_x += col_w[c] + gx;
    }
    let mut acc_y = 60.0_f32;
    for r in 0..rows {
        row_y[r] = acc_y;
        acc_y += row_h[r] + gy;
    }

    let mut coords = HashMap::with_capacity(n);
    for (pos, &idx) in order.iter().enumerate() {
        let r = pos / cols;
        let c = pos % cols;
        let (w, h) = unit_dim(idx);
        coords.insert(
            ids[idx].clone(),
            (
                (col_x[c] + (col_w[c] - w) * 0.5).round(),
                (row_y[r] + (row_h[r] - h) * 0.5).round(),
            ),
        );
    }
    coords
}

/// Parallel swimlane columns grouped by `Group` container (when present) or `NodeCategory`.
fn layout_swimlane_macro(
    doc: &GraphDocument,
    unit_ids: &[String],
    edges: &[(String, String)],
    dims: &HashMap<String, (f32, f32)>,
) -> HashMap<String, (f32, f32)> {
    let GraphIndex { ids, adj, preds, in_deg } = build_graph_index(unit_ids, edges);
    let layer = compute_topo_layers(&ids, &adj, &preds, in_deg);
    let node_map: HashMap<&str, &super::model::GraphNode> =
        doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let has_top_groups = ids
        .iter()
        .any(|id| node_map.get(id.as_str()).is_some_and(|n| n.is_group()));

    let mut lanes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, id) in ids.iter().enumerate() {
        let lane_key = if has_top_groups {
            if node_map.get(id.as_str()).is_some_and(|n| n.is_group()) {
                format!("group:{id}")
            } else {
                let cat = node_map
                    .get(id.as_str())
                    .map(|n| n.category.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Default");
                format!("cat:{cat}")
            }
        } else {
            node_map
                .get(id.as_str())
                .map(|n| n.category.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Default")
                .to_owned()
        };
        lanes.entry(lane_key).or_default().push(i);
    }

    let mut ordered_lanes: Vec<(usize, String, Vec<usize>)> = lanes
        .into_iter()
        .map(|(k, mut members)| {
            members.sort_by(|&a, &b| layer[a].cmp(&layer[b]).then_with(|| ids[a].cmp(&ids[b])));
            let min_l = members.iter().map(|&m| layer[m]).min().unwrap_or(0);
            (min_l, k, members)
        })
        .collect();
    ordered_lanes.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let unit_dim = |i: usize| dims.get(&ids[i]).copied().unwrap_or((166.0, 96.0));
    let mut coords = HashMap::with_capacity(ids.len());
    let mut x = 40.0_f32;
    let lane_col_gap = 64.0_f32;
    let lane_row_gap = 40.0_f32;
    for (_, _, members) in ordered_lanes {
        let lane_w = members
            .iter()
            .map(|&i| unit_dim(i).0)
            .fold(1.0_f32, f32::max);
        let mut y = 60.0_f32;
        for idx in members {
            let (w, h) = unit_dim(idx);
            coords.insert(
                ids[idx].clone(),
                ((x + (lane_w - w) * 0.5).round(), y.round()),
            );
            y += h + lane_row_gap;
        }
        x += lane_w + lane_col_gap;
    }
    coords
}

fn barycenter(neighbors: &[usize], pos: &HashMap<usize, f32>) -> f32 {
    let mut sum = 0.0_f32;
    let mut cnt = 0usize;
    for n in neighbors {
        if let Some(&p) = pos.get(n) {
            sum += p;
            cnt += 1;
        }
    }
    if cnt == 0 {
        f32::MAX * 0.25
    } else {
        sum / cnt as f32
    }
}

fn refit_single_group(doc: &mut GraphDocument, gid: &str) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    for ch in &doc.nodes {
        if ch.parent_id.as_deref() == Some(gid) {
            any = true;
            let [cx, cy, cw, chh] = ch.rect_world();
            min_x = min_x.min(cx);
            min_y = min_y.min(cy);
            max_x = max_x.max(cx + cw);
            max_y = max_y.max(cy + chh);
        }
    }
    if any && let Some(g) = doc.nodes.iter_mut().find(|n| n.id == gid) {
        let x0 = floor_to_grid(min_x - GROUP_PAD_X, 20.0);
        let y0 = floor_to_grid(min_y - GROUP_HEADER_PAD_TOP, 20.0);
        let x1 = ceil_to_grid(max_x + GROUP_PAD_X, 20.0);
        let y1 = ceil_to_grid(max_y + GROUP_PAD_BOTTOM, 20.0);
        g.x = x0;
        g.y = y0;
        g.width = Some((x1 - x0).max(g.min_width()));
        g.height = Some((y1 - y0).max(g.min_height()));
    }
}

/// Refits every SubFlow `Group` container outward around its direct children with guaranteed
/// header (`>= 56px`) and side padding.
pub fn refit_group_containers(doc: &mut GraphDocument) {
    let depth_map = compute_group_depths(doc);
    let mut group_ids: Vec<String> = doc
        .nodes
        .iter()
        .filter(|n| n.is_group())
        .map(|n| n.id.clone())
        .collect();
    group_ids.sort_by(|a, b| {
        let da = depth_map.get(a).copied().unwrap_or(0);
        let db = depth_map.get(b).copied().unwrap_or(0);
        db.cmp(&da).then_with(|| a.cmp(b))
    });
    for gid in group_ids {
        refit_single_group(doc, &gid);
    }
}

/// Expands ancestor `Group` containers outward (never shrinking) whenever moved child nodes step
/// past their parent's padded bounds.
pub fn expand_ancestor_groups_for_nodes(doc: &mut GraphDocument, moved_ids: &[String]) {
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut seen: HashSet<String> = HashSet::new();
    for id in moved_ids {
        if let Some(pid) = doc
            .nodes
            .iter()
            .find(|n| &n.id == id)
            .and_then(|n| n.parent_id.clone())
            && seen.insert(pid.clone())
        {
            queue.push_back(pid);
        }
    }
    while let Some(gid) = queue.pop_front() {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut any = false;
        for ch in &doc.nodes {
            if ch.parent_id.as_deref() == Some(gid.as_str()) {
                any = true;
                min_x = min_x.min(ch.x);
                min_y = min_y.min(ch.y);
                max_x = max_x.max(ch.x + ch.width());
                max_y = max_y.max(ch.y + ch.height());
            }
        }
        if !any {
            continue;
        }
        let mut next_parent: Option<String> = None;
        if let Some(g) = doc.nodes.iter_mut().find(|n| n.id == gid) {
            let cur_x0 = g.x;
            let cur_y0 = g.y;
            let cur_x1 = g.x + g.width();
            let cur_y1 = g.y + g.height();
            let new_x0 = cur_x0.min(min_x - GROUP_PAD_X);
            let new_y0 = cur_y0.min(min_y - GROUP_HEADER_PAD_TOP);
            let new_x1 = cur_x1.max(max_x + GROUP_PAD_X);
            let new_y1 = cur_y1.max(max_y + GROUP_PAD_BOTTOM);
            if new_x0 < cur_x0 - 0.1
                || new_y0 < cur_y0 - 0.1
                || new_x1 > cur_x1 + 0.1
                || new_y1 > cur_y1 + 0.1
            {
                g.x = new_x0;
                g.y = new_y0;
                g.width = Some((new_x1 - new_x0).max(g.min_width()));
                g.height = Some((new_y1 - new_y0).max(g.min_height()));
                next_parent = g.parent_id.clone();
            }
        }
        if let Some(pid) = next_parent
            && seen.insert(pid.clone())
        {
            queue.push_back(pid);
        }
    }
}

/// Pushes unselected sibling nodes (and their descendants) outward along the smallest escape axis
/// whenever they intersect a newly created group's padded bounding box.
pub fn push_apart_siblings_from_group(
    doc: &mut GraphDocument,
    group_id: &str,
    margin: f32,
    snap_grid: bool,
    grid_size: f32,
) {
    let Some((gr, group_parent)) = doc
        .nodes
        .iter()
        .find(|n| n.id == group_id)
        .map(|g| (g.rect_world(), g.parent_id.clone()))
    else {
        return;
    };
    let keepout = [
        gr[0] - margin,
        gr[1] - margin,
        gr[2] + margin * 2.0,
        gr[3] + margin * 2.0,
    ];
    let excluded: HashSet<String> = doc
        .descendant_node_ids(&[group_id.to_owned()])
        .into_iter()
        .collect();
    let sibling_ids: Vec<String> = doc
        .nodes
        .iter()
        .filter(|n| !excluded.contains(&n.id) && n.parent_id == group_parent)
        .map(|n| n.id.clone())
        .collect();

    let shift_unit = |doc: &mut GraphDocument, uid: &str, dx: f32, dy: f32| {
        if dx.abs() < 0.01 && dy.abs() < 0.01 {
            return;
        }
        let ids = doc.descendant_node_ids(&[uid.to_owned()]);
        for n in &mut doc.nodes {
            if ids.iter().any(|id| id == &n.id) {
                n.x += dx;
                n.y += dy;
            }
        }
    };

    for sid in &sibling_ids {
        let Some(sr) = doc
            .nodes
            .iter()
            .find(|n| &n.id == sid)
            .map(|n| n.rect_world())
        else {
            continue;
        };
        if !rects_intersect(sr, keepout) {
            continue;
        }
        let left = keepout[0] - (sr[0] + sr[2]);
        let right = (keepout[0] + keepout[2]) - sr[0];
        let up = keepout[1] - (sr[1] + sr[3]);
        let down = (keepout[1] + keepout[3]) - sr[1];
        let candidates = [(left, 0.0), (right, 0.0), (0.0, up), (0.0, down)];
        let (mut dx, mut dy) = candidates
            .into_iter()
            .min_by(|a, b| (a.0.abs() + a.1.abs()).total_cmp(&(b.0.abs() + b.1.abs())))
            .unwrap_or((right, 0.0));
        if snap_grid && grid_size > 1.0 {
            if dx > 0.0 {
                dx = ceil_to_grid(sr[0] + dx, grid_size) - sr[0];
            } else if dx < 0.0 {
                dx = floor_to_grid(sr[0] + dx, grid_size) - sr[0];
            }
            if dy > 0.0 {
                dy = ceil_to_grid(sr[1] + dy, grid_size) - sr[1];
            } else if dy < 0.0 {
                dy = floor_to_grid(sr[1] + dy, grid_size) - sr[1];
            }
        }
        shift_unit(doc, sid, dx, dy);
    }

    // Secondary sibling-vs-sibling de-overlap sweep (bounded).
    let pair_pad = 24.0_f32;
    for _ in 0..4 {
        let mut moved_any = false;
        for i in 0..sibling_ids.len() {
            for j in (i + 1)..sibling_ids.len() {
                let (Some(ra), Some(rb)) = (
                    doc.nodes
                        .iter()
                        .find(|n| n.id == sibling_ids[i])
                        .map(|n| n.rect_world()),
                    doc.nodes
                        .iter()
                        .find(|n| n.id == sibling_ids[j])
                        .map(|n| n.rect_world()),
                ) else {
                    continue;
                };
                let exp_a = [
                    ra[0] - pair_pad,
                    ra[1] - pair_pad,
                    ra[2] + pair_pad * 2.0,
                    ra[3] + pair_pad * 2.0,
                ];
                if !rects_intersect(rb, exp_a) {
                    continue;
                }
                let right = (exp_a[0] + exp_a[2]) - rb[0];
                let down = (exp_a[1] + exp_a[3]) - rb[1];
                let (dx, dy) = if right <= down {
                    (right, 0.0)
                } else {
                    (0.0, down)
                };
                shift_unit(doc, &sibling_ids[j], dx, dy);
                moved_any = true;
            }
        }
        if !moved_any {
            break;
        }
    }
}

/// Finds a non-overlapping world position inside the visible viewport for newly added or duplicated
/// nodes, avoiding existing node boxes (`+28px`) and edge-label pill regions.
pub fn find_non_overlapping_pos(
    doc: &GraphDocument,
    vp: GraphViewport,
    canvas_size: [f32; 2],
    node_w: f32,
    node_h: f32,
    preferred_world: Option<[f32; 2]>,
) -> [f32; 2] {
    let grid = if vp.snap_grid && vp.grid_size > 1.0 {
        vp.grid_size
    } else {
        20.0
    };
    let cw = canvas_size[0].max(320.0);
    let ch = canvas_size[1].max(240.0);
    let vis_min = vp.screen_to_world([28.0, 28.0]);
    let vis_max = vp.screen_to_world([cw - 28.0, ch - 28.0]);
    let base = preferred_world.unwrap_or_else(|| {
        let center = vp.screen_to_world([cw * 0.5, ch * 0.48]);
        [center[0] - node_w * 0.5, center[1] - node_h * 0.5]
    });
    let base_x = snap_to_grid(base[0], vp.snap_grid, grid);
    let base_y = snap_to_grid(base[1], vp.snap_grid, grid);

    let node_pad = 28.0_f32;
    let node_obstacles: Vec<[f32; 4]> = doc
        .nodes
        .iter()
        .filter(|n| !n.is_group())
        .map(|n| {
            [
                n.x - node_pad,
                n.y - node_pad,
                n.width() + node_pad * 2.0,
                n.height() + node_pad * 2.0,
            ]
        })
        .collect();
    let label_obstacles: Vec<[f32; 4]> = doc
        .edges
        .iter()
        .filter_map(|e| {
            let fn_ = doc.nodes.iter().find(|n| n.id == e.from_node)?;
            let tn_ = doc.nodes.iter().find(|n| n.id == e.to_node)?;
            let kind = e.edge_type.unwrap_or(EdgeType::Bezier);
            let (p0, s0, p1, s1) = if kind == EdgeType::Floating {
                let fp = compute_floating_edge_params(fn_.rect_world(), tn_.rect_world());
                ([fp.sx, fp.sy], fp.source_side, [fp.tx, fp.ty], fp.target_side)
            } else {
                let (p0, s0, _, _) = fn_.port_world_pos_with_side(&e.from_port)?;
                let (p1, s1, _, _) = tn_.port_world_pos_with_side(&e.to_port)?;
                (p0, s0, p1, s1)
            };
            let geom = sample_edge_path(kind, p0, s0, p1, s1, vp.zoom);
            Some([geom.label_pos[0] - 42.0, geom.label_pos[1] - 24.0, 84.0, 48.0])
        })
        .collect();

    let in_visible = |x: f32, y: f32| -> bool {
        x >= vis_min[0] && y >= vis_min[1] && x + node_w <= vis_max[0] && y + node_h <= vis_max[1]
    };
    let hits_any = |rect: [f32; 4], list: &[[f32; 4]]| list.iter().any(|&o| rects_intersect(rect, o));

    let step = grid.max(20.0) * 2.0;
    let mut best_no_label_fallback: Option<[f32; 2]> = None;

    for ring in 0..=12_i32 {
        for dy_i in -ring..=ring {
            for dx_i in -ring..=ring {
                if ring > 0 && dx_i.abs() != ring && dy_i.abs() != ring {
                    continue;
                }
                let cx = snap_to_grid(base_x + dx_i as f32 * step, vp.snap_grid, grid);
                let cy = snap_to_grid(base_y + dy_i as f32 * step, vp.snap_grid, grid);
                let rect = [cx, cy, node_w, node_h];
                if !in_visible(cx, cy) || hits_any(rect, &node_obstacles) {
                    continue;
                }
                if !hits_any(rect, &label_obstacles) {
                    return [cx, cy];
                }
                if best_no_label_fallback.is_none() {
                    best_no_label_fallback = Some([cx, cy]);
                }
            }
        }
    }
    if let Some(pos) = best_no_label_fallback {
        return pos;
    }

    // Outside-visible fallback: right of rightmost non-group node, or below bottommost node.
    if let Some([min_x, min_y, bw, bh]) = doc.world_bounds() {
        let cand_below = [
            snap_to_grid(min_x, vp.snap_grid, grid),
            snap_to_grid(min_y + bh + 44.0, vp.snap_grid, grid),
        ];
        if !hits_any([cand_below[0], cand_below[1], node_w, node_h], &node_obstacles) {
            return cand_below;
        }
        return [
            snap_to_grid(min_x + bw + 44.0, vp.snap_grid, grid),
            snap_to_grid(min_y, vp.snap_grid, grid),
        ];
    }
    [base_x, base_y]
}

/// Computes magnetic alignment snaps (`dx_adj`, `dy_adj`) and guide segments against stationary
/// non-group nodes when moving a node or selection whose proposed world bbox is `bbox`.
pub fn compute_alignment_guides(
    doc: &GraphDocument,
    moving_ids: &[String],
    bbox: [f32; 4],
    threshold: f32,
) -> (f32, f32, Vec<AlignmentGuide>) {
    let [mx, my, mw, mh] = bbox;
    let m_xs = [mx, mx + mw * 0.5, mx + mw];
    let m_ys = [my, my + mh * 0.5, my + mh];

    let mut best_dx = f32::INFINITY;
    let mut best_dy = f32::INFINITY;
    let mut best_x_line: Option<(f32, f32, f32)> = None;
    let mut best_y_line: Option<(f32, f32, f32)> = None;

    for n in &doc.nodes {
        if n.is_group() || moving_ids.iter().any(|id| id == &n.id) {
            continue;
        }
        let [nx, ny, nw, nh] = n.rect_world();
        let n_xs = [nx, nx + nw * 0.5, nx + nw];
        let n_ys = [ny, ny + nh * 0.5, ny + nh];

        for &mx_a in &m_xs {
            for &nx_a in &n_xs {
                let d = nx_a - mx_a;
                if d.abs() <= threshold && d.abs() < best_dx.abs() {
                    best_dx = d;
                    best_x_line = Some((nx_a, my.min(ny) - 24.0, (my + mh).max(ny + nh) + 24.0));
                }
            }
        }
        for &my_a in &m_ys {
            for &ny_a in &n_ys {
                let d = ny_a - my_a;
                if d.abs() <= threshold && d.abs() < best_dy.abs() {
                    best_dy = d;
                    best_y_line = Some((ny_a, mx.min(nx) - 24.0, (mx + mw).max(nx + nw) + 24.0));
                }
            }
        }
    }

    let mut guides = Vec::with_capacity(2);
    let adj_x = if let Some((x, y0, y1)) = best_x_line {
        guides.push(AlignmentGuide::Vertical { x, y0, y1 });
        best_dx
    } else {
        0.0
    };
    let adj_y = if let Some((y, x0, x1)) = best_y_line {
        guides.push(AlignmentGuide::Horizontal { y, x0, x1 });
        best_dy
    } else {
        0.0
    };
    (adj_x, adj_y, guides)
}
