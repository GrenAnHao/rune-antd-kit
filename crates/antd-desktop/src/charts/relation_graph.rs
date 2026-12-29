//! `@ant-design/graphs` parity suite ([`RelationGraph`]) covering interactive modes:
//! - [`OrganizationChart`] — 4-way (`TB`/`BT`/`LR`/`RL`) org hierarchy with avatar/initial badges,
//!   metrics, `default_expand_level`, orthogonal connectors, and `+N` collapse count badges
//! - [`MindMap`] — `Alternate` / `LR` / `RL` mind map with smooth cubic Bezier curves,
//!   `assign_color_by_branch` automatic branch coloring, and `+N` collapse count badges
//! - [`FlowAnalysisGraph`] / [`FlowDirectionGraph`] — `LR`/`TB` layered DAG with multi-metric
//!   business cards (value + YoY/MoM trend badge + inline progress bar) and full upstream +
//!   downstream `hover_activate_chain` highlighting
//!
//! Integrates the shared [`graph_chrome`] monochrome SVG vector toolbar, inline search with
//! match counter & auto-center jump, expand/collapse all, wheel & button zoom, fit-view/reset,
//! real-time interactive minimap, zero-drift drag-to-pan with `Escape` rollback, and an opaque
//! docked Node Detail Side Card. Strict `0-FPS` idle.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, LineJoin, Phase, Shape, StrokeStyle, TextStyle,
    TxHandler, WheelEvent, WheelHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, sample_cubic_points};
use super::graph_chrome::{
    DetailCardSpec, GraphMinimapSpec, GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState,
    MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg, MinimapNodeBox, apply_graph_node_motion,
    blend_opaque, build_detail_card, build_graph_minimap, build_graph_toolbar,
    build_zoom_toggle_pill, center_on_node, clamp_pan, collect_match_ids,
    compute_graph_active_chain, compute_tree_active_chain, compute_visible_world_rect,
    count_descendants, estimate_label_width, fit_view_transform, graph_chain_opacity,
    graph_connector_neutral, sanitize_zoom, scaled_zoom_metrics, sync_graph_camera_transition,
    zoom_around_center,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

type MindMapUnderline = ([f32; 2], [f32; 2], usize, Option<Color>, String);

const ORG_CARD_W: f32 = 168.0;
const ORG_CARD_H: f32 = 70.0;
#[cfg(test)]
const ORG_COLLAPSE_HANDLE_HALF: f32 = 8.0;

/// Directional card content padding `[top, right, bottom, left]` scaled by `scale`,
/// leaving clean clearance away from the `-` / `+N` collapse indicator mounted on the card edge.
fn org_card_content_padding(dir: GraphDirection, scale: f32) -> [f32; 4] {
    let base = match dir {
        GraphDirection::TB => [4.0, 7.0, 12.0, 7.0],
        GraphDirection::BT => [12.0, 7.0, 4.0, 7.0],
        GraphDirection::LR => [5.0, 14.0, 5.0, 7.0],
        GraphDirection::RL => [5.0, 7.0, 5.0, 14.0],
    };
    [
        base[0] * scale,
        base[1] * scale,
        base[2] * scale,
        base[3] * scale,
    ]
}

fn mind_node_width(node: &RelationNode, depth: usize) -> f32 {
    let title_w = estimate_label_width(&node.title, if depth == 0 { 11.5 } else { 10.5 });
    let sub_w = node
        .subtitle
        .as_deref()
        .map(|s| estimate_label_width(s, 9.0))
        .unwrap_or(0.0);
    let pad = if depth >= 2 { 22.0 } else { 32.0 };
    (title_w.max(sub_w) + pad).clamp(if depth == 0 { 120.0 } else { 88.0 }, 204.0)
}

#[inline]
fn mind_anchor_y(y: f32, h: f32, depth: usize, style: MindMapStyle) -> f32 {
    if style == MindMapStyle::Linear && depth >= 2 {
        y + h - 4.0
    } else {
        y + h * 0.5
    }
}

/// Visual rendering style for [`MindMap`] branch nodes (`depth >= 2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MindMapStyle {
    /// Clean underline text style for leaf/deep branch nodes.
    #[default]
    Linear,
    /// Rounded bordered cards for all branch depths.
    Boxed,
}

/// Semantic execution/workflow status badge for [`FlowGraph`] / [`FlowAnalysisGraph`] nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlowNodeStatus {
    #[default]
    Default,
    Success,
    Processing,
    Warning,
    Error,
}

impl FlowNodeStatus {
    fn palette_colors(self, theme: &antd_tokens::theme::AntTheme) -> (Color, Color, Color) {
        match self {
            Self::Default => (theme.color_fill_secondary, theme.color_border, theme.color_text_secondary),
            Self::Success => (theme.success.bg, theme.success.border, theme.success.text),
            Self::Processing => (theme.info.bg, theme.info.border, theme.info.text),
            Self::Warning => (theme.warning.bg, theme.warning.border, theme.warning.text),
            Self::Error => (theme.error.bg, theme.error.border, theme.error.text),
        }
    }

    fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Default, true) => "待处理",
            (Self::Default, false) => "Default",
            (Self::Success, true) => "已完成",
            (Self::Success, false) => "Success",
            (Self::Processing, true) => "进行中",
            (Self::Processing, false) => "Processing",
            (Self::Warning, true) => "预警",
            (Self::Warning, false) => "Warning",
            (Self::Error, true) => "异常",
            (Self::Error, false) => "Error",
        }
    }
}

/// Layout mode for [`RelationGraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RelationGraphMode {
    #[default]
    OrganizationChart,
    MindMap,
    FlowAnalysisGraph,
}

/// Four-way directional orientation for [`OrganizationChart`] (and `LR`/`TB` for
/// [`FlowAnalysisGraph`] / [`FlowDirectionGraph`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GraphDirection {
    /// Top to bottom (root at top).
    #[default]
    TB,
    /// Bottom to top (root at bottom).
    BT,
    /// Left to right (root on left).
    LR,
    /// Right to left (root on right).
    RL,
}

/// Branch expansion direction for [`MindMap`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MindMapDirection {
    /// Root centered; top-level children alternate right and left.
    #[default]
    Alternate,
    /// All branches expand left-to-right from root.
    LR,
    /// All branches expand right-to-left from root.
    RL,
}

/// Tree / DAG node used by [`OrganizationChart`], [`MindMap`], [`FlowAnalysisGraph`],
/// and [`FlowDirectionGraph`].
#[derive(Clone, Debug)]
pub struct RelationNode {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub metrics: Vec<(String, String)>,
    pub color: Option<Color>,
    /// Optional hero numeric readout rendered prominently on flow business cards.
    pub primary_value: Option<String>,
    /// Optional YoY/MoM percentage delta rendered as a color-calibrated badge (e.g. `12.4` -> `+12.4%`).
    pub trend_pct: Option<f64>,
    /// Optional inline progress fraction clamped to `[0.0, 1.0]`.
    pub progress: Option<f32>,
    /// Optional avatar/initial badge text override for org cards.
    pub avatar_text: Option<String>,
    /// Optional semantic workflow status badge rendered on [`FlowGraph`] / [`FlowAnalysisGraph`] cards.
    pub status: Option<FlowNodeStatus>,
    pub children: Vec<RelationNode>,
}

impl RelationNode {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            metrics: Vec::new(),
            color: None,
            primary_value: None,
            trend_pct: None,
            progress: None,
            avatar_text: None,
            status: None,
            children: Vec::new(),
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn metric(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.metrics.push((key.into(), val.into()));
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn primary_value(mut self, val: impl Into<String>) -> Self {
        self.primary_value = Some(val.into());
        self
    }

    pub fn trend_pct(mut self, pct: f64) -> Self {
        self.trend_pct = if pct.is_finite() { Some(pct) } else { None };
        self
    }

    pub fn progress(mut self, frac: f32) -> Self {
        self.progress = if frac.is_finite() {
            Some(frac.clamp(0.0, 1.0))
        } else {
            None
        };
        self
    }

    pub fn avatar_text(mut self, txt: impl Into<String>) -> Self {
        self.avatar_text = Some(txt.into());
        self
    }

    pub fn status(mut self, status: FlowNodeStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn children(mut self, children: Vec<RelationNode>) -> Self {
        self.children = children;
        self
    }

    /// Returns total number of strict descendants in this subtree.
    pub fn descendant_count(&self) -> usize {
        count_descendants(&self.children, |n| &n.children)
    }
}

/// Directed edge metadata used in [`RelationGraphMode::FlowAnalysisGraph`].
#[derive(Clone, Debug)]
pub struct RelationEdge {
    pub source: String,
    pub target: String,
    pub label: Option<String>,
    pub value: Option<f64>,
}

impl RelationEdge {
    pub fn new(source: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
            label: None,
            value: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = if value.is_finite() { Some(value) } else { None };
        self
    }
}

#[derive(Clone, Debug, Default)]
struct RelationUiState {
    mode_override: Option<RelationGraphMode>,
    dir_override: Option<GraphDirection>,
    mind_dir_override: Option<MindMapDirection>,
    mind_style_override: Option<MindMapStyle>,
    expand_initialized: bool,
    collapsed_ids: HashSet<String>,
    selected_id: Option<String>,
    hover_id: Option<String>,
    is_dragging: bool,
    vp: GraphViewportState,
}

/// Semantic sub-parts exposed by [`RelationGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelationGraphPart {
    Root,
    Header,
    Canvas,
    DetailCard,
}

#[derive(Clone)]
struct PlacedNode<'a> {
    node: &'a RelationNode,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    depth: usize,
    branch_idx: usize,
    explicit_branch_color: Option<Color>,
    hidden_count: usize,
}

#[derive(Clone)]
struct PlacedEdge {
    source_id: String,
    target_id: String,
    p0: [f32; 2],
    p1: [f32; 2],
    is_elbow: bool,
    horizontal_elbow: bool,
    branch_idx: usize,
    explicit_branch_color: Option<Color>,
    label: Option<String>,
}

fn measure_subtree_leaves(node: &RelationNode, collapsed: &HashSet<String>) -> usize {
    if node.children.is_empty() || collapsed.contains(&node.id) {
        1
    } else {
        node.children
            .iter()
            .map(|c| measure_subtree_leaves(c, collapsed))
            .sum::<usize>()
            .max(1)
    }
}

/// Collects IDs of all expandable internal nodes (`children` non-empty) whose `depth >= level`.
fn collect_collapsed_for_level(root: &RelationNode, level: usize) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = vec![(root, 0usize)];
    while let Some((n, depth)) = stack.pop() {
        if !n.children.is_empty() {
            if depth >= level {
                out.insert(n.id.clone());
            } else {
                for ch in &n.children {
                    stack.push((ch, depth + 1));
                }
            }
        }
    }
    out
}

fn collect_all_internal_ids(root: &RelationNode) -> HashSet<String> {
    collect_collapsed_for_level(root, 0)
}

struct TreeLayoutCtx<'a, 'b> {
    slot_step: f32,
    level_step: f32,
    origin: f32,
    nw: f32,
    nh: f32,
    mind_style: MindMapStyle,
    collapsed: &'b HashSet<String>,
    nodes_out: &'b mut Vec<PlacedNode<'a>>,
    edges_out: &'b mut Vec<PlacedEdge>,
}

fn layout_org_tree<'a>(
    node: &'a RelationNode,
    depth: usize,
    dir: GraphDirection,
    slot_start: f32,
    branch_idx: usize,
    branch_color: Option<Color>,
    ctx: &mut TreeLayoutCtx<'a, '_>,
) -> f32 {
    let leaves = measure_subtree_leaves(node, ctx.collapsed) as f32;
    let span = leaves * ctx.slot_step;
    let mid = slot_start + span * 0.5;
    let is_col = ctx.collapsed.contains(&node.id) && !node.children.is_empty();
    let hidden_count = if is_col { node.descendant_count() } else { 0 };
    let my_color = node.color.or(branch_color);

    let (x, y) = match dir {
        GraphDirection::TB => (mid - ctx.nw * 0.5, ctx.origin + depth as f32 * ctx.level_step),
        GraphDirection::BT => (mid - ctx.nw * 0.5, ctx.origin - depth as f32 * ctx.level_step - ctx.nh),
        GraphDirection::LR => (ctx.origin + depth as f32 * ctx.level_step, mid - ctx.nh * 0.5),
        GraphDirection::RL => (ctx.origin - depth as f32 * ctx.level_step - ctx.nw, mid - ctx.nh * 0.5),
    };

    ctx.nodes_out.push(PlacedNode {
        node,
        x,
        y,
        w: ctx.nw,
        h: ctx.nh,
        depth,
        branch_idx,
        explicit_branch_color: my_color,
        hidden_count,
    });

    if !is_col {
        let mut cursor = slot_start;
        for (ci, child) in node.children.iter().enumerate() {
            let c_branch = if depth == 0 { ci } else { branch_idx };
            let c_color = if depth == 0 { child.color } else { my_color };
            let c_leaves = measure_subtree_leaves(child, ctx.collapsed) as f32;
            let c_mid = layout_org_tree(child, depth + 1, dir, cursor, c_branch, c_color, ctx);
            let (p0, p1, horiz_elbow) = match dir {
                GraphDirection::TB => (
                    [x + ctx.nw * 0.5, y + ctx.nh],
                    [c_mid, ctx.origin + (depth + 1) as f32 * ctx.level_step],
                    false,
                ),
                GraphDirection::BT => (
                    [x + ctx.nw * 0.5, y],
                    [c_mid, ctx.origin - (depth + 1) as f32 * ctx.level_step],
                    false,
                ),
                GraphDirection::LR => (
                    [x + ctx.nw, y + ctx.nh * 0.5],
                    [ctx.origin + (depth + 1) as f32 * ctx.level_step, c_mid],
                    true,
                ),
                GraphDirection::RL => (
                    [x, y + ctx.nh * 0.5],
                    [ctx.origin - (depth + 1) as f32 * ctx.level_step, c_mid],
                    true,
                ),
            };
            ctx.edges_out.push(PlacedEdge {
                source_id: node.id.clone(),
                target_id: child.id.clone(),
                p0,
                p1,
                is_elbow: false,
                horizontal_elbow: horiz_elbow,
                branch_idx: c_branch,
                explicit_branch_color: child.color.or(c_color),
                label: None,
            });
            cursor += c_leaves * ctx.slot_step;
        }
    }
    mid
}

#[allow(clippy::too_many_arguments)]
fn layout_mind_branch<'a>(
    node: &'a RelationNode,
    depth: usize,
    dir: f32,
    y_top: f32,
    inner_x: f32,
    branch_idx: usize,
    branch_color: Option<Color>,
    ctx: &mut TreeLayoutCtx<'a, '_>,
) -> (f32, f32) {
    let leaves = measure_subtree_leaves(node, ctx.collapsed) as f32;
    let total_h = leaves * ctx.slot_step;
    let cy = y_top + total_h * 0.5;
    let nw = mind_node_width(node, depth);
    let nh = if depth >= 2 { 32.0 } else { ctx.nh };
    let y = cy - nh * 0.5;
    let x = if dir >= 0.0 { inner_x } else { inner_x - nw };
    let is_col = ctx.collapsed.contains(&node.id) && !node.children.is_empty();
    let hidden_count = if is_col { node.descendant_count() } else { 0 };
    let eff_color = node.color.or(branch_color);
    let my_anchor_y = mind_anchor_y(y, nh, depth, ctx.mind_style);
    let my_outer_x = if dir >= 0.0 { x + nw } else { x };

    ctx.nodes_out.push(PlacedNode {
        node,
        x,
        y,
        w: nw,
        h: nh,
        depth,
        branch_idx,
        explicit_branch_color: eff_color,
        hidden_count,
    });
    if !is_col {
        let mut cursor = y_top;
        let child_inner_x = my_outer_x + dir * 48.0;
        for child in &node.children {
            let c_leaves = measure_subtree_leaves(child, ctx.collapsed) as f32;
            let (_c_cy, c_anchor_y) = layout_mind_branch(
                child,
                depth + 1,
                dir,
                cursor,
                child_inner_x,
                branch_idx,
                eff_color,
                ctx,
            );
            let p0 = [my_outer_x, my_anchor_y];
            let p1 = [child_inner_x, c_anchor_y];
            ctx.edges_out.push(PlacedEdge {
                source_id: node.id.clone(),
                target_id: child.id.clone(),
                p0,
                p1,
                is_elbow: false,
                horizontal_elbow: true,
                branch_idx,
                explicit_branch_color: child.color.or(eff_color),
                label: None,
            });
            cursor += c_leaves * ctx.slot_step;
        }
    }
    (cy, my_anchor_y)
}

fn flatten_nodes<'a>(
    node: &'a RelationNode,
    collapsed: &HashSet<String>,
    out: &mut Vec<(&'a RelationNode, usize, usize, Option<Color>)>,
) {
    fn walk<'b>(
        n: &'b RelationNode,
        d: usize,
        branch_idx: usize,
        b_col: Option<Color>,
        collapsed: &HashSet<String>,
        out: &mut Vec<(&'b RelationNode, usize, usize, Option<Color>)>,
    ) {
        let my_col = n.color.or(b_col);
        out.push((n, d, branch_idx, my_col));
        if !collapsed.contains(&n.id) {
            for (ci, ch) in n.children.iter().enumerate() {
                let cb = if d == 0 { ci } else { branch_idx };
                let cc = if d == 0 { ch.color } else { my_col };
                walk(ch, d + 1, cb, cc, collapsed, out);
            }
        }
    }
    walk(node, 0, 0, node.color, collapsed, out);
}

fn find_node<'a>(root: &'a RelationNode, id: &str) -> Option<&'a RelationNode> {
    if root.id == id {
        return Some(root);
    }
    for ch in &root.children {
        if let Some(found) = find_node(ch, id) {
            return Some(found);
        }
    }
    None
}

/// Computes the full upstream ancestor + downstream descendant chain sets `(chain_nodes, chain_edges)`
/// starting from `focus_id` over `edges` (pairs of `(source_id, target_id)`).
pub fn compute_active_chain<'a>(
    focus_id: &'a str,
    edges: &'a [(String, String)],
) -> (HashSet<String>, HashSet<usize>) {
    let mut incoming: HashMap<&str, Vec<(usize, &str)>> = HashMap::new();
    let mut outgoing: HashMap<&str, Vec<(usize, &str)>> = HashMap::new();
    for (ei, (s, t)) in edges.iter().enumerate() {
        outgoing.entry(s.as_str()).or_default().push((ei, t.as_str()));
        incoming.entry(t.as_str()).or_default().push((ei, s.as_str()));
    }

    let mut chain_nodes = HashSet::new();
    let mut chain_edges = HashSet::new();
    chain_nodes.insert(focus_id.to_owned());

    // BFS upstream (incoming)
    let mut q = VecDeque::new();
    let mut visited_up = HashSet::new();
    visited_up.insert(focus_id);
    q.push_back(focus_id);
    while let Some(u) = q.pop_front() {
        if let Some(preds) = incoming.get(u) {
            for &(ei, p) in preds {
                chain_edges.insert(ei);
                chain_nodes.insert(p.to_owned());
                if visited_up.insert(p) {
                    q.push_back(p);
                }
            }
        }
    }

    // BFS downstream (outgoing)
    let mut visited_dn = HashSet::new();
    visited_dn.insert(focus_id);
    q.push_back(focus_id);
    while let Some(u) = q.pop_front() {
        if let Some(succs) = outgoing.get(u) {
            for &(ei, nxt) in succs {
                chain_edges.insert(ei);
                chain_nodes.insert(nxt.to_owned());
                if visited_dn.insert(nxt) {
                    q.push_back(nxt);
                }
            }
        }
    }

    (chain_nodes, chain_edges)
}

fn compute_bounds(nodes: &[PlacedNode<'_>]) -> [f32; 4] {
    if nodes.is_empty() {
        return [0.0, 0.0, 200.0, 120.0];
    }
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for pn in nodes {
        min_x = min_x.min(pn.x - 16.0);
        min_y = min_y.min(pn.y - 16.0);
        max_x = max_x.max(pn.x + pn.w + 22.0);
        max_y = max_y.max(pn.y + pn.h + 18.0);
    }
    [min_x, min_y, max_x, max_y]
}

fn initials_for_title(title: &str) -> String {
    title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

struct ComputedRelation<'a> {
    nodes: Vec<PlacedNode<'a>>,
    edges: Vec<PlacedEdge>,
    bounds: [f32; 4],
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn compute_relation_layout<'a>(
    root: &'a RelationNode,
    explicit_edges: &[RelationEdge],
    mode: RelationGraphMode,
    org_dir: GraphDirection,
    mind_dir: MindMapDirection,
    collapsed: &HashSet<String>,
    canvas_w: f32,
    canvas_h: f32,
) -> ComputedRelation<'a> {
    compute_relation_layout_styled(
        root,
        explicit_edges,
        mode,
        org_dir,
        mind_dir,
        MindMapStyle::Linear,
        collapsed,
        canvas_w,
        canvas_h,
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_relation_layout_styled<'a>(
    root: &'a RelationNode,
    explicit_edges: &[RelationEdge],
    mode: RelationGraphMode,
    org_dir: GraphDirection,
    mind_dir: MindMapDirection,
    mind_style: MindMapStyle,
    collapsed: &HashSet<String>,
    canvas_w: f32,
    canvas_h: f32,
) -> ComputedRelation<'a> {
    let mut nodes: Vec<PlacedNode<'_>> = Vec::new();
    let mut edges: Vec<PlacedEdge> = Vec::new();

    match mode {
        RelationGraphMode::OrganizationChart => {
            let nw = ORG_CARD_W;
            let nh = ORG_CARD_H;
            let is_horiz = matches!(org_dir, GraphDirection::LR | GraphDirection::RL);
            let slot_step = if is_horiz { nh + 18.0 } else { nw + 22.0 };
            let level_step = if is_horiz { nw + 54.0 } else { nh + 44.0 };
            let mut lctx = TreeLayoutCtx {
                slot_step,
                level_step,
                origin: 0.0,
                nw,
                nh,
                mind_style,
                collapsed,
                nodes_out: &mut nodes,
                edges_out: &mut edges,
            };
            layout_org_tree(root, 0, org_dir, 0.0, 0, root.color, &mut lctx);
        }
        RelationGraphMode::MindMap => {
            let root_w = mind_node_width(root, 0);
            let nh = 42.0_f32;
            let slot_h = 56.0_f32;
            let level_gap = 48.0_f32;
            let origin_x = 0.0_f32;
            let origin_y = 0.0_f32;
            let is_root_col = collapsed.contains(&root.id) && !root.children.is_empty();
            let hidden_root = if is_root_col { root.descendant_count() } else { 0 };

            nodes.push(PlacedNode {
                node: root,
                x: origin_x - root_w * 0.5,
                y: origin_y - nh * 0.5,
                w: root_w,
                h: nh,
                depth: 0,
                branch_idx: 0,
                explicit_branch_color: root.color,
                hidden_count: hidden_root,
            });

            if !is_root_col {
                let mut left_children: Vec<(usize, &RelationNode)> = Vec::new();
                let mut right_children: Vec<(usize, &RelationNode)> = Vec::new();
                for (i, ch) in root.children.iter().enumerate() {
                    match mind_dir {
                        MindMapDirection::Alternate => {
                            if i % 2 == 0 {
                                right_children.push((i, ch));
                            } else {
                                left_children.push((i, ch));
                            }
                        }
                        MindMapDirection::LR => right_children.push((i, ch)),
                        MindMapDirection::RL => left_children.push((i, ch)),
                    }
                }
                let r_leaves: f32 = right_children
                    .iter()
                    .map(|(_, c)| measure_subtree_leaves(c, collapsed) as f32)
                    .sum::<f32>()
                    .max(1.0);
                let l_leaves: f32 = left_children
                    .iter()
                    .map(|(_, c)| measure_subtree_leaves(c, collapsed) as f32)
                    .sum::<f32>()
                    .max(1.0);

                let mut lctx = TreeLayoutCtx {
                    slot_step: slot_h,
                    level_step: level_gap,
                    origin: origin_x,
                    nw: root_w,
                    nh,
                    mind_style,
                    collapsed,
                    nodes_out: &mut nodes,
                    edges_out: &mut edges,
                };

                let right_inner_x = origin_x + root_w * 0.5 + level_gap;
                let mut ry = origin_y - r_leaves * slot_h * 0.5;
                for (bi, ch) in right_children {
                    let cl = measure_subtree_leaves(ch, lctx.collapsed) as f32;
                    let (_c_cy, c_ay) =
                        layout_mind_branch(ch, 1, 1.0, ry, right_inner_x, bi, ch.color, &mut lctx);
                    lctx.edges_out.push(PlacedEdge {
                        source_id: root.id.clone(),
                        target_id: ch.id.clone(),
                        p0: [origin_x + root_w * 0.5, origin_y],
                        p1: [right_inner_x, c_ay],
                        is_elbow: false,
                        horizontal_elbow: true,
                        branch_idx: bi,
                        explicit_branch_color: ch.color,
                        label: None,
                    });
                    ry += cl * slot_h;
                }

                let left_inner_x = origin_x - root_w * 0.5 - level_gap;
                let mut ly = origin_y - l_leaves * slot_h * 0.5;
                for (bi, ch) in left_children {
                    let cl = measure_subtree_leaves(ch, lctx.collapsed) as f32;
                    let (_c_cy, c_ay) =
                        layout_mind_branch(ch, 1, -1.0, ly, left_inner_x, bi, ch.color, &mut lctx);
                    lctx.edges_out.push(PlacedEdge {
                        source_id: root.id.clone(),
                        target_id: ch.id.clone(),
                        p0: [origin_x - root_w * 0.5, origin_y],
                        p1: [left_inner_x, c_ay],
                        is_elbow: false,
                        horizontal_elbow: true,
                        branch_idx: bi,
                        explicit_branch_color: ch.color,
                        label: None,
                    });
                    ly += cl * slot_h;
                }
            }
        }
        RelationGraphMode::FlowAnalysisGraph => {
            let nw = 164.0_f32;
            let nh = 74.0_f32;
            let is_tb = matches!(org_dir, GraphDirection::TB | GraphDirection::BT);
            let mut flat = Vec::new();
            flatten_nodes(root, collapsed, &mut flat);
            let max_d = flat.iter().map(|(_, d, _, _)| *d).max().unwrap_or(0);
            let mut layers: Vec<Vec<(&RelationNode, usize, Option<Color>)>> =
                vec![Vec::new(); max_d + 1];
            for &(n, d, bi, bc) in &flat {
                layers[d].push((n, bi, bc));
            }
            let level_step = if is_tb { nh + 52.0 } else {
                ((canvas_w - 60.0) / (max_d + 1).max(1) as f32).clamp(nw + 48.0, 236.0)
            };
            let cross_step = if is_tb { nw + 26.0 } else { nh + 24.0 };
            let mut rect_map: HashMap<&str, [f32; 4]> = HashMap::new();
            let mut branch_map: HashMap<&str, (usize, Option<Color>)> = HashMap::new();

            for (d, layer_nodes) in layers.iter().enumerate() {
                let total_cross = layer_nodes.len() as f32 * cross_step;
                let mut cursor = -total_cross * 0.5;
                for &(n, bi, bc) in layer_nodes {
                    let is_col = collapsed.contains(&n.id) && !n.children.is_empty();
                    let hidden_count = if is_col { n.descendant_count() } else { 0 };
                    let (x, y) = if is_tb {
                        (cursor, d as f32 * level_step)
                    } else {
                        (d as f32 * level_step, cursor)
                    };
                    nodes.push(PlacedNode {
                        node: n,
                        x,
                        y,
                        w: nw,
                        h: nh,
                        depth: d,
                        branch_idx: bi,
                        explicit_branch_color: bc,
                        hidden_count,
                    });
                    rect_map.insert(n.id.as_str(), [x, y, nw, nh]);
                    branch_map.insert(n.id.as_str(), (bi, bc));
                    cursor += cross_step;
                }
            }

            if !explicit_edges.is_empty() {
                for e in explicit_edges {
                    if let (Some(&sr), Some(&tr)) = (
                        rect_map.get(e.source.as_str()),
                        rect_map.get(e.target.as_str()),
                    ) {
                        let (bi, bc) = branch_map
                            .get(e.target.as_str())
                            .copied()
                            .unwrap_or((0, None));
                        let lbl = e
                            .label
                            .clone()
                            .or_else(|| e.value.map(|v| format_chart_number(v, 0)));
                        let (p0, p1) = if is_tb {
                            ([sr[0] + sr[2] * 0.5, sr[1] + sr[3]], [tr[0] + tr[2] * 0.5, tr[1]])
                        } else {
                            ([sr[0] + sr[2], sr[1] + sr[3] * 0.5], [tr[0], tr[1] + tr[3] * 0.5])
                        };
                        edges.push(PlacedEdge {
                            source_id: e.source.clone(),
                            target_id: e.target.clone(),
                            p0,
                            p1,
                            is_elbow: false,
                            horizontal_elbow: !is_tb,
                            branch_idx: bi,
                            explicit_branch_color: bc,
                            label: lbl,
                        });
                    }
                }
            } else {
                for &(n, _, _, _) in &flat {
                    if collapsed.contains(&n.id) {
                        continue;
                    }
                    if let Some(&sr) = rect_map.get(n.id.as_str()) {
                        for ch in &n.children {
                            if let Some(&tr) = rect_map.get(ch.id.as_str()) {
                                let (bi, bc) = branch_map
                                    .get(ch.id.as_str())
                                    .copied()
                                    .unwrap_or((0, None));
                                let (p0, p1) = if is_tb {
                                    ([sr[0] + sr[2] * 0.5, sr[1] + sr[3]], [tr[0] + tr[2] * 0.5, tr[1]])
                                } else {
                                    ([sr[0] + sr[2], sr[1] + sr[3] * 0.5], [tr[0], tr[1] + tr[3] * 0.5])
                                };
                                edges.push(PlacedEdge {
                                    source_id: n.id.clone(),
                                    target_id: ch.id.clone(),
                                    p0,
                                    p1,
                                    is_elbow: false,
                                    horizontal_elbow: !is_tb,
                                    branch_idx: bi,
                                    explicit_branch_color: bc,
                                    label: ch.badge.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    let bounds = compute_bounds(&nodes);
    let _ = canvas_h;
    ComputedRelation { nodes, edges, bounds }
}

/// Interactive relational graph widget supporting `OrganizationChart`, `MindMap`,
/// `FlowAnalysisGraph`, and `FlowDirectionGraph` with toolbar, search, minimap, collapse/expand
/// badges, pan/zoom, chain highlighting, and node detail side card.
pub struct RelationGraph {
    key: String,
    title: Option<String>,
    root: RelationNode,
    edges: Vec<RelationEdge>,
    mode: Option<RelationGraphMode>,
    default_mode: RelationGraphMode,
    direction: Option<GraphDirection>,
    default_direction: GraphDirection,
    mind_direction: Option<MindMapDirection>,
    default_mind_direction: MindMapDirection,
    mind_style: Option<MindMapStyle>,
    default_mind_style: MindMapStyle,
    show_style_toggle: bool,
    default_expand_level: Option<usize>,
    assign_color_by_branch: bool,
    hover_activate_chain: bool,
    show_mode_toggle: bool,
    show_direction_toggle: bool,
    show_toolbar: bool,
    show_minimap: bool,
    default_minimap_open: bool,
    show_search: bool,
    height: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<RelationGraphPart>,
}

impl RelationGraph {
    pub fn new(key: impl Into<String>, root: RelationNode) -> Self {
        Self {
            key: key.into(),
            title: None,
            root,
            edges: Vec::new(),
            mode: None,
            default_mode: RelationGraphMode::OrganizationChart,
            direction: None,
            default_direction: GraphDirection::TB,
            mind_direction: None,
            default_mind_direction: MindMapDirection::Alternate,
            mind_style: None,
            default_mind_style: MindMapStyle::Linear,
            show_style_toggle: true,
            default_expand_level: None,
            assign_color_by_branch: true,
            hover_activate_chain: true,
            show_mode_toggle: true,
            show_direction_toggle: true,
            show_toolbar: true,
            show_minimap: true,
            default_minimap_open: false,
            show_search: true,
            height: 380.0,
            animate: ChartAnimate::graph_tween(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn edges(mut self, edges: Vec<RelationEdge>) -> Self {
        self.edges = edges;
        self
    }

    pub fn mode(mut self, mode: RelationGraphMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: RelationGraphMode) -> Self {
        self.default_mode = mode;
        self
    }

    /// Controlled 4-way orientation (`TB`/`BT`/`LR`/`RL` for `OrganizationChart`;
    /// `LR`/`TB` for `FlowAnalysisGraph`).
    pub fn direction(mut self, dir: GraphDirection) -> Self {
        self.direction = Some(dir);
        self
    }

    /// Initial uncontrolled orientation.
    pub fn default_direction(mut self, dir: GraphDirection) -> Self {
        self.default_direction = dir;
        self
    }

    /// Controlled `MindMap` direction (`Alternate` / `LR` / `RL`).
    pub fn mind_map_direction(mut self, dir: MindMapDirection) -> Self {
        self.mind_direction = Some(dir);
        self
    }

    /// Initial uncontrolled `MindMap` direction.
    pub fn default_mind_map_direction(mut self, dir: MindMapDirection) -> Self {
        self.default_mind_direction = dir;
        self
    }

    /// Controlled `MindMap` node visual style (`Linear` underline vs `Boxed` cards).
    pub fn style(mut self, style: MindMapStyle) -> Self {
        self.mind_style = Some(style);
        self
    }

    /// Initial uncontrolled `MindMap` node visual style.
    pub fn default_style(mut self, style: MindMapStyle) -> Self {
        self.default_mind_style = style;
        self
    }

    /// Shows or hides the `Linear` / `Boxed` style toggle in `MindMap` mode.
    pub fn show_style_toggle(mut self, show: bool) -> Self {
        self.show_style_toggle = show;
        self
    }

    /// Configures finite graph layout/camera transitions (defaults to `ChartAnimate::graph_tween()`).
    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    /// Incremented to replay finite entrance transitions without looping.
    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    /// Collapses nodes at `depth >= level` once on initial mount (root is depth `0`).
    pub fn default_expand_level(mut self, level: usize) -> Self {
        self.default_expand_level = Some(level);
        self
    }

    /// Automatically colors each `MindMap` top-level branch subtree and its edges distinctly.
    pub fn assign_color_by_branch(mut self, assign: bool) -> Self {
        self.assign_color_by_branch = assign;
        self
    }

    /// Highlights the full upstream + downstream chain when hovering or selecting a flow node.
    pub fn hover_activate_chain(mut self, active: bool) -> Self {
        self.hover_activate_chain = active;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_direction_toggle(mut self, show: bool) -> Self {
        self.show_direction_toggle = show;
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
            height.max(220.0)
        } else {
            380.0
        };
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RelationGraphPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let default_minimap = self.default_minimap_open;
        let mut ui = store
            .get::<RelationUiState>(&scope, &self.key)
            .unwrap_or_else(|| RelationUiState {
                vp: GraphViewportState::with_defaults(680.0, default_minimap),
                ..Default::default()
            });
        ui.vp.sanitize();

        if !ui.expand_initialized {
            let init_col = self
                .default_expand_level
                .map(|lvl| collect_collapsed_for_level(&self.root, lvl))
                .unwrap_or_default();
            ui.collapsed_ids = init_col.clone();
            ui.expand_initialized = true;
            store.update(&scope, &self.key, RelationUiState::default, |u| {
                if !u.expand_initialized {
                    u.collapsed_ids = init_col;
                    u.expand_initialized = true;
                    u.vp.minimap_open = default_minimap;
                }
            });
        }

        let ctrl_mode = self.mode.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let ctrl_dir = self.direction.is_some();
        let active_dir = self.direction.unwrap_or_else(|| {
            ui.dir_override.unwrap_or_else(|| {
                if active_mode == RelationGraphMode::FlowAnalysisGraph
                    && self.direction.is_none()
                    && ui.dir_override.is_none()
                    && self.default_direction == GraphDirection::TB
                    && self.mode == Some(RelationGraphMode::FlowAnalysisGraph)
                {
                    GraphDirection::LR
                } else {
                    self.default_direction
                }
            })
        });
        let eff_flow_dir = match active_dir {
            GraphDirection::TB | GraphDirection::BT => GraphDirection::TB,
            GraphDirection::LR | GraphDirection::RL => GraphDirection::LR,
        };
        let ctrl_mind_dir = self.mind_direction.is_some();
        let active_mind_dir = self
            .mind_direction
            .unwrap_or_else(|| ui.mind_dir_override.unwrap_or(self.default_mind_direction));
        let ctrl_mind_style = self.mind_style.is_some();
        let active_mind_style = self
            .mind_style
            .unwrap_or_else(|| ui.mind_style_override.unwrap_or(self.default_mind_style));
        let anim_on = self.animate.is_active(theme);
        let node_anim_on = anim_on && !ui.is_dragging;
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let canvas_w = ui.vp.measured_w;
        let canvas_h = self.height;

        let computed = compute_relation_layout_styled(
            &self.root,
            &self.edges,
            active_mode,
            if active_mode == RelationGraphMode::FlowAnalysisGraph {
                eff_flow_dir
            } else {
                active_dir
            },
            active_mind_dir,
            active_mind_style,
            &ui.collapsed_ids,
            canvas_w,
            canvas_h,
        );

        let user_zoom = sanitize_zoom(ui.vp.zoom);
        let pan = clamp_pan(ui.vp.pan, 2400.0);
        let (base_z, content_center) =
            fit_view_transform(computed.bounds, canvas_w, canvas_h, 24.0, 1.0);
        let (eff_z, _) =
            fit_view_transform(computed.bounds, canvas_w, canvas_h, 24.0, user_zoom);
        let cam = sync_graph_camera_transition(cx, &self.key, pan, user_zoom, ui.is_dragging || !anim_on);
        // Inner coordinates sit at (base_z, pan=[0,0]); `cam.apply_transform` handles pan/zoom tween.
        let tx_local = |pt: [f32; 2]| -> [f32; 2] {
            [
                (pt[0] - content_center[0]) * base_z + canvas_w * 0.5,
                (pt[1] - content_center[1]) * base_z + canvas_h * 0.5,
            ]
        };
        let tx_screen = |pt: [f32; 2]| -> [f32; 2] {
            [
                (pt[0] - content_center[0]) * eff_z + canvas_w * 0.5 + pan[0],
                (pt[1] - content_center[1]) * eff_z + canvas_h * 0.5 + pan[1],
            ]
        };

        // Search matching across visible nodes.
        let match_ids: Vec<String> = if ui.vp.search_query.trim().is_empty() {
            Vec::new()
        } else {
            collect_match_ids(
                computed.nodes.iter().map(|pn| {
                    let hay = pn.node.title.as_str();
                    (pn.node.id.as_str(), hay)
                }),
                &ui.vp.search_query,
            )
        };
        let match_set: HashSet<&str> = match_ids.iter().map(String::as_str).collect();
        let active_match_idx = ui.vp.clamped_search_idx(match_ids.len());
        let active_match_id = active_match_idx.and_then(|i| match_ids.get(i)).map(String::as_str);

        // Precompute node centers for search jump callbacks.
        let node_center_map: Arc<HashMap<String, [f32; 2]>> = Arc::new(
            computed
                .nodes
                .iter()
                .map(|pn| (pn.node.id.clone(), [pn.x + pn.w * 0.5, pn.y + pn.h * 0.5]))
                .collect(),
        );
        let search_targets: Arc<Vec<(String, String)>> = Arc::new(
            computed
                .nodes
                .iter()
                .map(|pn| (pn.node.id.clone(), pn.node.title.clone()))
                .collect(),
        );

        // Upstream + downstream chain activation for FlowGraph / FlowAnalysisGraph / OrganizationChart.
        let edge_pairs: Vec<(String, String)> = computed
            .edges
            .iter()
            .map(|e| (e.source_id.clone(), e.target_id.clone()))
            .collect();
        let focus_chain_id = if self.hover_activate_chain
            && matches!(
                active_mode,
                RelationGraphMode::FlowAnalysisGraph | RelationGraphMode::OrganizationChart
            )
        {
            ui.hover_id
                .as_deref()
                .or(ui.selected_id.as_deref())
                .filter(|id| node_center_map.contains_key(*id))
        } else {
            None
        };
        let active_chain = focus_chain_id.map(|fid| {
            if active_mode == RelationGraphMode::OrganizationChart {
                compute_tree_active_chain(fid, &edge_pairs)
            } else {
                compute_graph_active_chain(fid, &edge_pairs)
            }
        });

        // 1:1 edge drawing via `canvas_with` (no `view_box` distortion).
        let draw_edges: Arc<Vec<PlacedEdge>> = Arc::new(computed.edges.clone());
        let draw_underlines: Vec<MindMapUnderline> =
            if active_mode == RelationGraphMode::MindMap && active_mind_style == MindMapStyle::Linear {
                computed
                    .nodes
                    .iter()
                    .filter(|pn| pn.depth >= 2)
                    .map(|pn| {
                        let uy = mind_anchor_y(pn.y, pn.h, pn.depth, active_mind_style);
                        (
                            [pn.x, uy],
                            [pn.x + pn.w, uy],
                            pn.branch_idx,
                            pn.explicit_branch_color,
                            pn.node.id.clone(),
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let draw_bounds = computed.bounds;
        let branch_color_on = self.assign_color_by_branch;
        let border_default = graph_connector_neutral(theme);
        let primary_c = theme.primary.base;
        let draw_chain = active_chain.clone();
        let zm_view = scaled_zoom_metrics(base_z);

        let edge_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let (dz, dc) = fit_view_transform(draw_bounds, cw, ch, 24.0, 1.0);
            let map = |pt: [f32; 2]| -> [f32; 2] {
                [(pt[0] - dc[0]) * dz + cw * 0.5, (pt[1] - dc[1]) * dz + ch * 0.5]
            };
            let mut sh = Shape::with_capacity(draw_edges.len() * 2 + draw_underlines.len() + 4);
            let elbow_style = StrokeStyle::new()
                .with_cap(LineCap::Round)
                .with_join(LineJoin::Round);

            for (ei, e) in draw_edges.iter().enumerate() {
                let a = map(e.p0);
                let b = map(e.p1);
                let on_chain = draw_chain
                    .as_ref()
                    .is_some_and(|ch| ch.edge_indices.contains(&ei));
                let dimmed = draw_chain.is_some() && !on_chain;

                let base_stroke = match active_mode {
                    RelationGraphMode::MindMap if branch_color_on => e
                        .explicit_branch_color
                        .unwrap_or(palette[e.branch_idx % palette.len()]),
                    RelationGraphMode::FlowAnalysisGraph | RelationGraphMode::OrganizationChart
                        if on_chain =>
                    {
                        primary_c
                    }
                    _ => border_default,
                };
                let alpha = if dimmed {
                    graph_chain_opacity(false, true)
                } else if on_chain {
                    1.0
                } else if active_mode == RelationGraphMode::MindMap && branch_color_on {
                    0.88
                } else {
                    0.95
                };
                let sw = if on_chain {
                    (2.4 * dz).clamp(1.2, 4.4)
                } else {
                    (1.5 * dz).clamp(0.85, 3.0)
                };

                if e.is_elbow {
                    let pts = if e.horizontal_elbow {
                        let mid_x = (a[0] + b[0]) * 0.5;
                        vec![a, [mid_x, a[1]], [mid_x, b[1]], b]
                    } else {
                        let mid_y = (a[1] + b[1]) * 0.5;
                        vec![a, [a[0], mid_y], [b[0], mid_y], b]
                    };
                    sh = sh.stroke_styled(
                        pts,
                        false,
                        sw,
                        elbow_style.clone(),
                        blend_opaque(base_stroke, alpha, rec),
                    );
                } else {
                    let pts = if !e.horizontal_elbow {
                        let dy = ((b[1] - a[1]).abs() * 0.5).max(16.0 * dz);
                        let dir = if b[1] >= a[1] { 1.0 } else { -1.0 };
                        sample_cubic_points(a, [a[0], a[1] + dir * dy], [b[0], b[1] - dir * dy], b, 20)
                    } else {
                        let dx = ((b[0] - a[0]).abs() * 0.5).max(16.0 * dz);
                        let dir = if b[0] >= a[0] { 1.0 } else { -1.0 };
                        sample_cubic_points(a, [a[0] + dir * dx, a[1]], [b[0] - dir * dx, b[1]], b, 20)
                    };
                    sh = sh.stroke_with(
                        pts,
                        false,
                        sw,
                        LineCap::Round,
                        blend_opaque(base_stroke, alpha, rec),
                    );
                    if active_mode == RelationGraphMode::FlowAnalysisGraph {
                        let arrow_c = blend_opaque(primary_c, if dimmed { 0.25 } else { 0.92 }, rec);
                        let s = (if on_chain { 5.8 } else { 5.0 } * dz).clamp(2.4, 11.0);
                        let tri = if !e.horizontal_elbow {
                            vec![b, [b[0] - s * 0.75, b[1] - s * 1.4], [b[0] + s * 0.75, b[1] - s * 1.4]]
                        } else {
                            vec![b, [b[0] - s * 1.4, b[1] - s * 0.75], [b[0] - s * 1.4, b[1] + s * 0.75]]
                        };
                        sh = sh.fill(tri, arrow_c);
                    }
                }
            }

            // MindMap Linear Style leaf underlines seamlessly joined to Bezier branch endpoints.
            let ul_w = (1.5 * dz).clamp(0.85, 3.0);
            for (u0, u1, bidx, exp_c, _id) in &draw_underlines {
                let c = if branch_color_on {
                    exp_c.unwrap_or(palette[*bidx % palette.len()])
                } else {
                    border_default
                };
                sh = sh.segment(map(*u0), map(*u1), ul_w, LineCap::Round, blend_opaque(c, 0.92, rec));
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
            .child(edge_canvas);

        // Edge badges for FlowAnalysisGraph / FlowGraph (hidden below 0.55 zoom for clean readability)
        if zm_view.show_secondary {
            let bw_half = 22.0 * base_z;
            let bh = (18.0 * base_z).clamp(8.0, 34.0);
            let bfs = (9.5 * base_z).clamp(4.5, 19.0);
            let blh = (12.0 * base_z).clamp(5.5, 22.0);
            for (i, e) in computed.edges.iter().enumerate() {
                if let Some(ref lbl) = e.label {
                    let a = tx_local(e.p0);
                    let b = tx_local(e.p1);
                    let on_chain = active_chain
                        .as_ref()
                        .is_some_and(|ch| ch.edge_indices.contains(&i));
                    let op = graph_chain_opacity(on_chain, active_chain.is_some());
                    world_layer = world_layer.child(
                        el().key(format!("{}/ebadge-{i}", self.key))
                            .pin(
                                Some((a[0] + b[0]) * 0.5 - bw_half),
                                Some((a[1] + b[1]) * 0.5 - bh * 0.5),
                                None,
                                None,
                            )
                            .px((5.0 * base_z).clamp(1.5, 10.0))
                            .h(bh)
                            .radius((4.0 * base_z).clamp(1.5, 8.0))
                            .fill(bg)
                            .border(
                                zm_view.border_w,
                                if on_chain {
                                    primary_c
                                } else {
                                    border_default
                                },
                            )
                            .opacity(op)
                            .center()
                            .inert()
                            .child(
                                text(lbl.clone())
                                    .font(theme.font_tabular(bfs).lh(blh))
                                    .color(sec_fg),
                            ),
                    );
                }
            }
        }

        // Render cards + collapse count badges (strict proportional zoom inside camera transform).
        let mut mini_nodes = Vec::with_capacity(computed.nodes.len());
        let handle_half = zm_view.badge_r;
        for pn in &computed.nodes {
            let n = pn.node;
            let tl = tx_local([pn.x, pn.y]);
            let w = pn.w * base_z;
            let h = pn.h * base_z;

            let accent = match active_mode {
                RelationGraphMode::MindMap if self.assign_color_by_branch => pn
                    .explicit_branch_color
                    .unwrap_or(palette[pn.branch_idx % palette.len()]),
                _ => n.color.unwrap_or(palette[pn.depth % palette.len()]),
            };

            let is_sel = ui.selected_id.as_deref() == Some(n.id.as_str());
            let is_match = match_set.contains(n.id.as_str());
            let is_active_match = active_match_id == Some(n.id.as_str());
            let in_chain = active_chain
                .as_ref()
                .is_none_or(|ch| ch.nodes.contains(&n.id));
            let op = graph_chain_opacity(in_chain, active_chain.is_some());

            mini_nodes.push(MinimapNodeBox {
                id: n.id.clone(),
                x: pn.x,
                y: pn.y,
                w: pn.w,
                h: pn.h,
                color: accent,
                active: is_sel,
                matched: is_match,
            });

            let has_ch = !n.children.is_empty();
            let is_col = ui.collapsed_ids.contains(&n.id) && has_ch;
            let is_mind_linear = active_mode == RelationGraphMode::MindMap
                && active_mind_style == MindMapStyle::Linear
                && pn.depth >= 2;
            let is_mind_root = active_mode == RelationGraphMode::MindMap && pn.depth == 0;

            let border_c = if is_active_match {
                theme.warning.base
            } else if is_sel {
                accent
            } else if is_match {
                theme.warning.base
            } else if is_mind_linear {
                Color::TRANSPARENT
            } else if is_mind_root {
                accent
            } else if active_mode == RelationGraphMode::FlowAnalysisGraph
                && let Some(st) = n.status
                && st != FlowNodeStatus::Default
            {
                st.palette_colors(theme).1
            } else {
                blend_opaque(accent, 0.55, bg)
            };
            let border_w = if is_mind_linear && !is_sel && !is_match && !is_active_match {
                0.0
            } else if is_active_match || is_sel {
                (2.0 * base_z).clamp(1.2, 3.6)
            } else {
                zm_view.border_w
            };
            let card_fill = if is_mind_linear {
                Color::TRANSPARENT
            } else if is_mind_root {
                accent
            } else {
                bg
            };
            let card_radius = match active_mode {
                RelationGraphMode::MindMap
                    if active_mind_style == MindMapStyle::Linear && pn.depth <= 1 =>
                {
                    (h * 0.42).clamp(2.0, 26.0)
                }
                _ => zm_view.radius,
            };

            let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            let nid_sel = n.id.clone();
            let nid_hov = n.id.clone();

            let mut card = el()
                .key(format!("{}/node-{}", self.key, n.id))
                .role("button")
                .label(n.title.clone())
                .pin(Some(tl[0]), Some(tl[1]), None, None)
                .size(w, h)
                .radius(card_radius)
                .fill(card_fill)
                .border(border_w, border_c)
                .opacity(op)
                .clip_rounded(card_radius)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_hover_change_any(move |inside, _| {
                    let cur = st_h.get::<RelationUiState>(&sc_h, &k_h).unwrap_or_default();
                    if cur.is_dragging {
                        return;
                    }
                    if inside {
                        if cur.hover_id.as_deref() != Some(nid_hov.as_str()) {
                            st_h.update(&sc_h, &k_h, RelationUiState::default, |u| {
                                u.hover_id = Some(nid_hov.clone());
                            });
                        }
                    } else if cur.hover_id.as_deref() == Some(nid_hov.as_str()) {
                        st_h.update(&sc_h, &k_h, RelationUiState::default, |u| {
                            u.hover_id = None;
                        });
                    }
                })
                .on_press(TxHandler::from_erased(move |_, _| {
                    st_s.update(&sc_s, &k_s, RelationUiState::default, |u| {
                        u.selected_id = Some(nid_sel.clone());
                    });
                }));

            match active_mode {
                RelationGraphMode::OrganizationChart => {
                    let avatar_sz = (26.0 * base_z).clamp(8.0, 56.0);
                    let avatar_fs = (9.5 * base_z).clamp(3.8, 22.0);
                    let avatar_lh = (11.0 * base_z).clamp(4.5, 24.0);
                    let avatar_lbl = n
                        .avatar_text
                        .clone()
                        .unwrap_or_else(|| initials_for_title(&n.title));
                    let avatar = el()
                        .size(avatar_sz, avatar_sz)
                        .radius(avatar_sz * 0.5)
                        .shrink_by(0.0)
                        .fill(accent)
                        .center()
                        .child(
                            text(avatar_lbl)
                                .font(TextStyle::new(avatar_fs, 700.0).lh(avatar_lh))
                                .color(best_contrast_ink(accent)),
                        );
                    let mut info = col()
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_center()
                        .gap((1.0 * base_z).clamp(0.4, 3.0))
                        .child(
                            text(n.title.clone())
                                .font(
                                    TextStyle::new(
                                        (10.5 * base_z).clamp(4.0, 26.0),
                                        600.0,
                                    )
                                    .lh((13.0 * base_z).clamp(5.0, 32.0)),
                                )
                                .color(theme.color_text)
                                .truncate(),
                        );
                    if zm_view.show_secondary {
                        if let Some(ref sub) = n.subtitle {
                            info = info.child(
                                text(sub.clone())
                                    .font(
                                        TextStyle::new(
                                            (9.0 * base_z).clamp(4.0, 22.0),
                                            400.0,
                                        )
                                        .lh((11.0 * base_z).clamp(5.0, 26.0)),
                                    )
                                    .color(sec_fg)
                                    .truncate(),
                            );
                        }
                        if let Some((mk, mv)) = n.metrics.first() {
                            info = info.child(
                                text(format!("{mk}: {mv}"))
                                    .font(
                                        theme
                                            .font_tabular((8.5 * base_z).clamp(3.8, 20.0))
                                            .lh((10.0 * base_z).clamp(4.5, 24.0)),
                                    )
                                    .color(ensure_chart_aa_contrast(accent, bg, theme.dark))
                                    .truncate(),
                            );
                        }
                    }
                    let [pt, pr, pb, pl] = org_card_content_padding(active_dir, base_z);
                    card = card.child(
                        row()
                            .w_full()
                            .h_full()
                            .pt(pt)
                            .pr(pr)
                            .pb(pb)
                            .pl(pl)
                            .gap((6.0 * base_z).clamp(1.5, 14.0))
                            .center_y()
                            .child(avatar)
                            .child(info),
                    );
                }
                RelationGraphMode::MindMap => {
                    let title_fs = (if is_mind_root { 11.5 } else { 10.5 } * base_z).clamp(4.0, 26.0);
                    let title_lh = (if is_mind_root { 14.0 } else { 13.0 } * base_z).clamp(5.0, 32.0);
                    let title_ink = if is_mind_root {
                        best_contrast_ink(accent)
                    } else {
                        theme.color_text
                    };
                    let mut inner = col()
                        .grow(1.0)
                        .min_w(0.0)
                        .px(if is_mind_linear {
                            (5.0 * base_z).clamp(1.5, 12.0)
                        } else {
                            zm_view.pad_x
                        })
                        .pb(if is_mind_linear {
                            (5.0 * base_z).clamp(1.5, 12.0)
                        } else {
                            0.0
                        })
                        .justify_center()
                        .gap((1.0 * base_z).clamp(0.4, 3.0))
                        .child(
                            text(n.title.clone())
                                .font(TextStyle::new(title_fs, if is_mind_root { 700.0 } else { 600.0 }).lh(title_lh))
                                .color(title_ink)
                                .truncate(),
                        );
                    if zm_view.show_secondary
                        && !is_mind_linear
                        && let Some(ref sub) = n.subtitle
                    {
                        let sub_ink = if is_mind_root {
                            best_contrast_ink(accent)
                        } else {
                            sec_fg
                        };
                        inner = inner.child(
                            text(sub.clone())
                                .font(
                                    TextStyle::new((9.0 * base_z).clamp(4.0, 22.0), 400.0)
                                        .lh((11.0 * base_z).clamp(5.0, 26.0)),
                                )
                                .color(sub_ink)
                                .truncate(),
                        );
                    }
                    if is_mind_root {
                        card = card.child(row().w_full().h_full().center().child(inner.items_center()));
                    } else if is_mind_linear {
                        card = card.child(row().w_full().h_full().items_end().child(inner));
                    } else {
                        let dot_sz = (6.0 * base_z).clamp(2.5, 14.0);
                        card = card.child(
                            row()
                                .w_full()
                                .h_full()
                                .pl((8.0 * base_z).clamp(2.0, 18.0))
                                .center_y()
                                .child(
                                    el().size(dot_sz, dot_sz)
                                        .radius(dot_sz * 0.5)
                                        .shrink_by(0.0)
                                        .fill(accent),
                                )
                                .child(inner),
                        );
                    }
                }
                RelationGraphMode::FlowAnalysisGraph => {
                    let mut body = col()
                        .w_full()
                        .h_full()
                        .px(zm_view.pad_x)
                        .py(zm_view.pad_y)
                        .justify_center()
                        .gap((3.0 * base_z).clamp(1.0, 7.0));
                    let mut top = row()
                        .w_full()
                        .min_w(0.0)
                        .gap((4.0 * base_z).clamp(1.0, 8.0))
                        .center_y()
                        .child(
                            text(n.title.clone())
                                .grow(1.0)
                                .min_w(0.0)
                                .font(
                                    TextStyle::new((10.0 * base_z).clamp(4.0, 24.0), 600.0)
                                        .lh((12.5 * base_z).clamp(5.0, 30.0)),
                                )
                                .color(theme.color_text)
                                .truncate(),
                        );
                    if zm_view.show_secondary {
                        if let Some(st) = n.status {
                            let (sbg, _sbd, sfg_raw) = st.palette_colors(theme);
                            let sfg = ensure_chart_aa_contrast(sfg_raw, sbg, theme.dark);
                            top = top.child(
                                el().px((4.0 * base_z).clamp(1.5, 9.0))
                                    .h((14.0 * base_z).clamp(7.0, 28.0))
                                    .shrink_by(0.0)
                                    .radius((3.0 * base_z).clamp(1.0, 6.0))
                                    .fill(sbg)
                                    .center()
                                    .child(
                                        text(st.label(is_zh))
                                            .font(
                                                TextStyle::new(
                                                    (8.0 * base_z).clamp(3.8, 17.0),
                                                    600.0,
                                                )
                                                .lh((10.0 * base_z).clamp(4.8, 22.0)),
                                            )
                                            .color(sfg),
                                    ),
                            );
                        } else if let Some(pct) = n.trend_pct {
                            let is_up = pct >= 0.0;
                            let badge_bg = if is_up { theme.success.bg } else { theme.error.bg };
                            let badge_fg = ensure_chart_aa_contrast(
                                if is_up { theme.success.text } else { theme.error.text },
                                badge_bg,
                                theme.dark,
                            );
                            let sign = if is_up { "+" } else { "" };
                            top = top.child(
                                el().px((4.0 * base_z).clamp(1.5, 9.0))
                                    .h((14.0 * base_z).clamp(7.0, 28.0))
                                    .shrink_by(0.0)
                                    .radius((3.0 * base_z).clamp(1.0, 6.0))
                                    .fill(badge_bg)
                                    .center()
                                    .child(
                                        text(format!("{sign}{pct:.1}%"))
                                            .font(
                                                theme
                                                    .font_tabular((8.5 * base_z).clamp(4.0, 18.0))
                                                    .lh((10.0 * base_z).clamp(5.0, 22.0)),
                                            )
                                            .color(badge_fg),
                                    ),
                            );
                        }
                    }
                    body = body.child(top);

                    if zm_view.show_secondary {
                        if let Some(ref val) = n.primary_value {
                            body = body.child(
                                text(val.clone())
                                    .font(
                                        theme
                                            .font_tabular((12.5 * base_z).clamp(5.0, 28.0))
                                            .lh((14.0 * base_z).clamp(6.0, 32.0)),
                                    )
                                    .color(theme.color_text)
                                    .truncate(),
                            );
                        } else if let Some(ref sub) = n.subtitle {
                            body = body.child(
                                text(sub.clone())
                                    .font(
                                        TextStyle::new((9.0 * base_z).clamp(4.0, 22.0), 400.0)
                                            .lh((11.0 * base_z).clamp(5.0, 26.0)),
                                    )
                                    .color(sec_fg)
                                    .truncate(),
                            );
                        }

                        if let Some(frac) = n.progress {
                            let bar_h = (4.0 * base_z).clamp(1.5, 9.0);
                            let track_w = (w - zm_view.pad_x * 2.0).max(4.0);
                            body = body.child(
                                el().w_full()
                                    .h(bar_h)
                                    .radius(bar_h * 0.5)
                                    .fill(rec)
                                    .clip_rounded(bar_h * 0.5)
                                    .child(
                                        el().w((track_w * frac).max(bar_h * 0.5))
                                            .h(bar_h)
                                            .radius(bar_h * 0.5)
                                            .fill(accent),
                                    ),
                            );
                        }
                    }
                    card = card.child(body);
                }
            }

            world_layer = world_layer.child(apply_graph_node_motion(card, theme, node_anim_on));

            if has_ch {
                let nid_t = n.id.clone();
                let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
                let btn_h = handle_half * 2.0;
                let pill_w_est = if is_col {
                    let txt = format!("+{}", pn.hidden_count);
                    let fs = (9.5 * zm_view.scale).clamp(3.8, 22.0);
                    (estimate_label_width(&txt, fs) + zm_view.pad_x * 0.9).max(btn_h * 1.45)
                } else {
                    btn_h
                };
                let (cx_b, cy_b) = match active_mode {
                    RelationGraphMode::OrganizationChart => match active_dir {
                        GraphDirection::TB => (tl[0] + w * 0.5, tl[1] + h),
                        GraphDirection::BT => (tl[0] + w * 0.5, tl[1]),
                        GraphDirection::LR => (tl[0] + w, tl[1] + h * 0.5),
                        GraphDirection::RL => (tl[0], tl[1] + h * 0.5),
                    },
                    RelationGraphMode::MindMap => {
                        let on_left = pn.x + pn.w * 0.5 < 0.0;
                        let anchor_y = tl[1]
                            + if is_mind_linear {
                                h - 4.0 * base_z
                            } else {
                                h * 0.5
                            };
                        (if on_left { tl[0] } else { tl[0] + w }, anchor_y)
                    }
                    _ => (tl[0] + w, tl[1] + h * 0.5),
                };
                let pill = build_zoom_toggle_pill(
                    format!("{}/toggle-{}", self.key, n.id),
                    format!("{} {}", if is_col { "Expand" } else { "Collapse" }, n.title),
                    is_col,
                    pn.hidden_count,
                    accent,
                    bg,
                    border_default,
                    base_z,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_t.update(&sc_t, &k_t, RelationUiState::default, |u| {
                            u.expand_initialized = true;
                            u.is_dragging = false;
                            if u.collapsed_ids.contains(&nid_t) {
                                u.collapsed_ids.remove(&nid_t);
                            } else {
                                u.collapsed_ids.insert(nid_t.clone());
                            }
                        });
                    }),
                );
                world_layer = world_layer.child(apply_graph_node_motion(
                    pill.pin(
                        Some(cx_b - pill_w_est * 0.5),
                        Some(cy_b - handle_half),
                        None,
                        None,
                    ),
                    theme,
                    node_anim_on,
                ));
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
                    .get::<RelationUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .vp
                    .measured_w;
                if rect[2] > 180.0 && rect[2].is_finite() && (rect[2] - prev).abs() > 2.0 {
                    st_lay.update(&sc_lay, &k_lay, RelationUiState::default, |u| {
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
                st_wh.update(&sc_wh, &k_wh, RelationUiState::default, |u| {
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
                            .get::<RelationUiState>(&sc_pan, &k_pan)
                            .unwrap_or_default()
                            .vp
                            .pan;
                        d.set_data_rect([cur[0], cur[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        let next_pan = clamp_pan([p0x + d.dx, p0y + d.dy], 2400.0);
                        st_pan.update(&sc_pan, &k_pan, RelationUiState::default, |u| {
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
                        st_pan.update(&sc_pan, &k_pan, RelationUiState::default, |u| {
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
        let tip_content = ui.hover_id.as_deref().and_then(|hid| {
            let pn = computed.nodes.iter().find(|p| p.node.id == hid)?;
            let n = pn.node;
            let accent = match active_mode {
                RelationGraphMode::MindMap if self.assign_color_by_branch => pn
                    .explicit_branch_color
                    .unwrap_or(palette[pn.branch_idx % palette.len()]),
                _ => n.color.unwrap_or(palette[pn.depth % palette.len()]),
            };
            let mut rows = Vec::new();
            if let Some(st) = n.status {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "状态" } else { "Status" },
                    st.label(is_zh),
                    Some(st.palette_colors(theme).1),
                ));
            }
            if let Some(ref sub) = n.subtitle {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "说明" } else { "Role" },
                    sub.clone(),
                    Some(accent),
                ));
            }
            if let Some(ref pv) = n.primary_value {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "指标" } else { "Value" },
                    pv.clone(),
                    None,
                ));
            }
            if let Some(pct) = n.trend_pct {
                let sign = if pct >= 0.0 { "+" } else { "" };
                rows.push(ChartTooltipRow::new(
                    if is_zh { "趋势" } else { "Trend" },
                    format!("{sign}{pct:.1}%"),
                    None,
                ));
            }
            for (mk, mv) in n.metrics.iter().take(2) {
                rows.push(ChartTooltipRow::new(mk.clone(), mv.clone(), None));
            }
            if pn.hidden_count > 0 {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "已折叠" } else { "Collapsed" },
                    format!("+{}", pn.hidden_count),
                    None,
                ));
            }
            if rows.is_empty() {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "子节点" } else { "Children" },
                    n.children.len().to_string(),
                    Some(accent),
                ));
            }
            let sc = tx_screen([pn.x + pn.w * 0.5, pn.y + pn.h * 0.5]);
            let tip_w = 198.0_f32;
            let tip_h = (44.0 + rows.len() as f32 * 20.0).min(148.0);
            let tx_x = (if sc[0] > canvas_w * 0.58 {
                sc[0] - tip_w - 14.0
            } else {
                sc[0] + 14.0
            })
            .clamp(6.0, (canvas_w - tip_w - 6.0).max(6.0));
            let tx_y = (if sc[1] > canvas_h * 0.62 {
                sc[1] - tip_h - 10.0
            } else {
                sc[1] + 10.0
            })
            .clamp(6.0, (canvas_h - tip_h - 6.0).max(6.0));
            Some((n.title.clone(), rows, [tx_x, tx_y]))
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            canvas = canvas.child(tip);
        }

        // Interactive real-time minimap pinned bottom-right when toggled open.
        if self.show_minimap && ui.vp.minimap_open {
            let mini_edges: Vec<MinimapEdgeSeg> = computed
                .edges
                .iter()
                .map(|e| MinimapEdgeSeg {
                    p0: e.p0,
                    p1: e.p1,
                    color: if active_mode == RelationGraphMode::MindMap && self.assign_color_by_branch {
                        e.explicit_branch_color.unwrap_or(palette[e.branch_idx % palette.len()])
                    } else {
                        theme.color_border
                    },
                })
                .collect();
            let vis_world = compute_visible_world_rect(canvas_w, canvas_h, content_center, eff_z, pan);
            let (st_mm, sc_mm, k_mm) = (store.clone(), scope.clone(), self.key.clone());
            let mm = build_graph_minimap(
                GraphMinimapSpec {
                    key: self.key.clone(),
                    width: MINIMAP_DEFAULT_W,
                    height: MINIMAP_DEFAULT_H,
                    graph_bounds: computed.bounds,
                    visible_world_rect: vis_world,
                    content_center,
                    eff_zoom: eff_z,
                    current_pan: pan,
                    nodes: mini_nodes,
                    edges: mini_edges,
                    on_pan_change: Rc::new(move |next_pan, _| {
                        st_mm.update(&sc_mm, &k_mm, RelationUiState::default, |u| {
                            u.vp.pan = next_pan;
                        });
                    }),
                },
                cx,
            );
            canvas = canvas.child(mm.pin(None, None, Some(10.0), Some(10.0)));
        }

        let canvas = el()
            .key(format!("{}/canvas", self.key))
            .grow(1.0)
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
        let canvas = self.parts.apply_part(RelationGraphPart::Canvas, canvas, theme);

        let mut body_row = row().w_full().min_w(0.0).gap(10.0).items_stretch().child(canvas);
        if let Some(sel_id) = ui.selected_id.as_deref()
            && let Some(sel_node) = find_node(&self.root, sel_id)
        {
            let (st_cl, sc_cl, k_cl) = (store.clone(), scope.clone(), self.key.clone());
            let mut footer = vec![(
                if is_zh { "直属子节点" } else { "Children" }.to_owned(),
                sel_node.children.len().to_string(),
            )];
            if let Some(ref pv) = sel_node.primary_value {
                footer.push((if is_zh { "指标值" } else { "Value" }.to_owned(), pv.clone()));
            }
            if let Some(pct) = sel_node.trend_pct {
                footer.push((
                    if is_zh { "环比/同比" } else { "Trend" }.to_owned(),
                    format!("{}{pct:.1}%", if pct >= 0.0 { "+" } else { "" }),
                ));
            }
            let badge_pair = sel_node
                .badge
                .as_deref()
                .map(|b| (b, sel_node.color.unwrap_or(palette[0])))
                .or_else(|| {
                    sel_node
                        .status
                        .map(|st| (st.label(is_zh), st.palette_colors(theme).1))
                });
            let detail = build_detail_card(
                DetailCardSpec {
                    key: &self.key,
                    title: &sel_node.title,
                    subtitle: sel_node.subtitle.as_deref(),
                    badge: badge_pair,
                    metrics: &sel_node.metrics,
                    footer_rows: footer,
                    on_close: TxHandler::from_erased(move |_, _| {
                        st_cl.update(&sc_cl, &k_cl, RelationUiState::default, |u| {
                            u.selected_id = None;
                        });
                    }),
                },
                cx,
            );
            body_row = body_row.child(self.parts.apply_part(RelationGraphPart::DetailCard, detail, theme));
        }

        // Unified monochrome SVG toolbar header.
        let header = if self.show_toolbar {
            let mut chips = Vec::new();
            if self.show_mode_toggle {
                for (m, lbl) in [
                    (RelationGraphMode::OrganizationChart, loc.graph_org.as_str()),
                    (RelationGraphMode::MindMap, loc.graph_mind.as_str()),
                    (RelationGraphMode::FlowAnalysisGraph, loc.graph_flow.as_str()),
                ] {
                    let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                    chips.push(build_chip_button(
                        format!("{}/mode-{m:?}", self.key),
                        lbl,
                        active_mode == m,
                        theme,
                        TxHandler::from_erased(move |_, _| {
                            if !ctrl_mode {
                                st_m.update(&sc_m, &k_m, RelationUiState::default, |u| {
                                    u.mode_override = Some(m);
                                    u.vp.reset_view();
                                });
                            }
                        }),
                    ));
                }
            }
            if self.show_direction_toggle {
                match active_mode {
                    RelationGraphMode::OrganizationChart => {
                        for (d, lbl) in [
                            (GraphDirection::TB, "TB"),
                            (GraphDirection::BT, "BT"),
                            (GraphDirection::LR, "LR"),
                            (GraphDirection::RL, "RL"),
                        ] {
                            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
                            chips.push(build_chip_button(
                                format!("{}/dir-{d:?}", self.key),
                                lbl,
                                active_dir == d,
                                theme,
                                TxHandler::from_erased(move |_, _| {
                                    if !ctrl_dir {
                                        st_d.update(&sc_d, &k_d, RelationUiState::default, |u| {
                                            u.dir_override = Some(d);
                                            u.vp.reset_view();
                                        });
                                    }
                                }),
                            ));
                        }
                    }
                    RelationGraphMode::MindMap => {
                        for (md, lbl) in [
                            (MindMapDirection::Alternate, if is_zh { "双向" } else { "Alt" }),
                            (MindMapDirection::LR, "LR"),
                            (MindMapDirection::RL, "RL"),
                        ] {
                            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
                            chips.push(build_chip_button(
                                format!("{}/mind-dir-{md:?}", self.key),
                                lbl,
                                active_mind_dir == md,
                                theme,
                                TxHandler::from_erased(move |_, _| {
                                    if !ctrl_mind_dir {
                                        st_d.update(&sc_d, &k_d, RelationUiState::default, |u| {
                                            u.mind_dir_override = Some(md);
                                            u.is_dragging = false;
                                            u.vp.reset_view();
                                        });
                                    }
                                }),
                            ));
                        }
                        if self.show_style_toggle {
                            for (ms, lbl) in [
                                (MindMapStyle::Linear, if is_zh { "线性" } else { "Linear" }),
                                (MindMapStyle::Boxed, if is_zh { "卡片" } else { "Boxed" }),
                            ] {
                                let (st_ms, sc_ms, k_ms) = (store.clone(), scope.clone(), self.key.clone());
                                chips.push(build_chip_button(
                                    format!("{}/mind-style-{ms:?}", self.key),
                                    lbl,
                                    active_mind_style == ms,
                                    theme,
                                    TxHandler::from_erased(move |_, _| {
                                        if !ctrl_mind_style {
                                            st_ms.update(&sc_ms, &k_ms, RelationUiState::default, |u| {
                                                u.mind_style_override = Some(ms);
                                                u.is_dragging = false;
                                            });
                                        }
                                    }),
                                ));
                            }
                        }
                    }
                    RelationGraphMode::FlowAnalysisGraph => {
                        for (fd, lbl) in [(GraphDirection::LR, "LR"), (GraphDirection::TB, "TB")] {
                            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
                            chips.push(build_chip_button(
                                format!("{}/dir-{fd:?}", self.key),
                                lbl,
                                eff_flow_dir == fd,
                                theme,
                                TxHandler::from_erased(move |_, _| {
                                    if !ctrl_dir {
                                        st_d.update(&sc_d, &k_d, RelationUiState::default, |u| {
                                            u.dir_override = Some(fd);
                                            u.vp.reset_view();
                                        });
                                    }
                                }),
                            ));
                        }
                    }
                }
            }

            let all_internal = collect_all_internal_ids(&self.root);
            let (st_zi, sc_zi, k_zi) = (store.clone(), scope.clone(), self.key.clone());
            let (st_zo, sc_zo, k_zo) = (store.clone(), scope.clone(), self.key.clone());
            let (st_ft, sc_ft, k_ft) = (store.clone(), scope.clone(), self.key.clone());
            let (st_rs, sc_rs, k_rs) = (store.clone(), scope.clone(), self.key.clone());
            let (st_ea, sc_ea, k_ea) = (store.clone(), scope.clone(), self.key.clone());
            let (st_ca, sc_ca, k_ca) = (store.clone(), scope.clone(), self.key.clone());
            let (st_mm, sc_mm, k_mm) = (store.clone(), scope.clone(), self.key.clone());
            let (st_sq, sc_sq, k_sq) = (store.clone(), scope.clone(), self.key.clone());
            let (st_ss, sc_ss, k_ss) = (store.clone(), scope.clone(), self.key.clone());
            let nc_sq = Arc::clone(&node_center_map);
            let nc_ss = Arc::clone(&node_center_map);
            let tg_sq = Arc::clone(&search_targets);
            let tg_ss = Arc::clone(&search_targets);

            build_graph_toolbar(
                GraphToolbarSpec {
                    key: self.key.clone(),
                    title: self.title,
                    controls_slot: chips,
                    zoom: ui.vp.zoom,
                    minimap_open: ui.vp.minimap_open,
                    show_minimap_toggle: self.show_minimap,
                    show_search: self.show_search,
                    search_query: ui.vp.search_query.clone(),
                    search_match_count: match_ids.len(),
                    search_active_idx: active_match_idx,
                    callbacks: GraphToolbarCallbacks {
                        on_zoom_in: TxHandler::from_erased(move |_, _| {
                            st_zi.update(&sc_zi, &k_zi, RelationUiState::default, |u| {
                                let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.18);
                                u.vp.zoom = nz;
                                u.vp.pan = np;
                                u.is_dragging = false;
                            });
                        }),
                        on_zoom_out: TxHandler::from_erased(move |_, _| {
                            st_zo.update(&sc_zo, &k_zo, RelationUiState::default, |u| {
                                let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.0 / 1.18);
                                u.vp.zoom = nz;
                                u.vp.pan = np;
                                u.is_dragging = false;
                            });
                        }),
                        on_fit_view: TxHandler::from_erased(move |_, _| {
                            st_ft.update(&sc_ft, &k_ft, RelationUiState::default, |u| {
                                u.vp.reset_view();
                                u.is_dragging = false;
                            });
                        }),
                        on_reset: TxHandler::from_erased(move |_, _| {
                            st_rs.update(&sc_rs, &k_rs, RelationUiState::default, |u| {
                                u.vp.reset_view();
                                u.vp.sync_search_query(String::new());
                                u.selected_id = None;
                                u.hover_id = None;
                                u.is_dragging = false;
                            });
                        }),
                        on_expand_all: Some(TxHandler::from_erased(move |_, _| {
                            st_ea.update(&sc_ea, &k_ea, RelationUiState::default, |u| {
                                u.expand_initialized = true;
                                u.collapsed_ids.clear();
                                u.is_dragging = false;
                            });
                        })),
                        on_collapse_all: Some(TxHandler::from_erased(move |_, _| {
                            st_ca.update(&sc_ca, &k_ca, RelationUiState::default, |u| {
                                u.expand_initialized = true;
                                u.collapsed_ids = all_internal.clone();
                                u.is_dragging = false;
                            });
                        })),
                        on_toggle_minimap: Some(TxHandler::from_erased(move |_, _| {
                            st_mm.update(&sc_mm, &k_mm, RelationUiState::default, |u| {
                                u.vp.minimap_open = !u.vp.minimap_open;
                            });
                        })),
                        on_search_change: Some(Rc::new(move |q, _| {
                            let ms = collect_match_ids(
                                tg_sq.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                                &q,
                            );
                            st_sq.update(&sc_sq, &k_sq, RelationUiState::default, |u| {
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
                            st_ss.update(&sc_ss, &k_ss, RelationUiState::default, |u| {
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
        } else {
            row().w_full().min_w(0.0)
        };
        let header = self.parts.apply_part(RelationGraphPart::Header, header, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(body_row);

        let has_active_view = ui.selected_id.is_some()
            || ui.hover_id.is_some()
            || (ui.vp.zoom - 1.0).abs() > 1e-3
            || ui.vp.pan[0].abs() > 0.5
            || ui.vp.pan[1].abs() > 0.5;
        if has_active_view {
            let (st_es, sc_es, k_es) = (store, scope, self.key);
            root = root.on_escape_handler(TxHandler::from_erased(move |_, tx| {
                st_es.update(&sc_es, &k_es, RelationUiState::default, |u| {
                    u.is_dragging = false;
                    if u.selected_id.is_some() {
                        u.selected_id = None;
                    } else {
                        u.vp.reset_view();
                        u.hover_id = None;
                    }
                });
                tx.instant();
            }));
        }

        self.parts.apply_root(root, theme)
    }
}

/// Convenience builder wrapper creating a [`RelationGraph`] in `OrganizationChart` mode.
pub struct OrganizationChart;
impl OrganizationChart {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, root: RelationNode) -> RelationGraph {
        RelationGraph::new(key, root)
            .mode(RelationGraphMode::OrganizationChart)
            .show_mode_toggle(false)
    }
}

/// Convenience builder wrapper creating a [`RelationGraph`] in `MindMap` mode.
pub struct MindMap;
impl MindMap {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, root: RelationNode) -> RelationGraph {
        RelationGraph::new(key, root)
            .mode(RelationGraphMode::MindMap)
            .assign_color_by_branch(true)
            .show_mode_toggle(false)
    }
}

/// Convenience builder wrapper creating a [`RelationGraph`] in `FlowAnalysisGraph` mode.
pub struct FlowAnalysisGraph;
impl FlowAnalysisGraph {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        key: impl Into<String>,
        root: RelationNode,
        edges: Vec<RelationEdge>,
    ) -> RelationGraph {
        RelationGraph::new(key, root)
            .edges(edges)
            .mode(RelationGraphMode::FlowAnalysisGraph)
            .default_direction(GraphDirection::LR)
            .hover_activate_chain(true)
            .show_mode_toggle(false)
    }
}

/// Preset builder wrapper matching `@ant-design/graphs` `FlowDirectionGraph` with
/// multi-metric cards, `LR`/`TB` toggle, and upstream+downstream chain highlighting enabled.
pub struct FlowDirectionGraph;
impl FlowDirectionGraph {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        key: impl Into<String>,
        root: RelationNode,
        edges: Vec<RelationEdge>,
    ) -> RelationGraph {
        RelationGraph::new(key, root)
            .edges(edges)
            .mode(RelationGraphMode::FlowAnalysisGraph)
            .default_direction(GraphDirection::LR)
            .show_direction_toggle(true)
            .hover_activate_chain(true)
            .show_mode_toggle(false)
    }
}

/// Process/decision workflow graph (`流程图`) built on the shared Dagre-layered
/// [`RelationGraph`] engine with semantic [`FlowNodeStatus`] badges, `hover_activate_chain`
/// defaulting to `true`, collapse/expand `+N` badges, `LR`/`TB` toggle, minimap, search,
/// detail card, finite `250ms EaseOutCubic` transitions, and gliding `.g2-tooltip`.
pub struct FlowGraph;
impl FlowGraph {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        key: impl Into<String>,
        root: RelationNode,
        edges: Vec<RelationEdge>,
    ) -> RelationGraph {
        RelationGraph::new(key, root)
            .edges(edges)
            .mode(RelationGraphMode::FlowAnalysisGraph)
            .default_direction(GraphDirection::LR)
            .show_direction_toggle(true)
            .hover_activate_chain(true)
            .show_mode_toggle(false)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    fn sample_org() -> RelationNode {
        RelationNode::new("ceo", "CEO")
            .subtitle("Executive")
            .children(vec![
                RelationNode::new("vp1", "VP Eng")
                    .primary_value("124 HC")
                    .trend_pct(14.2)
                    .progress(0.82)
                    .children(vec![
                        RelationNode::new("fe", "Frontend"),
                        RelationNode::new("be", "Backend"),
                    ]),
                RelationNode::new("vp2", "VP Design")
                    .primary_value("38 HC")
                    .trend_pct(-2.5)
                    .progress(0.64)
                    .children(vec![RelationNode::new("ux", "Systems")]),
            ])
    }

    #[test]
    fn org_four_way_directions_orient_root_correctly() {
        let root = sample_org();
        let none = HashSet::new();

        let tb = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::OrganizationChart,
            GraphDirection::TB,
            MindMapDirection::Alternate,
            &none,
            680.0,
            380.0,
        );
        let r_tb = tb.nodes.iter().find(|n| n.node.id == "ceo").unwrap();
        let c_tb = tb.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        assert!(c_tb.y > r_tb.y);

        let bt = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::OrganizationChart,
            GraphDirection::BT,
            MindMapDirection::Alternate,
            &none,
            680.0,
            380.0,
        );
        let r_bt = bt.nodes.iter().find(|n| n.node.id == "ceo").unwrap();
        let c_bt = bt.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        assert!(c_bt.y < r_bt.y);

        let lr = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::OrganizationChart,
            GraphDirection::LR,
            MindMapDirection::Alternate,
            &none,
            680.0,
            380.0,
        );
        let r_lr = lr.nodes.iter().find(|n| n.node.id == "ceo").unwrap();
        let c_lr = lr.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        assert!(c_lr.x > r_lr.x);

        let rl = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::OrganizationChart,
            GraphDirection::RL,
            MindMapDirection::Alternate,
            &none,
            680.0,
            380.0,
        );
        let r_rl = rl.nodes.iter().find(|n| n.node.id == "ceo").unwrap();
        let c_rl = rl.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        assert!(c_rl.x < r_rl.x);
    }

    #[test]
    fn default_expand_level_and_collapse_counts_are_exact() {
        let root = sample_org();
        let col_lvl1 = collect_collapsed_for_level(&root, 1);
        assert!(!col_lvl1.contains("ceo"));
        assert!(col_lvl1.contains("vp1"));
        assert!(col_lvl1.contains("vp2"));

        let lay = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::OrganizationChart,
            GraphDirection::TB,
            MindMapDirection::Alternate,
            &col_lvl1,
            680.0,
            380.0,
        );
        assert_eq!(lay.nodes.len(), 3);
        let vp1 = lay.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        assert_eq!(vp1.hidden_count, 2);
    }

    #[test]
    fn mind_map_directions_and_branch_indices_propagate() {
        let root = sample_org();
        let none = HashSet::new();
        let alt = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::MindMap,
            GraphDirection::LR,
            MindMapDirection::Alternate,
            &none,
            680.0,
            380.0,
        );
        let vp1 = alt.nodes.iter().find(|n| n.node.id == "vp1").unwrap();
        let vp2 = alt.nodes.iter().find(|n| n.node.id == "vp2").unwrap();
        let fe = alt.nodes.iter().find(|n| n.node.id == "fe").unwrap();
        assert!(vp1.x > 0.0 && vp2.x < 0.0);
        assert_eq!(fe.branch_idx, vp1.branch_idx);
        assert_ne!(vp1.branch_idx, vp2.branch_idx);

        let lr = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::MindMap,
            GraphDirection::LR,
            MindMapDirection::LR,
            &none,
            680.0,
            380.0,
        );
        assert!(lr.nodes.iter().filter(|n| n.depth >= 1).all(|n| n.x > 0.0));

        let rl = compute_relation_layout(
            &root,
            &[],
            RelationGraphMode::MindMap,
            GraphDirection::LR,
            MindMapDirection::RL,
            &none,
            680.0,
            380.0,
        );
        assert!(rl.nodes.iter().filter(|n| n.depth >= 1).all(|n| n.x + n.w < 0.0));
    }

    #[test]
    fn flow_active_chain_traces_full_upstream_and_downstream() {
        let edges = vec![
            ("a".into(), "b".into()),
            ("b".into(), "c".into()),
            ("c".into(), "d".into()),
            ("x".into(), "y".into()),
        ];
        let (nodes, eidxs) = compute_active_chain("b", &edges);
        assert!(nodes.contains("a") && nodes.contains("b") && nodes.contains("c") && nodes.contains("d"));
        assert!(!nodes.contains("x") && !nodes.contains("y"));
        assert!(eidxs.contains(&0) && eidxs.contains(&1) && eidxs.contains(&2));
        assert!(!eidxs.contains(&3));
    }

    #[test]
    fn renders_all_presets_in_light_and_dark_themes() {
        let root = sample_org();
        let edges = vec![
            RelationEdge::new("ceo", "vp1").label("76%"),
            RelationEdge::new("ceo", "vp2").label("24%"),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = OrganizationChart::new("org", root.clone())
                .default_expand_level(1)
                .default_direction(GraphDirection::LR)
                .build(&cx);
            let _ = MindMap::new("mm", root.clone())
                .assign_color_by_branch(true)
                .default_mind_map_direction(MindMapDirection::Alternate)
                .build(&cx);
            let _ = FlowDirectionGraph::new("fd", root.clone(), edges.clone())
                .hover_activate_chain(true)
                .build(&cx);
            let flow_root = RelationNode::new("start", "Start")
                .status(FlowNodeStatus::Success)
                .children(vec![
                    RelationNode::new("check", "Review")
                        .status(FlowNodeStatus::Processing)
                        .subtitle("Gate A"),
                    RelationNode::new("err", "Rollback")
                        .status(FlowNodeStatus::Error)
                        .subtitle("Fallback"),
                ]);
            let flow_edges = vec![
                RelationEdge::new("start", "check").label("ok"),
                RelationEdge::new("check", "err").label("fail"),
            ];
            let _ = FlowGraph::new("fg", flow_root, flow_edges)
                .animate(ChartAnimate::graph_tween())
                .replay_token(1)
                .build(&cx);
            let _ = MindMap::new("mm-boxed", root.clone())
                .style(MindMapStyle::Boxed)
                .show_style_toggle(true)
                .build(&cx);
        }
    }

    #[test]
    fn mind_map_boxed_and_flow_node_status_work() {
        let root = sample_org();
        let none = HashSet::new();
        let lin = compute_relation_layout_styled(
            &root,
            &[],
            RelationGraphMode::MindMap,
            GraphDirection::LR,
            MindMapDirection::Alternate,
            MindMapStyle::Linear,
            &none,
            680.0,
            380.0,
        );
        let box_lay = compute_relation_layout_styled(
            &root,
            &[],
            RelationGraphMode::MindMap,
            GraphDirection::LR,
            MindMapDirection::Alternate,
            MindMapStyle::Boxed,
            &none,
            680.0,
            380.0,
        );
        let fe_lin = lin.nodes.iter().find(|n| n.node.id == "fe").unwrap();
        let fe_box = box_lay.nodes.iter().find(|n| n.node.id == "fe").unwrap();
        assert_eq!(mind_anchor_y(fe_lin.y, fe_lin.h, fe_lin.depth, MindMapStyle::Linear), fe_lin.y + fe_lin.h - 4.0);
        assert_eq!(mind_anchor_y(fe_box.y, fe_box.h, fe_box.depth, MindMapStyle::Boxed), fe_box.y + fe_box.h * 0.5);

        let n = RelationNode::new("s", "Step").status(FlowNodeStatus::Warning);
        assert_eq!(n.status, Some(FlowNodeStatus::Warning));
        assert_eq!(FlowNodeStatus::default(), FlowNodeStatus::Default);
    }

    #[test]
    fn org_chart_cards_keep_clean_clearance_from_collapse_handle_in_all_directions() {
        const {
            assert!(ORG_CARD_H >= 66.0);
        }
        let root = sample_org();
        let none = HashSet::new();
        let three_line_text_h = 13.0 + 1.0 + 11.0 + 1.0 + 10.0;

        for dir in [
            GraphDirection::TB,
            GraphDirection::BT,
            GraphDirection::LR,
            GraphDirection::RL,
        ] {
            let lay = compute_relation_layout(
                &root,
                &[],
                RelationGraphMode::OrganizationChart,
                dir,
                MindMapDirection::Alternate,
                &none,
                680.0,
                380.0,
            );
            assert!(lay.nodes.iter().all(|n| n.h == ORG_CARD_H));
            let [pt, pr, pb, pl] = org_card_content_padding(dir, 1.0);

            match dir {
                GraphDirection::TB | GraphDirection::BT => {
                    for eff_z in [0.55_f32, 0.7, 0.85, 1.0, 1.5, 2.0] {
                        let [s_pt, _, s_pb, _] = org_card_content_padding(dir, eff_z);
                        let card_h = ORG_CARD_H * eff_z;
                        let inner_h = card_h - s_pt - s_pb;
                        let vert_slack = (inner_h - three_line_text_h * eff_z) * 0.5;
                        let edge_pad = if dir == GraphDirection::TB { s_pb } else { s_pt };
                        let clearance = edge_pad + vert_slack - ORG_COLLAPSE_HANDLE_HALF * eff_z;
                        assert!(
                            clearance >= 5.0 * eff_z,
                            "dir={dir:?} eff_z={eff_z} clearance={clearance:.2} < {:.2}",
                            5.0 * eff_z
                        );
                    }
                }
                GraphDirection::LR => {
                    assert!(pr >= ORG_COLLAPSE_HANDLE_HALF + 6.0);
                    let _ = pl;
                }
                GraphDirection::RL => {
                    assert!(pl >= ORG_COLLAPSE_HANDLE_HALF + 6.0);
                    let _ = pt;
                    let _ = pb;
                }
            }
        }
    }

    #[test]
    fn all_modes_keep_zero_sibling_overlap_and_text_fit_across_zooms() {
        let root = sample_org();
        let none = HashSet::new();
        let edges = vec![
            RelationEdge::new("ceo", "vp1").label("76%"),
            RelationEdge::new("ceo", "vp2").label("24%"),
        ];
        for mode in [
            RelationGraphMode::OrganizationChart,
            RelationGraphMode::MindMap,
            RelationGraphMode::FlowAnalysisGraph,
        ] {
            let lay = compute_relation_layout(
                &root,
                &edges,
                mode,
                if mode == RelationGraphMode::FlowAnalysisGraph {
                    GraphDirection::LR
                } else {
                    GraphDirection::TB
                },
                MindMapDirection::Alternate,
                &none,
                680.0,
                380.0,
            );
            // Smooth Bezier connectors on all 3 relation graph modes.
            assert!(lay.edges.iter().all(|e| !e.is_elbow), "mode={mode:?} must use cubic Bezier");

            for zoom in [0.4_f32, 0.7, 1.0, 1.5, 2.0] {
                let zm = scaled_zoom_metrics(zoom);
                for (i, a) in lay.nodes.iter().enumerate() {
                    let ax0 = a.x * zoom;
                    let ay0 = a.y * zoom;
                    let aw = a.w * zoom;
                    let ah = a.h * zoom;
                    let text_h = match mode {
                        RelationGraphMode::OrganizationChart => {
                            if zm.show_secondary {
                                (13.0 + 11.0 + 10.0) * zoom
                            } else {
                                13.0 * zoom
                            }
                        }
                        RelationGraphMode::MindMap => {
                            if zm.show_secondary && a.depth < 2 && a.node.subtitle.is_some() {
                                (13.0 + 11.0) * zoom
                            } else {
                                13.0 * zoom
                            }
                        }
                        RelationGraphMode::FlowAnalysisGraph => {
                            if zm.show_secondary {
                                (12.5 + 14.0 + 4.0 + 6.0) * zoom
                            } else {
                                12.5 * zoom
                            }
                        }
                    };
                    assert!(
                        text_h <= ah + 1e-3,
                        "mode={mode:?} zoom={zoom} node={} text_h={text_h:.2} > ah={ah:.2}",
                        a.node.id
                    );
                    for b in lay.nodes.iter().skip(i + 1) {
                        let bx0 = b.x * zoom;
                        let by0 = b.y * zoom;
                        let bw = b.w * zoom;
                        let bh = b.h * zoom;
                        let overlap = ax0 < bx0 + bw - 0.1
                            && ax0 + aw > bx0 + 0.1
                            && ay0 < by0 + bh - 0.1
                            && ay0 + ah > by0 + 0.1;
                        assert!(
                            !overlap,
                            "mode={mode:?} zoom={zoom} overlap between '{}' and '{}'",
                            a.node.id,
                            b.node.id
                        );
                    }
                }
            }
        }
    }
}
