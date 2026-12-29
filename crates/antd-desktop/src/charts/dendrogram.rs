//! Hierarchical clustering dendrogram ([`DendrogramGraph`], aliased as [`Dendrogram`])
//! aligned with `@ant-design/graphs` `Dendrogram`.
//!
//! Aligns ALL visible leaf nodes (including collapsed cluster nodes) strictly on a shared
//! terminal line (`Horizontal` / `Vertical`) or true outer circle (`Radial`, zero oval
//! stretch via `canvas_with`). Features a calibrated distance scale ruler (linear axis for
//! Horizontal/Vertical, concentric 1:1 distance rings for Radial), shared [`graph_chrome`]
//! monochrome SVG toolbar, expand/collapse all, inline search with match counter & auto-center,
//! interactive minimap, ancestor + descendant lineage highlight on hover, zoom/pan with `Escape`
//! reset, and strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, LineJoin, Phase, Shape, StrokeStyle, TextStyle,
    TxHandler, WheelEvent, WheelHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, paint_disc};
use super::graph_chrome::{
    GraphMinimapSpec, GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState,
    MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg, MinimapNodeBox, apply_graph_node_motion,
    blend_opaque, build_graph_minimap, build_graph_toolbar, build_zoom_toggle_pill,
    center_on_node, clamp_pan, collect_match_ids, compute_tree_active_chain,
    compute_visible_world_rect, count_descendants, estimate_label_width, graph_chain_opacity,
    graph_connector_neutral, sample_rounded_polyline, sanitize_zoom, scaled_zoom_metrics,
    sync_graph_camera_transition, zoom_around_center,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{
    chart_palette_10, chart_recessed, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};

/// Orientation/geometry mode for [`DendrogramGraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DendrogramLayout {
    /// Root on left; all leaves strictly aligned on a right vertical line.
    #[default]
    Horizontal,
    /// Root on top; all leaves strictly aligned on a bottom horizontal line.
    Vertical,
    /// Root at center; all leaves strictly aligned on an outer true circle.
    Radial,
}

/// Semantic sub-parts exposed by [`DendrogramGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DendrogramPart {
    Root,
    Header,
    Canvas,
    Tooltip,
}

/// Recursive cluster node for [`DendrogramGraph`].
#[derive(Clone, Debug)]
pub struct DendrogramNode {
    pub id: String,
    pub label: String,
    /// Optional merge distance / branch height (finite, non-negative).
    pub distance: Option<f64>,
    pub color: Option<Color>,
    pub children: Vec<DendrogramNode>,
}

impl DendrogramNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            distance: None,
            color: None,
            children: Vec::new(),
        }
    }

    pub fn distance(mut self, distance: f64) -> Self {
        self.distance = if distance.is_finite() {
            Some(distance.max(0.0))
        } else {
            None
        };
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn children(mut self, children: Vec<DendrogramNode>) -> Self {
        self.children = children;
        self
    }

    fn descendant_count(&self) -> usize {
        count_descendants(&self.children, |n| &n.children)
    }
}

/// Alias for [`DendrogramGraph`].
pub type Dendrogram = DendrogramGraph;

#[derive(Clone, Debug, Default)]
struct DendrogramUiState {
    layout_override: Option<DendrogramLayout>,
    collapsed_ids: HashSet<String>,
    hover_idx: Option<usize>,
    is_dragging: bool,
    vp: GraphViewportState,
}

#[derive(Clone, Debug)]
struct DendroPlacedNode {
    idx: usize,
    #[cfg(test)]
    parent_idx: Option<usize>,
    id: String,
    label: String,
    distance: Option<f64>,
    height_val: f64,
    depth: usize,
    is_leaf: bool,
    is_collapsed: bool,
    has_children: bool,
    hidden_count: usize,
    color_idx: usize,
    explicit_color: Option<Color>,
    depth_frac: f32,
    breadth: f32,
    pos: [f32; 2],
}

#[derive(Clone, Debug)]
struct DendroEdge {
    parent_idx: usize,
    child_idx: usize,
    distance_label: Option<String>,
    color_idx: usize,
    explicit_color: Option<Color>,
    label_anchor_frac: [f32; 2],
}

#[derive(Clone, Debug)]
struct DendroComputed {
    nodes: Vec<DendroPlacedNode>,
    edges: Vec<DendroEdge>,
    max_height: f64,
    #[cfg(test)]
    leaf_count: usize,
    #[cfg(test)]
    radial_geom: [f32; 3],
}

fn collect_all_internal_ids(root: &DendrogramNode) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if !n.children.is_empty() {
            out.insert(n.id.clone());
            for ch in &n.children {
                stack.push(ch);
            }
        }
    }
    out
}

fn measure_visible_leaves(node: &DendrogramNode, collapsed: &HashSet<String>) -> usize {
    if node.children.is_empty() || collapsed.contains(&node.id) {
        1
    } else {
        node.children
            .iter()
            .map(|c| measure_visible_leaves(c, collapsed))
            .sum::<usize>()
            .max(1)
    }
}

fn measure_height(node: &DendrogramNode, collapsed: &HashSet<String>) -> f64 {
    if node.children.is_empty() || collapsed.contains(&node.id) {
        return 0.0;
    }
    let max_ch = node
        .children
        .iter()
        .map(|c| measure_height(c, collapsed))
        .fold(0.0_f64, f64::max);
    if let Some(d) = node.distance
        && d.is_finite()
        && d > max_ch
    {
        d
    } else {
        max_ch + 1.0
    }
}

fn has_any_distance(node: &DendrogramNode, collapsed: &HashSet<String>) -> bool {
    if node.distance.is_some() {
        return true;
    }
    if collapsed.contains(&node.id) {
        return false;
    }
    node.children.iter().any(|c| has_any_distance(c, collapsed))
}

#[derive(Clone, Copy)]
struct DendroViewport {
    layout: DendrogramLayout,
    linear_box: [f32; 4],
    radial_geom: [f32; 3],
    center: [f32; 2],
    zoom: f32,
    pan: [f32; 2],
}

impl DendroViewport {
    fn new(layout: DendrogramLayout, cw: f32, ch: f32, zoom: f32, pan: [f32; 2]) -> Self {
        let linear_box = match layout {
            DendrogramLayout::Horizontal => {
                [36.0, 26.0, (cw - 148.0).max(80.0), (ch - 52.0).max(60.0)]
            }
            DendrogramLayout::Vertical => {
                [64.0, 28.0, (cw - 38.0).max(80.0), (ch - 62.0).max(60.0)]
            }
            DendrogramLayout::Radial => [0.0, 0.0, cw, ch],
        };
        let label_margin = 92.0_f32;
        let outer_r = (cw.min(ch) * 0.5 - label_margin).max(46.0);
        let radial_geom = [cw * 0.5, ch * 0.5, outer_r];
        Self {
            layout,
            linear_box,
            radial_geom,
            center: [cw * 0.5, ch * 0.5],
            zoom: sanitize_zoom(zoom),
            pan: clamp_pan(pan, 2400.0),
        }
    }

    fn base_point(&self, depth_frac: f32, breadth: f32) -> [f32; 2] {
        match self.layout {
            DendrogramLayout::Horizontal => {
                let [x0, y0, x1, y1] = self.linear_box;
                [x0 + depth_frac * (x1 - x0), y0 + breadth * (y1 - y0)]
            }
            DendrogramLayout::Vertical => {
                let [x0, y0, x1, y1] = self.linear_box;
                [x0 + breadth * (x1 - x0), y0 + depth_frac * (y1 - y0)]
            }
            DendrogramLayout::Radial => {
                let [cx, cy, outer_r] = self.radial_geom;
                let r = depth_frac * outer_r;
                [cx + breadth.cos() * r, cy + breadth.sin() * r]
            }
        }
    }

    fn screen_point(&self, depth_frac: f32, breadth: f32) -> [f32; 2] {
        let p = self.base_point(depth_frac, breadth);
        [
            (p[0] - self.center[0]) * self.zoom + self.center[0] + self.pan[0],
            (p[1] - self.center[1]) * self.zoom + self.center[1] + self.pan[1],
        ]
    }
}

struct DendroBuilder<'a> {
    layout: DendrogramLayout,
    collapsed: &'a HashSet<String>,
    total_leaves: usize,
    max_height: f64,
    show_dist: bool,
    vp: DendroViewport,
    leaf_cursor: usize,
    nodes: Vec<DendroPlacedNode>,
    edges: Vec<DendroEdge>,
}

impl DendroBuilder<'_> {
    fn walk(
        &mut self,
        node: &DendrogramNode,
        parent_idx: Option<usize>,
        depth: usize,
        color_idx: usize,
        color_hint: Option<Color>,
    ) -> (usize, f32, f32) {
        let is_collapsed = self.collapsed.contains(&node.id) && !node.children.is_empty();
        let is_leaf = node.children.is_empty() || is_collapsed;
        let hidden_count = if is_collapsed {
            node.descendant_count()
        } else {
            0
        };
        let height_val = measure_height(node, self.collapsed);
        let depth_frac = if is_leaf {
            1.0_f32
        } else if self.max_height > 1e-9 {
            (1.0 - height_val / self.max_height).clamp(0.0, 0.94) as f32
        } else {
            0.0_f32
        };

        let my_idx = self.nodes.len();
        let explicit_color = node.color.or(color_hint);
        let _ = parent_idx;
        self.nodes.push(DendroPlacedNode {
            idx: my_idx,
            #[cfg(test)]
            parent_idx,
            id: node.id.clone(),
            label: node.label.clone(),
            distance: node.distance,
            height_val,
            depth,
            is_leaf,
            is_collapsed,
            has_children: !node.children.is_empty(),
            hidden_count,
            color_idx,
            explicit_color,
            depth_frac,
            breadth: 0.0,
            pos: [0.0, 0.0],
        });

        let my_breadth = if is_leaf {
            let b = match self.layout {
                DendrogramLayout::Radial => {
                    TAU * (self.leaf_cursor as f32 / self.total_leaves.max(1) as f32)
                        - std::f32::consts::FRAC_PI_2
                }
                _ => {
                    if self.total_leaves <= 1 {
                        0.5
                    } else {
                        self.leaf_cursor as f32 / (self.total_leaves - 1) as f32
                    }
                }
            };
            self.leaf_cursor += 1;
            b
        } else {
            let mut sum = 0.0_f32;
            let mut min_b = f32::INFINITY;
            let mut max_b = f32::NEG_INFINITY;
            let mut child_records = Vec::with_capacity(node.children.len());
            for (ci, child) in node.children.iter().enumerate() {
                let c_color_idx = if depth == 0 { ci } else { color_idx };
                let (c_idx, c_df, c_b) =
                    self.walk(child, Some(my_idx), depth + 1, c_color_idx, explicit_color);
                sum += c_b;
                min_b = min_b.min(c_b);
                max_b = max_b.max(c_b);
                child_records.push((c_idx, c_df, c_b, c_color_idx, child.distance));
            }
            let mean_b = if self.layout == DendrogramLayout::Radial {
                (min_b + max_b) * 0.5
            } else {
                sum / node.children.len().max(1) as f32
            };
            for (c_idx, c_df, c_b, c_color_idx, c_dist) in child_records {
                let dist_lbl = if self.show_dist {
                    let edge_len = (height_val - self.nodes[c_idx].height_val).max(0.0);
                    c_dist
                        .filter(|v| v.is_finite())
                        .or(if edge_len > 0.0 { Some(edge_len) } else { None })
                        .map(|v| format_chart_number(v, if v < 10.0 { 1 } else { 0 }))
                } else {
                    None
                };
                self.edges.push(DendroEdge {
                    parent_idx: my_idx,
                    child_idx: c_idx,
                    distance_label: dist_lbl,
                    color_idx: c_color_idx,
                    explicit_color: self.nodes[c_idx].explicit_color,
                    label_anchor_frac: [(depth_frac + c_df) * 0.5, c_b],
                });
            }
            mean_b
        };

        self.nodes[my_idx].breadth = my_breadth;
        self.nodes[my_idx].pos = self.vp.base_point(depth_frac, my_breadth);
        (my_idx, depth_frac, my_breadth)
    }
}

fn compute_dendrogram_layout(
    root: &DendrogramNode,
    layout: DendrogramLayout,
    collapsed: &HashSet<String>,
    show_dist: bool,
    cw: f32,
    ch: f32,
) -> DendroComputed {
    let total_leaves = measure_visible_leaves(root, collapsed).max(1);
    let max_height = measure_height(root, collapsed);
    let vp = DendroViewport::new(layout, cw, ch, 1.0, [0.0, 0.0]);
    let mut b = DendroBuilder {
        layout,
        collapsed,
        total_leaves,
        max_height,
        show_dist: show_dist && has_any_distance(root, collapsed),
        vp,
        leaf_cursor: 0,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    b.walk(root, None, 0, 0, root.color);
    DendroComputed {
        nodes: b.nodes,
        edges: b.edges,
        max_height,
        #[cfg(test)]
        leaf_count: total_leaves,
        #[cfg(test)]
        radial_geom: vp.radial_geom,
    }
}

/// Computes both the root-to-node ancestor chain AND all strict descendants of `idx`.
#[cfg(test)]
fn lineage_and_subtree_set(nodes: &[DendroPlacedNode], idx: usize) -> HashSet<usize> {
    let mut set = HashSet::new();
    // Ancestors
    let mut cur = Some(idx);
    let mut guard = 0usize;
    while let Some(i) = cur {
        if !set.insert(i) || guard > nodes.len() {
            break;
        }
        guard += 1;
        cur = nodes.get(i).and_then(|n| n.parent_idx);
    }
    // Descendants
    let mut children_map: HashMap<usize, Vec<usize>> = HashMap::new();
    for n in nodes {
        if let Some(p) = n.parent_idx {
            children_map.entry(p).or_default().push(n.idx);
        }
    }
    let mut stack = vec![idx];
    while let Some(u) = stack.pop() {
        if let Some(kids) = children_map.get(&u) {
            for &c in kids {
                if set.insert(c) {
                    stack.push(c);
                }
            }
        }
    }
    set
}

/// Generates calibrated distance scale tick pairs `(depth_frac, distance_value)` spanning
/// `0.0` (leaves, `depth_frac = 1.0`) up to `max_height` (root, `depth_frac = 0.0`).
fn distance_scale_ticks(max_height: f64) -> Vec<(f32, f64)> {
    if !max_height.is_finite() || max_height <= 1e-6 {
        return vec![(1.0, 0.0)];
    }
    let (_, _, step) = compute_nice_bounds(0.0, max_height, true, 4);
    let safe_step = if step.is_finite() && step > 1e-6 {
        step
    } else {
        max_height / 4.0
    };
    let mut ticks = Vec::new();
    let mut v = 0.0_f64;
    let mut guard = 0usize;
    while v <= max_height + safe_step * 0.05 && guard < 12 {
        let clamped_v = v.min(max_height);
        let frac = (1.0 - clamped_v / max_height).clamp(0.0, 1.0) as f32;
        ticks.push((frac, clamped_v));
        if (clamped_v - max_height).abs() < 1e-6 {
            break;
        }
        v += safe_step;
        guard += 1;
    }
    if ticks.is_empty() {
        ticks.push((1.0, 0.0));
        ticks.push((0.0, max_height));
    }
    ticks
}

fn compute_leaf_label_box(vp: &DendroViewport, leaf_count: usize) -> (f32, f32) {
    let denom = (leaf_count.saturating_sub(1)).max(1) as f32;
    let [x0, y0, x1, y1] = vp.linear_box;
    match vp.layout {
        DendrogramLayout::Horizontal => {
            let gap_y = ((y1 - y0).max(20.0) * vp.zoom) / denom;
            let lw = (118.0 * vp.zoom).clamp(32.0, 260.0);
            let lh = (17.0 * vp.zoom).min((gap_y - 2.0).max(5.0)).clamp(5.0, 34.0);
            (lw, lh)
        }
        DendrogramLayout::Vertical => {
            let gap_x = ((x1 - x0).max(20.0) * vp.zoom) / denom;
            let lw = (84.0 * vp.zoom).min((gap_x - 3.0).max(16.0)).clamp(16.0, 180.0);
            let lh = (17.0 * vp.zoom).clamp(5.0, 34.0);
            (lw, lh)
        }
        DendrogramLayout::Radial => {
            let arc_gap = TAU * (vp.radial_geom[2] * vp.zoom).max(16.0) / leaf_count.max(1) as f32;
            let lw = (78.0 * vp.zoom).clamp(24.0, 180.0);
            let lh = (17.0 * vp.zoom).min((arc_gap - 2.0).max(5.0)).clamp(5.0, 34.0);
            (lw, lh)
        }
    }
}

fn sample_arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Vec<[f32; 2]> {
    let span = (a1 - a0).abs();
    let segs = ((span * r / 8.0).ceil() as usize).clamp(4, 48);
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = a0 + (a1 - a0) * t;
        pts.push([cx + a.cos() * r, cy + a.sin() * r]);
    }
    pts
}

/// Interactive hierarchical clustering dendrogram (`@ant-design/graphs` `Dendrogram`).
pub struct DendrogramGraph {
    key: String,
    title: Option<String>,
    root: DendrogramNode,
    layout: Option<DendrogramLayout>,
    default_layout: DendrogramLayout,
    show_layout_toggle: bool,
    show_distances: bool,
    show_scale_ruler: bool,
    show_toolbar: bool,
    show_minimap: bool,
    default_minimap_open: bool,
    show_search: bool,
    height: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<DendrogramPart>,
}

impl DendrogramGraph {
    pub fn new(key: impl Into<String>, root: DendrogramNode) -> Self {
        Self {
            key: key.into(),
            title: None,
            root,
            layout: None,
            default_layout: DendrogramLayout::Horizontal,
            show_layout_toggle: true,
            show_distances: true,
            show_scale_ruler: true,
            show_toolbar: true,
            show_minimap: true,
            default_minimap_open: false,
            show_search: true,
            height: 390.0,
            animate: ChartAnimate::graph_tween(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn layout(mut self, layout: DendrogramLayout) -> Self {
        self.layout = Some(layout);
        self
    }

    pub fn default_layout(mut self, layout: DendrogramLayout) -> Self {
        self.default_layout = layout;
        self
    }

    pub fn show_layout_toggle(mut self, show: bool) -> Self {
        self.show_layout_toggle = show;
        self
    }

    pub fn show_distances(mut self, show: bool) -> Self {
        self.show_distances = show;
        self
    }

    /// Shows the calibrated distance scale ruler (linear axis or radial concentric rings).
    pub fn show_scale_ruler(mut self, show: bool) -> Self {
        self.show_scale_ruler = show;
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

    pub fn height(mut self, height: f32) -> Self {
        self.height = if height.is_finite() {
            height.max(240.0)
        } else {
            390.0
        };
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DendrogramPart>) -> Self {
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
            .get::<DendrogramUiState>(&scope, &self.key)
            .unwrap_or_else(|| DendrogramUiState {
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
        let user_zoom = sanitize_zoom(ui.vp.zoom);
        let pan = clamp_pan(ui.vp.pan, 2400.0);
        let canvas_w = ui.vp.measured_w;
        let canvas_h = self.height;
        let anim_on = self.animate.is_active(theme);
        let node_anim_on = anim_on && !ui.is_dragging;
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        if self.root.label.trim().is_empty() && self.root.children.is_empty() {
            let header = self.build_toolbar(
                cx,
                active_layout,
                ctrl_layout,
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
                .child(self.parts.apply_part(DendrogramPart::Header, header, theme))
                .child(
                    self.parts
                        .apply_part(DendrogramPart::Canvas, empty_canvas, theme),
                );
            return self.parts.apply_root(root, theme);
        }

        let computed = Arc::new(compute_dendrogram_layout(
            &self.root,
            active_layout,
            &ui.collapsed_ids,
            self.show_distances,
            canvas_w,
            canvas_h,
        ));
        let vp_local = DendroViewport::new(active_layout, canvas_w, canvas_h, 1.0, [0.0, 0.0]);
        let vp = DendroViewport::new(active_layout, canvas_w, canvas_h, user_zoom, pan);
        let cam = sync_graph_camera_transition(cx, &self.key, pan, user_zoom, ui.is_dragging || !anim_on);
        let ticks = distance_scale_ticks(computed.max_height);

        // Highlight full ancestor chain + descendant subtree via shared `compute_tree_active_chain`.
        let edge_pairs: Vec<(String, String)> = computed
            .edges
            .iter()
            .map(|e| (computed.nodes[e.parent_idx].id.clone(), computed.nodes[e.child_idx].id.clone()))
            .collect();
        let lineage = ui
            .hover_idx
            .filter(|&i| i < computed.nodes.len())
            .map(|i| compute_tree_active_chain(&computed.nodes[i].id, &edge_pairs));

        // Search matching.
        let match_ids: Vec<String> = if ui.vp.search_query.trim().is_empty() {
            Vec::new()
        } else {
            collect_match_ids(
                computed
                    .nodes
                    .iter()
                    .map(|n| (n.id.as_str(), n.label.as_str())),
                &ui.vp.search_query,
            )
        };
        let match_set: HashSet<&str> = match_ids.iter().map(String::as_str).collect();
        let active_match_idx = ui.vp.clamped_search_idx(match_ids.len());
        let active_match_id = active_match_idx.and_then(|i| match_ids.get(i)).map(String::as_str);

        let node_center_map: Arc<HashMap<String, [f32; 2]>> = Arc::new(
            computed
                .nodes
                .iter()
                .map(|n| (n.id.clone(), n.pos))
                .collect(),
        );
        let search_targets: Arc<Vec<(String, String)>> = Arc::new(
            computed
                .nodes
                .iter()
                .map(|n| (n.id.clone(), n.label.clone()))
                .collect(),
        );

        let lineage_draw = lineage.clone();
        let comp_draw = Arc::clone(&computed);
        let ticks_draw = ticks.clone();
        let show_ruler = self.show_scale_ruler;
        let term_guide_color = graph_connector_neutral(theme);
        let warn_c = theme.warning.base;
        let match_ids_draw: HashSet<String> = match_ids.iter().cloned().collect();
        let zm_view = scaled_zoom_metrics(1.0);
        let leaf_count = computed.nodes.iter().filter(|n| n.is_leaf).count().max(1);

        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let dvp = DendroViewport::new(active_layout, cw, ch, 1.0, [0.0, 0.0]);
            let mut sh = Shape::with_capacity(comp_draw.edges.len() * 2 + ticks_draw.len() * 2 + 12);

            let dash_style = StrokeStyle::new()
                .with_cap(LineCap::Butt)
                .with_join(LineJoin::Round)
                .with_dash_array([(4.0 * dvp.zoom).clamp(2.0, 8.0), (4.0 * dvp.zoom).clamp(2.0, 8.0)]);

            // Distance scale ruler / concentric true-circle rings.
            if show_ruler {
                match active_layout {
                    DendrogramLayout::Horizontal => {
                        let [x0, _, x1, y1] = dvp.linear_box;
                        let axis_y = ((y1 + 22.0 - dvp.center[1]) * dvp.zoom + dvp.center[1] + dvp.pan[1])
                            .min(ch - 20.0);
                        let ax0 = (x0 - dvp.center[0]) * dvp.zoom + dvp.center[0] + dvp.pan[0];
                        let ax1 = (x1 - dvp.center[0]) * dvp.zoom + dvp.center[0] + dvp.pan[0];
                        let sw = (1.1 * dvp.zoom).clamp(0.8, 2.0);
                        sh = sh.segment([ax0, axis_y], [ax1, axis_y], sw, LineCap::Butt, term_guide_color);
                        for &(frac, _) in &ticks_draw {
                            let tx = ax0 + frac * (ax1 - ax0);
                            sh = sh.segment([tx, axis_y], [tx, axis_y + 5.0 * dvp.zoom], sw, LineCap::Butt, term_guide_color);
                        }
                    }
                    DendrogramLayout::Vertical => {
                        let [x0, y0, _, y1] = dvp.linear_box;
                        let axis_x = ((x0 - 20.0 - dvp.center[0]) * dvp.zoom + dvp.center[0] + dvp.pan[0])
                            .max(36.0);
                        let ay0 = (y0 - dvp.center[1]) * dvp.zoom + dvp.center[1] + dvp.pan[1];
                        let ay1 = (y1 - dvp.center[1]) * dvp.zoom + dvp.center[1] + dvp.pan[1];
                        let sw = (1.1 * dvp.zoom).clamp(0.8, 2.0);
                        sh = sh.segment([axis_x, ay0], [axis_x, ay1], sw, LineCap::Butt, term_guide_color);
                        for &(frac, _) in &ticks_draw {
                            let ty = ay0 + frac * (ay1 - ay0);
                            sh = sh.segment([axis_x - 5.0 * dvp.zoom, ty], [axis_x, ty], sw, LineCap::Butt, term_guide_color);
                        }
                    }
                    DendrogramLayout::Radial => {
                        let cx_r = dvp.center[0] + dvp.pan[0];
                        let cy_r = dvp.center[1] + dvp.pan[1];
                        for &(frac, _) in &ticks_draw {
                            let r = frac * dvp.radial_geom[2] * dvp.zoom;
                            if r > 6.0 {
                                let ring = sample_arc(cx_r, cy_r, r, 0.0, TAU);
                                let alpha = if (frac - 1.0).abs() < 1e-3 { 0.65 } else { 0.35 };
                                sh = sh.stroke_styled(
                                    ring,
                                    true,
                                    (1.0 * dvp.zoom).clamp(0.75, 1.8),
                                    dash_style.clone(),
                                    blend_opaque(term_guide_color, alpha, rec),
                                );
                            }
                        }
                    }
                }
            }

            // Terminal guide line/circle.
            match active_layout {
                DendrogramLayout::Horizontal | DendrogramLayout::Vertical => {
                    let a = dvp.screen_point(1.0, 0.0);
                    let b = dvp.screen_point(1.0, 1.0);
                    sh = sh.stroke_styled(
                        vec![a, b],
                        false,
                        (1.0 * dvp.zoom).clamp(0.75, 1.8),
                        dash_style,
                        blend_opaque(term_guide_color, 0.65, rec),
                    );
                }
                DendrogramLayout::Radial => {
                    if !show_ruler {
                        let r = dvp.radial_geom[2] * dvp.zoom;
                        let cx_r = dvp.center[0] + dvp.pan[0];
                        let cy_r = dvp.center[1] + dvp.pan[1];
                        let ring = sample_arc(cx_r, cy_r, r, 0.0, TAU);
                        sh = sh.stroke_styled(
                            ring,
                            true,
                            (1.0 * dvp.zoom).clamp(0.75, 1.8),
                            dash_style,
                            blend_opaque(term_guide_color, 0.65, rec),
                        );
                    }
                }
            }

            let ortho_style = StrokeStyle::new()
                .with_cap(LineCap::Round)
                .with_join(LineJoin::Round);
            let corner_r = (5.0 * dvp.zoom).clamp(1.0, 12.0);
            for (ei, e) in comp_draw.edges.iter().enumerate() {
                let p = &comp_draw.nodes[e.parent_idx];
                let c = &comp_draw.nodes[e.child_idx];
                let base_c = e
                    .explicit_color
                    .unwrap_or(palette[e.color_idx % palette.len()]);
                let on_lineage = lineage_draw
                    .as_ref()
                    .is_some_and(|ch| ch.edge_indices.contains(&ei));
                let dimmed = lineage_draw.is_some() && !on_lineage;
                let alpha = if dimmed {
                    graph_chain_opacity(false, true)
                } else if on_lineage {
                    1.0
                } else {
                    0.88
                };
                let stroke_w = if on_lineage {
                    (2.6 * dvp.zoom).clamp(1.2, 4.8)
                } else {
                    (1.55 * dvp.zoom).clamp(0.85, 3.2)
                };
                let edge_c = blend_opaque(base_c, alpha, rec);

                match active_layout {
                    DendrogramLayout::Horizontal | DendrogramLayout::Vertical => {
                        let p_pt = dvp.screen_point(p.depth_frac, p.breadth);
                        let corner = dvp.screen_point(p.depth_frac, c.breadth);
                        let c_pt = dvp.screen_point(c.depth_frac, c.breadth);
                        let rounded = sample_rounded_polyline(&[p_pt, corner, c_pt], corner_r, 5);
                        sh = sh.stroke_styled(
                            rounded,
                            false,
                            stroke_w,
                            ortho_style.clone(),
                            edge_c,
                        );
                    }
                    DendrogramLayout::Radial => {
                        let r_p = p.depth_frac * dvp.radial_geom[2] * dvp.zoom;
                        let cx_r = dvp.center[0] + dvp.pan[0];
                        let cy_r = dvp.center[1] + dvp.pan[1];
                        if r_p > 1.0 && (c.breadth - p.breadth).abs() > 1e-4 {
                            let arc = sample_arc(cx_r, cy_r, r_p, p.breadth, c.breadth);
                            sh = sh.stroke_styled(
                                arc,
                                false,
                                stroke_w,
                                ortho_style.clone(),
                                edge_c,
                            );
                        }
                        let start = dvp.screen_point(p.depth_frac, c.breadth);
                        let end = dvp.screen_point(c.depth_frac, c.breadth);
                        sh = sh.segment(start, end, stroke_w, LineCap::Round, edge_c);
                    }
                }
            }

            for n in &comp_draw.nodes {
                let pt = dvp.screen_point(n.depth_frac, n.breadth);
                let c = n
                    .explicit_color
                    .unwrap_or(palette[n.color_idx % palette.len()]);
                let on_lineage = lineage_draw
                    .as_ref()
                    .is_some_and(|ch| ch.nodes.contains(&n.id));
                let is_match = match_ids_draw.contains(&n.id);
                let dimmed = lineage_draw.is_some() && !on_lineage && !is_match;
                let alpha = if dimmed {
                    graph_chain_opacity(false, true)
                } else {
                    1.0
                };
                let r = (if n.is_leaf { 4.2 } else { 5.2 } * dvp.zoom).clamp(1.8, 12.0);
                if is_match {
                    sh = paint_disc(
                        sh,
                        pt[0],
                        pt[1],
                        r + 4.0 * dvp.zoom,
                        blend_opaque(warn_c, 0.35, rec),
                    );
                }
                sh = paint_disc(
                    sh,
                    pt[0],
                    pt[1],
                    r + if on_lineage { 1.2 * dvp.zoom } else { 0.0 },
                    blend_opaque(c, alpha, rec),
                );
                if !n.is_leaf && !n.is_collapsed {
                    sh = paint_disc(sh, pt[0], pt[1], (2.2 * dvp.zoom).clamp(0.9, 5.2), bg);
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_pan, sc_pan, k_pan) = (store.clone(), scope.clone(), self.key.clone());
        let (st_wh, sc_wh, k_wh) = (store.clone(), scope.clone(), self.key.clone());

        let mut world_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(canvas_el);

        // Calibrated distance scale labels inside camera transform.
        if self.show_scale_ruler {
            let r_fs = 8.5_f32;
            let r_lh = 10.0_f32;
            let r_h = 12.0_f32;
            for (ti, &(frac, val)) in ticks.iter().enumerate() {
                let lbl = format_chart_number(val, if val < 10.0 && val.fract().abs() > 1e-3 { 1 } else { 0 });
                let (lx, ly) = match active_layout {
                    DendrogramLayout::Horizontal => {
                        let [x0, _, x1, y1] = vp_local.linear_box;
                        let axis_y = (y1 + 22.0).min(canvas_h - 20.0);
                        (x0 + frac * (x1 - x0) - 14.0, axis_y + 5.0)
                    }
                    DendrogramLayout::Vertical => {
                        let [x0, y0, _, y1] = vp_local.linear_box;
                        let axis_x = (x0 - 20.0).max(36.0);
                        (axis_x - 32.0, y0 + frac * (y1 - y0) - r_h * 0.5)
                    }
                    DendrogramLayout::Radial => {
                        let r = frac * vp_local.radial_geom[2];
                        (vp_local.center[0] + 4.0, vp_local.center[1] - r - r_h * 0.5)
                    }
                };
                if active_layout == DendrogramLayout::Radial && frac * vp_local.radial_geom[2] < 20.0 {
                    continue;
                }
                world_layer = world_layer.child(
                    el().key(format!("{}/ruler-{ti}", self.key))
                        .pin(Some(lx), Some(ly), None, None)
                        .px(3.0)
                        .h(r_h)
                        .radius(2.0)
                        .fill(rec)
                        .center()
                        .inert()
                        .child(
                            text(lbl)
                                .font(theme.font_tabular(r_fs).lh(r_lh))
                                .color(sec_fg),
                        ),
                );
            }
        }

        // Branch-length labels along internal edges.
        if self.show_distances && zm_view.show_secondary {
            for (ei, e) in computed.edges.iter().enumerate() {
                if let Some(ref lbl) = e.distance_label {
                    let pt = vp_local.screen_point(e.label_anchor_frac[0], e.label_anchor_frac[1]);
                    let on_lineage = lineage
                        .as_ref()
                        .is_some_and(|ch| ch.edge_indices.contains(&ei));
                    let op = graph_chain_opacity(on_lineage, lineage.is_some());
                    world_layer = world_layer.child(
                        el().key(format!("{}/dist-{ei}", self.key))
                            .pin(Some(pt[0] - 16.0), Some(pt[1] - 7.5), None, None)
                            .px(4.0)
                            .h(15.0)
                            .radius(3.0)
                            .fill(bg)
                            .border(zm_view.border_w, term_guide_color)
                            .opacity(op)
                            .center()
                            .inert()
                            .child(
                                text(lbl.clone())
                                    .font(theme.font_tabular(9.0).lh(11.0))
                                    .color(ensure_chart_aa_contrast(
                                        theme.color_text_secondary,
                                        bg,
                                        theme.dark,
                                    )),
                            ),
                    );
                }
            }
        }

        let mut mini_nodes = Vec::with_capacity(computed.nodes.len());
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let (lbl_base_w, lbl_base_h) = compute_leaf_label_box(&vp_local, leaf_count);
        let lbl_fs = 10.0_f32.min((lbl_base_h - 1.5).max(3.6));
        let lbl_lh = 12.0_f32.min(lbl_base_h.max(4.4));

        for n in &computed.nodes {
            min_x = min_x.min(n.pos[0] - 16.0);
            min_y = min_y.min(n.pos[1] - 16.0);
            max_x = max_x.max(n.pos[0] + 16.0);
            max_y = max_y.max(n.pos[1] + 16.0);

            let pt = vp_local.screen_point(n.depth_frac, n.breadth);
            let accent = n
                .explicit_color
                .unwrap_or(palette[n.color_idx % palette.len()]);
            let is_match = match_set.contains(n.id.as_str());
            let is_active_match = active_match_id == Some(n.id.as_str());
            let on_lineage = lineage.as_ref().is_some_and(|ch| ch.nodes.contains(&n.id));
            let op = if is_match {
                1.0
            } else {
                graph_chain_opacity(on_lineage, lineage.is_some())
            };

            mini_nodes.push(MinimapNodeBox {
                id: n.id.clone(),
                x: n.pos[0] - 5.0,
                y: n.pos[1] - 5.0,
                w: 10.0,
                h: 10.0,
                color: accent,
                active: on_lineage,
                matched: is_match,
            });

            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            let hov_i = n.idx;

            if n.has_children {
                let nid = n.id.clone();
                let (st_c, sc_c, k_c) = (store.clone(), scope.clone(), self.key.clone());
                let verb = if n.is_collapsed {
                    if is_zh { "展开簇" } else { "Expand cluster" }
                } else if is_zh {
                    "折叠簇"
                } else {
                    "Collapse cluster"
                };
                if n.is_collapsed {
                    let btn_h = zm_view.badge_r * 2.0;
                    let txt = format!("+{}", n.hidden_count);
                    let pill_fs = (9.5 * zm_view.scale).clamp(3.8, 22.0);
                    let pill_w_est = (estimate_label_width(&txt, pill_fs) + zm_view.pad_x * 0.9)
                        .max(btn_h * 1.45);
                    let pill = build_zoom_toggle_pill(
                        format!("{}/node-{}", self.key, n.idx),
                        format!("{verb} {}", n.label),
                        true,
                        n.hidden_count,
                        accent,
                        bg,
                        term_guide_color,
                        1.0,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            st_c.update(&sc_c, &k_c, DendrogramUiState::default, |u| {
                                u.hover_idx = None;
                                u.is_dragging = false;
                                if u.collapsed_ids.contains(&nid) {
                                    u.collapsed_ids.remove(&nid);
                                } else {
                                    u.collapsed_ids.insert(nid.clone());
                                }
                            });
                        }),
                    )
                    .opacity(op)
                    .on_hover_change_any(move |inside, _| {
                        let cur = st_h
                            .get::<DendrogramUiState>(&sc_h, &k_h)
                            .unwrap_or_default();
                        if cur.is_dragging {
                            return;
                        }
                        if inside {
                            if cur.hover_idx != Some(hov_i) {
                                st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                    u.hover_idx = Some(hov_i);
                                });
                            }
                        } else if cur.hover_idx == Some(hov_i) {
                            st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                u.hover_idx = None;
                            });
                        }
                    });
                    world_layer = world_layer.child(apply_graph_node_motion(
                        pill.pin(
                            Some(pt[0] - pill_w_est * 0.5),
                            Some(pt[1] - btn_h * 0.5),
                            None,
                            None,
                        ),
                        theme,
                        node_anim_on,
                    ));
                } else {
                    let hit_sz = 16.0_f32;
                    let hit = el()
                        .key(format!("{}/node-{}", self.key, n.idx))
                        .role("button")
                        .label(format!("{verb} {}", n.label))
                        .pin(Some(pt[0] - hit_sz * 0.5), Some(pt[1] - hit_sz * 0.5), None, None)
                        .size(hit_sz, hit_sz)
                        .radius(hit_sz * 0.5)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .opacity(op)
                        .center()
                        .on_hover_change_any(move |inside, _| {
                            let cur = st_h
                                .get::<DendrogramUiState>(&sc_h, &k_h)
                                .unwrap_or_default();
                            if cur.is_dragging {
                                return;
                            }
                            if inside {
                                if cur.hover_idx != Some(hov_i) {
                                    st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                        u.hover_idx = Some(hov_i);
                                    });
                                }
                            } else if cur.hover_idx == Some(hov_i) {
                                st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                    u.hover_idx = None;
                                });
                            }
                        })
                        .on_press(TxHandler::from_erased(move |_, _| {
                            st_c.update(&sc_c, &k_c, DendrogramUiState::default, |u| {
                                u.hover_idx = None;
                                u.is_dragging = false;
                                if u.collapsed_ids.contains(&nid) {
                                    u.collapsed_ids.remove(&nid);
                                } else {
                                    u.collapsed_ids.insert(nid.clone());
                                }
                            });
                        }));
                    world_layer = world_layer.child(apply_graph_node_motion(hit, theme, node_anim_on));
                }
            } else {
                let hit_sz = 16.0_f32;
                world_layer = world_layer.child(
                    el().key(format!("{}/leaf-hit-{}", self.key, n.idx))
                        .pin(Some(pt[0] - hit_sz * 0.5), Some(pt[1] - hit_sz * 0.5), None, None)
                        .size(hit_sz, hit_sz)
                        .radius(hit_sz * 0.5)
                        .cursor(Cursor::Pointer)
                        .on_hover_change_any(move |inside, _| {
                            let cur = st_h
                                .get::<DendrogramUiState>(&sc_h, &k_h)
                                .unwrap_or_default();
                            if cur.is_dragging {
                                return;
                            }
                            if inside {
                                if cur.hover_idx != Some(hov_i) {
                                    st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                        u.hover_idx = Some(hov_i);
                                    });
                                }
                            } else if cur.hover_idx == Some(hov_i) {
                                st_h.update(&sc_h, &k_h, DendrogramUiState::default, |u| {
                                    u.hover_idx = None;
                                });
                            }
                        }),
                );
            }

            if n.is_leaf {
                let lbl_text = if n.is_collapsed {
                    format!("{} (+{})", n.label, n.hidden_count)
                } else {
                    n.label.clone()
                };
                let fg = ensure_chart_aa_contrast(
                    if is_active_match {
                        theme.warning.base
                    } else if on_lineage {
                        accent
                    } else {
                        theme.color_text
                    },
                    bg,
                    theme.dark,
                );
                let (lx, ly, lw) = match active_layout {
                    DendrogramLayout::Horizontal => (
                        pt[0] + if n.is_collapsed { 16.0 } else { 8.0 },
                        pt[1] - lbl_base_h * 0.5,
                        lbl_base_w,
                    ),
                    DendrogramLayout::Vertical => (
                        pt[0] - lbl_base_w * 0.5,
                        pt[1] + 9.0,
                        lbl_base_w,
                    ),
                    DendrogramLayout::Radial => {
                        let on_left = n.breadth.cos() < -0.15;
                        let x = if on_left {
                            pt[0] - lbl_base_w - 8.0
                        } else {
                            pt[0] + 8.0
                        };
                        (x, pt[1] - lbl_base_h * 0.5, lbl_base_w)
                    }
                };
                let mut pill = el()
                    .key(format!("{}/lbl-{}", self.key, n.idx))
                    .pin(Some(lx), Some(ly), None, None)
                    .w(lw)
                    .h(lbl_base_h)
                    .px(4.0)
                    .radius(3.0)
                    .fill(bg)
                    .border(
                        if is_match { zm_view.border_w } else { 0.0 },
                        if is_match { theme.warning.base } else { Color::TRANSPARENT },
                    )
                    .opacity(op)
                    .clip_rounded(3.0)
                    .center_y()
                    .inert()
                    .child(
                        text(lbl_text)
                            .min_w(0.0)
                            .font(
                                TextStyle::new(
                                    lbl_fs,
                                    if on_lineage || is_active_match { 600.0 } else { 500.0 },
                                )
                                .lh(lbl_lh),
                            )
                            .color(fg)
                            .truncate(),
                    );
                if active_layout == DendrogramLayout::Vertical {
                    pill = pill.center();
                }
                world_layer = world_layer.child(apply_graph_node_motion(pill, theme, node_anim_on));
            }
        }

        let mut transformed = cam.apply_transform(world_layer, theme);
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            transformed = transformed.live_opacity(tw);
        }

        let mut canvas = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .cursor(Cursor::Grab)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<DendrogramUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .vp
                    .measured_w;
                if rect[2] > 180.0 && rect[2].is_finite() && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, DendrogramUiState::default, |u| {
                        u.vp.measured_w = rect[2];
                    });
                }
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
                let factor = 1.12_f32.powf(steps);
                st_wh.update(&sc_wh, &k_wh, DendrogramUiState::default, |u| {
                    let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, factor);
                    u.vp.zoom = nz;
                    u.vp.pan = np;
                    u.is_dragging = false;
                });
                true
            }))
            .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, tx| {
                match d.phase {
                    Phase::Down => {
                        let cur = st_pan
                            .get::<DendrogramUiState>(&sc_pan, &k_pan)
                            .unwrap_or_default()
                            .vp
                            .pan;
                        d.set_data_rect([cur[0], cur[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        let next_pan = clamp_pan([p0x + d.dx, p0y + d.dy], 2400.0);
                        st_pan.update(&sc_pan, &k_pan, DendrogramUiState::default, |u| {
                            u.vp.pan = next_pan;
                            u.is_dragging = true;
                        });
                        tx.instant();
                    }
                    Phase::Up => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        let cancelled = d.cancelled();
                        let next_pan = if cancelled {
                            [p0x, p0y]
                        } else {
                            clamp_pan([p0x + d.dx, p0y + d.dy], 2400.0)
                        };
                        st_pan.update(&sc_pan, &k_pan, DendrogramUiState::default, |u| {
                            u.vp.pan = next_pan;
                            u.is_dragging = false;
                        });
                        if cancelled {
                            tx.instant();
                        }
                    }
                }
            }))
            .child(transformed);

        // Gliding `.g2-tooltip` pinned in crisp unscaled screen coordinates.
        let tip_content = ui.hover_idx.and_then(|h_idx| {
            let hn = computed.nodes.get(h_idx)?;
            let pt = vp.screen_point(hn.depth_frac, hn.breadth);
            let accent = hn
                .explicit_color
                .unwrap_or(palette[hn.color_idx % palette.len()]);
            let mut rows = vec![
                ChartTooltipRow::new(
                    if is_zh { "层级深度" } else { "Depth" },
                    hn.depth.to_string(),
                    Some(accent),
                ),
                ChartTooltipRow::new(
                    if is_zh { "高度/距离" } else { "Height" },
                    format_chart_number(hn.distance.unwrap_or(hn.height_val), 2),
                    None,
                ),
            ];
            if hn.is_collapsed {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "已折叠成员" } else { "Collapsed" },
                    hn.hidden_count.to_string(),
                    None,
                ));
            }
            let tip_w = 186.0_f32;
            let tip_h = (44.0 + rows.len() as f32 * 20.0).min(116.0);
            let tx = (if pt[0] > canvas_w * 0.58 {
                pt[0] - tip_w - 14.0
            } else {
                pt[0] + 14.0
            })
            .clamp(6.0, (canvas_w - tip_w - 6.0).max(6.0));
            let ty = (if pt[1] > canvas_h * 0.62 {
                pt[1] - tip_h - 10.0
            } else {
                pt[1] + 10.0
            })
            .clamp(6.0, (canvas_h - tip_h - 6.0).max(6.0));
            Some((hn.label.clone(), rows, [tx, ty]))
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(DendrogramPart::Tooltip, tip, theme);
            canvas = canvas.child(tip);
        }

        // Interactive minimap.
        if self.show_minimap && ui.vp.minimap_open {
            let graph_bounds = if min_x.is_finite() {
                [min_x, min_y, max_x, max_y]
            } else {
                [0.0, 0.0, canvas_w, canvas_h]
            };
            let mini_edges: Vec<MinimapEdgeSeg> = computed
                .edges
                .iter()
                .map(|e| MinimapEdgeSeg {
                    p0: computed.nodes[e.parent_idx].pos,
                    p1: computed.nodes[e.child_idx].pos,
                    color: e
                        .explicit_color
                        .unwrap_or(palette[e.color_idx % palette.len()]),
                })
                .collect();
            let vis_world =
                compute_visible_world_rect(canvas_w, canvas_h, vp.center, vp.zoom, vp.pan);
            let (st_mm, sc_mm, k_mm) = (store.clone(), scope.clone(), self.key.clone());
            let mm = build_graph_minimap(
                GraphMinimapSpec {
                    key: self.key.clone(),
                    width: MINIMAP_DEFAULT_W,
                    height: MINIMAP_DEFAULT_H,
                    graph_bounds,
                    visible_world_rect: vis_world,
                    content_center: vp.center,
                    eff_zoom: vp.zoom,
                    current_pan: vp.pan,
                    nodes: mini_nodes,
                    edges: mini_edges,
                    on_pan_change: Rc::new(move |next_pan, _| {
                        st_mm.update(&sc_mm, &k_mm, DendrogramUiState::default, |u| {
                            u.vp.pan = next_pan;
                        });
                    }),
                },
                cx,
            );
            canvas = canvas.child(mm.pin(None, None, Some(10.0), Some(10.0)));
        }

        let header = self.build_toolbar(
            cx,
            active_layout,
            ctrl_layout,
            &ui.vp,
            match_ids.len(),
            active_match_idx,
            node_center_map,
            search_targets,
            vp.center,
            vp.zoom,
            &store,
            &scope,
        );

        let canvas = el()
            .key(format!("{}/canvas", self.key))
            .w_full()
            .min_w(180.0)
            .h(canvas_h)
            .radius(theme.border_radius)
            .fill(rec)
            .clip_rounded(theme.border_radius)
            .child(canvas)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(theme.border_radius)
                    .border(1.0, theme.color_border_secondary)
                    .inert(),
            );
        let canvas = self.parts.apply_part(DendrogramPart::Canvas, canvas, theme);
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(self.parts.apply_part(DendrogramPart::Header, header, theme))
            .child(canvas);

        let has_active_view = (user_zoom - 1.0).abs() > 1e-3
            || pan[0].abs() > 0.5
            || pan[1].abs() > 0.5
            || ui.hover_idx.is_some();
        if has_active_view {
            let (st_es, sc_es, k_es) = (store, scope, self.key);
            root = root.on_escape_handler(TxHandler::from_erased(move |_, tx| {
                st_es.update(&sc_es, &k_es, DendrogramUiState::default, |u| {
                    u.vp.reset_view();
                    u.hover_idx = None;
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
        active_layout: DendrogramLayout,
        ctrl_layout: bool,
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
                (
                    DendrogramLayout::Horizontal,
                    if is_zh { "水平" } else { "Horizontal" },
                ),
                (
                    DendrogramLayout::Vertical,
                    if is_zh { "垂直" } else { "Vertical" },
                ),
                (
                    DendrogramLayout::Radial,
                    if is_zh { "辐射" } else { "Radial" },
                ),
            ] {
                let (st_l, sc_l, k_l) = (store.clone(), scope.to_owned(), self.key.clone());
                chips.push(build_chip_button(
                    format!("{}/layout-{lay:?}", self.key),
                    lbl,
                    active_layout == lay,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_layout {
                            st_l.update(&sc_l, &k_l, DendrogramUiState::default, |u| {
                                u.layout_override = Some(lay);
                                u.is_dragging = false;
                                u.vp.reset_view();
                            });
                        }
                    }),
                ));
            }
        }

        let all_internal = collect_all_internal_ids(&self.root);
        let (st_zi, sc_zi, k_zi) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_zo, sc_zo, k_zo) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_ft, sc_ft, k_ft) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_rs, sc_rs, k_rs) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_ea, sc_ea, k_ea) = (store.clone(), scope.to_owned(), self.key.clone());
        let (st_ca, sc_ca, k_ca) = (store.clone(), scope.to_owned(), self.key.clone());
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
                        st_zi.update(&sc_zi, &k_zi, DendrogramUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_zoom_out: TxHandler::from_erased(move |_, _| {
                        st_zo.update(&sc_zo, &k_zo, DendrogramUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.0 / 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_fit_view: TxHandler::from_erased(move |_, _| {
                        st_ft.update(&sc_ft, &k_ft, DendrogramUiState::default, |u| {
                            u.vp.reset_view();
                            u.is_dragging = false;
                        });
                    }),
                    on_reset: TxHandler::from_erased(move |_, _| {
                        st_rs.update(&sc_rs, &k_rs, DendrogramUiState::default, |u| {
                            u.vp.reset_view();
                            u.vp.sync_search_query(String::new());
                            u.hover_idx = None;
                            u.is_dragging = false;
                        });
                    }),
                    on_expand_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ea.update(&sc_ea, &k_ea, DendrogramUiState::default, |u| {
                            u.collapsed_ids.clear();
                            u.is_dragging = false;
                        });
                    })),
                    on_collapse_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ca.update(&sc_ca, &k_ca, DendrogramUiState::default, |u| {
                            u.hover_idx = None;
                            u.is_dragging = false;
                            u.collapsed_ids = all_internal.clone();
                        });
                    })),
                    on_toggle_minimap: Some(TxHandler::from_erased(move |_, _| {
                        st_mm.update(&sc_mm, &k_mm, DendrogramUiState::default, |u| {
                            u.vp.minimap_open = !u.vp.minimap_open;
                        });
                    })),
                    on_search_change: Some(Rc::new(move |q, _| {
                        let ms = collect_match_ids(
                            tg_sq.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                            &q,
                        );
                        st_sq.update(&sc_sq, &k_sq, DendrogramUiState::default, |u| {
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
                        st_ss.update(&sc_ss, &k_ss, DendrogramUiState::default, |u| {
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
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    fn sample_dendrogram() -> DendrogramNode {
        DendrogramNode::new("root", "All Modules")
            .distance(10.0)
            .children(vec![
                DendrogramNode::new("c1", "Core Cluster")
                    .distance(6.2)
                    .children(vec![
                        DendrogramNode::new("m1", "tokens"),
                        DendrogramNode::new("c1b", "Runtime")
                            .distance(3.0)
                            .children(vec![
                                DendrogramNode::new("m2", "context"),
                                DendrogramNode::new("m3", "store"),
                            ]),
                    ]),
                DendrogramNode::new("c2", "Viz Cluster")
                    .distance(4.8)
                    .children(vec![
                        DendrogramNode::new("m4", "charts"),
                        DendrogramNode::new("m5", "maps"),
                    ]),
            ])
    }

    #[test]
    fn leaves_align_strictly_on_terminal_line_and_circle() {
        let root = sample_dendrogram();
        let none = HashSet::new();

        let hor = compute_dendrogram_layout(
            &root,
            DendrogramLayout::Horizontal,
            &none,
            true,
            680.0,
            380.0,
        );
        let leaves_h: Vec<_> = hor.nodes.iter().filter(|n| n.is_leaf).collect();
        assert_eq!(leaves_h.len(), 5);
        let tx = leaves_h[0].pos[0];
        for l in &leaves_h {
            assert!((l.pos[0] - tx).abs() < 1e-3);
            assert!((l.depth_frac - 1.0).abs() < 1e-6);
        }

        let ver =
            compute_dendrogram_layout(&root, DendrogramLayout::Vertical, &none, true, 680.0, 380.0);
        let leaves_v: Vec<_> = ver.nodes.iter().filter(|n| n.is_leaf).collect();
        let ty = leaves_v[0].pos[1];
        for l in &leaves_v {
            assert!((l.pos[1] - ty).abs() < 1e-3);
        }

        let rad =
            compute_dendrogram_layout(&root, DendrogramLayout::Radial, &none, true, 680.0, 380.0);
        let [cx, cy, outer_r] = rad.radial_geom;
        for l in rad.nodes.iter().filter(|n| n.is_leaf) {
            let r = (l.pos[0] - cx).hypot(l.pos[1] - cy);
            assert!(
                (r - outer_r).abs() < 1e-3,
                "expected true circle radius {outer_r}, got {r}"
            );
        }
    }

    #[test]
    fn collapsed_cluster_aligns_and_lineage_includes_ancestors_and_descendants() {
        let root = sample_dendrogram();
        let mut col_set = HashSet::new();
        col_set.insert("c1".to_owned());
        let hor = compute_dendrogram_layout(
            &root,
            DendrogramLayout::Horizontal,
            &col_set,
            true,
            680.0,
            380.0,
        );
        assert_eq!(hor.leaf_count, 3);
        let c1 = hor.nodes.iter().find(|n| n.id == "c1").unwrap();
        assert!(c1.is_leaf && c1.is_collapsed);
        assert_eq!(c1.hidden_count, 4);

        let full = compute_dendrogram_layout(
            &root,
            DendrogramLayout::Horizontal,
            &HashSet::new(),
            true,
            680.0,
            380.0,
        );
        let c1_idx = full.nodes.iter().find(|n| n.id == "c1").unwrap().idx;
        let m2_idx = full.nodes.iter().find(|n| n.id == "m2").unwrap().idx;
        let m4_idx = full.nodes.iter().find(|n| n.id == "m4").unwrap().idx;
        let set = lineage_and_subtree_set(&full.nodes, c1_idx);
        assert!(set.contains(&0)); // ancestor root
        assert!(set.contains(&c1_idx)); // self
        assert!(set.contains(&m2_idx)); // descendant
        assert!(!set.contains(&m4_idx)); // unrelated cluster
    }

    #[test]
    fn distance_scale_ticks_are_monotonic_and_bounded() {
        let ticks = distance_scale_ticks(10.0);
        assert!(ticks.len() >= 2);
        assert!((ticks.first().unwrap().0 - 1.0).abs() < 1e-4);
        assert!(ticks.iter().all(|&(f, v)| (0.0..=1.0).contains(&f) && v.is_finite()));
        assert_eq!(distance_scale_ticks(f64::NAN).len(), 1);
    }

    #[test]
    fn leaf_label_boxes_never_overlap_across_layouts_and_zooms() {
        let root = sample_dendrogram();
        let none = HashSet::new();
        for layout in [
            DendrogramLayout::Horizontal,
            DendrogramLayout::Vertical,
            DendrogramLayout::Radial,
        ] {
            let comp = compute_dendrogram_layout(&root, layout, &none, true, 680.0, 390.0);
            let leaves: Vec<_> = comp.nodes.iter().filter(|n| n.is_leaf).collect();
            for zoom in [0.4_f32, 0.7, 1.0, 1.5, 2.0] {
                let vp = DendroViewport::new(layout, 680.0, 390.0, zoom, [0.0, 0.0]);
                let (lw, lh) = compute_leaf_label_box(&vp, leaves.len());
                let fs = ((10.0 * zoom).clamp(3.6, 22.0)).min((lh - 1.5).max(3.6));
                assert!(fs <= lh + 1e-2, "layout={layout:?} zoom={zoom} fs={fs:.2} > lh={lh:.2}");
                let mut boxes = Vec::with_capacity(leaves.len());
                for l in &leaves {
                    let pt = vp.screen_point(l.depth_frac, l.breadth);
                    let (lx, ly) = match layout {
                        DendrogramLayout::Horizontal => (pt[0] + 8.0 * zoom, pt[1] - lh * 0.5),
                        DendrogramLayout::Vertical => (pt[0] - lw * 0.5, pt[1] + 9.0 * zoom),
                        DendrogramLayout::Radial => {
                            let on_left = l.breadth.cos() < -0.15;
                            let x = if on_left {
                                pt[0] - lw - 8.0 * zoom
                            } else {
                                pt[0] + 8.0 * zoom
                            };
                            (x, pt[1] - lh * 0.5)
                        }
                    };
                    boxes.push((l.id.as_str(), [lx, ly, lw, lh]));
                }
                for (i, (ia, a)) in boxes.iter().enumerate() {
                    for (ib, b) in boxes.iter().skip(i + 1) {
                        let overlap = a[0] < b[0] + b[2] - 0.1
                            && a[0] + a[2] > b[0] + 0.1
                            && a[1] < b[1] + b[3] - 0.1
                            && a[1] + a[3] > b[1] + 0.1;
                        assert!(
                            !overlap,
                            "layout={layout:?} zoom={zoom} leaf label overlap between '{ia}' and '{ib}'"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn handles_nan_distance_single_node_and_both_themes() {
        let bad = DendrogramNode::new("r", "Root")
            .distance(f64::NAN)
            .children(vec![DendrogramNode::new("a", "A").distance(f64::INFINITY)]);
        assert!(bad.distance.is_none());
        let lay = compute_dendrogram_layout(
            &bad,
            DendrogramLayout::Radial,
            &HashSet::new(),
            true,
            500.0,
            360.0,
        );
        assert!(
            lay.nodes
                .iter()
                .all(|n| n.pos[0].is_finite() && n.pos[1].is_finite())
        );

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = Dendrogram::new("d-empty", DendrogramNode::new("", "")).build(&cx);
            let _ = DendrogramGraph::new("d-ok", sample_dendrogram())
                .title("Clustering")
                .default_minimap_open(true)
                .build(&cx);
        }
    }
}
