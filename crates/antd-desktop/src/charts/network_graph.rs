//! General many-to-many relationship graph ([`NetworkGraph`]) aligned with
//! `@ant-design/graphs` `NetworkGraph` / `Graph`.
//!
//! Supports cycles, community groups with soft halos & interactive legend filtering,
//! directed/undirected weighted edges, curved parallel edges, self-loops, unknown-endpoint
//! safety, and three deterministic pure-Rust layouts:
//! - [`NetworkLayout::ForceDirected`] — seeded Fruchterman-Reingold (fixed iterations, zero
//!   `thread_local!`, zero RNG crate dependency, zero continuous animation)
//! - [`NetworkLayout::Circular`] — equidistant true-circle ordering grouped by community
//! - [`NetworkLayout::Radial`] — BFS concentric rings centered on selected or highest-degree hub
//!
//! Interactive features: shared [`graph_chrome`] monochrome SVG toolbar, inline search with
//! match counter & auto-center jump, real-time interactive minimap, wheel zoom, drag pan AND
//! **live interactive node dragging** (re-routing straight/curved/self-loop edges with `Escape`
//! rollback), **1-hop / 2-hop neighborhood highlight toggle**, **Tarjan bridge edge dashed
//! highlight + legend badge**, bridge-aware collapse/expand of non-bridge neighbors, docked
//! opaque detail side card with in/out neighbor navigation, node/edge hover tooltips, and strict
//! `0-FPS` idle.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    StrokeStyle, TextStyle, TxHandler, WheelEvent, WheelHandler, canvas_with, col, el, row, text,
};

use super::common::{
    ChartTooltipRow, build_chip_button, paint_disc, paint_ring_stroke,
};
use super::graph_chrome::{
    GraphMinimapSpec, GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState,
    MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg, MinimapNodeBox, apply_graph_node_motion,
    blend_opaque, build_graph_minimap, build_graph_toolbar, center_on_node, clamp_pan,
    collect_match_ids, compute_graph_active_neighbors, compute_visible_world_rect,
    graph_chain_opacity, sanitize_zoom, sync_graph_camera_transition, zoom_around_center,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, chart_tooltip_surface,
    ensure_chart_aa_contrast, format_chart_number,
};

const DEFAULT_SEED: u64 = 0x414E_5444_4752_4150;
const DEFAULT_ITERATIONS: usize = 140;
const PARALLEL_SPREAD: f32 = 22.0;

/// Deterministic layout algorithm for [`NetworkGraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NetworkLayout {
    /// Deterministic seeded Fruchterman-Reingold force-directed layout.
    #[default]
    ForceDirected,
    /// Equidistant true-circle layout sorted by community group.
    Circular,
    /// BFS concentric-ring radial layout anchored at selected or hub node.
    Radial,
}

/// Neighborhood expansion depth when highlighting a focused node in [`NetworkGraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NeighborhoodHops {
    #[default]
    One,
    Two,
}

impl NeighborhoodHops {
    pub const fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }
}

/// Semantic sub-parts exposed by [`NetworkGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetworkGraphPart {
    Root,
    Header,
    Canvas,
    Legend,
    DetailCard,
    Tooltip,
}

/// Vertex definition for [`NetworkGraph`].
#[derive(Clone, Debug)]
pub struct NetworkNode {
    pub id: String,
    pub label: String,
    pub group: Option<String>,
    pub weight: f64,
    pub metrics: Vec<(String, String)>,
    pub color: Option<Color>,
}

impl NetworkNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            group: None,
            weight: 1.0,
            metrics: Vec::new(),
            color: None,
        }
    }

    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn weight(mut self, weight: f64) -> Self {
        self.weight = if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            1.0
        };
        self
    }

    pub fn metric(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metrics.push((key.into(), value.into()));
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Edge definition for [`NetworkGraph`] (supports directed/undirected, parallel, self-loops).
#[derive(Clone, Debug)]
pub struct NetworkEdge {
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub weight: f64,
    pub directed: bool,
    pub color: Option<Color>,
}

impl NetworkEdge {
    pub fn new(source: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            label: None,
            weight: 1.0,
            directed: true,
            color: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn weight(mut self, weight: f64) -> Self {
        self.weight = if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            1.0
        };
        self
    }

    pub fn directed(mut self, directed: bool) -> Self {
        self.directed = directed;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

#[derive(Clone, Debug)]
struct NetworkUiState {
    layout_override: Option<NetworkLayout>,
    selected_id: Option<String>,
    hover_node: Option<usize>,
    hover_edge: Option<usize>,
    hover_pos: [f32; 2],
    hidden_groups: HashSet<String>,
    collapsed_neighbors_of: HashSet<String>,
    node_offsets: HashMap<String, [f32; 2]>,
    hops_override: Option<NeighborhoodHops>,
    bridge_override: Option<bool>,
    is_dragging: bool,
    vp: GraphViewportState,
}

impl Default for NetworkUiState {
    fn default() -> Self {
        Self {
            layout_override: None,
            selected_id: None,
            hover_node: None,
            hover_edge: None,
            hover_pos: [0.0, 0.0],
            hidden_groups: HashSet::new(),
            collapsed_neighbors_of: HashSet::new(),
            node_offsets: HashMap::new(),
            hops_override: None,
            bridge_override: None,
            is_dragging: false,
            vp: GraphViewportState::default(),
        }
    }
}

/// Pure-Rust SplitMix64 deterministic PRNG (zero external crate, zero `thread_local!`).
#[derive(Clone, Debug)]
struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { DEFAULT_SEED } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        bits as f32 / (1u32 << 24) as f32
    }
}

#[derive(Clone, Debug)]
struct NormNode {
    idx: usize,
    id: String,
    label: String,
    group_key: String,
    group_idx: usize,
    weight: f64,
    metrics: Vec<(String, String)>,
    explicit_color: Option<Color>,
    radius: f32,
    pos: [f32; 2],
    layer: usize,
}

#[derive(Clone, Debug)]
struct NormEdge {
    idx: usize,
    src: usize,
    tgt: usize,
    label: Option<String>,
    weight: f64,
    directed: bool,
    explicit_color: Option<Color>,
    curve_offset: f32,
    is_self_loop: bool,
    is_bridge: bool,
}

#[derive(Clone, Debug)]
struct ComputedNetwork {
    layout: NetworkLayout,
    nodes: Vec<NormNode>,
    edges: Vec<NormEdge>,
    groups: Vec<String>,
    visible_nodes: Vec<bool>,
    hidden_by_collapse: HashSet<usize>,
    in_degree: Vec<usize>,
    out_degree: Vec<usize>,
    total_degree: Vec<usize>,
    bridge_count: usize,
    radial_center: [f32; 2],
    radial_ring_radii: Vec<f32>,
    community_halos: Vec<(usize, [f32; 2], f32)>,
}

/// Applies canonical per-node drag offsets safely (ignoring non-finite offsets).
pub fn apply_node_drag_offset(base: [f32; 2], start_offset: [f32; 2], drag_delta: [f32; 2], zoom: f32) -> [f32; 2] {
    let z = if zoom.is_finite() && zoom > 1e-4 { zoom } else { 1.0 };
    let ox = if start_offset[0].is_finite() { start_offset[0] } else { 0.0 };
    let oy = if start_offset[1].is_finite() { start_offset[1] } else { 0.0 };
    let dx = if drag_delta[0].is_finite() { drag_delta[0] / z } else { 0.0 };
    let dy = if drag_delta[1].is_finite() { drag_delta[1] / z } else { 0.0 };
    let _ = base;
    [
        (ox + dx).clamp(-2000.0, 2000.0),
        (oy + dy).clamp(-2000.0, 2000.0),
    ]
}

/// Computes BFS hop distances from `start` up to `max_hops` over visible undirected edges.
fn compute_hop_distances(
    edges: &[NormEdge],
    visible_nodes: &[bool],
    start: usize,
    max_hops: usize,
) -> HashMap<usize, usize> {
    let mut dist = HashMap::new();
    if start >= visible_nodes.len() || !visible_nodes[start] {
        return dist;
    }
    dist.insert(start, 0);
    let mut q = VecDeque::new();
    q.push_back((start, 0usize));
    while let Some((u, d)) = q.pop_front() {
        if d >= max_hops {
            continue;
        }
        for e in edges {
            if e.is_self_loop || !visible_nodes[e.src] || !visible_nodes[e.tgt] {
                continue;
            }
            let nb = if e.src == u {
                Some(e.tgt)
            } else if e.tgt == u {
                Some(e.src)
            } else {
                None
            };
            if let Some(v) = nb
                && !dist.contains_key(&v)
            {
                dist.insert(v, d + 1);
                q.push_back((v, d + 1));
            }
        }
    }
    dist
}

/// Identifies bridge edges on an undirected multigraph using Tarjan's DFS algorithm.
fn compute_tarjan_bridges(n: usize, edges: &[(usize, usize)]) -> Vec<bool> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, &(u, v)) in edges.iter().enumerate() {
        if u != v && u < n && v < n {
            adj[u].push((v, ei));
            adj[v].push((u, ei));
        }
    }

    let mut disc = vec![usize::MAX; n];
    let mut low = vec![0usize; n];
    let mut is_bridge = vec![false; edges.len()];
    let mut timer = 0usize;

    struct Frame {
        u: usize,
        parent_edge: Option<usize>,
        next_pos: usize,
    }

    for start in 0..n {
        if disc[start] != usize::MAX {
            continue;
        }
        disc[start] = timer;
        low[start] = timer;
        timer += 1;
        let mut stack = vec![Frame {
            u: start,
            parent_edge: None,
            next_pos: 0,
        }];

        while let Some(top) = stack.last_mut() {
            let u = top.u;
            if top.next_pos < adj[u].len() {
                let (v, ei) = adj[u][top.next_pos];
                top.next_pos += 1;
                if Some(ei) == top.parent_edge {
                    continue;
                }
                if disc[v] == usize::MAX {
                    disc[v] = timer;
                    low[v] = timer;
                    timer += 1;
                    stack.push(Frame {
                        u: v,
                        parent_edge: Some(ei),
                        next_pos: 0,
                    });
                } else {
                    low[u] = low[u].min(disc[v]);
                }
            } else {
                let finished = stack.pop().unwrap();
                if let Some(pe) = finished.parent_edge
                    && let Some(parent) = stack.last_mut()
                {
                    let pu = parent.u;
                    low[pu] = low[pu].min(low[finished.u]);
                    if low[finished.u] > disc[pu] {
                        is_bridge[pe] = true;
                    }
                }
            }
        }
    }

    is_bridge
}

fn recompute_halos(nodes: &[NormNode], visible_nodes: &[bool], group_count: usize, _cw: f32, _ch: f32) -> Vec<(usize, [f32; 2], f32)> {
    let mut halos = Vec::new();
    for gidx in 0..group_count {
        let members: Vec<&NormNode> = nodes
            .iter()
            .filter(|nd| nd.group_idx == gidx && visible_nodes[nd.idx])
            .collect();
        if members.len() >= 2 {
            let cx_g = members.iter().map(|m| m.pos[0]).sum::<f32>() / members.len() as f32;
            let cy_g = members.iter().map(|m| m.pos[1]).sum::<f32>() / members.len() as f32;
            let max_d = members
                .iter()
                .map(|m| (m.pos[0] - cx_g).hypot(m.pos[1] - cy_g) + m.radius + 14.0)
                .fold(0.0_f32, f32::max);
            if max_d.is_finite() {
                halos.push((gidx, [cx_g, cy_g], max_d.min(2000.0)));
            }
        }
    }
    halos
}

fn apply_offsets_and_recompute_halos(
    net: &mut ComputedNetwork,
    offsets: &HashMap<String, [f32; 2]>,
    cw: f32,
    ch: f32,
) {
    if !offsets.is_empty() {
        for nd in &mut net.nodes {
            if let Some(&off) = offsets.get(&nd.id)
                && off[0].is_finite()
                && off[1].is_finite()
            {
                nd.pos[0] += off[0];
                nd.pos[1] += off[1];
            }
        }
        if net.layout == NetworkLayout::ForceDirected {
            net.community_halos =
                recompute_halos(&net.nodes, &net.visible_nodes, net.groups.len(), cw, ch);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_computed_network(
    raw_nodes: &[NetworkNode],
    raw_edges: &[NetworkEdge],
    layout: NetworkLayout,
    seed: u64,
    iterations: usize,
    anchor_selected: Option<&str>,
    hidden_groups: &HashSet<String>,
    collapsed_neighbors_of: &HashSet<String>,
    cw: f32,
    ch: f32,
) -> ComputedNetwork {
    let mut id_to_idx: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<String> = Vec::new();
    let mut group_map: HashMap<String, usize> = HashMap::new();
    let mut nodes: Vec<NormNode> = Vec::new();

    let default_group = "default".to_owned();
    for rn in raw_nodes {
        if id_to_idx.contains_key(&rn.id) {
            continue;
        }
        let gname = rn
            .group
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&default_group)
            .to_owned();
        let gidx = match group_map.get(&gname) {
            Some(&i) => i,
            None => {
                let i = groups.len();
                groups.push(gname.clone());
                group_map.insert(gname.clone(), i);
                i
            }
        };
        let w = if rn.weight.is_finite() && rn.weight > 0.0 {
            rn.weight
        } else {
            1.0
        };
        let idx = nodes.len();
        id_to_idx.insert(rn.id.clone(), idx);
        nodes.push(NormNode {
            idx,
            id: rn.id.clone(),
            label: rn.label.clone(),
            group_key: gname,
            group_idx: gidx,
            weight: w,
            metrics: rn.metrics.clone(),
            explicit_color: rn.color,
            radius: 14.0,
            pos: [cw * 0.5, ch * 0.5],
            layer: 0,
        });
    }

    let n = nodes.len();
    if n == 0 {
        return ComputedNetwork {
            layout,
            nodes,
            edges: Vec::new(),
            groups,
            visible_nodes: Vec::new(),
            hidden_by_collapse: HashSet::new(),
            in_degree: Vec::new(),
            out_degree: Vec::new(),
            total_degree: Vec::new(),
            bridge_count: 0,
            radial_center: [cw * 0.5, ch * 0.5],
            radial_ring_radii: Vec::new(),
            community_halos: Vec::new(),
        };
    }

    let mut in_degree = vec![0usize; n];
    let mut out_degree = vec![0usize; n];
    let mut total_degree = vec![0usize; n];
    let mut pair_edges: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    let mut edges: Vec<NormEdge> = Vec::new();
    let mut simple_pairs: Vec<(usize, usize)> = Vec::new();

    for re in raw_edges {
        let (Some(&u), Some(&v)) = (id_to_idx.get(&re.source), id_to_idx.get(&re.target)) else {
            continue;
        };
        let w = if re.weight.is_finite() && re.weight > 0.0 {
            re.weight
        } else {
            1.0
        };
        let ei = edges.len();
        let is_self_loop = u == v;
        if re.directed {
            out_degree[u] += 1;
            in_degree[v] += 1;
        }
        total_degree[u] += 1;
        if !is_self_loop {
            total_degree[v] += 1;
            let key = if u < v { (u, v) } else { (v, u) };
            pair_edges.entry(key).or_default().push(ei);
        }
        simple_pairs.push((u, v));
        edges.push(NormEdge {
            idx: ei,
            src: u,
            tgt: v,
            label: re.label.clone(),
            weight: w,
            directed: re.directed,
            explicit_color: re.color,
            curve_offset: 0.0,
            is_self_loop,
            is_bridge: false,
        });
    }

    for (&(a, b), list) in &pair_edges {
        let count = list.len();
        if count > 1 {
            for (slot, &ei) in list.iter().enumerate() {
                let raw = (slot as f32 - (count - 1) as f32 * 0.5) * PARALLEL_SPREAD;
                let dir_sign = if edges[ei].src == a && edges[ei].tgt == b {
                    1.0
                } else {
                    -1.0
                };
                edges[ei].curve_offset = raw * dir_sign;
            }
        }
    }
    let mut seen_loop = vec![0usize; n];
    for e in &mut edges {
        if e.is_self_loop {
            let slot = seen_loop[e.src];
            seen_loop[e.src] += 1;
            e.curve_offset = 22.0 + slot as f32 * 14.0;
        }
    }

    let bridge_flags = compute_tarjan_bridges(n, &simple_pairs);
    let mut bridge_count = 0usize;
    for (ei, flag) in bridge_flags.into_iter().enumerate() {
        edges[ei].is_bridge = flag;
        if flag {
            bridge_count += 1;
        }
    }

    let max_w = nodes
        .iter()
        .map(|nd| nd.weight)
        .fold(1.0_f64, f64::max)
        .max(1e-6);
    for nd in &mut nodes {
        let deg_bonus = (total_degree[nd.idx] as f32).sqrt() * 2.2;
        let wt_bonus = (nd.weight / max_w).sqrt() as f32 * 5.0;
        nd.radius = (11.0 + deg_bonus + wt_bonus).clamp(11.0, 24.0);
    }

    let mut hidden_by_collapse: HashSet<usize> = HashSet::new();
    for anchor_id in collapsed_neighbors_of {
        if let Some(&u) = id_to_idx.get(anchor_id) {
            let mut has_bridge_to = HashSet::new();
            let mut neighbors = HashSet::new();
            for e in &edges {
                if e.is_self_loop {
                    continue;
                }
                if e.src == u || e.tgt == u {
                    let nb = if e.src == u { e.tgt } else { e.src };
                    neighbors.insert(nb);
                    if e.is_bridge {
                        has_bridge_to.insert(nb);
                    }
                }
            }
            for nb in neighbors {
                if !has_bridge_to.contains(&nb) && nb != u {
                    hidden_by_collapse.insert(nb);
                }
            }
        }
    }

    let visible_nodes: Vec<bool> = nodes
        .iter()
        .map(|nd| !hidden_groups.contains(&nd.group_key) && !hidden_by_collapse.contains(&nd.idx))
        .collect();

    let mut radial_ring_radii = Vec::new();
    let radial_center = [cw * 0.5, ch * 0.5];
    let mut community_halos = Vec::new();

    match layout {
        NetworkLayout::ForceDirected => {
            layout_force_directed(&mut nodes, &edges, groups.len(), seed, iterations, cw, ch);
            community_halos = recompute_halos(&nodes, &visible_nodes, groups.len(), cw, ch);
        }
        NetworkLayout::Circular => {
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| {
                nodes[a]
                    .group_idx
                    .cmp(&nodes[b].group_idx)
                    .then_with(|| nodes[a].id.cmp(&nodes[b].id))
            });
            let r = (cw.min(ch) * 0.5 - 58.0).max(40.0);
            for (slot, idx) in order.into_iter().enumerate() {
                let a = if n == 1 {
                    0.0
                } else {
                    TAU * (slot as f32 / n as f32) - std::f32::consts::FRAC_PI_2
                };
                nodes[idx].pos = if n == 1 {
                    [cw * 0.5, ch * 0.5]
                } else {
                    [cw * 0.5 + a.cos() * r, ch * 0.5 + a.sin() * r]
                };
            }
        }
        NetworkLayout::Radial => {
            let root_idx = anchor_selected
                .and_then(|id| id_to_idx.get(id).copied())
                .unwrap_or_else(|| {
                    (0..n)
                        .max_by(|&a, &b| {
                            total_degree[a]
                                .cmp(&total_degree[b])
                                .then_with(|| {
                                    nodes[a]
                                        .weight
                                        .partial_cmp(&nodes[b].weight)
                                        .unwrap_or(std::cmp::Ordering::Equal)
                                })
                                .then_with(|| b.cmp(&a))
                        })
                        .unwrap_or(0)
                });
            let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
            for e in &edges {
                if !e.is_self_loop {
                    adj[e.src].push(e.tgt);
                    adj[e.tgt].push(e.src);
                }
            }
            let mut dist = vec![usize::MAX; n];
            dist[root_idx] = 0;
            let mut q = VecDeque::new();
            q.push_back(root_idx);
            while let Some(u) = q.pop_front() {
                for &v in &adj[u] {
                    if dist[v] == usize::MAX {
                        dist[v] = dist[u] + 1;
                        q.push_back(v);
                    }
                }
            }
            let max_conn_layer = dist
                .iter()
                .copied()
                .filter(|&d| d != usize::MAX)
                .max()
                .unwrap_or(0);
            let mut has_disconnected = false;
            for d in &mut dist {
                if *d == usize::MAX {
                    *d = max_conn_layer + 1;
                    has_disconnected = true;
                }
            }
            let max_layer = if has_disconnected {
                max_conn_layer + 1
            } else {
                max_conn_layer
            };
            let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
            for (i, &d) in dist.iter().enumerate() {
                nodes[i].layer = d;
                layers[d].push(i);
            }
            let max_r = (cw.min(ch) * 0.5 - 52.0).max(40.0);
            for (l_idx, members) in layers.iter_mut().enumerate() {
                members.sort_by(|&a, &b| {
                    nodes[a]
                        .group_idx
                        .cmp(&nodes[b].group_idx)
                        .then_with(|| nodes[a].id.cmp(&nodes[b].id))
                });
                if l_idx == 0 {
                    for &m in members.iter() {
                        nodes[m].pos = radial_center;
                    }
                } else {
                    let r = max_r * (l_idx as f32 / max_layer.max(1) as f32);
                    radial_ring_radii.push(r);
                    let count = members.len().max(1);
                    for (slot, &m) in members.iter().enumerate() {
                        let a = TAU * (slot as f32 / count as f32) - std::f32::consts::FRAC_PI_2;
                        nodes[m].pos = [
                            radial_center[0] + a.cos() * r,
                            radial_center[1] + a.sin() * r,
                        ];
                    }
                }
            }
        }
    }

    ComputedNetwork {
        layout,
        nodes,
        edges,
        groups,
        visible_nodes,
        hidden_by_collapse,
        in_degree,
        out_degree,
        total_degree,
        bridge_count,
        radial_center,
        radial_ring_radii,
        community_halos,
    }
}

fn layout_force_directed(
    nodes: &mut [NormNode],
    edges: &[NormEdge],
    group_count: usize,
    seed: u64,
    iterations: usize,
    cw: f32,
    ch: f32,
) {
    let n = nodes.len();
    if n == 1 {
        nodes[0].pos = [cw * 0.5, ch * 0.5];
        return;
    }

    let mut rng = SeededRng::new(seed);
    let area = (cw * ch).max(40_000.0);
    let k = (area / n as f32).sqrt().clamp(52.0, 140.0);
    let k2 = k * k;
    let g_r = (cw.min(ch) * 0.28).max(40.0);

    let mut pos: Vec<[f32; 2]> = nodes
        .iter()
        .map(|nd| {
            let ga = TAU * (nd.group_idx as f32 / group_count.max(1) as f32);
            let gx = ga.cos() * g_r;
            let gy = ga.sin() * g_r;
            let jx = (rng.next_unit() - 0.5) * k * 1.1;
            let jy = (rng.next_unit() - 0.5) * k * 1.1;
            [gx + jx, gy + jy]
        })
        .collect();

    let iters = if n > 120 {
        iterations.clamp(20, 60)
    } else {
        iterations.clamp(20, 300)
    };
    let mut disp = vec![[0.0_f32; 2]; n];
    let init_temp = k * 0.9;

    for step in 0..iters {
        let temp = init_temp * (1.0 - step as f32 / iters as f32).max(0.04);
        disp.fill([0.0, 0.0]);

        for i in 0..n {
            for j in (i + 1)..n {
                let mut dx = pos[i][0] - pos[j][0];
                let mut dy = pos[i][1] - pos[j][1];
                let dist_sq = dx * dx + dy * dy;
                if dist_sq < 1e-4 {
                    dx = 0.5 + (i as f32 % 3.0) * 0.2;
                    dy = 0.5 + (j as f32 % 3.0) * 0.2;
                }
                let dist = (dx * dx + dy * dy).sqrt().max(0.1);
                let ux = dx / dist;
                let uy = dy / dist;
                let rep = (k2 / dist).min(k * 6.0);
                disp[i][0] += ux * rep;
                disp[i][1] += uy * rep;
                disp[j][0] -= ux * rep;
                disp[j][1] -= uy * rep;

                if nodes[i].group_idx == nodes[j].group_idx {
                    let pull = (dist / k) * 0.28;
                    disp[i][0] -= ux * pull;
                    disp[i][1] -= uy * pull;
                    disp[j][0] += ux * pull;
                    disp[j][1] += uy * pull;
                }
            }
        }

        for e in edges {
            if e.is_self_loop {
                continue;
            }
            let u = e.src;
            let v = e.tgt;
            let dx = pos[u][0] - pos[v][0];
            let dy = pos[u][1] - pos[v][1];
            let dist = dx.hypot(dy).max(0.1);
            let wt = (e.weight.clamp(0.25, 8.0) as f32).sqrt();
            let att = (dist * dist / k) * (0.42 + wt * 0.14);
            let ux = dx / dist;
            let uy = dy / dist;
            disp[u][0] -= ux * att;
            disp[u][1] -= uy * att;
            disp[v][0] += ux * att;
            disp[v][1] += uy * att;
        }

        for i in 0..n {
            disp[i][0] -= pos[i][0] * 0.18;
            disp[i][1] -= pos[i][1] * 0.18;
            let dlen = disp[i][0].hypot(disp[i][1]);
            if dlen.is_finite() && dlen > 1e-4 {
                let step_len = dlen.min(temp);
                pos[i][0] += disp[i][0] / dlen * step_len;
                pos[i][1] += disp[i][1] / dlen * step_len;
            }
            if !pos[i][0].is_finite() || !pos[i][1].is_finite() {
                pos[i] = [0.0, 0.0];
            }
        }
    }

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &pos {
        min_x = min_x.min(p[0]);
        min_y = min_y.min(p[1]);
        max_x = max_x.max(p[0]);
        max_y = max_y.max(p[1]);
    }
    let bw = (max_x - min_x).max(1.0);
    let bh = (max_y - min_y).max(1.0);
    let pad_x = 64.0_f32;
    let pad_y = 52.0_f32;
    let scale = (((cw - pad_x * 2.0).max(80.0)) / bw).min(((ch - pad_y * 2.0).max(80.0)) / bh);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    for (i, p) in pos.into_iter().enumerate() {
        nodes[i].pos = [
            (p[0] - mid_x) * scale + cw * 0.5,
            (p[1] - mid_y) * scale + ch * 0.5,
        ];
    }
}

fn edge_control_point(p0: [f32; 2], p1: [f32; 2], curve_offset: f32) -> [f32; 2] {
    let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
    if curve_offset.abs() < 0.5 {
        return mid;
    }
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    let len = dx.hypot(dy).max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    [mid[0] + nx * curve_offset, mid[1] + ny * curve_offset]
}

fn sample_quad_curve(p0: [f32; 2], ctrl: [f32; 2], p2: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let n = steps.max(4);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        pts.push([
            mt * mt * p0[0] + 2.0 * mt * t * ctrl[0] + t * t * p2[0],
            mt * mt * p0[1] + 2.0 * mt * t * ctrl[1] + t * t * p2[1],
        ]);
    }
    pts
}

fn sample_self_loop(center: [f32; 2], node_r: f32, loop_r: f32) -> Vec<[f32; 2]> {
    let lc = [center[0], center[1] - node_r - loop_r * 0.72];
    let segs = 24usize;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = std::f32::consts::FRAC_PI_2 + 0.35 + (TAU - 0.7) * (i as f32 / segs as f32);
        pts.push([lc[0] + a.cos() * loop_r, lc[1] + a.sin() * loop_r]);
    }
    pts
}

fn dist_to_polyline(pt: [f32; 2], line: &[[f32; 2]]) -> f32 {
    let mut best = f32::INFINITY;
    for w in line.windows(2) {
        let a = w[0];
        let b = w[1];
        let vx = b[0] - a[0];
        let vy = b[1] - a[1];
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 1e-4 {
            (((pt[0] - a[0]) * vx + (pt[1] - a[1]) * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let px = a[0] + vx * t;
        let py = a[1] + vy * t;
        best = best.min((pt[0] - px).hypot(pt[1] - py));
    }
    best
}

/// Single unified world-to-screen transform shared across node discs, node labels,
/// community hulls, regular edges, self-loops, Tarjan dashed bridges, and pointer hit-testing.
#[inline]
fn world_to_screen(p: [f32; 2], center: [f32; 2], zoom: f32, pan: [f32; 2]) -> [f32; 2] {
    let z = sanitize_zoom(zoom);
    let safe_pan = clamp_pan(pan, 2400.0);
    [
        (p[0] - center[0]) * z + center[0] + safe_pan[0],
        (p[1] - center[1]) * z + center[1] + safe_pan[1],
    ]
}

/// Computes finite screen-space `(p0, ctrl, p1)` for a non-self-loop edge under the single
/// unified [`world_to_screen`] transform.
#[inline]
fn network_edge_screen_pts(
    net: &ComputedNetwork,
    edge: &NormEdge,
    center: [f32; 2],
    zoom: f32,
    pan: [f32; 2],
) -> Option<([f32; 2], [f32; 2], [f32; 2])> {
    let z = sanitize_zoom(zoom);
    let p0 = world_to_screen(net.nodes[edge.src].pos, center, z, pan);
    let p1 = world_to_screen(net.nodes[edge.tgt].pos, center, z, pan);
    if !p0[0].is_finite() || !p0[1].is_finite() || !p1[0].is_finite() || !p1[1].is_finite() {
        return None;
    }
    if (p1[0] - p0[0]).hypot(p1[1] - p0[1]) < 0.5 {
        return None;
    }
    let ctrl = edge_control_point(p0, p1, edge.curve_offset * z);
    if !ctrl[0].is_finite() || !ctrl[1].is_finite() {
        return None;
    }
    Some((p0, ctrl, p1))
}

#[inline]
fn scaled_node_radius(base_r: f32, zoom: f32) -> f32 {
    (base_r * sanitize_zoom(zoom)).max(4.0)
}

fn hit_test_network(
    net: &ComputedNetwork,
    pt: [f32; 2],
    center: [f32; 2],
    zoom: f32,
    pan: [f32; 2],
) -> (Option<usize>, Option<usize>) {
    let z = sanitize_zoom(zoom);
    for nd in net.nodes.iter().rev() {
        if !net.visible_nodes[nd.idx] {
            continue;
        }
        let sp = world_to_screen(nd.pos, center, z, pan);
        let hit_r = scaled_node_radius(nd.radius, z) + 5.0;
        if (pt[0] - sp[0]).hypot(pt[1] - sp[1]) <= hit_r {
            return (Some(nd.idx), None);
        }
    }
    let mut best_edge = None;
    let mut best_d = 7.5_f32;
    for e in &net.edges {
        if !net.visible_nodes[e.src] || !net.visible_nodes[e.tgt] {
            continue;
        }
        let d = if e.is_self_loop {
            let sp = world_to_screen(net.nodes[e.src].pos, center, z, pan);
            let nr = scaled_node_radius(net.nodes[e.src].radius, z);
            let pts = sample_self_loop(sp, nr, (e.curve_offset * 0.65 * z).max(6.0));
            dist_to_polyline(pt, &pts)
        } else if let Some((p0, ctrl, p1)) = network_edge_screen_pts(net, e, center, z, pan) {
            if e.curve_offset.abs() < 0.5 {
                dist_to_polyline(pt, &[p0, p1])
            } else {
                let pts = sample_quad_curve(p0, ctrl, p1, 16);
                dist_to_polyline(pt, &pts)
            }
        } else {
            f32::INFINITY
        };
        if d < best_d {
            best_d = d;
            best_edge = Some(e.idx);
        }
    }
    (None, best_edge)
}

/// Interactive many-to-many network topology graph (`@ant-design/graphs` `NetworkGraph`).
pub struct NetworkGraph {
    key: String,
    title: Option<String>,
    nodes: Vec<NetworkNode>,
    edges: Vec<NetworkEdge>,
    layout: Option<NetworkLayout>,
    default_layout: NetworkLayout,
    default_hops: NeighborhoodHops,
    highlight_bridges: bool,
    show_layout_toggle: bool,
    show_legend: bool,
    show_toolbar: bool,
    show_minimap: bool,
    default_minimap_open: bool,
    show_search: bool,
    seed: u64,
    iterations: usize,
    height: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<NetworkGraphPart>,
}

impl NetworkGraph {
    pub fn new(key: impl Into<String>, nodes: Vec<NetworkNode>, edges: Vec<NetworkEdge>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            edges,
            layout: None,
            default_layout: NetworkLayout::ForceDirected,
            default_hops: NeighborhoodHops::One,
            highlight_bridges: true,
            show_layout_toggle: true,
            show_legend: true,
            show_toolbar: true,
            show_minimap: true,
            default_minimap_open: false,
            show_search: true,
            seed: DEFAULT_SEED,
            iterations: DEFAULT_ITERATIONS,
            height: 430.0,
            animate: ChartAnimate::graph_tween(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn layout(mut self, layout: NetworkLayout) -> Self {
        self.layout = Some(layout);
        self
    }

    pub fn default_layout(mut self, layout: NetworkLayout) -> Self {
        self.default_layout = layout;
        self
    }

    /// Sets default 1-hop or 2-hop neighborhood highlight depth.
    pub fn default_hops(mut self, hops: NeighborhoodHops) -> Self {
        self.default_hops = hops;
        self
    }

    /// Highlights Tarjan bridge edges with a distinct dashed accent style.
    pub fn highlight_bridges(mut self, highlight: bool) -> Self {
        self.highlight_bridges = highlight;
        self
    }

    pub fn show_layout_toggle(mut self, show: bool) -> Self {
        self.show_layout_toggle = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_toolbar(mut self, show: bool) -> Self {
        self.show_toolbar = show;
        self
    }

    pub fn show_minimap(mut self, show: bool) -> Self {
        self.show_minimap = show;
        self
    }

    pub fn default_minimap_open(mut self, open: bool) -> Self {
        self.default_minimap_open = open;
        self
    }

    pub fn show_search(mut self, show: bool) -> Self {
        self.show_search = show;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn iterations(mut self, iterations: usize) -> Self {
        self.iterations = iterations.clamp(20, 300);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = if height.is_finite() {
            height.max(260.0)
        } else {
            430.0
        };
        self
    }

    pub fn parts(mut self, parts: PartModifiers<NetworkGraphPart>) -> Self {
        self.parts = parts;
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

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let default_minimap = self.default_minimap_open;
        let mut ui = store
            .get::<NetworkUiState>(&scope, &self.key)
            .unwrap_or_else(|| NetworkUiState {
                vp: GraphViewportState::with_defaults(680.0, default_minimap),
                ..Default::default()
            });
        ui.vp.sanitize();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);

        let ctrl_layout = self.layout.is_some();
        let active_layout = self
            .layout
            .unwrap_or_else(|| ui.layout_override.unwrap_or(self.default_layout));
        let active_hops = ui.hops_override.unwrap_or(self.default_hops);
        let show_bridges = ui.bridge_override.unwrap_or(self.highlight_bridges);
        let user_zoom = sanitize_zoom(ui.vp.zoom);
        let pan = clamp_pan(ui.vp.pan, 2400.0);
        let canvas_w = ui.vp.measured_w;
        let canvas_h = self.height;
        let anim_on = self.animate.is_active(theme);
        let node_anim_on = anim_on && !ui.is_dragging;
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        if self.nodes.is_empty() {
            let header = self.build_toolbar(
                cx,
                active_layout,
                ctrl_layout,
                active_hops,
                show_bridges,
                &ui.vp,
                0,
                None,
                Arc::new(HashMap::new()),
                Arc::new(Vec::new()),
                [canvas_w * 0.5, canvas_h * 0.5],
                1.0,
                &store,
                &scope,
            );
            let empty_canvas = el()
                .key(format!("{}/canvas", self.key))
                .w_full()
                .min_w(0.0)
                .h(canvas_h)
                .radius(theme.border_radius)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(if is_zh { "暂无数据" } else { "No data" })
                        .font(theme.font_sm())
                        .color(sec_fg),
                );
            let root = col()
                .key(self.key.clone())
                .w_full()
                .min_w(0.0)
                .padding(14.0)
                .gap(10.0)
                .radius(theme.border_radius_lg)
                .fill(bg)
                .border(1.0, theme.color_border_secondary)
                .child(
                    self.parts
                        .apply_part(NetworkGraphPart::Header, header, theme),
                )
                .child(
                    self.parts
                        .apply_part(NetworkGraphPart::Canvas, empty_canvas, theme),
                );
            return self.parts.apply_root(root, theme);
        }

        let mut net_val = build_computed_network(
            &self.nodes,
            &self.edges,
            active_layout,
            self.seed,
            self.iterations,
            ui.selected_id.as_deref(),
            &ui.hidden_groups,
            &ui.collapsed_neighbors_of,
            canvas_w,
            canvas_h,
        );

        // Apply interactive per-node drag offsets live before computing halos, hit tests, edges, and minimap.
        apply_offsets_and_recompute_halos(&mut net_val, &ui.node_offsets, canvas_w, canvas_h);

        let net = Arc::new(net_val);
        let center = [canvas_w * 0.5, canvas_h * 0.5];
        let cam = sync_graph_camera_transition(cx, &self.key, pan, user_zoom, ui.is_dragging || !anim_on);

        let sel_idx = ui
            .selected_id
            .as_deref()
            .and_then(|sid| {
                net.nodes
                    .iter()
                    .find(|n| n.id == sid && net.visible_nodes[n.idx])
            })
            .map(|n| n.idx);
        let focus_node = sel_idx.or(ui
            .hover_node
            .filter(|&i| i < net.nodes.len() && net.visible_nodes[i]));

        let vis_edge_pairs: Vec<(String, String)> = net
            .edges
            .iter()
            .filter(|e| !e.is_self_loop && net.visible_nodes[e.src] && net.visible_nodes[e.tgt])
            .map(|e| (net.nodes[e.src].id.clone(), net.nodes[e.tgt].id.clone()))
            .collect();
        let active_neighbors = focus_node.map(|fi| {
            compute_graph_active_neighbors(&net.nodes[fi].id, &vis_edge_pairs, active_hops.count())
        });
        let hop_dist: Option<HashMap<usize, usize>> =
            focus_node.map(|fi| compute_hop_distances(&net.edges, &net.visible_nodes, fi, active_hops.count()));

        // Search matching across visible nodes.
        let match_ids: Vec<String> = if ui.vp.search_query.trim().is_empty() {
            Vec::new()
        } else {
            collect_match_ids(
                net.nodes
                    .iter()
                    .filter(|n| net.visible_nodes[n.idx])
                    .map(|n| (n.id.as_str(), n.label.as_str())),
                &ui.vp.search_query,
            )
        };
        let match_set: HashSet<&str> = match_ids.iter().map(String::as_str).collect();
        let active_match_idx = ui.vp.clamped_search_idx(match_ids.len());
        let active_match_id = active_match_idx.and_then(|i| match_ids.get(i)).map(String::as_str);

        let node_center_map: Arc<HashMap<String, [f32; 2]>> = Arc::new(
            net.nodes
                .iter()
                .filter(|n| net.visible_nodes[n.idx])
                .map(|n| (n.id.clone(), n.pos))
                .collect(),
        );
        let search_targets: Arc<Vec<(String, String)>> = Arc::new(
            net.nodes
                .iter()
                .filter(|n| net.visible_nodes[n.idx])
                .map(|n| (n.id.clone(), n.label.clone()))
                .collect(),
        );

        let net_draw = Arc::clone(&net);
        let hop_draw = hop_dist.clone();
        let nb_draw = active_neighbors.clone();
        let hover_edge_idx = ui.hover_edge;
        let sel_idx_draw = sel_idx;
        let ring_color = theme.color_border;
        let edge_base_color = ensure_chart_aa_contrast(theme.color_text_tertiary, rec, theme.dark);
        let bridge_accent = ensure_chart_aa_contrast(theme.error.base, rec, theme.dark);
        let warn_c = theme.warning.base;
        let border_hi = theme.color_text;
        let dark = theme.dark;
        let match_ids_draw: HashSet<String> = match_ids.iter().cloned().collect();

        // Render geometry at unscaled world coords (zoom=1.0, pan=[0,0]); GPU `cam.apply_transform`
        // smoothly tweens pan & zoom over `250ms EaseOutCubic` and settles to `0 FPS` idle.
        let canvas_el = canvas_with(move |_sz: [f32; 2], _sc: f32| {
            let map_n = |p: [f32; 2]| -> [f32; 2] { p };

            let mut sh =
                Shape::with_capacity(net_draw.edges.len() * 3 + net_draw.nodes.len() * 4 + 12);

            if net_draw.layout == NetworkLayout::ForceDirected {
                for &(gidx, cpos, rad) in &net_draw.community_halos {
                    let gc = palette[gidx % palette.len()];
                    let sc = map_n(cpos);
                    let hr = rad.max(8.0);
                    sh = paint_disc(
                        sh,
                        sc[0],
                        sc[1],
                        hr,
                        gc.alpha(if dark { 0.08 } else { 0.07 }),
                    );
                    sh = paint_ring_stroke(
                        sh,
                        sc[0],
                        sc[1],
                        hr,
                        1.0,
                        blend_opaque(gc, if dark { 0.28 } else { 0.24 }, rec),
                    );
                }
            } else if net_draw.layout == NetworkLayout::Radial {
                let rc = map_n(net_draw.radial_center);
                for &rr in &net_draw.radial_ring_radii {
                    sh = paint_ring_stroke(
                        sh,
                        rc[0],
                        rc[1],
                        rr.max(4.0),
                        1.0,
                        blend_opaque(ring_color, 0.55, rec),
                    );
                }
            }

            let bridge_style = StrokeStyle::new()
                .with_cap(LineCap::Round)
                .with_dash_array([6.0, 4.0]);

            for e in &net_draw.edges {
                if !net_draw.visible_nodes[e.src] || !net_draw.visible_nodes[e.tgt] {
                    continue;
                }
                let is_hov_e = hover_edge_idx == Some(e.idx);
                let edge_hop_tier = hop_draw.as_ref().and_then(|hd| {
                    let ds = hd.get(&e.src).copied()?;
                    let dt = hd.get(&e.tgt).copied()?;
                    Some(ds.max(dt))
                });
                let in_nb = nb_draw.as_ref().is_none_or(|nb| {
                    nb.nodes.contains(&net_draw.nodes[e.src].id)
                        && nb.nodes.contains(&net_draw.nodes[e.tgt].id)
                });
                let dimmed = (nb_draw.is_some() && !in_nb && !is_hov_e)
                    || (hover_edge_idx.is_some() && !is_hov_e && nb_draw.is_none());
                let alpha = if dimmed {
                    graph_chain_opacity(false, true) * 0.72
                } else if is_hov_e || edge_hop_tier == Some(1) {
                    1.0
                } else if edge_hop_tier == Some(2) {
                    0.72
                } else if show_bridges && e.is_bridge {
                    0.96
                } else {
                    0.62
                };

                let base_c = e.explicit_color.unwrap_or(if show_bridges && e.is_bridge {
                    bridge_accent
                } else if is_hov_e || edge_hop_tier == Some(1) {
                    palette[net_draw.nodes[e.src].group_idx % palette.len()]
                } else {
                    edge_base_color
                });
                let stroke_w = ((0.9 + (e.weight.clamp(0.5, 8.0) as f32).sqrt() * 0.52)
                    + if is_hov_e {
                        1.3
                    } else if show_bridges && e.is_bridge {
                        0.75
                    } else if edge_hop_tier == Some(1) {
                        0.55
                    } else {
                        0.0
                    })
                .min(4.6);
                let scaled_sw = stroke_w.clamp(0.85, 5.2);
                let edge_color = blend_opaque(base_c, alpha, rec);

                if e.is_self_loop {
                    let sp = map_n(net_draw.nodes[e.src].pos);
                    let nr = net_draw.nodes[e.src].radius.max(4.0);
                    let pts = sample_self_loop(sp, nr, (e.curve_offset * 0.65).max(6.0));
                    sh = sh.stroke_with(pts, false, scaled_sw, LineCap::Round, edge_color);
                    continue;
                }

                let Some((p0, ctrl, p1)) =
                    network_edge_screen_pts(&net_draw, e, center, 1.0, [0.0, 0.0])
                else {
                    continue;
                };
                let r_tgt = net_draw.nodes[e.tgt].radius.max(4.0);
                let pts = if e.curve_offset.abs() < 0.5 {
                    vec![p0, p1]
                } else {
                    sample_quad_curve(p0, ctrl, p1, 18)
                };
                if show_bridges && e.is_bridge {
                    sh = sh.stroke_styled(
                        pts,
                        false,
                        scaled_sw,
                        bridge_style.clone(),
                        edge_color,
                    );
                } else {
                    sh = sh.stroke_with(pts, false, scaled_sw, LineCap::Round, edge_color);
                }

                if e.directed {
                    let dx = p1[0] - ctrl[0];
                    let dy = p1[1] - ctrl[1];
                    let len = dx.hypot(dy);
                    if len.is_finite() && len > 0.5 {
                        let ux = dx / len;
                        let uy = dy / len;
                        let tip = [
                            p1[0] - ux * (r_tgt + 2.0),
                            p1[1] - uy * (r_tgt + 2.0),
                        ];
                        let aw = 7.5_f32;
                        let ah = 4.2_f32;
                        sh = sh.fill(
                            vec![
                                tip,
                                [tip[0] - ux * aw - uy * ah, tip[1] - uy * aw + ux * ah],
                                [tip[0] - ux * aw + uy * ah, tip[1] - uy * aw - ux * ah],
                            ],
                            edge_color,
                        );
                    }
                }
            }

            for nd in &net_draw.nodes {
                if !net_draw.visible_nodes[nd.idx] {
                    continue;
                }
                let sp = map_n(nd.pos);
                let r = nd.radius.max(4.0);
                let base_c = nd
                    .explicit_color
                    .unwrap_or(palette[nd.group_idx % palette.len()]);
                let tier = hop_draw.as_ref().and_then(|hd| hd.get(&nd.idx).copied());
                let is_match = match_ids_draw.contains(&nd.id);
                let is_sel = sel_idx_draw == Some(nd.idx);
                let in_focus = nb_draw.as_ref().is_none_or(|nb| nb.nodes.contains(&nd.id)) || is_match;
                let alpha = if !in_focus {
                    graph_chain_opacity(false, true)
                } else if tier == Some(2) {
                    0.82
                } else {
                    1.0
                };

                // Subtle soft node elevation ring halo under active/visible nodes.
                if in_focus {
                    sh = paint_disc(
                        sh,
                        sp[0],
                        sp[1] + 1.2,
                        r + 2.0,
                        blend_opaque(Color::BLACK, if dark { 0.24 } else { 0.08 }, rec),
                    );
                }

                if is_match {
                    sh = paint_disc(
                        sh,
                        sp[0],
                        sp[1],
                        r + 6.0,
                        blend_opaque(warn_c, 0.28, rec),
                    );
                    sh = paint_ring_stroke(sh, sp[0], sp[1], r + 3.6, 2.0, warn_c);
                } else if is_sel {
                    sh = paint_disc(
                        sh,
                        sp[0],
                        sp[1],
                        r + 5.0,
                        blend_opaque(base_c, 0.26, rec),
                    );
                    sh = paint_ring_stroke(sh, sp[0], sp[1], r + 2.8, 2.0, border_hi);
                } else if focus_node == Some(nd.idx) {
                    sh = paint_disc(
                        sh,
                        sp[0],
                        sp[1],
                        r + 4.2,
                        blend_opaque(base_c, 0.24, rec),
                    );
                } else if tier == Some(2) {
                    sh = paint_ring_stroke(
                        sh,
                        sp[0],
                        sp[1],
                        r + 2.5,
                        1.3,
                        blend_opaque(base_c, 0.58, rec),
                    );
                }
                sh = paint_disc(sh, sp[0], sp[1], r, blend_opaque(base_c, alpha, rec));
                if !in_focus {
                    continue;
                }
                sh = paint_ring_stroke(sh, sp[0], sp[1], r, 1.5, bg);
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_wh, sc_wh, k_wh) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dr, sc_dr, k_dr) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let net_dr = Arc::clone(&net);
        let net_mv = Arc::clone(&net);

        let mut visual_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(canvas_el);

        let mut mini_nodes = Vec::with_capacity(net.nodes.len());
        let mut bx0 = 0.0_f32;
        let mut by0 = 0.0_f32;
        let mut bx1 = canvas_w;
        let mut by1 = canvas_h;

        for nd in &net.nodes {
            if !net.visible_nodes[nd.idx] {
                continue;
            }
            bx0 = bx0.min(nd.pos[0] - 32.0);
            by0 = by0.min(nd.pos[1] - 32.0);
            bx1 = bx1.max(nd.pos[0] + 32.0);
            by1 = by1.max(nd.pos[1] + 32.0);

            let is_match = match_set.contains(nd.id.as_str());
            let is_active_match = active_match_id == Some(nd.id.as_str());
            let in_focus = active_neighbors.as_ref().is_none_or(|nb| nb.nodes.contains(&nd.id)) || is_match;
            let accent = nd
                .explicit_color
                .unwrap_or(palette[nd.group_idx % palette.len()]);
            mini_nodes.push(MinimapNodeBox {
                id: nd.id.clone(),
                x: nd.pos[0] - nd.radius * 0.6,
                y: nd.pos[1] - nd.radius * 0.6,
                w: nd.radius * 1.2,
                h: nd.radius * 1.2,
                color: accent,
                active: sel_idx == Some(nd.idx),
                matched: is_match,
            });

            let sp = nd.pos;
            let r = nd.radius.max(4.0);
            let fg = ensure_chart_aa_contrast(
                if is_active_match { theme.warning.base } else { theme.color_text },
                bg,
                theme.dark,
            );
            let lbl_el = el()
                .key(format!("{}/lbl-{}", self.key, nd.idx))
                .pin(Some(sp[0] - 48.0), Some(sp[1] + r + 3.0), None, None)
                .w(96.0)
                .h(16.0)
                .px(4.0)
                .radius(3.0)
                .fill(bg)
                .border(
                    if is_match { 1.0 } else { 0.0 },
                    if is_match { theme.warning.base } else { Color::TRANSPARENT },
                )
                .opacity(graph_chain_opacity(in_focus, active_neighbors.is_some()))
                .center()
                .clip_rounded(3.0)
                .inert()
                .child(
                    text(nd.label.clone())
                        .min_w(0.0)
                        .font(
                            TextStyle::new(
                                9.5,
                                if sel_idx == Some(nd.idx) || is_active_match {
                                    700.0
                                } else {
                                    500.0
                                },
                            )
                            .lh(12.0),
                        )
                        .color(fg)
                        .truncate(),
                );
            visual_layer = visual_layer.child(apply_graph_node_motion(lbl_el, theme, node_anim_on));
        }

        let mut transformed = cam.apply_transform(visual_layer, theme);
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            transformed = transformed.live_opacity(tw);
        }

        let interactive = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .cursor(if ui.hover_node.is_some() || ui.hover_edge.is_some() {
                Cursor::Pointer
            } else {
                Cursor::Grab
            })
            .on_wheel_handler(WheelHandler::from_erased(move |_, ev: WheelEvent, _| {
                if !ev.dy.is_finite() || ev.dy.abs() <= 1e-4 {
                    return false;
                }
                let steps = ev
                    .ticks
                    .filter(|t| t.is_finite() && t.abs() > 1e-4)
                    .unwrap_or_else(|| {
                        if ev.dy.abs() >= 40.0 {
                            ev.dy / 120.0
                        } else {
                            ev.dy / 60.0
                        }
                    })
                    .clamp(-3.0, 3.0);
                let factor = 1.14_f32.powf(steps);
                st_wh.update(&sc_wh, &k_wh, NetworkUiState::default, |u| {
                    let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, factor);
                    u.vp.zoom = nz;
                    u.vp.pan = np;
                    u.is_dragging = false;
                });
                true
            }))
            .on_drag_handler(DragHandler::from_erased(
                move |_, d: &mut Drag, tx| match d.phase {
                    Phase::Down => {
                        let cur = st_dr
                            .get::<NetworkUiState>(&sc_dr, &k_dr)
                            .unwrap_or_default();
                        let cur_z = sanitize_zoom(cur.vp.zoom);
                        let cur_pan = clamp_pan(cur.vp.pan, 2400.0);
                        let (hit_n, _) =
                            hit_test_network(&net_dr, [d.x, d.y], center, cur_z, cur_pan);
                        if let Some(ni) = hit_n {
                            let id = &net_dr.nodes[ni].id;
                            let off = cur.node_offsets.get(id).copied().unwrap_or([0.0, 0.0]);
                            // Encode node drag: [start_ox, start_oy, ni, 1.0]
                            d.set_data_rect([off[0], off[1], ni as f32, 1.0]);
                        } else {
                            // Encode canvas pan: [start_pan_x, start_pan_y, -1.0, 0.0]
                            d.set_data_rect([cur_pan[0], cur_pan[1], -1.0, 0.0]);
                        }
                    }
                    Phase::Move => {
                        let [s0, s1, idx_f, is_node] = d.data_rect();
                        if is_node > 0.5 && d.dx.hypot(d.dy) > 1.5 {
                            let ni = idx_f.round().max(0.0) as usize;
                            if let Some(nd) = net_dr.nodes.get(ni) {
                                let id = nd.id.clone();
                                let cur_z = sanitize_zoom(
                                    st_dr
                                        .get::<NetworkUiState>(&sc_dr, &k_dr)
                                        .unwrap_or_default()
                                        .vp
                                        .zoom,
                                );
                                let next_off =
                                    apply_node_drag_offset(nd.pos, [s0, s1], [d.dx, d.dy], cur_z);
                                st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                    u.node_offsets.insert(id, next_off);
                                    u.is_dragging = true;
                                });
                                tx.instant();
                            }
                        } else if d.dx.hypot(d.dy) > 2.0 {
                            st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                u.vp.pan = clamp_pan([s0 + d.dx, s1 + d.dy], 2400.0);
                                u.is_dragging = true;
                            });
                            tx.instant();
                        }
                    }
                    Phase::Up => {
                        let [s0, s1, idx_f, is_node] = d.data_rect();
                        if d.cancelled() {
                            if is_node > 0.5 {
                                let ni = idx_f.round().max(0.0) as usize;
                                if let Some(nd) = net_dr.nodes.get(ni) {
                                    let id = nd.id.clone();
                                    st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                        if s0.abs() < 1e-4 && s1.abs() < 1e-4 {
                                            u.node_offsets.remove(&id);
                                        } else {
                                            u.node_offsets.insert(id, [s0, s1]);
                                        }
                                        u.is_dragging = false;
                                    });
                                }
                            } else {
                                st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                    u.vp.pan = [s0, s1];
                                    u.is_dragging = false;
                                });
                            }
                            tx.instant();
                        } else if d.dx.hypot(d.dy) <= 4.0 {
                            let cur = st_dr
                                .get::<NetworkUiState>(&sc_dr, &k_dr)
                                .unwrap_or_default();
                            let (hit_n, _) = hit_test_network(
                                &net_dr,
                                [d.x, d.y],
                                center,
                                sanitize_zoom(cur.vp.zoom),
                                clamp_pan(cur.vp.pan, 2400.0),
                            );
                            st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                u.selected_id = hit_n.map(|i| net_dr.nodes[i].id.clone());
                                u.is_dragging = false;
                            });
                        } else if is_node > 0.5 {
                            let ni = idx_f.round().max(0.0) as usize;
                            if let Some(nd) = net_dr.nodes.get(ni) {
                                let id = nd.id.clone();
                                let cur_z = sanitize_zoom(
                                    st_dr
                                        .get::<NetworkUiState>(&sc_dr, &k_dr)
                                        .unwrap_or_default()
                                        .vp
                                        .zoom,
                                );
                                let next_off =
                                    apply_node_drag_offset(nd.pos, [s0, s1], [d.dx, d.dy], cur_z);
                                st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                    u.node_offsets.insert(id, next_off);
                                    u.is_dragging = false;
                                });
                            }
                        } else {
                            st_dr.update(&sc_dr, &k_dr, NetworkUiState::default, |u| {
                                u.vp.pan = clamp_pan([s0 + d.dx, s1 + d.dy], 2400.0);
                                u.is_dragging = false;
                            });
                        }
                    }
                },
            ))
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let cur = st_mv
                        .get::<NetworkUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    if cur.is_dragging {
                        return;
                    }
                    let (hn, he) = hit_test_network(
                        &net_mv,
                        [ev.x, ev.y],
                        center,
                        sanitize_zoom(cur.vp.zoom),
                        clamp_pan(cur.vp.pan, 2400.0),
                    );
                    let pos_changed = (hn.is_some() || he.is_some())
                        && ((ev.x - cur.hover_pos[0]).abs() > 1.5
                            || (ev.y - cur.hover_pos[1]).abs() > 1.5);
                    if cur.hover_node != hn || cur.hover_edge != he || pos_changed {
                        st_mv.update(&sc_mv, &k_mv, NetworkUiState::default, |u| {
                            u.hover_node = hn;
                            u.hover_edge = he;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<NetworkUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_node.is_some() || cur.hover_edge.is_some() {
                        st_ex.update(&sc_ex, &k_ex, NetworkUiState::default, |u| {
                            u.hover_node = None;
                            u.hover_edge = None;
                        });
                    }
                }
            })
            .child(transformed);

        // Inner strict-clipped coordinate frame matching `[canvas_w, canvas_h]` identically
        // with zero border inset discrepancy between `canvas_el`, labels, and pointer hit tests.
        let mut canvas_inner = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<NetworkUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .vp
                    .measured_w;
                if rect[2] > 180.0 && rect[2].is_finite() && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, NetworkUiState::default, |u| {
                        u.vp.measured_w = rect[2];
                    });
                }
            })
            .child(interactive);

        // Gliding `.g2-tooltip` pinned in crisp unscaled screen coordinates.
        let tip_content = if let Some(hn) = ui.hover_node.and_then(|i| net.nodes.get(i))
            && net.visible_nodes[hn.idx]
        {
            let gc = hn
                .explicit_color
                .unwrap_or(palette[hn.group_idx % palette.len()]);
            let mut rows = vec![
                ChartTooltipRow::new(
                    if is_zh { "社区" } else { "Group" },
                    hn.group_key.clone(),
                    Some(gc),
                ),
                ChartTooltipRow::new(
                    if is_zh { "度数 (入/出)" } else { "Degree (in/out)" },
                    format!(
                        "{} ({}/{})",
                        net.total_degree[hn.idx], net.in_degree[hn.idx], net.out_degree[hn.idx]
                    ),
                    None,
                ),
                ChartTooltipRow::new(
                    if is_zh { "权重" } else { "Weight" },
                    format_chart_number(hn.weight, 1),
                    None,
                ),
            ];
            if let Some((mk, mv)) = hn.metrics.first() {
                rows.push(ChartTooltipRow::new(mk.clone(), mv.clone(), None));
            }
            let (tx, ty) = place_tooltip(ui.hover_pos, canvas_w, canvas_h, 196.0, 96.0);
            Some((hn.label.clone(), rows, [tx, ty]))
        } else if let Some(he) = ui.hover_edge.and_then(|i| net.edges.get(i)) {
            let s_lbl = &net.nodes[he.src].label;
            let t_lbl = &net.nodes[he.tgt].label;
            let arrow = if he.directed { "→" } else { "—" };
            let mut rows = vec![ChartTooltipRow::new(
                if is_zh { "权重" } else { "Weight" },
                format_chart_number(he.weight, 1),
                he.explicit_color,
            )];
            if let Some(ref lbl) = he.label {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "关系" } else { "Relation" },
                    lbl.clone(),
                    None,
                ));
            }
            rows.push(ChartTooltipRow::new(
                if is_zh { "结构角色" } else { "Topology" },
                if he.is_self_loop {
                    if is_zh { "自环" } else { "Self-loop" }
                } else if he.is_bridge {
                    if is_zh { "桥边 (关键链路)" } else { "Bridge edge" }
                } else if is_zh {
                    "冗余/环边"
                } else {
                    "Non-bridge / cycle"
                },
                if he.is_bridge { Some(bridge_accent) } else { None },
            ));
            let (tx, ty) = place_tooltip(ui.hover_pos, canvas_w, canvas_h, 210.0, 96.0);
            Some((format!("{s_lbl} {arrow} {t_lbl}"), rows, [tx, ty]))
        } else {
            None
        };
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            canvas_inner =
                canvas_inner.child(self.parts.apply_part(NetworkGraphPart::Tooltip, tip, theme));
        }

        // Interactive real-time minimap.
        if self.show_minimap && ui.vp.minimap_open {
            let mini_edges: Vec<MinimapEdgeSeg> = net
                .edges
                .iter()
                .filter(|e| net.visible_nodes[e.src] && net.visible_nodes[e.tgt] && !e.is_self_loop)
                .map(|e| MinimapEdgeSeg {
                    p0: net.nodes[e.src].pos,
                    p1: net.nodes[e.tgt].pos,
                    color: if show_bridges && e.is_bridge {
                        bridge_accent
                    } else {
                        theme.color_border
                    },
                })
                .collect();
            let vis_world = compute_visible_world_rect(canvas_w, canvas_h, center, user_zoom, pan);
            let (st_mm, sc_mm, k_mm) = (store.clone(), scope.clone(), self.key.clone());
            let mm = build_graph_minimap(
                GraphMinimapSpec {
                    key: self.key.clone(),
                    width: MINIMAP_DEFAULT_W,
                    height: MINIMAP_DEFAULT_H,
                    graph_bounds: [bx0, by0, bx1, by1],
                    visible_world_rect: vis_world,
                    content_center: center,
                    eff_zoom: user_zoom,
                    current_pan: pan,
                    nodes: mini_nodes,
                    edges: mini_edges,
                    on_pan_change: Rc::new(move |next_pan, _| {
                        st_mm.update(&sc_mm, &k_mm, NetworkUiState::default, |u| {
                            u.vp.pan = next_pan;
                        });
                    }),
                },
                cx,
            );
            canvas_inner = canvas_inner.child(mm.pin(None, None, Some(10.0), Some(10.0)));
        }

        let canvas = el()
            .key(format!("{}/canvas", self.key))
            .grow(1.0)
            .min_w(180.0)
            .h(canvas_h)
            .radius(theme.border_radius)
            .fill(rec)
            .clip_rounded(theme.border_radius)
            .child(canvas_inner)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(theme.border_radius)
                    .border(1.0, theme.color_border_secondary)
                    .inert(),
            );

        let header = self.build_toolbar(
            cx,
            active_layout,
            ctrl_layout,
            active_hops,
            show_bridges,
            &ui.vp,
            match_ids.len(),
            active_match_idx,
            node_center_map,
            search_targets,
            center,
            user_zoom,
            &store,
            &scope,
        );

        let canvas = self
            .parts
            .apply_part(NetworkGraphPart::Canvas, canvas, theme);
        let mut body_row = row()
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .items_stretch()
            .child(canvas);
        if let Some(sidx) = sel_idx {
            let detail = self.build_detail_card(
                cx,
                &net,
                sidx,
                &ui.collapsed_neighbors_of,
                &palette,
                is_zh,
                &store,
                &scope,
            );
            body_row = body_row.child(self.parts.apply_part(
                NetworkGraphPart::DetailCard,
                detail,
                theme,
            ));
        }

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(
                self.parts
                    .apply_part(NetworkGraphPart::Header, header, theme),
            )
            .child(body_row);

        if self.show_legend && !net.groups.is_empty() {
            let legend = self.build_group_legend(
                cx,
                &net,
                &ui.hidden_groups,
                show_bridges,
                bridge_accent,
                &palette,
                is_zh,
                &store,
                &scope,
            );
            root = root.child(
                self.parts
                    .apply_part(NetworkGraphPart::Legend, legend, theme),
            );
        }

        let has_active_view = ui.selected_id.is_some()
            || (user_zoom - 1.0).abs() > 1e-3
            || pan[0].abs() > 0.5
            || pan[1].abs() > 0.5
            || ui.hover_node.is_some()
            || ui.hover_edge.is_some();
        if has_active_view {
            let (st_es, sc_es, k_es) = (store, scope, self.key);
            root = root.on_escape_handler(TxHandler::from_erased(move |_, tx| {
                st_es.update(&sc_es, &k_es, NetworkUiState::default, |u| {
                    if u.selected_id.is_some() {
                        u.selected_id = None;
                    } else {
                        u.vp.reset_view();
                        u.hover_node = None;
                        u.hover_edge = None;
                    }
                });
                tx.instant();
            }));
        }

        self.parts.apply_root(root, theme)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_toolbar(
        &self,
        cx: &UiCtx,
        active_layout: NetworkLayout,
        ctrl_layout: bool,
        active_hops: NeighborhoodHops,
        show_bridges: bool,
        vp: &GraphViewportState,
        match_count: usize,
        active_match_idx: Option<usize>,
        node_center_map: Arc<HashMap<String, [f32; 2]>>,
        search_targets: Arc<Vec<(String, String)>>,
        content_center: [f32; 2],
        eff_z: f32,
        store: &antd_primitives::store::WidgetStore,
        scope: &str,
    ) -> El {
        if !self.show_toolbar {
            return row().w_full().min_w(0.0);
        }
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let mut chips = Vec::new();
        if self.show_layout_toggle {
            for (lay, lbl) in [
                (NetworkLayout::ForceDirected, if is_zh { "力导向" } else { "Force" }),
                (NetworkLayout::Circular, if is_zh { "环形" } else { "Circular" }),
                (NetworkLayout::Radial, if is_zh { "辐射" } else { "Radial" }),
            ] {
                let (st_l, sc_l, k_l) = (store.clone(), scope.to_owned(), self.key.clone());
                chips.push(build_chip_button(
                    format!("{}/layout-{lay:?}", self.key),
                    lbl,
                    active_layout == lay,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_layout {
                            st_l.update(&sc_l, &k_l, NetworkUiState::default, |u| {
                                u.layout_override = Some(lay);
                                u.node_offsets.clear();
                                u.is_dragging = false;
                                u.vp.reset_view();
                            });
                        }
                    }),
                ));
            }
        }

        // 1-hop / 2-hop neighborhood highlight toggle.
        for (hp, lbl) in [(NeighborhoodHops::One, "1-hop"), (NeighborhoodHops::Two, "2-hop")] {
            let (st_h, sc_h, k_h) = (store.clone(), scope.to_owned(), self.key.clone());
            chips.push(build_chip_button(
                format!("{}/hop-{}", self.key, hp.count()),
                lbl,
                active_hops == hp,
                theme,
                TxHandler::from_erased(move |_, tx| {
                    st_h.update(&sc_h, &k_h, NetworkUiState::default, |u| {
                        u.hops_override = Some(hp);
                    });
                    tx.instant();
                }),
            ));
        }

        // Tarjan bridge edge highlight toggle.
        let (st_b, sc_b, k_b) = (store.clone(), scope.to_owned(), self.key.clone());
        chips.push(build_chip_button(
            format!("{}/bridge-toggle", self.key),
            if is_zh { "桥边" } else { "Bridges" },
            show_bridges,
            theme,
            TxHandler::from_erased(move |_, tx| {
                st_b.update(&sc_b, &k_b, NetworkUiState::default, |u| {
                    let cur = u.bridge_override.unwrap_or(show_bridges);
                    u.bridge_override = Some(!cur);
                });
                tx.instant();
            }),
        ));

        let (st_zi, sc_zi, k_zi) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_zo, sc_zo, k_zo) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_ft, sc_ft, k_ft) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_rs, sc_rs, k_rs) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_mm, sc_mm, k_mm) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_sq, sc_sq, k_sq) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_ss, sc_ss, k_ss) = (store.clone(), scope.to_owned(), self.key.clone());
        let nc_sq = Arc::clone(&node_center_map);
        let nc_ss = node_center_map;
        let tg_sq = Arc::clone(&search_targets);
        let tg_ss = search_targets;

        build_graph_toolbar(
            GraphToolbarSpec {
                key: self.key.clone(),
                title: self.title.clone(),
                controls_slot: chips,
                zoom: vp.zoom,
                minimap_open: vp.minimap_open,
                show_minimap_toggle: self.show_minimap,
                show_search: self.show_search,
                search_query: vp.search_query.clone(),
                search_match_count: match_count,
                search_active_idx: active_match_idx,
                callbacks: GraphToolbarCallbacks {
                    on_zoom_in: TxHandler::from_erased(move |_, _| {
                        st_zi.update(&sc_zi, &k_zi, NetworkUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_zoom_out: TxHandler::from_erased(move |_, _| {
                        st_zo.update(&sc_zo, &k_zo, NetworkUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.0 / 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_fit_view: TxHandler::from_erased(move |_, _| {
                        st_ft.update(&sc_ft, &k_ft, NetworkUiState::default, |u| {
                            u.vp.reset_view();
                            u.is_dragging = false;
                        });
                    }),
                    on_reset: TxHandler::from_erased(move |_, _| {
                        st_rs.update(&sc_rs, &k_rs, NetworkUiState::default, |u| {
                            u.vp.reset_view();
                            u.vp.sync_search_query(String::new());
                            u.collapsed_neighbors_of.clear();
                            u.node_offsets.clear();
                            u.is_dragging = false;
                        });
                    }),
                    on_expand_all: None,
                    on_collapse_all: None,
                    on_toggle_minimap: Some(TxHandler::from_erased(move |_, _| {
                        st_mm.update(&sc_mm, &k_mm, NetworkUiState::default, |u| {
                            u.vp.minimap_open = !u.vp.minimap_open;
                        });
                    })),
                    on_search_change: Some(Rc::new(move |q, _| {
                        let ms = collect_match_ids(
                            tg_sq.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                            &q,
                        );
                        st_sq.update(&sc_sq, &k_sq, NetworkUiState::default, |u| {
                            u.vp.sync_search_query(q);
                            u.is_dragging = false;
                            if let Some(first) = ms.first()
                                && let Some(&nc) = nc_sq.get(first)
                            {
                                u.vp.pan = center_on_node(nc, content_center, eff_z);
                            }
                        });
                    })),
                    on_search_step: Some(Rc::new(move |delta, _| {
                        st_ss.update(&sc_ss, &k_ss, NetworkUiState::default, |u| {
                            u.is_dragging = false;
                            let ms = collect_match_ids(
                                tg_ss.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                                &u.vp.search_query,
                            );
                            u.vp.step_search(delta, ms.len());
                            if let Some(idx) = u.vp.clamped_search_idx(ms.len())
                                && let Some(&nc) = nc_ss.get(&ms[idx])
                            {
                                u.vp.pan = center_on_node(nc, content_center, eff_z);
                            }
                        });
                    })),
                },
            },
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_group_legend(
        &self,
        cx: &UiCtx,
        net: &ComputedNetwork,
        hidden_groups: &HashSet<String>,
        show_bridges: bool,
        bridge_accent: Color,
        palette: &[Color; 10],
        is_zh: bool,
        store: &antd_primitives::store::WidgetStore,
        scope: &str,
    ) -> El {
        let theme = cx.theme();
        let rec = chart_recessed(theme);
        let mut legend = row().w_full().min_w(0.0).flex_wrap().gap(6.0).center_y();
        for (gi, gname) in net.groups.iter().enumerate() {
            let visible = !hidden_groups.contains(gname);
            let gc = palette[gi % palette.len()];
            let count = net.nodes.iter().filter(|n| n.group_idx == gi).count();
            let g_toggle = gname.clone();
            let (st_g, sc_g, k_g) = (store.clone(), scope.to_owned(), self.key.clone());
            let fg = ensure_chart_aa_contrast(theme.color_text, rec, theme.dark);
            let suf_fg = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);
            legend = legend.child(
                row()
                    .key(format!("{}/group-{gi}", self.key))
                    .role("button")
                    .label(format!("{gname} ({count})"))
                    .checked(visible)
                    .px(8.0)
                    .h(22.0)
                    .gap(5.0)
                    .radius(theme.border_radius_sm)
                    .fill(rec)
                    .border(
                        1.0,
                        if visible {
                            gc.alpha(0.55)
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .opacity(if visible { 1.0 } else { 0.45 })
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_g.update(&sc_g, &k_g, NetworkUiState::default, |u| {
                            if u.hidden_groups.contains(&g_toggle) {
                                u.hidden_groups.remove(&g_toggle);
                            } else {
                                u.hidden_groups.insert(g_toggle.clone());
                            }
                        });
                    }))
                    .child(
                        el().size(8.0, 8.0)
                            .radius(4.0)
                            .shrink_by(0.0)
                            .fill(if visible {
                                gc
                            } else {
                                theme.color_text_quaternary
                            }),
                    )
                    .child(
                        text(gname.clone())
                            .font(TextStyle::new(11.0, 500.0).lh(14.0))
                            .color(fg),
                    )
                    .child(
                        text(count.to_string())
                            .font(theme.font_tabular(10.0).lh(13.0))
                            .color(suf_fg),
                    ),
            );
        }
        if net.bridge_count > 0 {
            let b_fg = ensure_chart_aa_contrast(bridge_accent, rec, theme.dark);
            legend = legend.child(
                row()
                    .key(format!("{}/bridge-legend", self.key))
                    .px(8.0)
                    .h(22.0)
                    .gap(5.0)
                    .radius(theme.border_radius_sm)
                    .fill(rec)
                    .border(
                        1.0,
                        if show_bridges {
                            bridge_accent.alpha(0.65)
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .opacity(if show_bridges { 1.0 } else { 0.48 })
                    .center_y()
                    .child(
                        row()
                            .gap(2.0)
                            .center_y()
                            .child(el().w(6.0).h(2.0).radius(1.0).fill(bridge_accent))
                            .child(el().w(6.0).h(2.0).radius(1.0).fill(bridge_accent)),
                    )
                    .child(
                        text(if is_zh {
                            format!("关键桥边: {}", net.bridge_count)
                        } else {
                            format!("Bridges: {}", net.bridge_count)
                        })
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(b_fg),
                    ),
            );
        }
        if !net.hidden_by_collapse.is_empty() {
            legend = legend.child(
                text(if is_zh {
                    format!("已折叠 {} 个非桥邻居", net.hidden_by_collapse.len())
                } else {
                    format!("{} non-bridge hidden", net.hidden_by_collapse.len())
                })
                .font(theme.font_tabular(10.5).lh(14.0))
                .color(ensure_chart_aa_contrast(
                    theme.color_text_secondary,
                    chart_surface(theme),
                    theme.dark,
                )),
            );
        }
        legend
    }

    #[allow(clippy::too_many_arguments)]
    fn build_detail_card(
        &self,
        cx: &UiCtx,
        net: &ComputedNetwork,
        sel_idx: usize,
        collapsed_neighbors_of: &HashSet<String>,
        palette: &[Color; 10],
        is_zh: bool,
        store: &antd_primitives::store::WidgetStore,
        scope: &str,
    ) -> El {
        let theme = cx.theme();
        let node = &net.nodes[sel_idx];
        let card_bg = chart_tooltip_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, card_bg, theme.dark);
        let accent = node
            .explicit_color
            .unwrap_or(palette[node.group_idx % palette.len()]);

        let mut in_neighbors: Vec<usize> = Vec::new();
        let mut out_neighbors: Vec<usize> = Vec::new();
        let mut non_bridge_nbs: HashSet<usize> = HashSet::new();
        let mut bridge_nbs: HashSet<usize> = HashSet::new();
        for e in &net.edges {
            if e.is_self_loop {
                continue;
            }
            if e.src == sel_idx {
                if !out_neighbors.contains(&e.tgt) {
                    out_neighbors.push(e.tgt);
                }
                if e.is_bridge {
                    bridge_nbs.insert(e.tgt);
                } else {
                    non_bridge_nbs.insert(e.tgt);
                }
            } else if e.tgt == sel_idx {
                if !in_neighbors.contains(&e.src) {
                    in_neighbors.push(e.src);
                }
                if e.is_bridge {
                    bridge_nbs.insert(e.src);
                } else {
                    non_bridge_nbs.insert(e.src);
                }
            }
        }
        let collapsible_count = non_bridge_nbs
            .iter()
            .filter(|nb| !bridge_nbs.contains(nb))
            .count();
        let is_collapsed_here = collapsed_neighbors_of.contains(&node.id);

        let (st_cl, sc_cl, k_cl) = (store.clone(), scope.to_owned(), self.key.clone());
        let mut card = col()
            .key(format!("{}/detail-card", self.key))
            .w(228.0)
            .min_w(0.0)
            .shrink_by(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius)
            .fill(card_bg)
            .border(1.0, theme.color_border)
            .clip_x()
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .justify_between()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(node.label.clone())
                            .grow(1.0)
                            .min_w(0.0)
                            .font(theme.font_strong())
                            .color(theme.color_text)
                            .truncate(),
                    )
                    .child(
                        el().key(format!("{}/detail-close", self.key))
                            .role("button")
                            .label(if is_zh { "关闭详情卡片" } else { "Close detail card" })
                            .size(20.0, 20.0)
                            .radius(4.0)
                            .fill(rec)
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center()
                            .on_press(TxHandler::from_erased(move |_, _| {
                                st_cl.update(&sc_cl, &k_cl, NetworkUiState::default, |u| {
                                    u.selected_id = None;
                                });
                            }))
                            .child(
                                text("×")
                                    .font(TextStyle::new(13.0, 600.0).lh(14.0))
                                    .color(theme.color_text),
                            ),
                    ),
            )
            .child(
                row().child(
                    el().px(6.0)
                        .h(20.0)
                        .radius(4.0)
                        .fill(accent)
                        .center_y()
                        .child(
                            text(node.group_key.clone())
                                .font(TextStyle::new(10.5, 600.0).lh(13.0))
                                .color(best_contrast_ink(accent)),
                        ),
                ),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(
                        text(if is_zh { "总度 / 入 / 出" } else { "Deg / In / Out" })
                            .font(theme.font_sm())
                            .color(sec_fg),
                    )
                    .child(
                        text(format!(
                            "{} / {} / {}",
                            net.total_degree[sel_idx],
                            net.in_degree[sel_idx],
                            net.out_degree[sel_idx]
                        ))
                        .font(theme.font_tabular(11.0).lh(14.0))
                        .color(theme.color_text),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(text(if is_zh { "节点权重" } else { "Weight" }).font(theme.font_sm()).color(sec_fg))
                    .child(
                        text(format_chart_number(node.weight, 1))
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.color_text),
                    ),
            );

        for (k, v) in &node.metrics {
            card = card.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .justify_between()
                    .gap(6.0)
                    .child(text(k.clone()).font(theme.font_sm()).color(sec_fg).truncate())
                    .child(
                        text(v.clone())
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.color_text),
                    ),
            );
        }

        let nid_col = node.id.clone();
        let (st_nb, sc_nb, k_nb) = (store.clone(), scope.to_owned(), self.key.clone());
        let btn_lbl = if is_collapsed_here {
            if is_zh { "展开非桥邻居".to_owned() } else { "Expand neighbors".to_owned() }
        } else if is_zh {
            format!("折叠非桥邻居 ({collapsible_count})")
        } else {
            format!("Hide non-bridge ({collapsible_count})")
        };
        if collapsible_count > 0 || is_collapsed_here {
            card = card.child(build_chip_button(
                format!("{}/toggle-nonbridge", self.key),
                &btn_lbl,
                is_collapsed_here,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_nb.update(&sc_nb, &k_nb, NetworkUiState::default, |u| {
                        if u.collapsed_neighbors_of.contains(&nid_col) {
                            u.collapsed_neighbors_of.remove(&nid_col);
                        } else {
                            u.collapsed_neighbors_of.insert(nid_col.clone());
                        }
                    });
                }),
            ));
        } else {
            card = card.child(
                text(if is_zh {
                    "仅含桥边邻居 (不可折叠)"
                } else {
                    "Bridge-only neighbors"
                })
                .font(TextStyle::new(10.0, 400.0).lh(13.0))
                .color(sec_fg),
            );
        }

        if !in_neighbors.is_empty() {
            card = card.child(
                text(if is_zh { "入度邻居" } else { "In neighbors" })
                    .font(TextStyle::new(10.5, 600.0).lh(13.0))
                    .color(sec_fg),
            );
            let mut pills = row().w_full().flex_wrap().gap(4.0);
            for (pos, nb_i) in in_neighbors.into_iter().take(6).enumerate() {
                let nb_id = net.nodes[nb_i].id.clone();
                let nb_lbl = net.nodes[nb_i].label.clone();
                let (st_j, sc_j, k_j) = (store.clone(), scope.to_owned(), self.key.clone());
                pills = pills.child(build_chip_button(
                    format!("{}/in-{pos}", self.key),
                    &nb_lbl,
                    false,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_j.update(&sc_j, &k_j, NetworkUiState::default, |u| {
                            u.selected_id = Some(nb_id.clone());
                        });
                    }),
                ));
            }
            card = card.child(pills);
        }

        if !out_neighbors.is_empty() {
            card = card.child(
                text(if is_zh { "出度邻居" } else { "Out neighbors" })
                    .font(TextStyle::new(10.5, 600.0).lh(13.0))
                    .color(sec_fg),
            );
            let mut pills = row().w_full().flex_wrap().gap(4.0);
            for (pos, nb_i) in out_neighbors.into_iter().take(6).enumerate() {
                let nb_id = net.nodes[nb_i].id.clone();
                let nb_lbl = net.nodes[nb_i].label.clone();
                let (st_j, sc_j, k_j) = (store.clone(), scope.to_owned(), self.key.clone());
                pills = pills.child(build_chip_button(
                    format!("{}/out-{pos}", self.key),
                    &nb_lbl,
                    false,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_j.update(&sc_j, &k_j, NetworkUiState::default, |u| {
                            u.selected_id = Some(nb_id.clone());
                        });
                    }),
                ));
            }
            card = card.child(pills);
        }

        card
    }
}

fn place_tooltip(anchor: [f32; 2], w: f32, h: f32, tip_w: f32, tip_h: f32) -> (f32, f32) {
    let tx = (if anchor[0] > w * 0.58 {
        anchor[0] - tip_w - 14.0
    } else {
        anchor[0] + 14.0
    })
    .clamp(4.0, (w - tip_w - 4.0).max(4.0));
    let ty = (if anchor[1] > h * 0.62 {
        anchor[1] - tip_h - 10.0
    } else {
        anchor[1] + 10.0
    })
    .clamp(4.0, (h - tip_h - 4.0).max(4.0));
    (tx, ty)
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    fn sample_graph() -> (Vec<NetworkNode>, Vec<NetworkEdge>) {
        let nodes = vec![
            NetworkNode::new("a", "A").group("core").weight(5.0),
            NetworkNode::new("b", "B").group("core").weight(3.0),
            NetworkNode::new("c", "C").group("core").weight(3.0),
            NetworkNode::new("d", "D").group("edge").weight(2.0),
            NetworkNode::new("e", "E").group("isolated").weight(1.0),
        ];
        let edges = vec![
            NetworkEdge::new("a", "b").weight(2.0),
            NetworkEdge::new("b", "c").weight(2.0),
            NetworkEdge::new("c", "a").weight(2.0),
            NetworkEdge::new("b", "a").label("retry").weight(1.0),
            NetworkEdge::new("a", "a").label("self"),
            NetworkEdge::new("c", "d").weight(1.5),
            NetworkEdge::new("a", "missing"),
        ];
        (nodes, edges)
    }

    #[test]
    fn force_layout_is_deterministic_finite_and_separated() {
        let (nodes, edges) = sample_graph();
        let a = build_computed_network(
            &nodes, &edges, NetworkLayout::ForceDirected, 42, 120, None,
            &HashSet::new(), &HashSet::new(), 640.0, 400.0,
        );
        let b = build_computed_network(
            &nodes, &edges, NetworkLayout::ForceDirected, 42, 120, None,
            &HashSet::new(), &HashSet::new(), 640.0, 400.0,
        );
        assert_eq!(a.nodes.len(), 5);
        assert_eq!(a.edges.len(), 6);
        for (na, nb) in a.nodes.iter().zip(&b.nodes) {
            assert!(na.pos[0].is_finite() && na.pos[1].is_finite());
            assert!((na.pos[0] - nb.pos[0]).abs() < 1e-6);
            assert!((na.pos[1] - nb.pos[1]).abs() < 1e-6);
        }
        let spread =
            (a.nodes[0].pos[0] - a.nodes[3].pos[0]).hypot(a.nodes[0].pos[1] - a.nodes[3].pos[1]);
        assert!(spread > 10.0);
    }

    #[test]
    fn one_hop_and_two_hop_neighborhoods_distinguish_depth() {
        let nodes = vec![
            NetworkNode::new("n0", "0"),
            NetworkNode::new("n1", "1"),
            NetworkNode::new("n2", "2"),
            NetworkNode::new("n3", "3"),
        ];
        let edges = vec![
            NetworkEdge::new("n0", "n1"),
            NetworkEdge::new("n1", "n2"),
            NetworkEdge::new("n2", "n3"),
        ];
        let net = build_computed_network(
            &nodes, &edges, NetworkLayout::ForceDirected, 3, 40, None,
            &HashSet::new(), &HashSet::new(), 500.0, 320.0,
        );
        let h1 = compute_hop_distances(&net.edges, &net.visible_nodes, 0, NeighborhoodHops::One.count());
        assert_eq!(h1.get(&0), Some(&0));
        assert_eq!(h1.get(&1), Some(&1));
        assert!(!h1.contains_key(&2));

        let h2 = compute_hop_distances(&net.edges, &net.visible_nodes, 0, NeighborhoodHops::Two.count());
        assert_eq!(h2.get(&2), Some(&2));
        assert!(!h2.contains_key(&3));
    }

    #[test]
    fn node_drag_offset_math_scales_by_zoom_and_guards_nan() {
        let off = apply_node_drag_offset([100.0, 100.0], [10.0, -5.0], [40.0, 20.0], 2.0);
        assert!((off[0] - 30.0).abs() < 1e-4);
        assert!((off[1] - 5.0).abs() < 1e-4);

        let safe = apply_node_drag_offset([0.0, 0.0], [f32::NAN, 2.0], [10.0, f32::INFINITY], 0.0);
        assert_eq!(safe, [10.0, 2.0]);
    }

    #[test]
    fn circular_and_radial_preserve_true_circle_geometry() {
        let (nodes, edges) = sample_graph();
        let circ = build_computed_network(
            &nodes, &edges, NetworkLayout::Circular, 1, 80, None,
            &HashSet::new(), &HashSet::new(), 700.0, 400.0,
        );
        let r0 = (circ.nodes[0].pos[0] - 350.0).hypot(circ.nodes[0].pos[1] - 200.0);
        for nd in &circ.nodes {
            let r = (nd.pos[0] - 350.0).hypot(nd.pos[1] - 200.0);
            assert!((r - r0).abs() < 1e-2);
        }

        let rad = build_computed_network(
            &nodes, &edges, NetworkLayout::Radial, 1, 80, Some("a"),
            &HashSet::new(), &HashSet::new(), 700.0, 400.0,
        );
        assert!((rad.nodes[0].pos[0] - 350.0).abs() < 1e-3);
        assert!((rad.nodes[0].pos[1] - 200.0).abs() < 1e-3);
        assert!(rad.nodes[4].layer >= 2);
    }

    #[test]
    fn detects_bridges_parallel_offsets_and_collapses_non_bridge_neighbors() {
        let (nodes, edges) = sample_graph();
        let mut col_set = HashSet::new();
        col_set.insert("c".to_owned());
        let net = build_computed_network(
            &nodes, &edges, NetworkLayout::ForceDirected, 7, 80, None,
            &HashSet::new(), &col_set, 640.0, 400.0,
        );
        let ab: Vec<_> = net
            .edges
            .iter()
            .filter(|e| (e.src == 0 && e.tgt == 1) || (e.src == 1 && e.tgt == 0))
            .collect();
        assert_eq!(ab.len(), 2);
        assert!(ab[0].curve_offset.abs() > 1.0 && ab[1].curve_offset.abs() > 1.0);
        assert!(!ab[0].is_bridge && !ab[1].is_bridge);

        let cd = net.edges.iter().find(|e| e.src == 2 && e.tgt == 3).unwrap();
        assert!(cd.is_bridge);
        assert_eq!(net.bridge_count, 1);

        assert!(net.hidden_by_collapse.contains(&1));
        assert!(!net.hidden_by_collapse.contains(&3));
    }

    #[test]
    fn dragged_node_edges_bridges_and_halos_align_under_unified_transform() {
        let (nodes, edges) = sample_graph();
        let (cw, ch) = (680.0_f32, 430.0_f32);
        let center = [cw * 0.5, ch * 0.5];
        for (zoom, pan) in [
            (0.4_f32, [0.0, 0.0]),
            (0.7, [-45.0, 32.0]),
            (1.0, [24.0, -18.0]),
            (1.5, [80.0, 40.0]),
            (2.0, [-120.0, 90.0]),
        ] {
            let mut net = build_computed_network(
                &nodes,
                &edges,
                NetworkLayout::ForceDirected,
                19,
                100,
                None,
                &HashSet::new(),
                &HashSet::new(),
                cw,
                ch,
            );
            // Drag node "c" (index 2, incident to Tarjan bridge c->d AND core cycle a-b-c).
            let c_idx = net.nodes.iter().position(|n| n.id == "c").unwrap();
            let base_pos = net.nodes[c_idx].pos;
            let off = apply_node_drag_offset(base_pos, [0.0, 0.0], [180.0, -140.0], zoom);
            let mut offsets = HashMap::new();
            offsets.insert("c".to_owned(), off);
            apply_offsets_and_recompute_halos(&mut net, &offsets, cw, ch);

            let expected_c_screen = world_to_screen(net.nodes[c_idx].pos, center, zoom, pan);
            let expected_c_pos = [base_pos[0] + off[0], base_pos[1] + off[1]];
            assert!((net.nodes[c_idx].pos[0] - expected_c_pos[0]).abs() < 1e-4);
            assert!((net.nodes[c_idx].pos[1] - expected_c_pos[1]).abs() < 1e-4);

            // Hit-test directly on dragged screen position must resolve to node "c".
            let (hit_n, _) = hit_test_network(&net, expected_c_screen, center, zoom, pan);
            assert_eq!(hit_n, Some(c_idx), "zoom={zoom} pan={pan:?} hit miss on dragged node");

            // Every incident regular edge and Tarjan bridge must share exact screen endpoints.
            let mut saw_bridge = false;
            let mut saw_regular = false;
            for e in &net.edges {
                if e.is_self_loop || (e.src != c_idx && e.tgt != c_idx) {
                    continue;
                }
                let (p0, ctrl, p1) =
                    network_edge_screen_pts(&net, e, center, zoom, pan).expect("finite edge");
                assert!(ctrl[0].is_finite() && ctrl[1].is_finite());
                if e.src == c_idx {
                    assert!((p0[0] - expected_c_screen[0]).abs() < 1e-3);
                    assert!((p0[1] - expected_c_screen[1]).abs() < 1e-3);
                } else {
                    assert!((p1[0] - expected_c_screen[0]).abs() < 1e-3);
                    assert!((p1[1] - expected_c_screen[1]).abs() < 1e-3);
                }
                if e.is_bridge {
                    saw_bridge = true;
                } else {
                    saw_regular = true;
                }
            }
            assert!(saw_bridge && saw_regular);

            // Recomputed community halo must strictly contain dragged node "c" in screen space.
            let gidx = net.nodes[c_idx].group_idx;
            let &(_, hcenter, hrad) = net
                .community_halos
                .iter()
                .find(|(gi, _, _)| *gi == gidx)
                .expect("halo for core community");
            let hc_screen = world_to_screen(hcenter, center, zoom, pan);
            let dist = (expected_c_screen[0] - hc_screen[0])
                .hypot(expected_c_screen[1] - hc_screen[1]);
            assert!(
                dist + scaled_node_radius(net.nodes[c_idx].radius, zoom) <= hrad * zoom + 1e-2,
                "zoom={zoom} dragged node escaped community halo: dist={dist:.2} r={:.2}",
                hrad * zoom
            );
        }
    }

    #[test]
    fn handles_empty_single_duplicate_nan_and_renders_both_themes() {
        let (nodes, edges) = sample_graph();
        let bad_nodes = vec![
            NetworkNode::new("x", "X").weight(f64::NAN),
            NetworkNode::new("x", "Dup"),
        ];
        let bad_edges = vec![NetworkEdge::new("x", "x").weight(f64::INFINITY)];
        let net = build_computed_network(
            &bad_nodes, &bad_edges, NetworkLayout::ForceDirected, 9, 40, None,
            &HashSet::new(), &HashSet::new(), 480.0, 320.0,
        );
        assert_eq!(net.nodes.len(), 1);
        assert!(net.nodes[0].pos[0].is_finite());

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = NetworkGraph::new("ng-empty", Vec::new(), Vec::new()).build(&cx);
            let _ = NetworkGraph::new("ng-ok", nodes.clone(), edges.clone())
                .title("Topology")
                .default_hops(NeighborhoodHops::Two)
                .highlight_bridges(true)
                .default_minimap_open(true)
                .build(&cx);
        }
    }
}
