//! Edge routing (`Bezier`, `SmoothStep`, `Step`, `Straight`), arrowheads,
//! optional animated flowing dashes, and rubber-band `ConnectionLine` rendering.

use std::collections::{HashMap, HashSet};

use rune::{Color, LineCap, LineJoin, Shape, StrokeStyle};

use super::model::{
    EDGE_STROKE_MIN_PX, EdgeType, GraphDocument, GraphNode, GraphViewport, HANDLE_DOT_SIZE,
    HandlePosition, MarkerType,
};

/// Maximum endpoint distance in world units for two edges on the same node pair to be treated
/// as coincident and fanned apart with a perpendicular parallel offset.
pub const COINCIDENT_ENDPOINT_EPS_WORLD: f32 = 6.0;

/// Perpendicular separation step in world units between truly parallel / bidirectional edges.
const PARALLEL_OFFSET_STEP_WORLD: f32 = 34.0;

/// Resolved edge endpoint descriptor used to group only coincident parallel/bidirectional edges.
#[derive(Clone, Copy, Debug)]
pub struct ParallelEdgeAnchor<'a> {
    pub eff_from: &'a str,
    pub from_port: &'a str,
    pub eff_to: &'a str,
    pub to_port: &'a str,
    /// `true` when anchored to explicit node ports (neither `EdgeType::Floating` nor redirected
    /// across a collapsed group container).
    pub port_anchored: bool,
    pub w0: [f32; 2],
    pub w1: [f32; 2],
}

#[inline]
fn dist_world(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[inline]
fn anchors_are_coincident(a: &ParallelEdgeAnchor<'_>, b: &ParallelEdgeAnchor<'_>) -> bool {
    let same_ports = a.port_anchored
        && b.port_anchored
        && (((a.eff_from, a.from_port) == (b.eff_from, b.from_port)
            && (a.eff_to, a.to_port) == (b.eff_to, b.to_port))
            || ((a.eff_from, a.from_port) == (b.eff_to, b.to_port)
                && (a.eff_to, a.to_port) == (b.eff_from, b.from_port)));
    if same_ports {
        return true;
    }
    let eps = COINCIDENT_ENDPOINT_EPS_WORLD;
    (dist_world(a.w0, b.w0) <= eps && dist_world(a.w1, b.w1) <= eps)
        || (dist_world(a.w0, b.w1) <= eps && dist_world(a.w1, b.w0) <= eps)
}

/// Computes `(parallel_offset_px, parallel_normal)` for each resolved edge anchor.
///
/// Only edges that actually share the same unordered port-endpoint pair OR have both start and
/// end world coordinates within [`COINCIDENT_ENDPOINT_EPS_WORLD`] (`6.0` world units) receive a
/// perpendicular fan-out offset. Edges connecting distinct, already-separated ports on the same
/// node pair receive `0.0` so they stay parallel on their own tracks without crossing.
pub fn compute_parallel_edge_offsets(
    anchors: &[ParallelEdgeAnchor<'_>],
    zoom: f32,
) -> Vec<(f32, [f32; 2])> {
    let mut out = vec![(0.0_f32, [0.0, 1.0]); anchors.len()];
    let mut buckets: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (idx, a) in anchors.iter().enumerate() {
        let pair = if a.eff_from <= a.eff_to {
            (a.eff_from, a.eff_to)
        } else {
            (a.eff_to, a.eff_from)
        };
        buckets.entry(pair).or_default().push(idx);
    }

    for idxs in buckets.into_values() {
        if idxs.len() <= 1 {
            continue;
        }
        let mut visited = vec![false; idxs.len()];
        for start in 0..idxs.len() {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut queue = vec![start];
            let mut cluster = vec![idxs[start]];
            let mut qi = 0usize;
            while qi < queue.len() {
                let u = queue[qi];
                qi += 1;
                for v in 0..idxs.len() {
                    if !visited[v] && anchors_are_coincident(&anchors[idxs[u]], &anchors[idxs[v]]) {
                        visited[v] = true;
                        queue.push(v);
                        cluster.push(idxs[v]);
                    }
                }
            }
            if cluster.len() <= 1 {
                continue;
            }
            cluster.sort_unstable();
            let e0 = &anchors[cluster[0]];
            let (ca, cb) = if e0.w0[0] < e0.w1[0]
                || ((e0.w0[0] - e0.w1[0]).abs() < 1e-4 && e0.w0[1] <= e0.w1[1])
            {
                (e0.w0, e0.w1)
            } else {
                (e0.w1, e0.w0)
            };
            let dx = cb[0] - ca[0];
            let dy = cb[1] - ca[1];
            let len = dx.hypot(dy).max(1.0);
            let nrm = [-dy / len, dx / len];
            let count = cluster.len();
            for (slot_idx, &orig_idx) in cluster.iter().enumerate() {
                let off =
                    (slot_idx as f32 - (count - 1) as f32 * 0.5) * PARALLEL_OFFSET_STEP_WORLD * zoom;
                out[orig_idx] = (off, nrm);
            }
        }
    }
    out
}

/// Alias for dynamic floating handle sides.
pub type HandleSide = HandlePosition;

/// Floating edge anchor parameters derived via slab ray-rectangle intersection
/// against each node's actual effective bounding box (`(x, y, effective_w, effective_h)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingEdgeParams {
    pub sx: f32,
    pub sy: f32,
    pub tx: f32,
    pub ty: f32,
    pub source_side: HandlePosition,
    pub target_side: HandlePosition,
}

/// Resolved screen-space edge geometry produced from the single source of truth
/// ([`resolve_document_edges`]).
#[derive(Clone, Debug)]
pub(crate) struct ResolvedDocumentEdge {
    pub(crate) edge_idx: usize,
    pub(crate) is_floating: bool,
    pub(crate) p0: [f32; 2],
    pub(crate) p1: [f32; 2],
    pub(crate) geom: EdgePathGeometry,
}

/// Resolves and samples every visible edge path in `doc` using the exact same collapsed-group
/// redirection, dynamic Floating Edge math, bidirectional multi-edge separation, collinear
/// obstacle avoidance, and per-(node, side) anchor de-stacking as the canvas renderer.
pub(crate) fn resolve_document_edges(
    doc: &GraphDocument,
    vp: GraphViewport,
    default_edge_type: EdgeType,
) -> Vec<ResolvedDocumentEdge> {
    struct Item<'a> {
        edge_idx: usize,
        edge: &'a super::model::GraphEdge,
        eff_from: &'a str,
        eff_to: &'a str,
        from_rect: [f32; 4],
        to_rect: [f32; 4],
        kind: EdgeType,
        is_floating: bool,
        w0: [f32; 2],
        side0: HandlePosition,
        w1: [f32; 2],
        side1: HandlePosition,
        par_bow_world: [f32; 2],
        detour: Option<([f32; 2], f32, [f32; 2])>,
        hit_obs: Vec<[f32; 4]>,
    }

    let node_map: HashMap<&str, &GraphNode> =
        doc.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut collapsed_ancestor: HashMap<&str, &str> = HashMap::new();
    let mut hidden_nodes: HashSet<&str> = HashSet::new();
    for n in &doc.nodes {
        if n.hidden {
            hidden_nodes.insert(n.id.as_str());
        }
        let mut cur = n.parent_id.as_deref();
        let mut top_collapsed: Option<&str> = None;
        let mut steps = 0usize;
        while let Some(pid) = cur {
            if steps >= doc.nodes.len() {
                break;
            }
            steps += 1;
            let Some(parent) = node_map.get(pid).copied() else {
                break;
            };
            if parent.hidden {
                hidden_nodes.insert(n.id.as_str());
            }
            if parent.collapsed {
                hidden_nodes.insert(n.id.as_str());
                top_collapsed = Some(parent.id.as_str());
            }
            cur = parent.parent_id.as_deref();
        }
        if let Some(cid) = top_collapsed {
            collapsed_ancestor.insert(n.id.as_str(), cid);
        }
    }

    // Pass 1: resolve visible endpoints (redirecting across collapsed groups).
    let mut items: Vec<Item<'_>> = Vec::with_capacity(doc.edges.len());
    for (edge_idx, edge) in doc.edges.iter().enumerate() {
        let (Some(&fn_orig), Some(&tn_orig)) = (
            node_map.get(edge.from_node.as_str()),
            node_map.get(edge.to_node.as_str()),
        ) else {
            continue;
        };
        if fn_orig.hidden || tn_orig.hidden {
            continue;
        }
        let eff_from = collapsed_ancestor
            .get(edge.from_node.as_str())
            .copied()
            .unwrap_or(edge.from_node.as_str());
        let eff_to = collapsed_ancestor
            .get(edge.to_node.as_str())
            .copied()
            .unwrap_or(edge.to_node.as_str());
        if eff_from == eff_to {
            continue;
        }
        let (Some(&fn_n), Some(&tn_n)) = (node_map.get(eff_from), node_map.get(eff_to)) else {
            continue;
        };
        let from_rect = fn_n.rect_world();
        let to_rect = tn_n.rect_world();
        let redirected = eff_from != edge.from_node.as_str() || eff_to != edge.to_node.as_str();
        let kind = edge.edge_type.unwrap_or(default_edge_type);
        let is_floating = kind == EdgeType::Floating || redirected;
        let (w0, side0, w1, side1) = if is_floating {
            let p = compute_floating_edge_params(from_rect, to_rect);
            ([p.sx, p.sy], p.source_side, [p.tx, p.ty], p.target_side)
        } else {
            let (Some((w0, s0, _, _)), Some((w1, s1, _, _))) = (
                fn_n.port_world_pos_with_side(&edge.from_port),
                tn_n.port_world_pos_with_side(&edge.to_port),
            ) else {
                continue;
            };
            (w0, s0, w1, s1)
        };
        items.push(Item {
            edge_idx,
            edge,
            eff_from,
            eff_to,
            from_rect,
            to_rect,
            kind,
            is_floating,
            w0,
            side0,
            w1,
            side1,
            par_bow_world: [0.0, 0.0],
            detour: None,
            hit_obs: Vec::new(),
        });
    }

    // Pass 2: bidirectional & parallel Floating multi-edge separation along face tangents.
    let mut float_buckets: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (idx, it) in items.iter().enumerate() {
        if it.is_floating && it.edge.waypoints.is_empty() {
            let pair = if it.eff_from <= it.eff_to {
                (it.eff_from, it.eff_to)
            } else {
                (it.eff_to, it.eff_from)
            };
            float_buckets.entry(pair).or_default().push(idx);
        }
    }
    for (pair, mut idxs) in float_buckets {
        if idxs.len() <= 1 {
            continue;
        }
        idxs.sort_unstable();
        let (Some(&na), Some(&nb)) = (node_map.get(pair.0), node_map.get(pair.1)) else {
            continue;
        };
        let ra = na.rect_world();
        let rb = nb.rect_world();
        let ca = [ra[0] + ra[2] * 0.5, ra[1] + ra[3] * 0.5];
        let cb = [rb[0] + rb[2] * 0.5, rb[1] + rb[3] * 0.5];
        let dir_ab = normalize_or([cb[0] - ca[0], cb[1] - ca[1]], [1.0, 0.0]);
        let canon_perp = [-dir_ab[1], dir_ab[0]];
        let count = idxs.len();
        let mut usable = f32::INFINITY;
        for &idx in &idxs {
            let it = &items[idx];
            let (s0_min, s0_max) = face_safe_span(it.from_rect, it.side0);
            let (s1_min, s1_max) = face_safe_span(it.to_rect, it.side1);
            usable = usable.min((s0_max - s0_min).max(0.0)).min((s1_max - s1_min).max(0.0));
        }
        let step = if count > 1 {
            24.0_f32.min(usable / (count - 1) as f32)
        } else {
            0.0
        };
        for (slot_idx, &idx) in idxs.iter().enumerate() {
            let slot = slot_idx as f32 - (count - 1) as f32 * 0.5;
            let it = &mut items[idx];
            let tang0 = side_tangent(it.side0);
            let sign0 = if tang0[0] * canon_perp[0] + tang0[1] * canon_perp[1] >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let tang1 = side_tangent(it.side1);
            let sign1 = if tang1[0] * canon_perp[0] + tang1[1] * canon_perp[1] >= 0.0 {
                1.0
            } else {
                -1.0
            };
            it.w0 = shift_anchor_on_face(it.w0, it.from_rect, it.side0, slot * step * sign0);
            it.w1 = shift_anchor_on_face(it.w1, it.to_rect, it.side1, slot * step * sign1);
            let bow = slot * 22.0;
            it.par_bow_world = [canon_perp[0] * bow, canon_perp[1] * bow];
        }
    }

    // Pass 3: collinear skip-edge obstacle avoidance in world space.
    let obstacles: Vec<(&str, [f32; 4])> = doc
        .nodes
        .iter()
        .filter(|n| !n.is_group() && !hidden_nodes.contains(n.id.as_str()))
        .map(|n| (n.id.as_str(), n.rect_world()))
        .collect();

    const OBS_HIT_PAD: f32 = 10.0;
    for it in &mut items {
        if !it.is_floating || !it.edge.waypoints.is_empty() {
            continue;
        }
        let (init_c1, init_c2) = build_floating_cps(
            it.w0,
            it.side0,
            it.w1,
            it.side1,
            1.0,
            it.par_bow_world,
            None,
        );
        let chord_min_x = it.w0[0].min(it.w1[0]).min(init_c1[0]).min(init_c2[0]) - 40.0;
        let chord_min_y = it.w0[1].min(it.w1[1]).min(init_c1[1]).min(init_c2[1]) - 40.0;
        let chord_max_x = it.w0[0].max(it.w1[0]).max(init_c1[0]).max(init_c2[0]) + 40.0;
        let chord_max_y = it.w0[1].max(it.w1[1]).max(init_c1[1]).max(init_c2[1]) + 40.0;
        let sweep_aabb = [
            chord_min_x,
            chord_min_y,
            chord_max_x - chord_min_x,
            chord_max_y - chord_min_y,
        ];

        let mut hit_obs: Vec<[f32; 4]> = Vec::new();
        for &(oid, orect) in &obstacles {
            if oid == it.eff_from || oid == it.eff_to {
                continue;
            }
            if !super::model::rects_intersect(sweep_aabb, orect) {
                continue;
            }
            let inf = inflate_rect(orect, OBS_HIT_PAD);
            let mut hits = segment_intersects_rect(it.w0, it.w1, inf);
            if !hits {
                for s in 1..24usize {
                    let t = s as f32 / 24.0;
                    let pt = eval_cubic_point(it.w0, init_c1, init_c2, it.w1, t);
                    if point_in_rect_inclusive(pt, inf) {
                        hits = true;
                        break;
                    }
                }
            }
            if hits {
                hit_obs.push(orect);
            }
        }
        if hit_obs.is_empty() {
            continue;
        }

        if let Some((dir, shift_s, apex_pt)) = select_bezier_detour(
            it.w0,
            it.w1,
            it.eff_from,
            it.eff_to,
            &hit_obs,
            &obstacles,
            |d| build_floating_cps(it.w0, it.side0, it.w1, it.side1, 1.0, it.par_bow_world, d),
        ) {
            it.detour = Some((dir, shift_s, apex_pt));
            it.hit_obs = hit_obs;
        }
    }

    // Pass 4: per-(node, side) incident Floating anchor de-stacking so arrowheads never pile up.
    let mut face_buckets: HashMap<(&str, HandlePosition), Vec<(usize, bool)>> = HashMap::new();
    for (idx, it) in items.iter().enumerate() {
        if it.is_floating {
            face_buckets
                .entry((it.eff_from, it.side0))
                .or_default()
                .push((idx, false));
            face_buckets
                .entry((it.eff_to, it.side1))
                .or_default()
                .push((idx, true));
        }
    }
    for ((nid, side), entries) in face_buckets {
        if entries.len() <= 1 {
            continue;
        }
        let Some(&node) = node_map.get(nid) else {
            continue;
        };
        let rect = node.rect_world();
        let (span_min, span_max) = face_safe_span(rect, side);
        let usable = (span_max - span_min).max(0.0);
        let axis = if matches!(side, HandlePosition::Top | HandlePosition::Bottom) {
            0
        } else {
            1
        };

        let mut list: Vec<(usize, bool, f32, f32, usize)> = entries
            .into_iter()
            .map(|(idx, is_tgt)| {
                let it = &items[idx];
                let anchor = if is_tgt { it.w1 } else { it.w0 };
                let opp = if is_tgt { it.w0 } else { it.w1 };
                let approach = it.detour.map_or(opp[axis], |(_, _, apex)| apex[axis]);
                (idx, is_tgt, anchor[axis], approach, it.edge_idx)
            })
            .collect();
        list.sort_by(|a, b| {
            a.2.total_cmp(&b.2)
                .then_with(|| a.3.total_cmp(&b.3))
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.4.cmp(&b.4))
        });

        let mut start = 0usize;
        while start < list.len() {
            let mut end = start + 1;
            while end < list.len() && (list[end].2 - list[end - 1].2).abs() < 14.0 {
                end += 1;
            }
            let m = end - start;
            if m >= 2 {
                let cluster = &mut list[start..end];
                let mean = cluster.iter().map(|e| e.2).sum::<f32>() / m as f32;
                cluster.sort_by(|a, b| {
                    a.3.total_cmp(&b.3)
                        .then_with(|| a.1.cmp(&b.1))
                        .then_with(|| a.4.cmp(&b.4))
                });
                let step = 20.0_f32.min(usable / (m - 1) as f32);
                let half = (m - 1) as f32 * 0.5 * step;
                let base_start = (mean - half).clamp(span_min, (span_max - half * 2.0).max(span_min));
                for (si, entry) in cluster.iter().enumerate() {
                    let target_coord = (base_start + si as f32 * step).clamp(span_min, span_max);
                    let it = &mut items[entry.0];
                    if entry.1 {
                        it.w1[axis] = target_coord;
                    } else {
                        it.w0[axis] = target_coord;
                    }
                }
            }
            start = end;
        }
    }

    // Pass 5: final geometry evaluation (port-anchored parallel offsets vs Floating refined cubic).
    let port_anchors: Vec<ParallelEdgeAnchor<'_>> = items
        .iter()
        .map(|it| ParallelEdgeAnchor {
            eff_from: it.eff_from,
            from_port: it.edge.from_port.as_str(),
            eff_to: it.eff_to,
            to_port: it.edge.to_port.as_str(),
            port_anchored: !it.is_floating,
            w0: it.w0,
            w1: it.w1,
        })
        .collect();
    let port_offsets_world = compute_parallel_edge_offsets(&port_anchors, 1.0);

    items
        .into_iter()
        .zip(port_offsets_world)
        .map(|(it, (off_world, nrm))| {
            let p0 = vp.world_to_screen(it.w0);
            let p1 = vp.world_to_screen(it.w1);
            let geom = if it.is_floating && it.edge.waypoints.is_empty() {
                let (c1_w, c2_w) = refine_bezier_detour(
                    it.w0,
                    it.w1,
                    &it.hit_obs,
                    it.detour.map(|(dir, s, _)| (dir, s)),
                    |d| build_floating_cps(it.w0, it.side0, it.w1, it.side1, 1.0, it.par_bow_world, d),
                );
                let c1_sc = vp.world_to_screen(c1_w);
                let c2_sc = vp.world_to_screen(c2_w);
                let points = eval_cubic(p0, c1_sc, c2_sc, p1, 32);
                let label_pos = eval_cubic_point(p0, c1_sc, c2_sc, p1, 0.5);
                let n1 = it.side1.normal();
                let end_tangent = normalize_or(
                    [p1[0] - c2_sc[0], p1[1] - c2_sc[1]],
                    [-n1[0], -n1[1]],
                );
                EdgePathGeometry {
                    points,
                    label_pos,
                    end_tangent,
                }
            } else if !it.is_floating && it.kind == EdgeType::Bezier && it.edge.waypoints.is_empty() {
                let par_bow_w = if off_world.abs() > 0.5 {
                    [nrm[0] * off_world, nrm[1] * off_world]
                } else {
                    [0.0, 0.0]
                };
                let (init_c1, init_c2) =
                    build_fixed_bezier_cps(it.w0, it.side0, it.w1, it.side1, par_bow_w, None);
                let chord_min_x = it.w0[0].min(it.w1[0]).min(init_c1[0]).min(init_c2[0]) - 40.0;
                let chord_min_y = it.w0[1].min(it.w1[1]).min(init_c1[1]).min(init_c2[1]) - 40.0;
                let chord_max_x = it.w0[0].max(it.w1[0]).max(init_c1[0]).max(init_c2[0]) + 40.0;
                let chord_max_y = it.w0[1].max(it.w1[1]).max(init_c1[1]).max(init_c2[1]) + 40.0;
                let sweep_aabb = [
                    chord_min_x,
                    chord_min_y,
                    chord_max_x - chord_min_x,
                    chord_max_y - chord_min_y,
                ];
                let mut hit_obs: Vec<[f32; 4]> = Vec::new();
                for &(oid, orect) in &obstacles {
                    if oid == it.eff_from || oid == it.eff_to {
                        continue;
                    }
                    if !super::model::rects_intersect(sweep_aabb, orect) {
                        continue;
                    }
                    const INTERIOR_STEPS: usize = 28;
                    let mut prev = eval_cubic_point(it.w0, init_c1, init_c2, it.w1, 0.15);
                    let mut hits = point_in_rect_inclusive(prev, orect);
                    if !hits {
                        for s in 1..=INTERIOR_STEPS {
                            let t = 0.15 + 0.70 * (s as f32 / INTERIOR_STEPS as f32);
                            let pt = eval_cubic_point(it.w0, init_c1, init_c2, it.w1, t);
                            if point_in_rect_inclusive(pt, orect)
                                || segment_intersects_rect(prev, pt, orect)
                            {
                                hits = true;
                                break;
                            }
                            prev = pt;
                        }
                    }
                    if hits {
                        hit_obs.push(orect);
                    }
                }
                if !hit_obs.is_empty()
                    && let Some((dir, shift_s, _)) = select_bezier_detour(
                        it.w0,
                        it.w1,
                        it.eff_from,
                        it.eff_to,
                        &hit_obs,
                        &obstacles,
                        |d| build_fixed_bezier_cps(it.w0, it.side0, it.w1, it.side1, par_bow_w, d),
                    )
                {
                    let (c1_w, c2_w) = refine_bezier_detour(
                        it.w0,
                        it.w1,
                        &hit_obs,
                        Some((dir, shift_s)),
                        |d| build_fixed_bezier_cps(it.w0, it.side0, it.w1, it.side1, par_bow_w, d),
                    );
                    let c1_sc = vp.world_to_screen(c1_w);
                    let c2_sc = vp.world_to_screen(c2_w);
                    let points = eval_cubic(p0, c1_sc, c2_sc, p1, 32);
                    let label_pos = eval_cubic_point(p0, c1_sc, c2_sc, p1, 0.5);
                    let n1 = it.side1.normal();
                    let end_tangent = normalize_or(
                        [p1[0] - c2_sc[0], p1[1] - c2_sc[1]],
                        [-n1[0], -n1[1]],
                    );
                    EdgePathGeometry {
                        points,
                        label_pos,
                        end_tangent,
                    }
                } else {
                    sample_edge_path_with_options(
                        it.kind,
                        p0,
                        it.side0,
                        p1,
                        it.side1,
                        vp.zoom,
                        off_world * vp.zoom,
                        nrm,
                        &[],
                    )
                }
            } else {
                let wp_screen: Vec<[f32; 2]> = it
                    .edge
                    .waypoints
                    .iter()
                    .map(|&wp| vp.world_to_screen(wp))
                    .collect();
                let (eff_off, eff_nrm) = if it.is_floating {
                    (0.0, [0.0, 1.0])
                } else {
                    (off_world * vp.zoom, nrm)
                };
                sample_edge_path_with_options(
                    it.kind,
                    p0,
                    it.side0,
                    p1,
                    it.side1,
                    vp.zoom,
                    eff_off,
                    eff_nrm,
                    &wp_screen,
                )
            };
            ResolvedDocumentEdge {
                edge_idx: it.edge_idx,
                is_floating: it.is_floating,
                p0,
                p1,
                geom,
            }
        })
        .collect()
}

/// Resolves and samples every visible edge path in `doc` using the exact same collapsed-group
/// redirection, Floating Edge separation, and obstacle-avoidance rules as the canvas renderer.
pub fn compute_document_edge_paths(
    doc: &GraphDocument,
    vp: GraphViewport,
    default_edge_type: EdgeType,
) -> Vec<(String, EdgePathGeometry)> {
    resolve_document_edges(doc, vp, default_edge_type)
        .into_iter()
        .map(|r| (doc.edges[r.edge_idx].id.clone(), r.geom))
        .collect()
}

/// Sampled polyline geometry, midpoint label coordinate, and incoming target tangent.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgePathGeometry {
    pub points: Vec<[f32; 2]>,
    pub label_pos: [f32; 2],
    pub end_tangent: [f32; 2],
}

impl EdgePathGeometry {
    /// Returns the axis-aligned bounding box `[x, y, w, h]` of this curve inflated by `pad`.
    pub fn aabb(&self, pad: f32) -> Option<[f32; 4]> {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for p in &self.points {
            if !p[0].is_finite() || !p[1].is_finite() {
                continue;
            }
            min_x = min_x.min(p[0]);
            min_y = min_y.min(p[1]);
            max_x = max_x.max(p[0]);
            max_y = max_y.max(p[1]);
        }
        min_x.is_finite().then_some([
            min_x - pad,
            min_y - pad,
            (max_x - min_x) + pad * 2.0,
            (max_y - min_y) + pad * 2.0,
        ])
    }
}

/// Evaluates a smooth horizontal cubic Bezier curve from `p0` to `p3`.
pub fn sample_cubic_bezier(p0: [f32; 2], p3: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let n = steps.max(6);
    let dx = ((p3[0] - p0[0]).abs() * 0.5).max(46.0);
    let p1 = [p0[0] + dx, p0[1]];
    let p2 = [p3[0] - dx, p3[1]];
    eval_cubic(p0, p1, p2, p3, n)
}

#[inline]
fn eval_cubic_point(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    t: f32,
) -> [f32; 2] {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    [
        uu * u * p0[0] + 3.0 * uu * t * p1[0] + 3.0 * u * tt * p2[0] + tt * t * p3[0],
        uu * u * p0[1] + 3.0 * uu * t * p1[1] + 3.0 * u * tt * p2[1] + tt * t * p3[1],
    ]
}

fn eval_cubic(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    steps: usize,
) -> Vec<[f32; 2]> {
    let n = steps.max(6);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        pts.push(eval_cubic_point(p0, p1, p2, p3, i as f32 / n as f32));
    }
    pts
}

#[inline]
fn inflate_rect(r: [f32; 4], pad: f32) -> [f32; 4] {
    [r[0] - pad, r[1] - pad, r[2] + pad * 2.0, r[3] + pad * 2.0]
}

#[inline]
fn point_in_rect_inclusive(p: [f32; 2], r: [f32; 4]) -> bool {
    p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3]
}

/// Slab segment-vs-AABB intersection check between `a..=b` and `rect` (`[x, y, w, h]`).
fn segment_intersects_rect(a: [f32; 2], b: [f32; 2], rect: [f32; 4]) -> bool {
    let min_x = rect[0];
    let min_y = rect[1];
    let max_x = rect[0] + rect[2];
    let max_y = rect[1] + rect[3];
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for (p, q) in [
        (-dx, a[0] - min_x),
        (dx, max_x - a[0]),
        (-dy, a[1] - min_y),
        (dy, max_y - a[1]),
    ] {
        if p.abs() <= 1e-6 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    t0 <= t1
}

#[inline]
fn side_tangent(side: HandlePosition) -> [f32; 2] {
    match side {
        HandlePosition::Top | HandlePosition::Bottom => [1.0, 0.0],
        HandlePosition::Left | HandlePosition::Right => [0.0, 1.0],
    }
}

fn face_safe_span(rect: [f32; 4], side: HandlePosition) -> (f32, f32) {
    let [x, y, w, h] = rect;
    match side {
        HandlePosition::Top | HandlePosition::Bottom => {
            let pad = (w * 0.14).clamp(12.0, 22.0).min(w * 0.45);
            (x + pad, (x + w - pad).max(x + pad))
        }
        HandlePosition::Left | HandlePosition::Right => {
            let pad = (h * 0.18).clamp(10.0, 20.0).min(h * 0.45);
            (y + pad, (y + h - pad).max(y + pad))
        }
    }
}

fn shift_anchor_on_face(pt: [f32; 2], rect: [f32; 4], side: HandlePosition, delta: f32) -> [f32; 2] {
    let (lo, hi) = face_safe_span(rect, side);
    match side {
        HandlePosition::Top | HandlePosition::Bottom => [(pt[0] + delta).clamp(lo, hi), pt[1]],
        HandlePosition::Left | HandlePosition::Right => [pt[0], (pt[1] + delta).clamp(lo, hi)],
    }
}

/// Control-offset calculation with curvature `0.25` and outward-normal floors so
/// adjacent or closely packed floating edges never fold backward into a node card.
#[inline]
fn calculate_control_offset(
    axial_dist: f32,
    chord: f32,
    adjacent_sides: bool,
    scale: f32,
) -> f32 {
    if axial_dist >= 0.0 {
        let factor = if adjacent_sides { 0.55 } else { 0.50 };
        let floor = (chord * if adjacent_sides { 0.20 } else { 0.25 })
            .min(24.0 * scale)
            .max(8.0 * scale);
        (axial_dist * factor).clamp(floor, 150.0 * scale)
    } else {
        (0.25 * 25.0 * (-axial_dist).sqrt() * scale.sqrt()).clamp(24.0 * scale, 150.0 * scale)
    }
}

/// Computes outward-normal cubic Bezier control points for a floating edge from `(p0, pos0)` to
/// `(p1, pos1)`.
fn floating_control_points(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    scale: f32,
) -> ([f32; 2], [f32; 2]) {
    let n0 = pos0.normal();
    let n1 = pos1.normal();
    let chord = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    let same_side = pos0 == pos1;
    let adjacent = (n0[0] * n1[0] + n0[1] * n1[1]).abs() < 0.5;
    let (d0, d1) = if same_side {
        let d = (chord * 0.35).clamp(28.0 * scale, 140.0 * scale);
        (d, d)
    } else {
        let axial0 = (p1[0] - p0[0]) * n0[0] + (p1[1] - p0[1]) * n0[1];
        let axial1 = (p0[0] - p1[0]) * n1[0] + (p0[1] - p1[1]) * n1[1];
        (
            calculate_control_offset(axial0, chord, adjacent, scale),
            calculate_control_offset(axial1, chord, adjacent, scale),
        )
    };
    (
        [p0[0] + n0[0] * d0, p0[1] + n0[1] * d0],
        [p1[0] + n1[0] * d1, p1[1] + n1[1] * d1],
    )
}

fn build_floating_cps(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    scale: f32,
    par_bow: [f32; 2],
    detour: Option<([f32; 2], f32)>,
) -> ([f32; 2], [f32; 2]) {
    let (mut c1, mut c2) = floating_control_points(p0, pos0, p1, pos1, scale);
    let n0 = pos0.normal();
    let n1 = pos1.normal();
    c1[0] += par_bow[0];
    c1[1] += par_bow[1];
    c2[0] += par_bow[0];
    c2[1] += par_bow[1];
    let mut min_out = 16.0 * scale;
    if let Some((dir, shift_s)) = detour {
        c1[0] += dir[0] * shift_s;
        c1[1] += dir[1] * shift_s;
        c2[0] += dir[0] * shift_s;
        c2[1] += dir[1] * shift_s;
        min_out = (0.45 * shift_s).max(20.0 * scale);
    }
    let out0 = (c1[0] - p0[0]) * n0[0] + (c1[1] - p0[1]) * n0[1];
    if out0 < min_out {
        let fix = min_out - out0;
        c1[0] += n0[0] * fix;
        c1[1] += n0[1] * fix;
    }
    let out1 = (c2[0] - p1[0]) * n1[0] + (c2[1] - p1[1]) * n1[1];
    if out1 < min_out {
        let fix = min_out - out1;
        c2[0] += n1[0] * fix;
        c2[1] += n1[1] * fix;
    }
    (c1, c2)
}

fn build_fixed_bezier_cps(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    par_bow: [f32; 2],
    detour: Option<([f32; 2], f32)>,
) -> ([f32; 2], [f32; 2]) {
    let n0 = pos0.normal();
    let n1 = pos1.normal();
    let dist = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    let handle_len = (dist * 0.45).clamp(32.0, 150.0);
    let mut c1 = [
        p0[0] + n0[0] * handle_len + par_bow[0],
        p0[1] + n0[1] * handle_len + par_bow[1],
    ];
    let mut c2 = [
        p1[0] + n1[0] * handle_len + par_bow[0],
        p1[1] + n1[1] * handle_len + par_bow[1],
    ];
    if let Some((dir, shift_s)) = detour {
        c1[0] += dir[0] * shift_s;
        c1[1] += dir[1] * shift_s;
        c2[0] += dir[0] * shift_s;
        c2[1] += dir[1] * shift_s;
        let min_out = (0.45 * shift_s).max(20.0);
        let out0 = (c1[0] - p0[0]) * n0[0] + (c1[1] - p0[1]) * n0[1];
        if out0 < min_out {
            let fix = min_out - out0;
            c1[0] += n0[0] * fix;
            c1[1] += n0[1] * fix;
        }
        let out1 = (c2[0] - p1[0]) * n1[0] + (c2[1] - p1[1]) * n1[1];
        if out1 < min_out {
            let fix = min_out - out1;
            c2[0] += n1[0] * fix;
            c2[1] += n1[1] * fix;
        }
    }
    (c1, c2)
}

fn select_bezier_detour(
    w0: [f32; 2],
    w1: [f32; 2],
    eff_from: &str,
    eff_to: &str,
    hit_obs: &[[f32; 4]],
    obstacles: &[(&str, [f32; 4])],
    build_cps: impl Fn(Option<([f32; 2], f32)>) -> ([f32; 2], [f32; 2]),
) -> Option<([f32; 2], f32, [f32; 2])> {
    let u = normalize_or([w1[0] - w0[0], w1[1] - w0[1]], [1.0, 0.0]);
    let perp = [-u[1], u[0]];
    let margin = if perp[0].abs() > perp[1].abs() {
        46.0_f32
    } else {
        34.0_f32
    };

    struct DetourCandidate {
        secondary_hits: usize,
        apex_needed: f32,
        preferred: bool,
        dir: [f32; 2],
        shift_s: f32,
        apex_pt: [f32; 2],
    }
    let mut best: Option<DetourCandidate> = None;
    for sign in [-1.0_f32, 1.0_f32] {
        let dir = [perp[0] * sign, perp[1] * sign];
        let mut max_proj = 0.0_f32;
        for r in hit_obs {
            for corner in [
                [r[0], r[1]],
                [r[0] + r[2], r[1]],
                [r[0], r[1] + r[3]],
                [r[0] + r[2], r[1] + r[3]],
            ] {
                let proj = (corner[0] - w0[0]) * dir[0] + (corner[1] - w0[1]) * dir[1];
                max_proj = max_proj.max(proj);
            }
        }
        let apex_needed = max_proj + margin;
        let shift_s = apex_needed / 0.75;
        let (trial_c1, trial_c2) = build_cps(Some((dir, shift_s)));
        let mut secondary_hits = 0usize;
        for &(oid, orect) in obstacles {
            if oid == eff_from || oid == eff_to {
                continue;
            }
            if hit_obs
                .iter()
                .any(|&h| (h[0] - orect[0]).abs() < 1e-3 && (h[1] - orect[1]).abs() < 1e-3)
            {
                continue;
            }
            let inf = inflate_rect(orect, 6.0);
            for s in 2..23usize {
                let t = s as f32 / 24.0;
                if point_in_rect_inclusive(eval_cubic_point(w0, trial_c1, trial_c2, w1, t), inf) {
                    secondary_hits += 1;
                    break;
                }
            }
        }
        // Deterministic preference when tied: above (-y) for horizontal chords, right (+x) for vertical chords.
        let preferred = if u[0].abs() >= u[1].abs() {
            dir[1] < 0.0
        } else {
            dir[0] > 0.0
        };
        let apex_pt = eval_cubic_point(w0, trial_c1, trial_c2, w1, 0.5);
        let better = match &best {
            None => true,
            Some(b) => {
                if secondary_hits != b.secondary_hits {
                    secondary_hits < b.secondary_hits
                } else if (apex_needed - b.apex_needed).abs() >= 2.0 {
                    apex_needed < b.apex_needed
                } else {
                    preferred && !b.preferred
                }
            }
        };
        if better {
            best = Some(DetourCandidate {
                secondary_hits,
                apex_needed,
                preferred,
                dir,
                shift_s,
                apex_pt,
            });
        }
    }
    best.map(|b| (b.dir, b.shift_s, b.apex_pt))
}

fn refine_bezier_detour(
    w0: [f32; 2],
    w1: [f32; 2],
    hit_obs: &[[f32; 4]],
    mut detour: Option<([f32; 2], f32)>,
    build_cps: impl Fn(Option<([f32; 2], f32)>) -> ([f32; 2], [f32; 2]),
) -> ([f32; 2], [f32; 2]) {
    let (mut c1_w, mut c2_w) = build_cps(detour);
    if let Some((dir, mut s)) = detour
        && !hit_obs.is_empty()
    {
        for _ in 0..2 {
            let mut collides = false;
            for &orect in hit_obs {
                let inf = inflate_rect(orect, 10.0);
                for step_i in 3..30usize {
                    let t = step_i as f32 / 32.0;
                    if point_in_rect_inclusive(eval_cubic_point(w0, c1_w, c2_w, w1, t), inf) {
                        collides = true;
                        break;
                    }
                }
                if collides {
                    break;
                }
            }
            if !collides {
                break;
            }
            s *= 1.25;
            detour = Some((dir, s));
            let updated = build_cps(detour);
            c1_w = updated.0;
            c2_w = updated.1;
        }
    }
    (c1_w, c2_w)
}

fn normalize_or(v: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len > 1e-4 {
        [v[0] / len, v[1] / len]
    } else {
        fallback
    }
}

/// Squared shortest distance from point `p` to line segment `a..=b`.
pub fn point_to_segment_dist_sq(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let denom = abx * abx + aby * aby;
    if denom <= 1e-6 {
        let dx = p[0] - a[0];
        let dy = p[1] - a[1];
        return dx * dx + dy * dy;
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / denom).clamp(0.0, 1.0);
    let qx = a[0] + abx * t;
    let qy = a[1] + aby * t;
    let dx = p[0] - qx;
    let dy = p[1] - qy;
    dx * dx + dy * dy
}

/// Shortest Euclidean distance from point `p` to a sampled polyline.
pub fn distance_to_polyline(p: [f32; 2], points: &[[f32; 2]]) -> f32 {
    if points.is_empty() {
        return f32::INFINITY;
    }
    if points.len() == 1 {
        return (p[0] - points[0][0]).hypot(p[1] - points[0][1]);
    }
    let mut best_sq = f32::INFINITY;
    for w in points.windows(2) {
        best_sq = best_sq.min(point_to_segment_dist_sq(p, w[0], w[1]));
    }
    best_sq.sqrt()
}

/// Samples position and unit tangent along a polyline at normalized arc-length fraction `frac`.
pub fn sample_polyline_at(points: &[[f32; 2]], frac: f32) -> ([f32; 2], [f32; 2]) {
    if points.is_empty() {
        return ([0.0, 0.0], [1.0, 0.0]);
    }
    if points.len() == 1 {
        return (points[0], [1.0, 0.0]);
    }
    let mut total = 0.0_f32;
    for w in points.windows(2) {
        total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
    }
    let target = total * frac.clamp(0.0, 1.0);
    let mut acc = 0.0_f32;
    for w in points.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let seg = dx.hypot(dy);
        if acc + seg >= target && seg > 1e-5 {
            let t = (target - acc) / seg;
            return ([w[0][0] + dx * t, w[0][1] + dy * t], [dx / seg, dy / seg]);
        }
        acc += seg;
    }
    let last = points[points.len() - 1];
    let prev = points[points.len() - 2];
    (last, normalize_or([last[0] - prev[0], last[1] - prev[1]], [1.0, 0.0]))
}

/// Finds the closest edge ID whose polyline passes within `radius_px` of `cursor`.
pub fn hit_test_edges_points(
    cursor: [f32; 2],
    candidates: &[(&str, &[[f32; 2]])],
    radius_px: f32,
) -> Option<String> {
    let mut best_d = radius_px;
    let mut best_id: Option<&str> = None;
    for &(eid, pts) in candidates {
        let d = distance_to_polyline(cursor, pts);
        if d <= best_d {
            best_d = d;
            best_id = Some(eid);
        }
    }
    best_id.map(str::to_owned)
}

/// Computes the exact midpoint along total polyline arc length.
pub fn sample_polyline_midpoint(points: &[[f32; 2]]) -> [f32; 2] {
    sample_polyline_at(points, 0.5).0
}

fn orthogonal_waypoints(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    zoom: f32,
) -> Vec<[f32; 2]> {
    let z = zoom.clamp(0.25, 2.5);
    let off = 22.0 * z;
    let n0 = pos0.normal();
    let n1 = pos1.normal();
    let s = [p0[0] + n0[0] * off, p0[1] + n0[1] * off];
    let e = [p1[0] + n1[0] * off, p1[1] + n1[1] * off];
    let horiz0 = n0[0].abs() > 0.5;
    let horiz1 = n1[0].abs() > 0.5;

    let mut pts = vec![p0, s];
    if horiz0 && horiz1 {
        let forward = if n0[0] > 0.0 {
            e[0] >= s[0]
        } else {
            e[0] <= s[0]
        };
        if forward {
            let mid_x = (s[0] + e[0]) * 0.5;
            pts.push([mid_x, s[1]]);
            pts.push([mid_x, e[1]]);
        } else {
            let mid_y = if (p1[1] - p0[1]).abs() > 12.0 * z {
                (s[1] + e[1]) * 0.5
            } else {
                s[1] - 44.0 * z
            };
            pts.push([s[0], mid_y]);
            pts.push([e[0], mid_y]);
        }
    } else if !horiz0 && !horiz1 {
        let forward = if n0[1] > 0.0 {
            e[1] >= s[1]
        } else {
            e[1] <= s[1]
        };
        if forward {
            let mid_y = (s[1] + e[1]) * 0.5;
            pts.push([s[0], mid_y]);
            pts.push([e[0], mid_y]);
        } else {
            let mid_x = if (p1[0] - p0[0]).abs() > 12.0 * z {
                (s[0] + e[0]) * 0.5
            } else {
                s[0] + 54.0 * z
            };
            pts.push([mid_x, s[1]]);
            pts.push([mid_x, e[1]]);
        }
    } else if horiz0 {
        pts.push([e[0], s[1]]);
    } else {
        pts.push([s[0], e[1]]);
    }
    pts.push(e);
    pts.push(p1);

    // Deduplicate consecutive near-identical points.
    let mut clean: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for p in pts {
        if clean
            .last()
            .is_none_or(|prev| (prev[0] - p[0]).hypot(prev[1] - p[1]) > 0.5)
        {
            clean.push(p);
        }
    }
    if clean.len() < 2 {
        clean = vec![p0, p1];
    }
    clean
}

fn fillet_polyline(waypoints: &[[f32; 2]], corner_radius: f32) -> Vec<[f32; 2]> {
    if waypoints.len() < 3 || corner_radius <= 0.5 {
        return waypoints.to_vec();
    }
    let mut out = Vec::with_capacity(waypoints.len() * 4);
    out.push(waypoints[0]);
    for i in 1..(waypoints.len() - 1) {
        let prev = waypoints[i - 1];
        let curr = waypoints[i];
        let next = waypoints[i + 1];
        let v_in = [curr[0] - prev[0], curr[1] - prev[1]];
        let v_out = [next[0] - curr[0], next[1] - curr[1]];
        let l_in = v_in[0].hypot(v_in[1]);
        let l_out = v_out[0].hypot(v_out[1]);
        if l_in < 1.0 || l_out < 1.0 {
            out.push(curr);
            continue;
        }
        let u_in = [v_in[0] / l_in, v_in[1] / l_in];
        let u_out = [v_out[0] / l_out, v_out[1] / l_out];
        // Skip nearly collinear joints.
        if (u_in[0] * u_out[0] + u_in[1] * u_out[1]) > 0.99 {
            out.push(curr);
            continue;
        }
        let r = corner_radius.min(l_in * 0.45).min(l_out * 0.45);
        let a = [curr[0] - u_in[0] * r, curr[1] - u_in[1] * r];
        let b = [curr[0] + u_out[0] * r, curr[1] + u_out[1] * r];
        out.push(a);
        const ARC_STEPS: usize = 5;
        for s in 1..=ARC_STEPS {
            let t = s as f32 / ARC_STEPS as f32;
            let u = 1.0 - t;
            out.push([
                u * u * a[0] + 2.0 * u * t * curr[0] + t * t * b[0],
                u * u * a[1] + 2.0 * u * t * curr[1] + t * t * b[1],
            ]);
        }
    }
    out.push(*waypoints.last().unwrap());
    out
}

/// Evaluates any of the 5 built-in edge types in screen space (with optional parallel
/// offset and user-defined waypoints).
pub fn sample_edge_path(
    kind: EdgeType,
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    zoom: f32,
) -> EdgePathGeometry {
    sample_edge_path_with_options(kind, p0, pos0, p1, pos1, zoom, 0.0, [0.0, 1.0], &[])
}

fn sanitize_rect(rect: [f32; 4]) -> [f32; 4] {
    let x = if rect[0].is_finite() { rect[0] } else { 0.0 };
    let y = if rect[1].is_finite() { rect[1] } else { 0.0 };
    let w = if rect[2].is_finite() {
        rect[2].max(2.0)
    } else {
        2.0
    };
    let h = if rect[3].is_finite() {
        rect[3].max(2.0)
    } else {
        2.0
    };
    [x, y, w, h]
}

fn slab_ray_rect(rect: [f32; 4], dir: [f32; 2]) -> ([f32; 2], HandlePosition) {
    let [x, y, w, h] = rect;
    let hw = w * 0.5;
    let hh = h * 0.5;
    let cx = x + hw;
    let cy = y + hh;
    let dx = dir[0];
    let dy = dir[1];
    let tx = if dx.abs() > 1e-6 {
        hw / dx.abs()
    } else {
        f32::INFINITY
    };
    let ty = if dy.abs() > 1e-6 {
        hh / dy.abs()
    } else {
        f32::INFINITY
    };
    let pad = (w.min(h) * 0.12).clamp(4.0, 10.0).min(w.min(h) * 0.45);
    if tx <= ty {
        let hit_y = (cy + dy * tx).clamp(y + pad, y + h - pad);
        if dx >= 0.0 {
            ([x + w, hit_y], HandlePosition::Right)
        } else {
            ([x, hit_y], HandlePosition::Left)
        }
    } else {
        let hit_x = (cx + dx * ty).clamp(x + pad, x + w - pad);
        if dy >= 0.0 {
            ([hit_x, y + h], HandlePosition::Bottom)
        } else {
            ([hit_x, y], HandlePosition::Top)
        }
    }
}

/// Computes dynamic border-to-border floating edge anchor
/// coordinates and hit sides using exact slab ray-rectangle intersection along center rays, with
/// a finite non-NaN fallback for overlapping or coincident rectangles.
pub fn compute_floating_edge_params(
    source_rect: [f32; 4],
    target_rect: [f32; 4],
) -> FloatingEdgeParams {
    let sr = sanitize_rect(source_rect);
    let tr = sanitize_rect(target_rect);
    let sc = [sr[0] + sr[2] * 0.5, sr[1] + sr[3] * 0.5];
    let dc = [tr[0] + tr[2] * 0.5, tr[1] + tr[3] * 0.5];
    let dir = [dc[0] - sc[0], dc[1] - sc[1]];
    let dist = dir[0].hypot(dir[1]);
    if !dist.is_finite() || dist < 1e-3 {
        return FloatingEdgeParams {
            sx: sr[0] + sr[2],
            sy: sc[1],
            tx: tr[0],
            ty: dc[1],
            source_side: HandlePosition::Right,
            target_side: HandlePosition::Left,
        };
    }
    let (sp, source_side) = slab_ray_rect(sr, dir);
    let (tp, target_side) = slab_ray_rect(tr, [-dir[0], -dir[1]]);
    FloatingEdgeParams {
        sx: sp[0],
        sy: sp[1],
        tx: tp[0],
        ty: tp[1],
        source_side,
        target_side,
    }
}

/// Computes dynamic border-to-border floating endpoints between two rectangles along the line
/// connecting their centers (`EdgeType::Floating`).
pub fn compute_floating_endpoints(
    src_rect: [f32; 4],
    dst_rect: [f32; 4],
) -> ([f32; 2], HandlePosition, [f32; 2], HandlePosition) {
    let p = compute_floating_edge_params(src_rect, dst_rect);
    ([p.sx, p.sy], p.source_side, [p.tx, p.ty], p.target_side)
}

fn eval_quad(p0: [f32; 2], c: [f32; 2], p2: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let n = steps.max(6);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        pts.push([
            u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p2[0],
            u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p2[1],
        ]);
    }
    pts
}

fn orthogonal_through_waypoints(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    waypoints: &[[f32; 2]],
    zoom: f32,
) -> Vec<[f32; 2]> {
    let mut ctrl = Vec::with_capacity(waypoints.len() + 2);
    ctrl.push(p0);
    ctrl.extend_from_slice(waypoints);
    ctrl.push(p1);
    let mut out = Vec::with_capacity(ctrl.len() * 4);
    for i in 0..(ctrl.len() - 1) {
        let a = ctrl[i];
        let b = ctrl[i + 1];
        let sa = if i == 0 {
            pos0
        } else if (b[0] - a[0]).abs() >= (b[1] - a[1]).abs() {
            if b[0] >= a[0] {
                HandlePosition::Right
            } else {
                HandlePosition::Left
            }
        } else if b[1] >= a[1] {
            HandlePosition::Bottom
        } else {
            HandlePosition::Top
        };
        let sb = if i + 1 == ctrl.len() - 1 {
            pos1
        } else {
            sa.opposite()
        };
        let seg = orthogonal_waypoints(a, sa, b, sb, zoom);
        if out.is_empty() {
            out.extend(seg);
        } else {
            out.extend(seg.into_iter().skip(1));
        }
    }
    out
}

fn smooth_bezier_through_waypoints(
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    waypoints: &[[f32; 2]],
    zoom: f32,
) -> Vec<[f32; 2]> {
    let z = zoom.clamp(0.25, 2.5);
    let mut ctrl = Vec::with_capacity(waypoints.len() + 2);
    ctrl.push(p0);
    ctrl.extend_from_slice(waypoints);
    ctrl.push(p1);
    let n = ctrl.len();
    let mut out = Vec::with_capacity((n - 1) * 14 + 1);
    let n0 = pos0.normal();
    let n1 = pos1.normal();
    for i in 0..(n - 1) {
        let a = ctrl[i];
        let b = ctrl[i + 1];
        let seg_len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let handle = (seg_len * 0.35).clamp(18.0 * z, 120.0 * z);
        let c1 = if i == 0 {
            [a[0] + n0[0] * handle, a[1] + n0[1] * handle]
        } else {
            let prev = ctrl[i - 1];
            [a[0] + (b[0] - prev[0]) * 0.2, a[1] + (b[1] - prev[1]) * 0.2]
        };
        let c2 = if i + 1 == n - 1 {
            [b[0] + n1[0] * handle, b[1] + n1[1] * handle]
        } else {
            let next = ctrl[i + 2];
            [b[0] - (next[0] - a[0]) * 0.2, b[1] - (next[1] - a[1]) * 0.2]
        };
        let seg = eval_cubic(a, c1, c2, b, 14);
        if out.is_empty() {
            out.extend(seg);
        } else {
            out.extend(seg.into_iter().skip(1));
        }
    }
    out
}

/// Evaluates any built-in edge type with optional multi-edge perpendicular offset and waypoints.
#[allow(clippy::too_many_arguments)]
pub fn sample_edge_path_with_options(
    kind: EdgeType,
    p0: [f32; 2],
    pos0: HandlePosition,
    p1: [f32; 2],
    pos1: HandlePosition,
    zoom: f32,
    parallel_offset_px: f32,
    parallel_normal: [f32; 2],
    waypoints_screen: &[[f32; 2]],
) -> EdgePathGeometry {
    let z = zoom.clamp(0.25, 2.5);
    let has_wp = !waypoints_screen.is_empty();
    let has_par = parallel_offset_px.abs() > 0.5;
    let pn = normalize_or(parallel_normal, [0.0, 1.0]);

    let mut analytic_label_pos: Option<[f32; 2]> = None;
    let mut analytic_end_tangent: Option<[f32; 2]> = None;
    let points = if has_wp {
        match kind {
            EdgeType::Straight => {
                let mut pts = Vec::with_capacity(waypoints_screen.len() + 2);
                pts.push(p0);
                pts.extend_from_slice(waypoints_screen);
                pts.push(p1);
                pts
            }
            EdgeType::Step => orthogonal_through_waypoints(p0, pos0, p1, pos1, waypoints_screen, z),
            EdgeType::SmoothStep => {
                let wp = orthogonal_through_waypoints(p0, pos0, p1, pos1, waypoints_screen, z);
                fillet_polyline(&wp, 8.5 * z)
            }
            EdgeType::Bezier | EdgeType::Floating => {
                smooth_bezier_through_waypoints(p0, pos0, p1, pos1, waypoints_screen, z)
            }
        }
    } else {
        match kind {
            EdgeType::Floating => {
                let par_bow = if has_par {
                    [pn[0] * parallel_offset_px, pn[1] * parallel_offset_px]
                } else {
                    [0.0, 0.0]
                };
                let (c1, c2) = build_floating_cps(p0, pos0, p1, pos1, z, par_bow, None);
                let n1 = pos1.normal();
                analytic_label_pos = Some(eval_cubic_point(p0, c1, c2, p1, 0.5));
                analytic_end_tangent = Some(normalize_or(
                    [p1[0] - c2[0], p1[1] - c2[1]],
                    [-n1[0], -n1[1]],
                ));
                eval_cubic(p0, c1, c2, p1, 32)
            }
            EdgeType::Bezier => {
                let n0 = pos0.normal();
                let n1 = pos1.normal();
                let dist = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
                let handle_len = (dist * 0.45).clamp(32.0 * z, 150.0 * z);
                let mut c1 = [p0[0] + n0[0] * handle_len, p0[1] + n0[1] * handle_len];
                let mut c2 = [p1[0] + n1[0] * handle_len, p1[1] + n1[1] * handle_len];
                if has_par {
                    c1[0] += pn[0] * parallel_offset_px;
                    c1[1] += pn[1] * parallel_offset_px;
                    c2[0] += pn[0] * parallel_offset_px;
                    c2[1] += pn[1] * parallel_offset_px;
                }
                eval_cubic(p0, c1, c2, p1, 28)
            }
            EdgeType::Straight => {
                if has_par {
                    let mid = [
                        (p0[0] + p1[0]) * 0.5 + pn[0] * parallel_offset_px,
                        (p0[1] + p1[1]) * 0.5 + pn[1] * parallel_offset_px,
                    ];
                    eval_quad(p0, mid, p1, 20)
                } else {
                    vec![p0, p1]
                }
            }
            EdgeType::Step | EdgeType::SmoothStep => {
                let mut wp = orthogonal_waypoints(p0, pos0, p1, pos1, z);
                if has_par && wp.len() >= 4 {
                    let mid_end = wp.len() - 2;
                    for pt in &mut wp[2..mid_end] {
                        pt[0] += pn[0] * parallel_offset_px * 0.7;
                        pt[1] += pn[1] * parallel_offset_px * 0.7;
                    }
                }
                if kind == EdgeType::SmoothStep {
                    fillet_polyline(&wp, 8.5 * z)
                } else {
                    wp
                }
            }
        }
    };
    let end_tangent = analytic_end_tangent.unwrap_or_else(|| {
        if points.len() >= 2 {
            let last = points[points.len() - 1];
            let prev = points[points.len() - 2];
            normalize_or(
                [last[0] - prev[0], last[1] - prev[1]],
                pos1.normal().map(|v| -v),
            )
        } else {
            pos1.normal().map(|v| -v)
        }
    });
    let label_pos = analytic_label_pos.unwrap_or_else(|| {
        if has_wp || has_par {
            sample_polyline_midpoint(&points)
        } else {
            match kind {
                EdgeType::Bezier | EdgeType::Floating => points[points.len() / 2],
                EdgeType::Straight => [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5],
                EdgeType::Step | EdgeType::SmoothStep => sample_polyline_midpoint(&points),
            }
        }
    });
    EdgePathGeometry {
        points,
        label_pos,
        end_tangent,
    }
}

/// Computes the insertion index inside `waypoints` for a newly added control point clicked at
/// `click_screen`, preserving monotonic segment order along `[p0, ..waypoints, p1]`.
pub fn insert_waypoint_index(
    waypoints_screen: &[[f32; 2]],
    p0: [f32; 2],
    p1: [f32; 2],
    click_screen: [f32; 2],
) -> usize {
    let mut ctrl = Vec::with_capacity(waypoints_screen.len() + 2);
    ctrl.push(p0);
    ctrl.extend_from_slice(waypoints_screen);
    ctrl.push(p1);
    let mut best_i = 0usize;
    let mut best_d = f32::INFINITY;
    for i in 0..(ctrl.len() - 1) {
        let d = point_to_segment_dist_sq(click_screen, ctrl[i], ctrl[i + 1]);
        if d < best_d {
            best_d = d;
            best_i = i;
        }
    }
    best_i
}

/// Arc-length polyline trim that walks backward from the target endpoint without ever folding
/// a short final segment backward into a 180° hairpin.
fn trim_polyline_end(points: &[[f32; 2]], trim_dist: f32) -> Vec<[f32; 2]> {
    if points.len() < 2 || trim_dist <= 0.0 {
        return points.to_vec();
    }
    let mut remaining = trim_dist;
    let mut end_idx = points.len() - 1;
    while end_idx >= 1 {
        let a = points[end_idx - 1];
        let b = points[end_idx];
        let seg = (b[0] - a[0]).hypot(b[1] - a[1]);
        if seg > remaining && seg > 1e-4 {
            let t = 1.0 - remaining / seg;
            let mut out = points[..end_idx].to_vec();
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            return out;
        }
        remaining -= seg;
        end_idx -= 1;
    }
    vec![points[0], points[0]]
}

/// Renders one edge (selection/hover halo, solid or animated dashed stroke, arrowhead marker,
/// and optional glowing pulse dot sharing the exact sampled curve geometry).
#[allow(clippy::too_many_arguments)]
pub fn paint_edge_into_shape(
    shape: Shape,
    geom: &EdgePathGeometry,
    color: Color,
    stroke_w: f32,
    is_selected: bool,
    is_hovered: bool,
    is_dimmed: bool,
    marker: MarkerType,
    animated: bool,
    dash_phase: f32,
    zoom: f32,
) -> Shape {
    paint_edge_into_shape_ex(
        shape,
        geom,
        color,
        stroke_w,
        is_selected,
        is_hovered,
        is_dimmed,
        marker,
        animated,
        dash_phase,
        zoom,
        false,
        -1.0,
    )
}

/// Extended edge painter supporting border-kissing `EdgeType::Floating` arrowheads driven
/// strictly by analytical `geom.end_tangent` and optional animated pulse dot along `geom.points`.
#[allow(clippy::too_many_arguments)]
pub fn paint_edge_into_shape_ex(
    mut shape: Shape,
    geom: &EdgePathGeometry,
    color: Color,
    stroke_w: f32,
    is_selected: bool,
    is_hovered: bool,
    is_dimmed: bool,
    marker: MarkerType,
    animated: bool,
    dash_phase: f32,
    zoom: f32,
    is_floating: bool,
    pulse_t: f32,
) -> Shape {
    if geom.points.len() < 2 {
        return shape;
    }
    let z = zoom.clamp(0.25, 2.5);
    let eff_color = if is_dimmed { color.alpha(0.28) } else { color };
    let base_w = if is_selected {
        stroke_w.max(3.0)
    } else if is_hovered {
        stroke_w.max(2.7)
    } else {
        stroke_w
    };
    let eff_stroke = (base_w * z).max(EDGE_STROKE_MIN_PX);
    let handle_r = (HANDLE_DOT_SIZE * z).max(3.0) * 0.5;
    let handle_pull = if is_floating {
        1.5 * z
    } else if marker == MarkerType::None {
        handle_r * 0.9
    } else {
        handle_r
    };
    let sz = (6.2 * z).max(2.8);
    let last = geom.points[geom.points.len() - 1];
    let prev = geom.points[geom.points.len() - 2];
    let fallback_dir = normalize_or([last[0] - prev[0], last[1] - prev[1]], [1.0, 0.0]);
    let dir = normalize_or(geom.end_tangent, fallback_dir);
    let tip = [last[0] - dir[0] * handle_pull, last[1] - dir[1] * handle_pull];
    let stroke_trim = if marker == MarkerType::ArrowClosed {
        handle_pull + sz * 0.96
    } else {
        handle_pull
    };
    let line_pts = trim_polyline_end(&geom.points, stroke_trim);

    if is_selected {
        shape = shape.stroke(line_pts.clone(), eff_stroke + 5.8 * z, eff_color.alpha(0.32));
    } else if is_hovered {
        shape = shape.stroke(line_pts.clone(), eff_stroke + 4.4 * z, eff_color.alpha(0.24));
    }

    if animated {
        let dash_on = (6.0 * z).max(2.5);
        let dash_off = (5.0 * z).max(2.0);
        let dash_scale = (dash_on + dash_off) / 11.0;
        let style = StrokeStyle::new()
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round)
            .with_dash_array([dash_on, dash_off])
            .with_dash_offset(-(dash_phase * dash_scale));
        shape = shape.stroke_styled(line_pts, false, eff_stroke, style, eff_color);
    } else {
        shape = shape.stroke(line_pts, eff_stroke, eff_color);
    }

    if animated && pulse_t.is_finite() && pulse_t >= 0.0 {
        let (pt, _) = sample_polyline_at(&geom.points, pulse_t.clamp(0.0, 1.0));
        let outer_r = (5.5 * z).max(3.2);
        let core_r = (2.8 * z).max(1.6);
        shape = shape.rounded_rect(
            [pt[0] - outer_r, pt[1] - outer_r, outer_r * 2.0, outer_r * 2.0],
            outer_r,
            eff_color.alpha(0.32),
        );
        shape = shape.rounded_rect(
            [pt[0] - core_r, pt[1] - core_r, core_r * 2.0, core_r * 2.0],
            core_r,
            eff_color,
        );
    }

    let nx = -dir[1];
    let ny = dir[0];
    match marker {
        MarkerType::ArrowClosed => {
            let p_l = [
                tip[0] - dir[0] * sz * 1.45 + nx * sz * 0.7,
                tip[1] - dir[1] * sz * 1.45 + ny * sz * 0.7,
            ];
            let p_r = [
                tip[0] - dir[0] * sz * 1.45 - nx * sz * 0.7,
                tip[1] - dir[1] * sz * 1.45 - ny * sz * 0.7,
            ];
            shape = shape.fill(vec![tip, p_l, p_r], eff_color);
        }
        MarkerType::Arrow => {
            let p_l = [
                tip[0] - dir[0] * sz * 1.3 + nx * sz * 0.65,
                tip[1] - dir[1] * sz * 1.3 + ny * sz * 0.65,
            ];
            let p_r = [
                tip[0] - dir[0] * sz * 1.3 - nx * sz * 0.65,
                tip[1] - dir[1] * sz * 1.3 - ny * sz * 0.65,
            ];
            shape = shape.stroke_with(
                vec![p_l, tip, p_r],
                false,
                eff_stroke,
                LineCap::Round,
                eff_color,
            );
        }
        MarkerType::None => {}
    }
    shape
}

/// Draws the interactive dashed rubber-band `ConnectionLine` preview during handle drags.
pub fn paint_connection_line(
    mut shape: Shape,
    start_screen: [f32; 2],
    end_screen: [f32; 2],
    pos0: HandlePosition,
    pos1: HandlePosition,
    color: Color,
    zoom: f32,
) -> Shape {
    let z = zoom.clamp(0.25, 2.5);
    let geom = sample_edge_path(EdgeType::Bezier, start_screen, pos0, end_screen, pos1, z);
    let style = StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round)
        .with_dash_array([(5.0 * z).max(2.0), (4.0 * z).max(1.8)]);
    shape = shape.stroke_styled(
        geom.points,
        false,
        (2.2 * z).max(EDGE_STROKE_MIN_PX),
        style,
        color,
    );
    // Crisp target indicator dot at cursor/snapped handle.
    let d = (9.0 * z).max(4.0);
    let r = d * 0.5;
    shape = shape.rounded_rect(
        [end_screen[0] - r, end_screen[1] - r, d, d],
        r,
        color,
    );
    shape
}
