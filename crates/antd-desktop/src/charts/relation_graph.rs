//! `@ant-design/graphs` parity suite ([`RelationGraph`]) covering three interactive modes:
//! - [`OrganizationChart`] — top-down organizational hierarchy tree with orthogonal connectors
//! - [`MindMap`] — bidirectional mind map expanding left & right with smooth cubic Bezier curves
//! - [`FlowAnalysisGraph`] — left-to-right layered DAG flow graph with metric badges & arrowheads
//!
//! Supports node click expand/collapse, zero-drift drag-to-pan with `Escape` rollback,
//! zoom in/out/reset controls, mode switching, and an opaque docked Node Detail Side Card.
//! Strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, Shape, TextStyle, TxHandler, col, el,
    row, text,
};

use super::common::{build_chip_button, sample_cubic_points};
use super::theme::{
    chart_palette_10, best_contrast_ink, chart_recessed, chart_surface, chart_tooltip_surface,
    ensure_chart_aa_contrast,
};
use crate::locale::DesktopLocale;

/// Layout mode for [`RelationGraph`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RelationGraphMode {
    #[default]
    OrganizationChart,
    MindMap,
    FlowAnalysisGraph,
}

/// Tree node used by [`OrganizationChart`] and [`MindMap`] (and convertible for flow graphs).
#[derive(Clone, Debug)]
pub struct RelationNode {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub metrics: Vec<(String, String)>,
    pub color: Option<Color>,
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

    pub fn children(mut self, children: Vec<RelationNode>) -> Self {
        self.children = children;
        self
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
        self.value = Some(value);
        self
    }
}

#[derive(Clone, Debug)]
struct RelationUiState {
    mode_override: Option<RelationGraphMode>,
    collapsed_ids: HashSet<String>,
    selected_id: Option<String>,
    zoom: f32,
    pan: [f32; 2],
    measured_w: f32,
}

impl Default for RelationUiState {
    fn default() -> Self {
        Self {
            mode_override: None,
            collapsed_ids: HashSet::new(),
            selected_id: None,
            zoom: 1.0,
            pan: [0.0, 0.0],
            measured_w: 680.0,
        }
    }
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
}

struct PlacedEdge {
    p0: [f32; 2],
    p1: [f32; 2],
    is_elbow: bool,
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

struct TreeLayoutCtx<'a, 'b> {
    slot_step: f32,
    level_step: f32,
    origin_x: f32,
    nw: f32,
    nh: f32,
    collapsed: &'b HashSet<String>,
    nodes_out: &'b mut Vec<PlacedNode<'a>>,
    edges_out: &'b mut Vec<PlacedEdge>,
}

fn layout_org_tree<'a>(
    node: &'a RelationNode,
    depth: usize,
    x_left: f32,
    ctx: &mut TreeLayoutCtx<'a, '_>,
) -> f32 {
    let leaves = measure_subtree_leaves(node, ctx.collapsed) as f32;
    let total_w = leaves * ctx.slot_step;
    let cx = x_left + total_w * 0.5;
    let y = 26.0 + depth as f32 * ctx.level_step;
    ctx.nodes_out.push(PlacedNode {
        node,
        x: cx - ctx.nw * 0.5,
        y,
        w: ctx.nw,
        h: ctx.nh,
        depth,
    });
    if !ctx.collapsed.contains(&node.id) {
        let mut cursor = x_left;
        for child in &node.children {
            let c_leaves = measure_subtree_leaves(child, ctx.collapsed) as f32;
            let c_cx = layout_org_tree(child, depth + 1, cursor, ctx);
            ctx.edges_out.push(PlacedEdge {
                p0: [cx, y + ctx.nh],
                p1: [c_cx, 26.0 + (depth + 1) as f32 * ctx.level_step],
                is_elbow: true,
                label: None,
            });
            cursor += c_leaves * ctx.slot_step;
        }
    }
    cx
}

fn layout_mind_branch<'a>(
    node: &'a RelationNode,
    depth: usize,
    dir: f32,
    y_top: f32,
    ctx: &mut TreeLayoutCtx<'a, '_>,
) -> f32 {
    let leaves = measure_subtree_leaves(node, ctx.collapsed) as f32;
    let total_h = leaves * ctx.slot_step;
    let cy = y_top + total_h * 0.5;
    let x = ctx.origin_x + dir * (depth as f32 * ctx.level_step);
    ctx.nodes_out.push(PlacedNode {
        node,
        x: x - ctx.nw * 0.5,
        y: cy - ctx.nh * 0.5,
        w: ctx.nw,
        h: ctx.nh,
        depth,
    });
    if !ctx.collapsed.contains(&node.id) {
        let mut cursor = y_top;
        for child in &node.children {
            let c_leaves = measure_subtree_leaves(child, ctx.collapsed) as f32;
            let c_cy = layout_mind_branch(child, depth + 1, dir, cursor, ctx);
            let cx_child = ctx.origin_x + dir * ((depth + 1) as f32 * ctx.level_step);
            let p0 = [x + dir * (ctx.nw * 0.5), cy];
            let p1 = [cx_child - dir * (ctx.nw * 0.5), c_cy];
            ctx.edges_out.push(PlacedEdge {
                p0,
                p1,
                is_elbow: false,
                label: None,
            });
            cursor += c_leaves * ctx.slot_step;
        }
    }
    cy
}

fn flatten_nodes<'a>(
    node: &'a RelationNode,
    collapsed: &HashSet<String>,
    out: &mut Vec<(&'a RelationNode, usize)>,
) {
    fn walk<'b>(
        n: &'b RelationNode,
        d: usize,
        collapsed: &HashSet<String>,
        out: &mut Vec<(&'b RelationNode, usize)>,
    ) {
        out.push((n, d));
        if !collapsed.contains(&n.id) {
            for ch in &n.children {
                walk(ch, d + 1, collapsed, out);
            }
        }
    }
    walk(node, 0, collapsed, out);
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

/// Interactive relational graph widget supporting `OrganizationChart`, `MindMap`, and
/// `FlowAnalysisGraph` modes with collapse/expand, pan/zoom, and node detail side card.
pub struct RelationGraph {
    key: String,
    title: Option<String>,
    root: RelationNode,
    edges: Vec<RelationEdge>,
    mode: Option<RelationGraphMode>,
    default_mode: RelationGraphMode,
    show_mode_toggle: bool,
    height: f32,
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
            show_mode_toggle: true,
            height: 360.0,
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

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(220.0);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<RelationGraphPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<RelationUiState>(&scope, &self.key)
            .unwrap_or_default();

        let ctrl_mode = self.mode.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let canvas_w = if ui.measured_w > 180.0 {
            ui.measured_w
        } else {
            680.0
        };
        let canvas_h = self.height;
        let nw = 132.0_f32;
        let nh = 46.0_f32;

        let mut placed_nodes: Vec<PlacedNode<'_>> = Vec::new();
        let mut placed_edges: Vec<PlacedEdge> = Vec::new();

        match active_mode {
            RelationGraphMode::OrganizationChart => {
                let leaves = measure_subtree_leaves(&self.root, &ui.collapsed_ids).max(1);
                let slot_w = (nw + 20.0).max((canvas_w - 40.0) / leaves as f32).min(180.0);
                let total_w = leaves as f32 * slot_w;
                let x_start = (canvas_w - total_w) * 0.5;
                let mut lctx = TreeLayoutCtx {
                    slot_step: slot_w,
                    level_step: 88.0,
                    origin_x: 0.0,
                    nw,
                    nh,
                    collapsed: &ui.collapsed_ids,
                    nodes_out: &mut placed_nodes,
                    edges_out: &mut placed_edges,
                };
                layout_org_tree(&self.root, 0, x_start, &mut lctx);
            }
            RelationGraphMode::MindMap => {
                let origin_x = canvas_w * 0.5;
                let origin_y = canvas_h * 0.5;
                let mut left_children = Vec::new();
                let mut right_children = Vec::new();
                if !ui.collapsed_ids.contains(&self.root.id) {
                    for (i, ch) in self.root.children.iter().enumerate() {
                        if i % 2 == 0 {
                            right_children.push(ch);
                        } else {
                            left_children.push(ch);
                        }
                    }
                }
                let r_leaves: f32 = right_children
                    .iter()
                    .map(|c| measure_subtree_leaves(c, &ui.collapsed_ids) as f32)
                    .sum::<f32>()
                    .max(1.0);
                let l_leaves: f32 = left_children
                    .iter()
                    .map(|c| measure_subtree_leaves(c, &ui.collapsed_ids) as f32)
                    .sum::<f32>()
                    .max(1.0);
                let slot_h = 66.0_f32;
                let level_w = 172.0_f32;

                placed_nodes.push(PlacedNode {
                    node: &self.root,
                    x: origin_x - nw * 0.5,
                    y: origin_y - nh * 0.5,
                    w: nw,
                    h: nh,
                    depth: 0,
                });

                let mut lctx = TreeLayoutCtx {
                    slot_step: slot_h,
                    level_step: level_w,
                    origin_x,
                    nw,
                    nh,
                    collapsed: &ui.collapsed_ids,
                    nodes_out: &mut placed_nodes,
                    edges_out: &mut placed_edges,
                };

                let mut ry = origin_y - r_leaves * slot_h * 0.5;
                for ch in right_children {
                    let cl = measure_subtree_leaves(ch, lctx.collapsed) as f32;
                    let c_cy = layout_mind_branch(ch, 1, 1.0, ry, &mut lctx);
                    lctx.edges_out.push(PlacedEdge {
                        p0: [origin_x + nw * 0.5, origin_y],
                        p1: [origin_x + level_w - nw * 0.5, c_cy],
                        is_elbow: false,
                        label: None,
                    });
                    ry += cl * slot_h;
                }
                let mut ly = origin_y - l_leaves * slot_h * 0.5;
                for ch in left_children {
                    let cl = measure_subtree_leaves(ch, lctx.collapsed) as f32;
                    let c_cy = layout_mind_branch(ch, 1, -1.0, ly, &mut lctx);
                    lctx.edges_out.push(PlacedEdge {
                        p0: [origin_x - nw * 0.5, origin_y],
                        p1: [origin_x - level_w + nw * 0.5, c_cy],
                        is_elbow: false,
                        label: None,
                    });
                    ly += cl * slot_h;
                }
            }
            RelationGraphMode::FlowAnalysisGraph => {
                let mut flat = Vec::new();
                flatten_nodes(&self.root, &ui.collapsed_ids, &mut flat);
                let max_d = flat.iter().map(|(_, d)| *d).max().unwrap_or(0);
                let mut cols: Vec<Vec<&RelationNode>> = vec![Vec::new(); max_d + 1];
                for &(n, d) in &flat {
                    cols[d].push(n);
                }
                let level_w = ((canvas_w - 60.0) / (max_d + 1).max(1) as f32).clamp(160.0, 220.0);
                let mut rect_map: HashMap<&str, [f32; 4]> = HashMap::new();
                for (d, col_nodes) in cols.iter().enumerate() {
                    let x = 24.0 + d as f32 * level_w;
                    let total_h = col_nodes.len() as f32 * 76.0;
                    let mut y = (canvas_h - total_h) * 0.5 + 14.0;
                    for &n in col_nodes {
                        placed_nodes.push(PlacedNode {
                            node: n,
                            x,
                            y,
                            w: nw,
                            h: nh,
                            depth: d,
                        });
                        rect_map.insert(n.id.as_str(), [x, y, nw, nh]);
                        y += 76.0;
                    }
                }
                if !self.edges.is_empty() {
                    for e in &self.edges {
                        if let (Some(&sr), Some(&tr)) = (
                            rect_map.get(e.source.as_str()),
                            rect_map.get(e.target.as_str()),
                        ) {
                            let lbl = e.label.clone().or_else(|| {
                                e.value.map(|v| format!("{v:.0}"))
                            });
                            placed_edges.push(PlacedEdge {
                                p0: [sr[0] + sr[2], sr[1] + sr[3] * 0.5],
                                p1: [tr[0], tr[1] + tr[3] * 0.5],
                                is_elbow: false,
                                label: lbl,
                            });
                        }
                    }
                } else {
                    for &(n, _) in &flat {
                        if ui.collapsed_ids.contains(&n.id) {
                            continue;
                        }
                        if let Some(&sr) = rect_map.get(n.id.as_str()) {
                            for ch in &n.children {
                                if let Some(&tr) = rect_map.get(ch.id.as_str()) {
                                    placed_edges.push(PlacedEdge {
                                        p0: [sr[0] + sr[2], sr[1] + sr[3] * 0.5],
                                        p1: [tr[0], tr[1] + tr[3] * 0.5],
                                        is_elbow: false,
                                        label: ch.badge.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Apply auto-fit breathing room for MindMap plus user zoom & pan around center.
        let (base_z, center_x, center_y) =
            if active_mode == RelationGraphMode::MindMap && !placed_nodes.is_empty() {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for pn in &placed_nodes {
                    min_x = min_x.min(pn.x);
                    min_y = min_y.min(pn.y);
                    max_x = max_x.max(pn.x + pn.w + 10.0);
                    max_y = max_y.max(pn.y + pn.h);
                }
                let bw = (max_x - min_x).max(1.0);
                let bh = (max_y - min_y).max(1.0);
                let pad_x = (canvas_w * 0.08).max(36.0);
                let pad_y = (canvas_h * 0.08).max(24.0);
                let zx = (canvas_w - pad_x * 2.0).max(80.0) / bw;
                let zy = (canvas_h - pad_y * 2.0).max(80.0) / bh;
                (
                    zx.min(zy).clamp(0.55, 0.92),
                    (min_x + max_x) * 0.5,
                    (min_y + max_y) * 0.5,
                )
            } else {
                (1.0_f32, canvas_w * 0.5, canvas_h * 0.5)
            };
        let z = (base_z * ui.zoom).clamp(0.45, 1.8);
        let [px, py] = ui.pan;
        let tx_pt = |pt: [f32; 2]| -> [f32; 2] {
            [
                (pt[0] - center_x) * z + canvas_w * 0.5 + px,
                (pt[1] - center_y) * z + canvas_h * 0.5 + py,
            ]
        };

        let mut edge_sh = Shape::with_capacity(placed_edges.len() * 2).view_box(canvas_w, canvas_h);
        let mut edge_badges: Vec<(f32, f32, String)> = Vec::new();
        for e in &placed_edges {
            let a = tx_pt(e.p0);
            let b = tx_pt(e.p1);
            let stroke_c = theme.color_border;
            if e.is_elbow {
                let mid_y = (a[1] + b[1]) * 0.5;
                edge_sh = edge_sh.stroke_with(
                    vec![a, [a[0], mid_y], [b[0], mid_y], b],
                    false,
                    1.5,
                    LineCap::Round,
                    stroke_c,
                );
            } else {
                let dx = ((b[0] - a[0]).abs() * 0.45).max(24.0);
                let dir = if b[0] >= a[0] { 1.0 } else { -1.0 };
                let pts = sample_cubic_points(a, [a[0] + dir * dx, a[1]], [b[0] - dir * dx, b[1]], b, 14);
                edge_sh = edge_sh.stroke(pts, 1.6, stroke_c);
                if active_mode == RelationGraphMode::FlowAnalysisGraph {
                    let s = 5.0_f32;
                    edge_sh = edge_sh.fill(
                        vec![b, [b[0] - s * 1.4, b[1] - s * 0.75], [b[0] - s * 1.4, b[1] + s * 0.75]],
                        theme.primary.base.alpha(0.85),
                    );
                }
            }
            if let Some(ref lbl) = e.label {
                edge_badges.push(((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, lbl.clone()));
            }
        }

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();
        let st_pan = store.clone();
        let sc_pan = scope.clone();
        let k_pan = self.key.clone();

        let mut canvas = el()
            .key(format!("{}/canvas", self.key))
            .grow(1.0)
            .min_w(180.0)
            .h(canvas_h)
            .radius(theme.border_radius)
            .fill(rec)
            .border(1.0, theme.color_border_secondary)
            .clip_x()
            .clip_y()
            .cursor(Cursor::Grab)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<RelationUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 180.0 && (rect[2] - prev).abs() > 2.0 {
                    st_lay.update(&sc_lay, &k_lay, RelationUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_drag_handler(DragHandler::from_erased(move |_, d: &mut Drag, _| {
                let next_pan = match d.phase {
                    Phase::Down => {
                        let cur = st_pan
                            .get::<RelationUiState>(&sc_pan, &k_pan)
                            .unwrap_or_default()
                            .pan;
                        d.set_data_rect([cur[0], cur[1], 0.0, 0.0]);
                        cur
                    }
                    Phase::Move | Phase::Up => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        if d.phase == Phase::Up && d.cancelled() {
                            [p0x, p0y]
                        } else {
                            [p0x + d.dx, p0y + d.dy]
                        }
                    }
                };
                st_pan.update(&sc_pan, &k_pan, RelationUiState::default, |u| {
                    u.pan = next_pan;
                });
            }))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(edge_sh),
            );

        for (i, (ex, ey, lbl)) in edge_badges.into_iter().enumerate() {
            canvas = canvas.child(
                el().key(format!("{}/ebadge-{i}", self.key))
                    .pin(Some(ex - 24.0), Some(ey - 9.0), None, None)
                    .px(5.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(bg)
                    .border(1.0, theme.color_border_secondary)
                    .center()
                    .inert()
                    .child(text(lbl).font(theme.font_tabular(9.5).lh(12.0)).color(sec_fg)),
            );
        }

        for pn in placed_nodes {
            let n = pn.node;
            let tl = tx_pt([pn.x, pn.y]);
            let w = (pn.w * z).max(76.0);
            let h = (pn.h * z).max(34.0);
            let accent = n.color.unwrap_or(palette[pn.depth % palette.len()]);
            let is_sel = ui.selected_id.as_deref() == Some(n.id.as_str());
            let has_ch = !n.children.is_empty();
            let is_col = ui.collapsed_ids.contains(&n.id);

            let nid_sel = n.id.clone();
            let st_s = store.clone();
            let sc_s = scope.clone();
            let k_s = self.key.clone();

            let mut card = col()
                .key(format!("{}/node-{}", self.key, n.id))
                .role("button")
                .label(n.title.clone())
                .pin(Some(tl[0]), Some(tl[1]), None, None)
                .size(w, h)
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(bg)
                .border(
                    if is_sel { 2.0 } else { 1.0 },
                    if is_sel { accent } else { accent.alpha(0.55) },
                )
                .justify_center()
                .gap(1.0)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .clip_x()
                .on_press(TxHandler::from_erased(move |_, _| {
                    st_s.update(&sc_s, &k_s, RelationUiState::default, |u| {
                        u.selected_id = Some(nid_sel.clone());
                    });
                }))
                .child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .center_y()
                        .child(el().size(6.0, 6.0).radius(3.0).shrink_by(0.0).fill(accent))
                        .child(
                            text(n.title.clone())
                                .grow(1.0)
                                .min_w(0.0)
                                .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                .color(theme.color_text)
                                .truncate(),
                        ),
                );
            if let Some(ref sub) = n.subtitle {
                card = card.child(
                    text(sub.clone())
                        .font(TextStyle::new(9.5, 400.0).lh(12.0))
                        .color(sec_fg)
                        .truncate(),
                );
            }
            canvas = canvas.child(card);

            if has_ch {
                let nid_t = n.id.clone();
                let st_t = store.clone();
                let sc_t = scope.clone();
                let k_t = self.key.clone();
                let glyph = if is_col { "+" } else { "−" };
                let (bx, by) = match active_mode {
                    RelationGraphMode::OrganizationChart => (tl[0] + w * 0.5 - 8.0, tl[1] + h - 7.0),
                    _ => (tl[0] + w - 8.0, tl[1] + h * 0.5 - 8.0),
                };
                canvas = canvas.child(
                    el().key(format!("{}/toggle-{}", self.key, n.id))
                        .role("button")
                        .label(format!("{} {}", if is_col { "Expand" } else { "Collapse" }, n.title))
                        .pin(Some(bx), Some(by), None, None)
                        .size(16.0, 16.0)
                        .radius(8.0)
                        .fill(accent)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .center()
                        .on_press(TxHandler::from_erased(move |_, _| {
                            st_t.update(&sc_t, &k_t, RelationUiState::default, |u| {
                                if u.collapsed_ids.contains(&nid_t) {
                                    u.collapsed_ids.remove(&nid_t);
                                } else {
                                    u.collapsed_ids.insert(nid_t.clone());
                                }
                            });
                        }))
                        .child(
                            text(glyph)
                                .font(TextStyle::new(11.0, 700.0).lh(12.0))
                                .color(best_contrast_ink(accent)),
                        ),
                );
            }
        }

        let canvas = self.parts.apply_part(RelationGraphPart::Canvas, canvas, theme);

        // Optional opaque docked Node Detail Side Card
        let mut body_row = row().w_full().min_w(0.0).gap(10.0).items_stretch().child(canvas);
        if let Some(sel_id) = ui.selected_id.as_deref()
            && let Some(sel_node) = find_node(&self.root, sel_id)
        {
            let card_bg = chart_tooltip_surface(theme);
            let st_cl = store.clone();
            let sc_cl = scope.clone();
            let k_cl = self.key.clone();
            let mut detail = col()
                .key(format!("{}/detail-card", self.key))
                .w(212.0)
                .shrink_by(0.0)
                .padding(12.0)
                .gap(8.0)
                .radius(theme.border_radius)
                .fill(card_bg)
                .border(1.0, theme.color_border)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text(sel_node.title.clone())
                                .grow(1.0)
                                .min_w(0.0)
                                .font(theme.font_strong())
                                .color(theme.color_text)
                                .truncate(),
                        )
                        .child(
                            el().key(format!("{}/detail-close", self.key))
                                .role("button")
                                .label("Close detail card")
                                .size(20.0, 20.0)
                                .radius(4.0)
                                .fill(rec)
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .center()
                                .on_press(TxHandler::from_erased(move |_, _| {
                                    st_cl.update(&sc_cl, &k_cl, RelationUiState::default, |u| {
                                        u.selected_id = None;
                                    });
                                }))
                                .child(text("×").font(TextStyle::new(13.0, 600.0)).color(theme.color_text)),
                        ),
                );
            if let Some(ref sub) = sel_node.subtitle {
                detail = detail.child(
                    text(sub.clone())
                        .font(theme.font_sm())
                        .color(ensure_chart_aa_contrast(theme.color_text_secondary, card_bg, theme.dark)),
                );
            }
            if let Some(ref b) = sel_node.badge {
                let c = sel_node.color.unwrap_or(palette[0]);
                detail = detail.child(
                    el().px(6.0).h(20.0).radius(4.0).fill(c).justify_center().center_y().child(
                        text(b.clone()).font(TextStyle::new(10.5, 600.0)).color(best_contrast_ink(c)),
                    ),
                );
            }
            for (k, v) in &sel_node.metrics {
                detail = detail.child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(
                            text(k.clone())
                                .font(theme.font_sm())
                                .color(ensure_chart_aa_contrast(theme.color_text_secondary, card_bg, theme.dark)),
                        )
                        .child(
                            text(v.clone())
                                .font(theme.font_tabular(11.5).lh(15.0))
                                .color(theme.color_text),
                        ),
                );
            }
            detail = detail.child(
                text(format!("Children: {}", sel_node.children.len()))
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(ensure_chart_aa_contrast(theme.color_text_secondary, card_bg, theme.dark)),
            );
            body_row = body_row.child(self.parts.apply_part(RelationGraphPart::DetailCard, detail, theme));
        }

        // Header toolbar
        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = self.title {
            header = header.child(
                text(t).font(theme.font_strong()).color(theme.color_text).truncate(),
            );
        }
        let mut ctrls = row().gap(4.0).flex_wrap().center_y();
        if self.show_mode_toggle {
            for (m, lbl) in [
                (RelationGraphMode::OrganizationChart, loc.graph_org.as_str()),
                (RelationGraphMode::MindMap, loc.graph_mind.as_str()),
                (RelationGraphMode::FlowAnalysisGraph, loc.graph_flow.as_str()),
            ] {
                let st_m = store.clone();
                let sc_m = scope.clone();
                let k_m = self.key.clone();
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/mode-{m:?}", self.key),
                    lbl,
                    active_mode == m,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_mode {
                            st_m.update(&sc_m, &k_m, RelationUiState::default, |u| {
                                u.mode_override = Some(m);
                                u.pan = [0.0, 0.0];
                                u.zoom = 1.0;
                            });
                        }
                    }),
                ));
            }
        }
        let (st_zi, sc_zi, k_zi) = (store.clone(), scope.clone(), self.key.clone());
        let (st_zo, sc_zo, k_zo) = (store.clone(), scope.clone(), self.key.clone());
        let (st_zr, sc_zr, k_zr) = (store.clone(), scope.clone(), self.key.clone());
        ctrls = ctrls
            .child(build_chip_button(
                format!("{}/zoom-in", self.key),
                &loc.zoom_in,
                false,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_zi.update(&sc_zi, &k_zi, RelationUiState::default, |u| {
                        u.zoom = (u.zoom + 0.15).min(1.8);
                    });
                }),
            ))
            .child(build_chip_button(
                format!("{}/zoom-out", self.key),
                &loc.zoom_out,
                false,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_zo.update(&sc_zo, &k_zo, RelationUiState::default, |u| {
                        u.zoom = (u.zoom - 0.15).max(0.55);
                    });
                }),
            ))
            .child(build_chip_button(
                format!("{}/zoom-reset", self.key),
                &loc.zoom_reset,
                false,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_zr.update(&sc_zr, &k_zr, RelationUiState::default, |u| {
                        u.zoom = 1.0;
                        u.pan = [0.0, 0.0];
                    });
                }),
            ));
        header = header.child(ctrls);
        let header = self.parts.apply_part(RelationGraphPart::Header, header, theme);

        let root = col()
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
            .show_mode_toggle(false)
    }
}
