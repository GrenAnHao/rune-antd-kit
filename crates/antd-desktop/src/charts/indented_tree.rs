//! Indented hierarchical tree ([`IndentedTree`]) aligned with `@ant-design/graphs`
//! `IndentedTree`. Draws crisp orthogonal step connectors 1:1 via `canvas_with` across
//! `LR` (left-to-right), `RL` (right-to-left), and `H` (bidirectional split) directions.
//!
//! Features shared [`graph_chrome`] monochrome SVG toolbar, expand/collapse all, inline search
//! with match counter & auto-center, interactive minimap, ancestor chain highlighting on
//! hover/select, per-node `+/-` collapse toggles with `+N` hidden-descendant count badges,
//! zero-drift drag-to-pan with `Escape` rollback, wheel & button zoom/reset, and an opaque
//! docked Node Detail Side Card. Strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, LineJoin, Phase, Shape, StrokeStyle, TextStyle,
    TxHandler, WheelEvent, WheelHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button};
use super::graph_chrome::{
    DetailCardSpec, GraphMinimapSpec, GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState,
    MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg, MinimapNodeBox, apply_graph_node_motion,
    blend_opaque, build_detail_card, build_graph_minimap, build_graph_toolbar,
    build_zoom_toggle_pill, center_on_node, clamp_pan, collect_match_ids,
    compute_tree_active_chain, compute_visible_world_rect, count_descendants, estimate_label_width,
    fit_view_transform, graph_chain_opacity, graph_connector_neutral, sample_rounded_polyline,
    sanitize_zoom, scaled_zoom_metrics, sync_graph_camera_transition, zoom_around_center,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast};

const MIN_NODE_W: f32 = 196.0;
const MAX_NODE_W: f32 = 288.0;
const NODE_H: f32 = 48.0;
const DEFAULT_INDENT: f32 = 34.0;
const DEFAULT_ROW_GAP: f32 = 10.0;
const TRUNK_OFFSET: f32 = 18.0;

/// Computes an auto-sized card width so mixed CJK/Latin titles (e.g. `antd-rune 工作空间`,
/// `UI Kit & Widgets`, `RenderFrame`) fit comfortably without truncation at `100%` zoom.
fn compute_node_card_width(node: &IndentedTreeNode) -> f32 {
    let title_w = estimate_label_width(&node.title, 11.0);
    let sub_w = node
        .subtitle
        .as_deref()
        .map(|s| estimate_label_width(s, 9.5))
        .unwrap_or(0.0);
    (title_w.max(sub_w) + 34.0).clamp(MIN_NODE_W, MAX_NODE_W)
}

/// Expansion direction for [`IndentedTree`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IndentedDirection {
    /// Root top-left; children indent rightward.
    #[default]
    LR,
    /// Root top-right; children indent leftward.
    RL,
    /// Root centered at top; branches split left and right symmetrically.
    H,
}

/// Semantic sub-parts exposed by [`IndentedTree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IndentedTreePart {
    Root,
    Header,
    Canvas,
    DetailCard,
}

/// Recursive hierarchy node for [`IndentedTree`].
#[derive(Clone, Debug)]
pub struct IndentedTreeNode {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub metrics: Vec<(String, String)>,
    pub color: Option<Color>,
    pub children: Vec<IndentedTreeNode>,
}

impl IndentedTreeNode {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            metrics: Vec::new(),
            color: None,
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

    pub fn metric(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metrics.push((key.into(), value.into()));
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn children(mut self, children: Vec<IndentedTreeNode>) -> Self {
        self.children = children;
        self
    }

    /// Returns total number of strict descendants in this subtree.
    pub fn descendant_count(&self) -> usize {
        count_descendants(&self.children, |n| &n.children)
    }
}

#[derive(Clone, Debug, Default)]
struct IndentedUiState {
    direction_override: Option<IndentedDirection>,
    collapsed_initialized: bool,
    collapsed_ids: HashSet<String>,
    selected_id: Option<String>,
    hover_idx: Option<usize>,
    is_dragging: bool,
    vp: GraphViewportState,
}

#[derive(Clone, Debug)]
struct PlacedNode {
    node_idx: usize,
    #[cfg(test)]
    parent_idx: Option<usize>,
    id: String,
    title: String,
    subtitle: Option<String>,
    color: Option<Color>,
    child_count: usize,
    hidden_count: usize,
    depth: usize,
    branch_side: i8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Debug)]
struct OrthoEdge {
    parent_idx: usize,
    child_idx: usize,
    points: Vec<[f32; 2]>,
    color_idx: usize,
    explicit_color: Option<Color>,
}

#[derive(Clone, Debug)]
struct IndentedLayout {
    nodes: Vec<PlacedNode>,
    edges: Vec<OrthoEdge>,
    bounds: [f32; 4],
}

fn collect_all_internal_ids(root: &IndentedTreeNode) -> HashSet<String> {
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

#[cfg(test)]
fn ancestor_chain(nodes: &[PlacedNode], start_idx: usize) -> HashSet<usize> {
    let mut set = HashSet::new();
    let mut cur = Some(start_idx);
    let mut guard = 0usize;
    while let Some(i) = cur {
        if !set.insert(i) || guard > nodes.len() {
            break;
        }
        guard += 1;
        cur = nodes.get(i).and_then(|n| n.parent_idx);
    }
    set
}

struct WalkConfig<'a> {
    direction: IndentedDirection,
    indent_step: f32,
    row_gap: f32,
    collapsed: &'a HashSet<String>,
    nodes: Vec<PlacedNode>,
    edges: Vec<OrthoEdge>,
    cursor_y: f32,
}

impl WalkConfig<'_> {
    #[allow(clippy::too_many_arguments)]
    fn push_subtree(
        &mut self,
        node: &IndentedTreeNode,
        parent_idx: Option<usize>,
        depth: usize,
        side: i8,
        anchor_x: f32,
        color_hint: Option<Color>,
    ) -> usize {
        let is_collapsed = self.collapsed.contains(&node.id) && !node.children.is_empty();
        let hidden_count = if is_collapsed {
            node.descendant_count()
        } else {
            0
        };
        let node_w = compute_node_card_width(node);
        let x = if side >= 0 {
            anchor_x + depth as f32 * self.indent_step
        } else {
            anchor_x - depth as f32 * self.indent_step - node_w
        };
        let y = self.cursor_y;
        self.cursor_y += NODE_H + self.row_gap;

        let idx = self.nodes.len();
        let node_color = node.color.or(color_hint);
        let _ = parent_idx;
        self.nodes.push(PlacedNode {
            node_idx: idx,
            #[cfg(test)]
            parent_idx,
            id: node.id.clone(),
            title: node.title.clone(),
            subtitle: node.subtitle.clone(),
            color: node_color,
            child_count: node.children.len(),
            hidden_count,
            depth,
            branch_side: side,
            x,
            y,
            w: node_w,
            h: NODE_H,
        });

        if !is_collapsed {
            let trunk_x = if side >= 0 {
                x + TRUNK_OFFSET
            } else {
                x + node_w - TRUNK_OFFSET
            };
            let trunk_start_y = y + NODE_H;
            for child in &node.children {
                let c_idx = self.push_subtree(child, Some(idx), depth + 1, side, anchor_x, node_color);
                let cy = self.nodes[c_idx].y + NODE_H * 0.5;
                let cx = if side >= 0 {
                    self.nodes[c_idx].x
                } else {
                    self.nodes[c_idx].x + self.nodes[c_idx].w
                };
                self.edges.push(OrthoEdge {
                    parent_idx: idx,
                    child_idx: c_idx,
                    points: vec![[trunk_x, trunk_start_y], [trunk_x, cy], [cx, cy]],
                    color_idx: depth,
                    explicit_color: self.nodes[c_idx].color.or(node_color),
                });
            }
        }
        idx
    }
}

fn compute_indented_layout(
    root: &IndentedTreeNode,
    direction: IndentedDirection,
    indent_step: f32,
    row_gap: f32,
    collapsed: &HashSet<String>,
) -> IndentedLayout {
    let safe_indent = if indent_step.is_finite() {
        indent_step.clamp(20.0, 96.0)
    } else {
        DEFAULT_INDENT
    };
    let safe_gap = if row_gap.is_finite() {
        row_gap.clamp(4.0, 32.0)
    } else {
        DEFAULT_ROW_GAP
    };
    let mut cfg = WalkConfig {
        direction,
        indent_step: safe_indent,
        row_gap: safe_gap,
        collapsed,
        nodes: Vec::new(),
        edges: Vec::new(),
        cursor_y: 0.0,
    };

    match cfg.direction {
        IndentedDirection::LR => {
            cfg.push_subtree(root, None, 0, 1, 0.0, root.color);
        }
        IndentedDirection::RL => {
            cfg.push_subtree(root, None, 0, -1, 0.0, root.color);
        }
        IndentedDirection::H => {
            let is_collapsed = collapsed.contains(&root.id) && !root.children.is_empty();
            let hidden_count = if is_collapsed {
                root.descendant_count()
            } else {
                0
            };
            let root_w = compute_node_card_width(root);
            cfg.nodes.push(PlacedNode {
                node_idx: 0,
                #[cfg(test)]
                parent_idx: None,
                id: root.id.clone(),
                title: root.title.clone(),
                subtitle: root.subtitle.clone(),
                color: root.color,
                child_count: root.children.len(),
                hidden_count,
                depth: 0,
                branch_side: 0,
                x: -root_w * 0.5,
                y: 0.0,
                w: root_w,
                h: NODE_H,
            });
            if !is_collapsed && !root.children.is_empty() {
                let mut left_children = Vec::new();
                let mut right_children = Vec::new();
                for (i, ch) in root.children.iter().enumerate() {
                    if i % 2 == 0 {
                        right_children.push(ch);
                    } else {
                        left_children.push(ch);
                    }
                }
                let start_y = NODE_H + cfg.row_gap + 14.0;
                let trunk_bottom_y = NODE_H + 10.0;
                let root_cx = 0.0;
                let root_by = NODE_H;

                cfg.cursor_y = start_y;
                let right_anchor = 26.0;
                for ch in right_children {
                    let c_idx = cfg.push_subtree(ch, Some(0), 0, 1, right_anchor + 14.0, ch.color);
                    let cy = cfg.nodes[c_idx].y + NODE_H * 0.5;
                    let cx = cfg.nodes[c_idx].x;
                    cfg.edges.push(OrthoEdge {
                        parent_idx: 0,
                        child_idx: c_idx,
                        points: vec![
                            [root_cx, root_by],
                            [root_cx, trunk_bottom_y],
                            [right_anchor, trunk_bottom_y],
                            [right_anchor, cy],
                            [cx, cy],
                        ],
                        color_idx: 0,
                        explicit_color: cfg.nodes[c_idx].color.or(root.color),
                    });
                }

                cfg.cursor_y = start_y;
                let left_anchor = -26.0;
                for ch in left_children {
                    let c_idx = cfg.push_subtree(ch, Some(0), 0, -1, left_anchor - 14.0, ch.color);
                    let cy = cfg.nodes[c_idx].y + NODE_H * 0.5;
                    let cx = cfg.nodes[c_idx].x + cfg.nodes[c_idx].w;
                    cfg.edges.push(OrthoEdge {
                        parent_idx: 0,
                        child_idx: c_idx,
                        points: vec![
                            [root_cx, root_by],
                            [root_cx, trunk_bottom_y],
                            [left_anchor, trunk_bottom_y],
                            [left_anchor, cy],
                            [cx, cy],
                        ],
                        color_idx: 1,
                        explicit_color: cfg.nodes[c_idx].color.or(root.color),
                    });
                }
            }
        }
    }

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in &cfg.nodes {
        min_x = min_x.min(n.x - 16.0);
        min_y = min_y.min(n.y - 8.0);
        max_x = max_x.max(n.x + n.w + 26.0);
        max_y = max_y.max(n.y + n.h + 14.0);
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 1.0;
        max_y = 1.0;
    }

    IndentedLayout {
        nodes: cfg.nodes,
        edges: cfg.edges,
        bounds: [min_x, min_y, max_x, max_y],
    }
}

fn find_node<'a>(root: &'a IndentedTreeNode, id: &str) -> Option<&'a IndentedTreeNode> {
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

/// Interactive indented hierarchical tree widget (`@ant-design/graphs` `IndentedTree`).
pub struct IndentedTree {
    key: String,
    title: Option<String>,
    root: IndentedTreeNode,
    direction: Option<IndentedDirection>,
    default_direction: IndentedDirection,
    show_direction_toggle: bool,
    show_toolbar: bool,
    show_minimap: bool,
    default_minimap_open: bool,
    show_search: bool,
    initial_collapsed: HashSet<String>,
    height: f32,
    indent_step: f32,
    row_gap: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<IndentedTreePart>,
}

impl IndentedTree {
    pub fn new(key: impl Into<String>, root: IndentedTreeNode) -> Self {
        Self {
            key: key.into(),
            title: None,
            root,
            direction: None,
            default_direction: IndentedDirection::LR,
            show_direction_toggle: true,
            show_toolbar: true,
            show_minimap: true,
            default_minimap_open: false,
            show_search: true,
            initial_collapsed: HashSet::new(),
            height: 360.0,
            indent_step: DEFAULT_INDENT,
            row_gap: DEFAULT_ROW_GAP,
            animate: ChartAnimate::graph_tween(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn direction(mut self, direction: IndentedDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    pub fn default_direction(mut self, direction: IndentedDirection) -> Self {
        self.default_direction = direction;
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

    pub fn default_collapsed<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.initial_collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = if height.is_finite() {
            height.max(200.0)
        } else {
            360.0
        };
        self
    }

    pub fn indent_step(mut self, step: f32) -> Self {
        self.indent_step = if step.is_finite() {
            step.clamp(20.0, 96.0)
        } else {
            DEFAULT_INDENT
        };
        self
    }

    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = if gap.is_finite() {
            gap.clamp(4.0, 32.0)
        } else {
            DEFAULT_ROW_GAP
        };
        self
    }

    pub fn parts(mut self, parts: PartModifiers<IndentedTreePart>) -> Self {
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
        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let default_minimap = self.default_minimap_open;
        let mut ui = store
            .get::<IndentedUiState>(&scope, &self.key)
            .unwrap_or_else(|| IndentedUiState {
                vp: GraphViewportState::with_defaults(680.0, default_minimap),
                ..Default::default()
            });
        ui.vp.sanitize();
        if !ui.collapsed_initialized {
            let init_set = self.initial_collapsed.clone();
            ui.collapsed_ids = init_set.clone();
            ui.collapsed_initialized = true;
            store.update(&scope, &self.key, IndentedUiState::default, |u| {
                if !u.collapsed_initialized {
                    u.collapsed_ids = init_set;
                    u.collapsed_initialized = true;
                    u.vp.minimap_open = default_minimap;
                }
            });
        }

        let ctrl_dir = self.direction.is_some();
        let active_dir = self
            .direction
            .unwrap_or_else(|| ui.direction_override.unwrap_or(self.default_direction));
        let user_zoom = sanitize_zoom(ui.vp.zoom);
        let pan = clamp_pan(ui.vp.pan, 2400.0);
        let canvas_w = ui.vp.measured_w;
        let canvas_h = self.height;
        let anim_on = self.animate.is_active(theme);
        let node_anim_on = anim_on && !ui.is_dragging;
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let is_empty = self.root.title.trim().is_empty() && self.root.children.is_empty();
        if is_empty {
            let header = self.build_toolbar(
                cx,
                active_dir,
                ctrl_dir,
                &ui.vp,
                0,
                None,
                Arc::new(HashMap::new()),
                Arc::new(Vec::new()),
                [0.0, 0.0],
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
                        .color(ensure_chart_aa_contrast(
                            theme.color_text_secondary,
                            rec,
                            theme.dark,
                        )),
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
                        .apply_part(IndentedTreePart::Header, header, theme),
                )
                .child(
                    self.parts
                        .apply_part(IndentedTreePart::Canvas, empty_canvas, theme),
                );
            return self.parts.apply_root(root, theme);
        }

        let layout = Arc::new(compute_indented_layout(
            &self.root,
            active_dir,
            self.indent_step,
            self.row_gap,
            &ui.collapsed_ids,
        ));
        let (base_z, content_center) =
            fit_view_transform(layout.bounds, canvas_w, canvas_h, 22.0, 1.0);
        let (eff_z, _) =
            fit_view_transform(layout.bounds, canvas_w, canvas_h, 22.0, user_zoom);
        let cam = sync_graph_camera_transition(cx, &self.key, pan, user_zoom, ui.is_dragging || !anim_on);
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

        // Ancestor + descendant chain highlight via shared `compute_tree_active_chain`.
        let edge_pairs: Vec<(String, String)> = layout
            .edges
            .iter()
            .map(|e| (layout.nodes[e.parent_idx].id.clone(), layout.nodes[e.child_idx].id.clone()))
            .collect();
        let focus_id = ui
            .hover_idx
            .filter(|&i| i < layout.nodes.len())
            .map(|i| layout.nodes[i].id.as_str())
            .or_else(|| ui.selected_id.as_deref().filter(|sid| layout.nodes.iter().any(|n| n.id == *sid)));
        let chain = focus_id.map(|fid| compute_tree_active_chain(fid, &edge_pairs));

        // Search matches.
        let match_ids: Vec<String> = if ui.vp.search_query.trim().is_empty() {
            Vec::new()
        } else {
            collect_match_ids(
                layout.nodes.iter().map(|n| (n.id.as_str(), n.title.as_str())),
                &ui.vp.search_query,
            )
        };
        let match_set: HashSet<&str> = match_ids.iter().map(String::as_str).collect();
        let active_match_idx = ui.vp.clamped_search_idx(match_ids.len());
        let active_match_id = active_match_idx.and_then(|i| match_ids.get(i)).map(String::as_str);

        let node_center_map: Arc<HashMap<String, [f32; 2]>> = Arc::new(
            layout
                .nodes
                .iter()
                .map(|pn| (pn.id.clone(), [pn.x + pn.w * 0.5, pn.y + pn.h * 0.5]))
                .collect(),
        );
        let search_targets: Arc<Vec<(String, String)>> = Arc::new(
            layout
                .nodes
                .iter()
                .map(|pn| (pn.id.clone(), pn.title.clone()))
                .collect(),
        );

        let layout_draw = Arc::clone(&layout);
        let chain_draw = chain.clone();
        let border_default = graph_connector_neutral(theme);
        let zm_view = scaled_zoom_metrics(base_z);

        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let (dz, dcenter) = fit_view_transform(layout_draw.bounds, cw, ch, 22.0, 1.0);
            let mut sh = Shape::with_capacity(layout_draw.edges.len() * 2 + 2);
            let style = StrokeStyle::new()
                .with_cap(LineCap::Round)
                .with_join(LineJoin::Round);
            let corner_r = (6.0 * dz).clamp(1.5, 14.0);
            for (ei, e) in layout_draw.edges.iter().enumerate() {
                let on_chain = chain_draw
                    .as_ref()
                    .is_some_and(|ch| ch.edge_indices.contains(&ei));
                let dimmed = chain_draw.is_some() && !on_chain;
                let pts: Vec<[f32; 2]> = e
                    .points
                    .iter()
                    .map(|p| {
                        [
                            (p[0] - dcenter[0]) * dz + cw * 0.5,
                            (p[1] - dcenter[1]) * dz + ch * 0.5,
                        ]
                    })
                    .collect();
                let rounded = sample_rounded_polyline(&pts, corner_r, 6);
                let base_c = if on_chain {
                    e.explicit_color
                        .unwrap_or(palette[e.color_idx % palette.len()])
                } else {
                    border_default
                };
                let alpha = if dimmed {
                    graph_chain_opacity(false, true)
                } else if on_chain {
                    1.0
                } else {
                    0.95
                };
                let sw = if on_chain {
                    (2.3 * dz).clamp(1.2, 4.2)
                } else {
                    (1.5 * dz).clamp(0.85, 3.0)
                };
                sh = sh.stroke_styled(
                    rounded,
                    false,
                    sw,
                    style.clone(),
                    blend_opaque(base_c, alpha, rec),
                );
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

        let mut mini_nodes = Vec::with_capacity(layout.nodes.len());
        let stripe_w = (3.0 * base_z).clamp(1.0, 7.0);
        for pn in &layout.nodes {
            let tl = tx_local([pn.x, pn.y]);
            let w = pn.w * base_z;
            let h = pn.h * base_z;
            let accent = pn.color.unwrap_or(palette[pn.depth % palette.len()]);
            let is_sel = ui.selected_id.as_deref() == Some(pn.id.as_str());
            let is_match = match_set.contains(pn.id.as_str());
            let is_active_match = active_match_id == Some(pn.id.as_str());
            let on_chain = chain.as_ref().is_none_or(|s| s.nodes.contains(&pn.id));
            let op = if is_match {
                1.0
            } else {
                graph_chain_opacity(on_chain, chain.is_some())
            };
            let has_ch = pn.child_count > 0;
            let is_col = pn.hidden_count > 0;

            mini_nodes.push(MinimapNodeBox {
                id: pn.id.clone(),
                x: pn.x,
                y: pn.y,
                w: pn.w,
                h: pn.h,
                color: accent,
                active: is_sel || (chain.is_some() && on_chain),
                matched: is_match,
            });

            let nid_sel = pn.id.clone();
            let hov_i = pn.node_idx;
            let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());

            let stripe = el().w(stripe_w).h_full().shrink_by(0.0).fill(accent);
            let mut text_col = col()
                .grow(1.0)
                .min_w(0.0)
                .justify_center()
                .gap((1.5 * base_z).clamp(0.5, 4.0))
                .px(zm_view.pad_x)
                .child(
                    row().w_full().min_w(0.0).gap((4.0 * base_z).clamp(1.0, 8.0)).center_y().child(
                        text(pn.title.clone())
                            .grow(1.0)
                            .min_w(0.0)
                            .font(TextStyle::new(zm_view.font_size, 600.0).lh(zm_view.line_height))
                            .color(theme.color_text)
                            .truncate(),
                    ),
                );
            if zm_view.show_secondary
                && let Some(ref sub) = pn.subtitle
            {
                text_col = text_col.child(
                    text(sub.clone())
                        .min_w(0.0)
                        .font(
                            TextStyle::new(zm_view.secondary_font_size, 400.0)
                                .lh(zm_view.secondary_line_height),
                        )
                        .color(sec_fg)
                        .truncate(),
                );
            }

            let mut card_inner = row().w_full().h_full().min_w(0.0).items_stretch();
            if pn.branch_side < 0 {
                card_inner = card_inner.child(text_col).child(stripe);
            } else {
                card_inner = card_inner.child(stripe).child(text_col);
            }

            let border_c = if is_active_match {
                theme.warning.base
            } else if is_sel || (chain.is_some() && on_chain) {
                accent
            } else if is_match {
                theme.warning.base
            } else {
                blend_opaque(accent, 0.45, bg)
            };
            let border_w = if is_sel || is_active_match {
                (2.0 * base_z).clamp(1.2, 3.6)
            } else {
                zm_view.border_w
            };

            let card = el()
                .key(format!("{}/node-{}", self.key, pn.node_idx))
                .role("button")
                .label(pn.title.clone())
                .pin(Some(tl[0]), Some(tl[1]), None, None)
                .size(w, h)
                .radius(zm_view.radius)
                .fill(bg)
                .border(border_w, border_c)
                .opacity(op)
                .clip_rounded(zm_view.radius)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_hover_change_any(move |inside, _| {
                    let cur = st_h
                        .get::<IndentedUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.is_dragging {
                        return;
                    }
                    if inside {
                        if cur.hover_idx != Some(hov_i) {
                            st_h.update(&sc_h, &k_h, IndentedUiState::default, |u| {
                                u.hover_idx = Some(hov_i);
                            });
                        }
                    } else if cur.hover_idx == Some(hov_i) {
                        st_h.update(&sc_h, &k_h, IndentedUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                })
                .on_press(TxHandler::from_erased(move |_, _| {
                    st_s.update(&sc_s, &k_s, IndentedUiState::default, |u| {
                        u.selected_id = Some(nid_sel.clone());
                    });
                }))
                .child(card_inner);
            world_layer = world_layer.child(apply_graph_node_motion(card, theme, node_anim_on));

            if has_ch {
                let nid_t = pn.id.clone();
                let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
                let btn_h = zm_view.badge_r * 2.0;
                let pill_w_est = if is_col {
                    let txt = format!("+{}", pn.hidden_count);
                    let fs = (9.5 * zm_view.scale).clamp(3.8, 22.0);
                    (estimate_label_width(&txt, fs) + zm_view.pad_x * 0.9).max(btn_h * 1.45)
                } else {
                    btn_h
                };
                let (cx_b, cy_b) = if pn.branch_side == 0 {
                    (tl[0] + w * 0.5, tl[1] + h)
                } else if pn.branch_side < 0 {
                    (tl[0] + w - TRUNK_OFFSET * base_z, tl[1] + h)
                } else {
                    (tl[0] + TRUNK_OFFSET * base_z, tl[1] + h)
                };
                let label_verb = if is_col {
                    if is_zh { "展开" } else { "Expand" }
                } else if is_zh {
                    "折叠"
                } else {
                    "Collapse"
                };
                let pill = build_zoom_toggle_pill(
                    format!("{}/toggle-{}", self.key, pn.node_idx),
                    format!("{label_verb} {}", pn.title),
                    is_col,
                    pn.hidden_count,
                    accent,
                    bg,
                    border_default,
                    base_z,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        st_t.update(&sc_t, &k_t, IndentedUiState::default, |u| {
                            u.collapsed_initialized = true;
                            u.hover_idx = None;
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
                        Some(cy_b - btn_h * 0.5),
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
                    .get::<IndentedUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .vp
                    .measured_w;
                if rect[2] > 180.0 && rect[2].is_finite() && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, IndentedUiState::default, |u| {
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
                st_wh.update(&sc_wh, &k_wh, IndentedUiState::default, |u| {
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
                            .get::<IndentedUiState>(&sc_pan, &k_pan)
                            .unwrap_or_default()
                            .vp
                            .pan;
                        d.set_data_rect([cur[0], cur[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        let next_pan = clamp_pan([p0x + d.dx, p0y + d.dy], 2400.0);
                        st_pan.update(&sc_pan, &k_pan, IndentedUiState::default, |u| {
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
                        st_pan.update(&sc_pan, &k_pan, IndentedUiState::default, |u| {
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

        let tip_content = ui.hover_idx.and_then(|hi| {
            let pn = layout.nodes.get(hi)?;
            let accent = pn.color.unwrap_or(palette[pn.depth % palette.len()]);
            let mut rows = vec![ChartTooltipRow::new(
                if is_zh { "层级" } else { "Depth" },
                pn.depth.to_string(),
                Some(accent),
            )];
            if let Some(ref sub) = pn.subtitle {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "说明" } else { "Detail" },
                    sub.clone(),
                    None,
                ));
            }
            if pn.child_count > 0 {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "直属子节点" } else { "Children" },
                    pn.child_count.to_string(),
                    None,
                ));
            }
            if pn.hidden_count > 0 {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "已折叠" } else { "Collapsed" },
                    format!("+{}", pn.hidden_count),
                    None,
                ));
            }
            let sc = tx_screen([pn.x + pn.w * 0.5, pn.y + pn.h * 0.5]);
            let tip_w = 192.0_f32;
            let tip_h = (44.0 + rows.len() as f32 * 20.0).min(136.0);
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
            Some((pn.title.clone(), rows, [tx_x, tx_y]))
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            canvas = canvas.child(tip);
        }

        // Interactive real-time minimap pinned bottom-right when toggled open.
        if self.show_minimap && ui.vp.minimap_open {
            let mini_edges: Vec<MinimapEdgeSeg> = layout
                .edges
                .iter()
                .filter_map(|e| {
                    let p0 = *e.points.first()?;
                    let p1 = *e.points.last()?;
                    Some(MinimapEdgeSeg {
                        p0,
                        p1,
                        color: e
                            .explicit_color
                            .unwrap_or(palette[e.color_idx % palette.len()]),
                    })
                })
                .collect();
            let vis_world = compute_visible_world_rect(canvas_w, canvas_h, content_center, eff_z, pan);
            let (st_mm, sc_mm, k_mm) = (store.clone(), scope.clone(), self.key.clone());
            let mm = build_graph_minimap(
                GraphMinimapSpec {
                    key: self.key.clone(),
                    width: MINIMAP_DEFAULT_W,
                    height: MINIMAP_DEFAULT_H,
                    graph_bounds: layout.bounds,
                    visible_world_rect: vis_world,
                    content_center,
                    eff_zoom: eff_z,
                    current_pan: pan,
                    nodes: mini_nodes,
                    edges: mini_edges,
                    on_pan_change: Rc::new(move |next_pan, _| {
                        st_mm.update(&sc_mm, &k_mm, IndentedUiState::default, |u| {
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
        let canvas = self
            .parts
            .apply_part(IndentedTreePart::Canvas, canvas, theme);
        let mut body_row = row()
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .items_stretch()
            .child(canvas);
        if let Some(sel_id) = ui.selected_id.as_deref()
            && let Some(sel_node) = find_node(&self.root, sel_id)
        {
            let (st_cl, sc_cl, k_cl) = (store.clone(), scope.clone(), self.key.clone());
            let detail = build_detail_card(
                DetailCardSpec {
                    key: &self.key,
                    title: &sel_node.title,
                    subtitle: sel_node.subtitle.as_deref(),
                    badge: sel_node
                        .badge
                        .as_deref()
                        .map(|b| (b, sel_node.color.unwrap_or(palette[0]))),
                    metrics: &sel_node.metrics,
                    footer_rows: vec![
                        (
                            if is_zh { "直属子节点" } else { "Children" }.to_owned(),
                            sel_node.children.len().to_string(),
                        ),
                        (
                            if is_zh { "后代节点数" } else { "Descendants" }.to_owned(),
                            sel_node.descendant_count().to_string(),
                        ),
                    ],
                    on_close: TxHandler::from_erased(move |_, _| {
                        st_cl.update(&sc_cl, &k_cl, IndentedUiState::default, |u| {
                            u.selected_id = None;
                        });
                    }),
                },
                cx,
            );
            body_row = body_row.child(self.parts.apply_part(
                IndentedTreePart::DetailCard,
                detail,
                theme,
            ));
        }

        let header = self.build_toolbar(
            cx,
            active_dir,
            ctrl_dir,
            &ui.vp,
            match_ids.len(),
            active_match_idx,
            node_center_map,
            search_targets,
            content_center,
            eff_z,
            &store,
            &scope,
        );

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
                    .apply_part(IndentedTreePart::Header, header, theme),
            )
            .child(body_row);

        let has_active_view = ui.selected_id.is_some()
            || ui.hover_idx.is_some()
            || (user_zoom - 1.0).abs() > 1e-3
            || pan[0].abs() > 0.5
            || pan[1].abs() > 0.5;
        if has_active_view {
            let (st_es, sc_es, k_es) = (store, scope, self.key);
            root = root.on_escape_handler(TxHandler::from_erased(move |_, tx| {
                st_es.update(&sc_es, &k_es, IndentedUiState::default, |u| {
                    if u.selected_id.is_some() {
                        u.selected_id = None;
                    } else {
                        u.vp.reset_view();
                        u.hover_idx = None;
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
        active_dir: IndentedDirection,
        ctrl_dir: bool,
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
        if self.show_direction_toggle {
            for (dir, lbl) in [
                (IndentedDirection::LR, "LR"),
                (IndentedDirection::RL, "RL"),
                (
                    IndentedDirection::H,
                    if is_zh { "H 双向" } else { "H Split" },
                ),
            ] {
                let (st_d, sc_d, k_d) = (store.clone(), scope.to_owned(), self.key.clone());
                chips.push(build_chip_button(
                    format!("{}/dir-{dir:?}", self.key),
                    lbl,
                    active_dir == dir,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_dir {
                            st_d.update(&sc_d, &k_d, IndentedUiState::default, |u| {
                                u.direction_override = Some(dir);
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
                        st_zi.update(&sc_zi, &k_zi, IndentedUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_zoom_out: TxHandler::from_erased(move |_, _| {
                        st_zo.update(&sc_zo, &k_zo, IndentedUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.0 / 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_fit_view: TxHandler::from_erased(move |_, _| {
                        st_ft.update(&sc_ft, &k_ft, IndentedUiState::default, |u| {
                            u.vp.reset_view();
                            u.is_dragging = false;
                        });
                    }),
                    on_reset: TxHandler::from_erased(move |_, _| {
                        st_rs.update(&sc_rs, &k_rs, IndentedUiState::default, |u| {
                            u.vp.reset_view();
                            u.vp.sync_search_query(String::new());
                            u.selected_id = None;
                            u.hover_idx = None;
                            u.is_dragging = false;
                        });
                    }),
                    on_expand_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ea.update(&sc_ea, &k_ea, IndentedUiState::default, |u| {
                            u.collapsed_initialized = true;
                            u.collapsed_ids.clear();
                            u.is_dragging = false;
                        });
                    })),
                    on_collapse_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ca.update(&sc_ca, &k_ca, IndentedUiState::default, |u| {
                            u.collapsed_initialized = true;
                            u.collapsed_ids = all_internal.clone();
                            u.is_dragging = false;
                        });
                    })),
                    on_toggle_minimap: Some(TxHandler::from_erased(move |_, _| {
                        st_mm.update(&sc_mm, &k_mm, IndentedUiState::default, |u| {
                            u.vp.minimap_open = !u.vp.minimap_open;
                        });
                    })),
                    on_search_change: Some(Rc::new(move |q, _| {
                        let ms = collect_match_ids(
                            tg_sq.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                            &q,
                        );
                        st_sq.update(&sc_sq, &k_sq, IndentedUiState::default, |u| {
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
                        st_ss.update(&sc_ss, &k_ss, IndentedUiState::default, |u| {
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

    fn sample_tree() -> IndentedTreeNode {
        IndentedTreeNode::new("root", "Root")
            .subtitle("System")
            .children(vec![
                IndentedTreeNode::new("a", "Branch A").children(vec![
                    IndentedTreeNode::new("a1", "Leaf A1"),
                    IndentedTreeNode::new("a2", "Leaf A2")
                        .children(vec![IndentedTreeNode::new("a2x", "Deep A2x")]),
                ]),
                IndentedTreeNode::new("b", "Branch B")
                    .children(vec![IndentedTreeNode::new("b1", "Leaf B1")]),
            ])
    }

    #[test]
    fn lr_rl_h_indent_directions_and_orthogonal_edges() {
        let root = sample_tree();
        let none = HashSet::new();

        let lr = compute_indented_layout(&root, IndentedDirection::LR, 34.0, 10.0, &none);
        assert_eq!(lr.nodes.len(), 7);
        assert!((lr.nodes[1].x - lr.nodes[0].x - 34.0).abs() < 1e-3);
        assert!((lr.nodes[2].x - lr.nodes[1].x - 34.0).abs() < 1e-3);
        for e in &lr.edges {
            assert!(
                e.points
                    .windows(2)
                    .all(|w| (w[0][0] - w[1][0]).abs() < 1e-3 || (w[0][1] - w[1][1]).abs() < 1e-3)
            );
        }

        let rl = compute_indented_layout(&root, IndentedDirection::RL, 34.0, 10.0, &none);
        assert_eq!(rl.nodes.len(), 7);
        assert!((rl.nodes[1].x - rl.nodes[0].x + 34.0).abs() < 1e-3);
        assert!((rl.nodes[2].x - rl.nodes[1].x + 34.0).abs() < 1e-3);

        let h = compute_indented_layout(&root, IndentedDirection::H, 34.0, 10.0, &none);
        assert_eq!(h.nodes.len(), 7);
        let branch_a = h.nodes.iter().find(|n| n.id == "a").unwrap();
        let branch_b = h.nodes.iter().find(|n| n.id == "b").unwrap();
        assert!(branch_a.x > 0.0);
        assert!(branch_b.x + branch_b.w < 0.0);
    }

    #[test]
    fn collapse_counts_and_ancestor_chain_highlight_are_exact() {
        let root = sample_tree();
        let mut collapsed = HashSet::new();
        collapsed.insert("a".to_owned());
        let lay = compute_indented_layout(&root, IndentedDirection::LR, 34.0, 10.0, &collapsed);
        assert_eq!(lay.nodes.len(), 4);
        assert_eq!(lay.nodes.iter().find(|n| n.id == "a").unwrap().hidden_count, 3);

        let full = compute_indented_layout(&root, IndentedDirection::LR, 34.0, 10.0, &HashSet::new());
        let deep = full.nodes.iter().find(|n| n.id == "a2x").unwrap().node_idx;
        let chain = ancestor_chain(&full.nodes, deep);
        assert_eq!(chain.len(), 4);
        assert!(chain.contains(&0));
        assert!(chain.contains(&deep));
    }

    #[test]
    fn zero_overlap_and_title_fit_across_proportional_zooms() {
        let root = IndentedTreeNode::new("ws", "antd-rune 工作空间")
            .subtitle("6 Crate 单向依赖")
            .children(vec![
                IndentedTreeNode::new("ui", "UI Kit & Widgets")
                    .subtitle("Components")
                    .children(vec![IndentedTreeNode::new("rf", "RenderFrame").subtitle("DX12")]),
                IndentedTreeNode::new("core", "antd-primitives")
                    .subtitle("UiCtx & Store")
                    .children(vec![IndentedTreeNode::new("pf", "PopupFrame")]),
            ]);
        for dir in [
            IndentedDirection::LR,
            IndentedDirection::RL,
            IndentedDirection::H,
        ] {
            let lay = compute_indented_layout(&root, dir, 34.0, 10.0, &HashSet::new());
            // Auto-sized cards comfortably fit titles at 100% zoom without truncation.
            for pn in &lay.nodes {
                let inner_w = pn.w - 3.0 - 16.0;
                assert!(
                    estimate_label_width(&pn.title, 11.0) <= inner_w,
                    "title '{}' truncated inside width {:.1}",
                    pn.title,
                    pn.w
                );
            }
            for zoom in [0.4_f32, 0.7, 1.0, 1.5, 2.0] {
                let zm = scaled_zoom_metrics(zoom);
                assert_eq!(zm.show_secondary, zoom >= 0.55);
                for (i, a) in lay.nodes.iter().enumerate() {
                    let aw = a.w * zoom;
                    let ah = a.h * zoom;
                    let ax0 = a.x * zoom;
                    let ay0 = a.y * zoom;
                    let line_h = if zm.show_secondary && a.subtitle.is_some() {
                        zm.line_height + zm.secondary_line_height + 1.5 * zoom
                    } else {
                        zm.line_height
                    };
                    assert!(
                        line_h <= ah + 1e-3,
                        "dir={dir:?} zoom={zoom} node={} text_h={line_h:.2} > card_h={ah:.2}",
                        a.id
                    );
                    for b in lay.nodes.iter().skip(i + 1) {
                        let bw = b.w * zoom;
                        let bh = b.h * zoom;
                        let bx0 = b.x * zoom;
                        let by0 = b.y * zoom;
                        let overlap = ax0 < bx0 + bw - 0.1
                            && ax0 + aw > bx0 + 0.1
                            && ay0 < by0 + bh - 0.1
                            && ay0 + ah > by0 + 0.1;
                        assert!(
                            !overlap,
                            "dir={dir:?} zoom={zoom} overlap between '{}' and '{}'",
                            a.id,
                            b.id
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn handles_empty_single_duplicate_ids_and_nan_params() {
        let single = IndentedTreeNode::new("only", "Only");
        let lay = compute_indented_layout(
            &single,
            IndentedDirection::LR,
            f32::NAN,
            10.0,
            &HashSet::new(),
        );
        assert_eq!(lay.nodes.len(), 1);
        assert!(lay.bounds.iter().all(|v| v.is_finite()));

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = IndentedTree::new("t-empty", IndentedTreeNode::new("", "")).build(&cx);
            let _ = IndentedTree::new("t-ok", sample_tree())
                .title("Test")
                .default_minimap_open(true)
                .height(f32::NAN)
                .indent_step(f32::INFINITY)
                .build(&cx);
        }
    }
}
