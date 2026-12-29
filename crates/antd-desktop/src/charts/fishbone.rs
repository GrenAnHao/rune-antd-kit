//! Ishikawa cause-and-effect diagram ([`FishboneGraph`], aliased as [`Fishbone`])
//! aligned with `@ant-design/graphs` `Fishbone`.
//!
//! Draws a bold horizontal main spine arrow terminating at a right-side Fish-Head problem
//! card, alternating upper/lower angled (~60°) colored major ribs, horizontal sub-cause twigs,
//! and leaf cause pills 1:1 via `canvas_with`. Integrates [`graph_chrome`] monochrome SVG
//! toolbar, expand/collapse all ribs, inline search with match counter & auto-center,
//! interactive minimap, full causal-path chain highlight on hover/select with opaque clamped
//! tooltips, zoom/pan with `Escape` reset, and strict `0-FPS` idle.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, Drag, DragHandler, El, LineCap, Phase, Shape, TextStyle, TxHandler, WheelEvent,
    WheelHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, paint_disc};
use super::graph_chrome::{
    GraphMinimapSpec, GraphToolbarCallbacks, GraphToolbarSpec, GraphViewportState,
    MINIMAP_DEFAULT_H, MINIMAP_DEFAULT_W, MinimapEdgeSeg, MinimapNodeBox, apply_graph_node_motion,
    blend_opaque, build_graph_minimap, build_graph_toolbar, center_on_node, clamp_pan,
    collect_match_ids, compute_visible_world_rect, count_descendants, fit_view_transform,
    graph_chain_opacity, sanitize_zoom, scaled_zoom_metrics, sync_graph_camera_transition,
    zoom_around_center,
};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip};
use super::theme::{
    best_contrast_ink, chart_palette_10, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};

const DEFAULT_RIB_ANGLE_DEG: f32 = 60.0;
const HEAD_W: f32 = 138.0;
const HEAD_H: f32 = 56.0;
const CAT_W: f32 = 114.0;
const CAT_H: f32 = 30.0;
const SUB_H: f32 = 22.0;
const SUB_GAP: f32 = 32.0;
const SUB_TWIG_LEN: f32 = 116.0;

/// Recursive cause node for [`FishboneGraph`].
#[derive(Clone, Debug)]
pub struct FishboneNode {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub weight: Option<f64>,
    pub color: Option<Color>,
    pub children: Vec<FishboneNode>,
}

impl FishboneNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            weight: None,
            color: None,
            children: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn weight(mut self, weight: f64) -> Self {
        self.weight = if weight.is_finite() {
            Some(weight.max(0.0))
        } else {
            None
        };
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn children(mut self, children: Vec<FishboneNode>) -> Self {
        self.children = children;
        self
    }

    fn descendant_count(&self) -> usize {
        count_descendants(&self.children, |n| &n.children)
    }
}

/// Alias for [`FishboneGraph`].
pub type Fishbone = FishboneGraph;

/// Semantic sub-parts exposed by [`FishboneGraph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FishbonePart {
    Root,
    Header,
    Canvas,
    Tooltip,
    FishHead,
}

#[derive(Clone, Debug)]
struct FishboneUiState {
    collapsed_ribs: HashSet<String>,
    hover_idx: Option<usize>,
    selected_idx: Option<usize>,
    is_dragging: bool,
    vp: GraphViewportState,
}

impl Default for FishboneUiState {
    fn default() -> Self {
        Self {
            collapsed_ribs: HashSet::new(),
            hover_idx: None,
            selected_idx: None,
            is_dragging: false,
            vp: GraphViewportState::default(),
        }
    }
}

#[derive(Clone, Debug)]
struct PlacedBoneNode {
    idx: usize,
    parent_idx: Option<usize>,
    id: String,
    label: String,
    detail: Option<String>,
    weight: Option<f64>,
    branch_idx: usize,
    depth: usize,
    color_idx: usize,
    explicit_color: Option<Color>,
    has_children: bool,
    hidden_count: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Debug)]
struct BoneSegment {
    p0: [f32; 2],
    p1: [f32; 2],
    branch_idx: usize,
    owner_node_idx: usize,
    depth: usize,
    color_idx: usize,
    explicit_color: Option<Color>,
}

#[derive(Clone, Debug)]
struct FishboneLayout {
    tail_x: f32,
    head_rect: [f32; 4],
    spine_y: f32,
    rib_anchors: Vec<(usize, f32)>,
    nodes: Vec<PlacedBoneNode>,
    segments: Vec<BoneSegment>,
    bounds: [f32; 4],
}

/// Traces the exact causal path node indices from `focus_idx` upward through its parent
/// sub-cause to the owning major rib (which links onto the main spine and Fish Head).
fn compute_causal_path(nodes: &[PlacedBoneNode], focus_idx: usize) -> HashSet<usize> {
    let mut path = HashSet::new();
    let mut cur = Some(focus_idx);
    let mut guard = 0usize;
    while let Some(i) = cur {
        if !path.insert(i) || guard > nodes.len() {
            break;
        }
        guard += 1;
        cur = nodes.get(i).and_then(|n| n.parent_idx);
    }
    path
}

fn compute_fishbone_layout(
    root: &FishboneNode,
    rib_angle_deg: f32,
    collapsed_ribs: &HashSet<String>,
) -> FishboneLayout {
    let angle_deg = if rib_angle_deg.is_finite() {
        rib_angle_deg.clamp(35.0, 75.0)
    } else {
        DEFAULT_RIB_ANGLE_DEG
    };
    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();

    let spine_y = 0.0_f32;
    let head_x = 0.0_f32;
    let head_rect = [head_x, spine_y - HEAD_H * 0.5, HEAD_W, HEAD_H];

    let mut nodes: Vec<PlacedBoneNode> = Vec::new();
    let mut segments: Vec<BoneSegment> = Vec::new();
    let mut rib_anchors: Vec<(usize, f32)> = Vec::new();

    let mut upper_cursor_x = head_x - 52.0;
    let mut lower_cursor_x = head_x - 108.0;
    let mut min_anchor_x = head_x - 160.0;

    let mut min_x = head_x - 220.0;
    let mut max_x = head_x + HEAD_W + 16.0;
    let mut min_y = -HEAD_H * 0.5 - 24.0;
    let mut max_y = HEAD_H * 0.5 + 24.0;

    for (bi, rib) in root.children.iter().enumerate() {
        let side = if bi % 2 == 0 { -1.0_f32 } else { 1.0_f32 };
        let is_collapsed = collapsed_ribs.contains(&rib.id) && !rib.children.is_empty();
        let hidden_count = if is_collapsed {
            rib.descendant_count()
        } else {
            0
        };

        let visible_subs = if is_collapsed { 0usize } else { rib.children.len() };
        let extra_leaf_rows: usize = if is_collapsed {
            0
        } else {
            rib.children.iter().map(|c| c.children.len()).sum()
        };
        let row_slots = (visible_subs + extra_leaf_rows).max(1);
        let rib_len = if is_collapsed {
            88.0
        } else {
            (72.0 + row_slots as f32 * SUB_GAP).clamp(112.0, 290.0)
        };

        let max_twig_reach = if is_collapsed {
            CAT_W * 0.5 + 16.0
        } else {
            let has_leaves = rib.children.iter().any(|c| !c.children.is_empty());
            let base = SUB_TWIG_LEN + 26.0;
            if has_leaves { base + 126.0 } else { base }
        };

        let anchor_x = if side < 0.0 {
            let x = upper_cursor_x;
            upper_cursor_x = x - (rib_len * cos_a + max_twig_reach).max(168.0);
            x
        } else {
            let x = lower_cursor_x;
            lower_cursor_x = x - (rib_len * cos_a + max_twig_reach).max(168.0);
            x
        };
        min_anchor_x = min_anchor_x.min(anchor_x);
        rib_anchors.push((bi, anchor_x));

        let tip_x = anchor_x - rib_len * cos_a;
        let tip_y = spine_y + side * rib_len * sin_a;
        let rib_idx = nodes.len();
        segments.push(BoneSegment {
            p0: [anchor_x, spine_y],
            p1: [tip_x, tip_y],
            branch_idx: bi,
            owner_node_idx: rib_idx,
            depth: 1,
            color_idx: bi,
            explicit_color: rib.color,
        });

        let cat_x = tip_x - CAT_W * 0.5;
        let cat_y = if side < 0.0 {
            tip_y - CAT_H - 4.0
        } else {
            tip_y + 4.0
        };
        nodes.push(PlacedBoneNode {
            idx: rib_idx,
            parent_idx: None,
            id: rib.id.clone(),
            label: rib.label.clone(),
            detail: rib.detail.clone(),
            weight: rib.weight,
            branch_idx: bi,
            depth: 1,
            color_idx: bi,
            explicit_color: rib.color,
            has_children: !rib.children.is_empty(),
            hidden_count,
            x: cat_x,
            y: cat_y,
            w: CAT_W,
            h: CAT_H,
        });

        min_x = min_x.min(cat_x - 10.0);
        max_x = max_x.max(cat_x + CAT_W + 10.0);
        min_y = min_y.min(cat_y - 10.0);
        max_y = max_y.max(cat_y + CAT_H + 10.0);

        if !is_collapsed && !rib.children.is_empty() {
            let mut slot_acc = 0.0_f32;
            let total_units: f32 = row_slots as f32 + 0.6;
            for sub in &rib.children {
                let unit = 0.8 + slot_acc;
                let frac = (unit / total_units).clamp(0.18, 0.88);
                let jx = anchor_x - rib_len * frac * cos_a;
                let jy = spine_y + side * rib_len * frac * sin_a;
                let twig_end_x = jx - SUB_TWIG_LEN;
                let sub_idx = nodes.len();

                segments.push(BoneSegment {
                    p0: [jx, jy],
                    p1: [twig_end_x, jy],
                    branch_idx: bi,
                    owner_node_idx: sub_idx,
                    depth: 2,
                    color_idx: bi,
                    explicit_color: sub.color.or(rib.color),
                });

                let pill_w = (SUB_TWIG_LEN - 10.0).max(84.0);
                let pill_x = twig_end_x + 4.0;
                let pill_y = jy - SUB_H - 3.0;
                nodes.push(PlacedBoneNode {
                    idx: sub_idx,
                    parent_idx: Some(rib_idx),
                    id: sub.id.clone(),
                    label: sub.label.clone(),
                    detail: sub.detail.clone(),
                    weight: sub.weight,
                    branch_idx: bi,
                    depth: 2,
                    color_idx: bi,
                    explicit_color: sub.color.or(rib.color),
                    has_children: !sub.children.is_empty(),
                    hidden_count: 0,
                    x: pill_x,
                    y: pill_y,
                    w: pill_w,
                    h: SUB_H,
                });

                min_x = min_x.min(twig_end_x - 10.0);
                min_y = min_y.min(pill_y - 6.0);
                max_y = max_y.max(pill_y + SUB_H + 6.0);

                let mut leaf_step = 0.0_f32;
                for leaf in &sub.children {
                    leaf_step += 1.0;
                    let lx = twig_end_x - 10.0;
                    let ly = jy + side * (leaf_step * 24.0 - 4.0);
                    let l_idx = nodes.len();
                    segments.push(BoneSegment {
                        p0: [twig_end_x, jy],
                        p1: [lx, ly],
                        branch_idx: bi,
                        owner_node_idx: l_idx,
                        depth: 3,
                        color_idx: bi,
                        explicit_color: leaf.color.or(sub.color).or(rib.color),
                    });
                    let lw = 96.0_f32;
                    let lh = 19.0_f32;
                    nodes.push(PlacedBoneNode {
                        idx: l_idx,
                        parent_idx: Some(sub_idx),
                        id: leaf.id.clone(),
                        label: leaf.label.clone(),
                        detail: leaf.detail.clone(),
                        weight: leaf.weight,
                        branch_idx: bi,
                        depth: 3,
                        color_idx: bi,
                        explicit_color: leaf.color.or(sub.color).or(rib.color),
                        has_children: false,
                        hidden_count: 0,
                        x: lx - lw - 2.0,
                        y: ly - lh * 0.5,
                        w: lw,
                        h: lh,
                    });
                    min_x = min_x.min(lx - lw - 10.0);
                    min_y = min_y.min(ly - lh * 0.5 - 6.0);
                    max_y = max_y.max(ly + lh * 0.5 + 6.0);
                }
                slot_acc += 1.0 + sub.children.len() as f32;
            }
        }
    }

    let tail_x = (min_x - 12.0).min(min_anchor_x - 86.0);
    min_x = min_x.min(tail_x - 20.0);

    FishboneLayout {
        tail_x,
        head_rect,
        spine_y,
        rib_anchors,
        nodes,
        segments,
        bounds: [min_x, min_y, max_x, max_y],
    }
}

/// Interactive Ishikawa cause-and-effect diagram (`@ant-design/graphs` `Fishbone`).
pub struct FishboneGraph {
    key: String,
    title: Option<String>,
    root: FishboneNode,
    rib_angle_deg: f32,
    show_weights: bool,
    show_toolbar: bool,
    show_minimap: bool,
    default_minimap_open: bool,
    show_search: bool,
    height: f32,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<FishbonePart>,
}

impl FishboneGraph {
    pub fn new(key: impl Into<String>, root: FishboneNode) -> Self {
        Self {
            key: key.into(),
            title: None,
            root,
            rib_angle_deg: DEFAULT_RIB_ANGLE_DEG,
            show_weights: true,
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

    pub fn rib_angle_deg(mut self, deg: f32) -> Self {
        self.rib_angle_deg = if deg.is_finite() {
            deg.clamp(35.0, 75.0)
        } else {
            DEFAULT_RIB_ANGLE_DEG
        };
        self
    }

    pub fn show_weights(mut self, show: bool) -> Self {
        self.show_weights = show;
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

    pub fn parts(mut self, parts: PartModifiers<FishbonePart>) -> Self {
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
            .get::<FishboneUiState>(&scope, &self.key)
            .unwrap_or_else(|| FishboneUiState {
                vp: GraphViewportState::with_defaults(720.0, default_minimap),
                ..Default::default()
            });
        ui.vp.sanitize();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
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
                .child(self.parts.apply_part(FishbonePart::Header, header, theme))
                .child(
                    self.parts
                        .apply_part(FishbonePart::Canvas, empty_canvas, theme),
                );
            return self.parts.apply_root(root, theme);
        }

        let layout = Arc::new(compute_fishbone_layout(
            &self.root,
            self.rib_angle_deg,
            &ui.collapsed_ribs,
        ));
        let (base_z, content_center) =
            fit_view_transform(layout.bounds, canvas_w, canvas_h, 18.0, 1.0);
        let (eff_z, _) =
            fit_view_transform(layout.bounds, canvas_w, canvas_h, 18.0, user_zoom);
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

        // Causal chain highlight on hover or selected node.
        let focus_idx = ui
            .hover_idx
            .filter(|&i| i < layout.nodes.len())
            .or_else(|| ui.selected_idx.filter(|&i| i < layout.nodes.len()));
        let causal_branch = focus_idx.map(|fi| layout.nodes[fi].branch_idx);
        let causal_path = focus_idx.map(|fi| compute_causal_path(&layout.nodes, fi));
        // If hovering a major rib directly, highlight the entire branch downstream of it.
        let whole_rib_focus = focus_idx.is_some_and(|fi| layout.nodes[fi].depth == 1);

        // Search matching across visible nodes.
        let match_ids: Vec<String> = if ui.vp.search_query.trim().is_empty() {
            Vec::new()
        } else {
            collect_match_ids(
                layout.nodes.iter().map(|n| (n.id.as_str(), n.label.as_str())),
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
                .map(|pn| (pn.id.clone(), pn.label.clone()))
                .collect(),
        );

        let spine_color = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);
        let layout_draw = Arc::clone(&layout);
        let path_draw = causal_path.clone();
        let zm_view = scaled_zoom_metrics(base_z);

        let canvas_el = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(1.0);
            let ch = sz[1].max(1.0);
            let (dz, dcenter) = fit_view_transform(layout_draw.bounds, cw, ch, 18.0, 1.0);
            let map = |p: [f32; 2]| -> [f32; 2] {
                [
                    (p[0] - dcenter[0]) * dz + cw * 0.5,
                    (p[1] - dcenter[1]) * dz + ch * 0.5,
                ]
            };

            let mut sh = Shape::with_capacity(layout_draw.segments.len() + 16);
            let tail = map([layout_draw.tail_x, layout_draw.spine_y]);
            let head_tip = map([layout_draw.head_rect[0], layout_draw.spine_y]);

            sh = sh.fill(
                vec![
                    tail,
                    [tail[0] - 14.0 * dz, tail[1] - 20.0 * dz],
                    [tail[0] - 14.0 * dz, tail[1] + 20.0 * dz],
                ],
                blend_opaque(spine_color, 0.28, rec),
            );
            sh = sh.segment(
                tail,
                head_tip,
                (3.2 * dz).clamp(1.4, 6.0),
                LineCap::Round,
                spine_color,
            );

            if let Some(hb) = causal_branch
                && let Some((_, ax)) = layout_draw.rib_anchors.iter().find(|(b, _)| *b == hb)
            {
                let c = palette[hb % palette.len()];
                sh = sh.segment(
                    map([*ax, layout_draw.spine_y]),
                    head_tip,
                    (4.4 * dz).clamp(2.0, 8.0),
                    LineCap::Round,
                    c,
                );
            }

            let aw = (9.0 * dz).clamp(4.0, 18.0);
            let ah = (5.5 * dz).clamp(2.5, 11.0);
            sh = sh.fill(
                vec![
                    head_tip,
                    [head_tip[0] - aw, head_tip[1] - ah],
                    [head_tip[0] - aw, head_tip[1] + ah],
                ],
                causal_branch
                    .map(|hb| palette[hb % palette.len()])
                    .unwrap_or(spine_color),
            );

            for seg in &layout_draw.segments {
                let base_c = seg
                    .explicit_color
                    .unwrap_or(palette[seg.color_idx % palette.len()]);
                let on_path = if whole_rib_focus {
                    causal_branch == Some(seg.branch_idx)
                } else {
                    path_draw
                        .as_ref()
                        .is_some_and(|p| p.contains(&seg.owner_node_idx))
                };
                let same_branch = causal_branch == Some(seg.branch_idx);
                let alpha = if path_draw.is_none() {
                    0.92
                } else if on_path {
                    1.0
                } else if same_branch {
                    0.42
                } else {
                    graph_chain_opacity(false, true)
                };
                let base_w = match seg.depth {
                    1 => {
                        if on_path { 3.4 } else { 2.2 }
                    }
                    2 => {
                        if on_path { 2.4 } else { 1.45 }
                    }
                    _ => {
                        if on_path { 2.0 } else { 1.2 }
                    }
                };
                let width = (base_w * dz).clamp(0.85, 6.2);
                let seg_c = blend_opaque(base_c, alpha, rec);
                let p0 = map(seg.p0);
                let p1 = map(seg.p1);
                sh = sh.segment(p0, p1, width, LineCap::Round, seg_c);
                if seg.depth == 1 {
                    let dr = (if on_path { 4.2 } else { 3.0 } * dz).clamp(1.6, 8.0);
                    sh = paint_disc(sh, p0[0], p0[1], dr, seg_c);
                } else if seg.depth == 2 {
                    let dr = (if on_path { 3.2 } else { 2.2 } * dz).clamp(1.2, 6.0);
                    sh = paint_disc(sh, p0[0], p0[1], dr, seg_c);
                }
            }
            sh
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let mut world_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(canvas_el);

        // Right-side Fish-Head problem card (strict proportional vector zoom).
        let head_tl = tx_local([layout.head_rect[0], layout.head_rect[1]]);
        let head_w = layout.head_rect[2] * base_z;
        let head_h = layout.head_rect[3] * base_z;
        let head_bg = self.root.color.unwrap_or(theme.error.base);
        let head_ink = best_contrast_ink(head_bg);
        let head_rad = (8.0 * base_z).clamp(2.0, 18.0);
        let mut head_el = col()
            .key(format!("{}/fish-head", self.key))
            .pin(Some(head_tl[0]), Some(head_tl[1]), None, None)
            .size(head_w, head_h)
            .px(zm_view.pad_x)
            .py(zm_view.pad_y)
            .radius(head_rad)
            .fill(head_bg)
            .justify_center()
            .items_center()
            .clip_rounded(head_rad)
            .child(
                text(self.root.label.clone())
                    .min_w(0.0)
                    .font(
                        TextStyle::new((11.5 * base_z).clamp(4.2, 28.0), 700.0)
                            .lh((14.0 * base_z).clamp(5.2, 34.0)),
                    )
                    .color(head_ink)
                    .truncate(),
            );
        if zm_view.show_secondary {
            head_el = head_el.child(
                text(self.root.detail.clone().unwrap_or_else(|| {
                    if is_zh { "核心问题" } else { "Effect / Problem" }.to_owned()
                }))
                .min_w(0.0)
                .font(
                    TextStyle::new(zm_view.secondary_font_size, 400.0)
                        .lh(zm_view.secondary_line_height),
                )
                .color(head_ink.alpha(0.9))
                .truncate(),
            );
        }
        world_layer = world_layer.child(apply_graph_node_motion(
            self.parts.apply_part(FishbonePart::FishHead, head_el, theme),
            theme,
            node_anim_on,
        ));

        let mut mini_nodes = vec![MinimapNodeBox {
            id: self.root.id.clone(),
            x: layout.head_rect[0],
            y: layout.head_rect[1],
            w: layout.head_rect[2],
            h: layout.head_rect[3],
            color: head_bg,
            active: true,
            matched: false,
        }];

        for pn in &layout.nodes {
            let tl = tx_local([pn.x, pn.y]);
            let w = pn.w * base_z;
            let h = pn.h * base_z;
            let accent = pn
                .explicit_color
                .unwrap_or(palette[pn.color_idx % palette.len()]);
            let is_match = match_set.contains(pn.id.as_str());
            let is_active_match = active_match_id == Some(pn.id.as_str());
            let on_path = if whole_rib_focus {
                causal_branch == Some(pn.branch_idx)
            } else {
                causal_path.as_ref().is_some_and(|p| p.contains(&pn.idx))
            };
            let op = if causal_path.is_none() || on_path || is_match {
                1.0
            } else if causal_branch == Some(pn.branch_idx) {
                0.48
            } else {
                graph_chain_opacity(false, true)
            };
            let is_hov = ui.hover_idx == Some(pn.idx);
            let is_sel = ui.selected_idx == Some(pn.idx);

            mini_nodes.push(MinimapNodeBox {
                id: pn.id.clone(),
                x: pn.x,
                y: pn.y,
                w: pn.w,
                h: pn.h,
                color: accent,
                active: is_sel || on_path,
                matched: is_match,
            });

            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            let hov_i = pn.idx;

            if pn.depth == 1 {
                let is_col = pn.hidden_count > 0;
                let ink = best_contrast_ink(accent);
                let display_lbl = if is_col {
                    format!("{} (+{})", pn.label, pn.hidden_count)
                } else {
                    pn.label.clone()
                };
                let verb = if is_col {
                    if is_zh { "展开" } else { "Expand" }
                } else if is_zh {
                    "折叠"
                } else {
                    "Collapse"
                };
                let nid = pn.id.clone();
                let (st_c, sc_c, k_c) = (store.clone(), scope.clone(), self.key.clone());
                let has_ch = pn.has_children;
                let border_c = if is_active_match {
                    theme.warning.base
                } else if is_hov || on_path {
                    theme.color_text
                } else {
                    blend_opaque(accent, 0.35, accent)
                };
                let bw = if is_hov || is_active_match {
                    (2.0 * base_z).clamp(1.2, 3.4)
                } else {
                    zm_view.border_w
                };
                let mut pill = el()
                    .key(format!("{}/cat-{}", self.key, pn.idx))
                    .pin(Some(tl[0]), Some(tl[1]), None, None)
                    .size(w, h)
                    .px((7.0 * base_z).clamp(1.5, 16.0))
                    .radius(zm_view.radius)
                    .fill(accent)
                    .border(bw, border_c)
                    .opacity(op)
                    .clip_rounded(zm_view.radius)
                    .cursor(Cursor::Pointer)
                    .center()
                    .on_hover_change_any(move |inside, _| {
                        let cur = st_h.get::<FishboneUiState>(&sc_h, &k_h).unwrap_or_default();
                        if cur.is_dragging {
                            return;
                        }
                        if inside {
                            if cur.hover_idx != Some(hov_i) {
                                st_h.update(&sc_h, &k_h, FishboneUiState::default, |u| {
                                    u.hover_idx = Some(hov_i);
                                });
                            }
                        } else if cur.hover_idx == Some(hov_i) {
                            st_h.update(&sc_h, &k_h, FishboneUiState::default, |u| {
                                u.hover_idx = None;
                            });
                        }
                    })
                    .child(
                        text(display_lbl)
                            .min_w(0.0)
                            .font(
                                TextStyle::new((10.5 * base_z).clamp(4.0, 26.0), 600.0)
                                    .lh((13.0 * base_z).clamp(5.0, 32.0)),
                            )
                            .color(ink)
                            .truncate(),
                    );
                if has_ch {
                    pill = pill
                        .role("button")
                        .label(format!("{verb} {}", pn.label))
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |_, _| {
                            st_c.update(&sc_c, &k_c, FishboneUiState::default, |u| {
                                u.hover_idx = None;
                                u.selected_idx = None;
                                u.is_dragging = false;
                                if u.collapsed_ribs.contains(&nid) {
                                    u.collapsed_ribs.remove(&nid);
                                } else {
                                    u.collapsed_ribs.insert(nid.clone());
                                }
                            });
                        }));
                }
                world_layer = world_layer.child(apply_graph_node_motion(pill, theme, node_anim_on));
            } else {
                let pill_text = if self.show_weights
                    && zm_view.show_secondary
                    && let Some(wt) = pn.weight
                {
                    format!("{} · {}", pn.label, format_chart_number(wt, 0))
                } else {
                    pn.label.clone()
                };
                let fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);
                let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
                let sel_i = pn.idx;
                let border_c = if is_active_match {
                    theme.warning.base
                } else if is_hov || is_sel || on_path {
                    accent
                } else {
                    blend_opaque(accent, 0.55, bg)
                };
                let pr = (4.0 * base_z).clamp(1.2, 9.0);
                let bw = if is_hov || is_sel || is_active_match {
                    (2.0 * base_z).clamp(1.2, 3.4)
                } else {
                    zm_view.border_w
                };
                let fs = (if pn.depth == 2 { 10.0 } else { 9.0 } * base_z).clamp(3.6, 22.0);
                let lh = (12.0 * base_z).clamp(4.6, 26.0);
                let pill = el()
                    .key(format!("{}/cause-{}", self.key, pn.idx))
                    .role("button")
                    .label(pn.label.clone())
                    .pin(Some(tl[0]), Some(tl[1]), None, None)
                    .size(w, h)
                    .px((6.0 * base_z).clamp(1.5, 14.0))
                    .radius(pr)
                    .fill(bg)
                    .border(bw, border_c)
                    .opacity(op)
                    .clip_rounded(pr)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center_y()
                    .on_hover_change_any(move |inside, _| {
                        let cur = st_h.get::<FishboneUiState>(&sc_h, &k_h).unwrap_or_default();
                        if cur.is_dragging {
                            return;
                        }
                        if inside {
                            if cur.hover_idx != Some(hov_i) {
                                st_h.update(&sc_h, &k_h, FishboneUiState::default, |u| {
                                    u.hover_idx = Some(hov_i);
                                });
                            }
                        } else if cur.hover_idx == Some(hov_i) {
                            st_h.update(&sc_h, &k_h, FishboneUiState::default, |u| {
                                u.hover_idx = None;
                            });
                        }
                    })
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_s.update(&sc_s, &k_s, FishboneUiState::default, |u| {
                            u.selected_idx = if u.selected_idx == Some(sel_i) {
                                None
                            } else {
                                Some(sel_i)
                            };
                        });
                    }))
                    .child(
                        text(pill_text)
                            .min_w(0.0)
                            .font(TextStyle::new(fs, 500.0).lh(lh))
                            .color(fg)
                            .truncate(),
                    );
                world_layer = world_layer.child(apply_graph_node_motion(pill, theme, node_anim_on));
            }
        }

        let mut transformed = cam.apply_transform(world_layer, theme);
        if enter.is_active()
            && let Some(tw) = enter.progress_tween()
        {
            transformed = transformed.live_opacity(tw);
        }

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_pan, sc_pan, k_pan) = (store.clone(), scope.clone(), self.key.clone());
        let (st_wh, sc_wh, k_wh) = (store.clone(), scope.clone(), self.key.clone());

        let mut canvas = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .cursor(Cursor::Grab)
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<FishboneUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .vp
                    .measured_w;
                if rect[2] > 180.0 && rect[2].is_finite() && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, FishboneUiState::default, |u| {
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
                st_wh.update(&sc_wh, &k_wh, FishboneUiState::default, |u| {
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
                            .get::<FishboneUiState>(&sc_pan, &k_pan)
                            .unwrap_or_default()
                            .vp
                            .pan;
                        d.set_data_rect([cur[0], cur[1], 0.0, 0.0]);
                    }
                    Phase::Move => {
                        let [p0x, p0y, _, _] = d.data_rect();
                        let next_pan = clamp_pan([p0x + d.dx, p0y + d.dy], 2400.0);
                        st_pan.update(&sc_pan, &k_pan, FishboneUiState::default, |u| {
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
                        st_pan.update(&sc_pan, &k_pan, FishboneUiState::default, |u| {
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
            let hn = layout.nodes.get(h_idx)?;
            let branch_name = self
                .root
                .children
                .get(hn.branch_idx)
                .map(|b| b.label.as_str())
                .unwrap_or("—");
            let accent = hn
                .explicit_color
                .unwrap_or(palette[hn.color_idx % palette.len()]);
            let mut rows = vec![ChartTooltipRow::new(
                if is_zh { "所属大类" } else { "Category" },
                branch_name,
                Some(accent),
            )];
            if let Some(ref d) = hn.detail {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "说明" } else { "Detail" },
                    d.clone(),
                    None,
                ));
            }
            if let Some(wt) = hn.weight {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "权重" } else { "Weight" },
                    format_chart_number(wt, 1),
                    None,
                ));
            }
            if hn.depth == 1 && hn.hidden_count > 0 {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "已折叠子因" } else { "Collapsed" },
                    hn.hidden_count.to_string(),
                    None,
                ));
            }
            let sc = tx_screen([hn.x + hn.w * 0.5, hn.y + hn.h * 0.5]);
            let tip_w = 196.0_f32;
            let tip_h = (44.0 + rows.len() as f32 * 20.0).min(128.0);
            let tx = (if sc[0] > canvas_w * 0.58 {
                sc[0] - tip_w - 12.0
            } else {
                sc[0] + 12.0
            })
            .clamp(6.0, (canvas_w - tip_w - 6.0).max(6.0));
            let ty = (if sc[1] > canvas_h * 0.62 {
                sc[1] - tip_h - 10.0
            } else {
                sc[1] + 10.0
            })
            .clamp(6.0, (canvas_h - tip_h - 6.0).max(6.0));
            Some((hn.label.clone(), rows, [tx, ty]))
        });
        if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
            let tip = self.parts.apply_part(FishbonePart::Tooltip, tip, theme);
            canvas = canvas.child(tip);
        }

        // Interactive real-time minimap.
        if self.show_minimap && ui.vp.minimap_open {
            let mut mini_edges: Vec<MinimapEdgeSeg> = vec![MinimapEdgeSeg {
                p0: [layout.tail_x, layout.spine_y],
                p1: [layout.head_rect[0], layout.spine_y],
                color: spine_color,
            }];
            for seg in &layout.segments {
                mini_edges.push(MinimapEdgeSeg {
                    p0: seg.p0,
                    p1: seg.p1,
                    color: seg
                        .explicit_color
                        .unwrap_or(palette[seg.color_idx % palette.len()]),
                });
            }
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
                        st_mm.update(&sc_mm, &k_mm, FishboneUiState::default, |u| {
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
        let canvas = self.parts.apply_part(FishbonePart::Canvas, canvas, theme);
        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(self.parts.apply_part(FishbonePart::Header, header, theme))
            .child(canvas);

        let has_active_view = (user_zoom - 1.0).abs() > 1e-3
            || pan[0].abs() > 0.5
            || pan[1].abs() > 0.5
            || ui.hover_idx.is_some()
            || ui.selected_idx.is_some();
        if has_active_view {
            let (st_es, sc_es, k_es) = (store, scope, self.key);
            root = root.on_escape_handler(TxHandler::from_erased(move |_, tx| {
                st_es.update(&sc_es, &k_es, FishboneUiState::default, |u| {
                    if u.selected_idx.is_some() {
                        u.selected_idx = None;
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
        let all_ribs: HashSet<String> = self
            .root
            .children
            .iter()
            .filter(|r| !r.children.is_empty())
            .map(|r| r.id.clone())
            .collect();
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
                controls_slot: Vec::new(),
                zoom: vp.zoom,
                minimap_open: vp.minimap_open,
                show_minimap_toggle: self.show_minimap,
                show_search: self.show_search,
                search_query: vp.search_query.clone(),
                search_match_count: match_count,
                search_active_idx: active_match_idx,
                callbacks: GraphToolbarCallbacks {
                    on_zoom_in: TxHandler::from_erased(move |_, _| {
                        st_zi.update(&sc_zi, &k_zi, FishboneUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_zoom_out: TxHandler::from_erased(move |_, _| {
                        st_zo.update(&sc_zo, &k_zo, FishboneUiState::default, |u| {
                            let (nz, np) = zoom_around_center(u.vp.zoom, u.vp.pan, 1.0 / 1.18);
                            u.vp.zoom = nz;
                            u.vp.pan = np;
                            u.is_dragging = false;
                        });
                    }),
                    on_fit_view: TxHandler::from_erased(move |_, _| {
                        st_ft.update(&sc_ft, &k_ft, FishboneUiState::default, |u| {
                            u.vp.reset_view();
                            u.is_dragging = false;
                        });
                    }),
                    on_reset: TxHandler::from_erased(move |_, _| {
                        st_rs.update(&sc_rs, &k_rs, FishboneUiState::default, |u| {
                            u.vp.reset_view();
                            u.vp.sync_search_query(String::new());
                            u.selected_idx = None;
                            u.hover_idx = None;
                            u.is_dragging = false;
                        });
                    }),
                    on_expand_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ea.update(&sc_ea, &k_ea, FishboneUiState::default, |u| {
                            u.collapsed_ribs.clear();
                            u.is_dragging = false;
                        });
                    })),
                    on_collapse_all: Some(TxHandler::from_erased(move |_, _| {
                        st_ca.update(&sc_ca, &k_ca, FishboneUiState::default, |u| {
                            u.selected_idx = None;
                            u.hover_idx = None;
                            u.is_dragging = false;
                            u.collapsed_ribs = all_ribs.clone();
                        });
                    })),
                    on_toggle_minimap: Some(TxHandler::from_erased(move |_, _| {
                        st_mm.update(&sc_mm, &k_mm, FishboneUiState::default, |u| {
                            u.vp.minimap_open = !u.vp.minimap_open;
                        });
                    })),
                    on_search_change: Some(Rc::new(move |q, _| {
                        let ms = collect_match_ids(
                            tg_sq.iter().map(|(id, t)| (id.as_str(), t.as_str())),
                            &q,
                        );
                        st_sq.update(&sc_sq, &k_sq, FishboneUiState::default, |u| {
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
                        st_ss.update(&sc_ss, &k_ss, FishboneUiState::default, |u| {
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

    fn sample_fishbone() -> FishboneNode {
        FishboneNode::new("effect", "High Latency")
            .detail("P99 > 800ms")
            .children(vec![
                FishboneNode::new("db", "Database").children(vec![
                    FishboneNode::new("db1", "Missing Index").weight(35.0),
                    FishboneNode::new("db2", "Lock Contention").weight(25.0),
                ]),
                FishboneNode::new("net", "Network")
                    .children(vec![FishboneNode::new("net1", "Cross-AZ Hop").weight(20.0)]),
                FishboneNode::new("app", "Service").children(vec![
                    FishboneNode::new("app1", "GC Pause")
                        .weight(15.0)
                        .children(vec![FishboneNode::new("app1a", "Large Heap")]),
                ]),
            ])
    }

    #[test]
    fn ribs_alternate_at_60_deg_and_twigs_are_horizontal() {
        let root = sample_fishbone();
        let lay = compute_fishbone_layout(&root, 60.0, &HashSet::new());

        let ribs: Vec<_> = lay.segments.iter().filter(|s| s.depth == 1).collect();
        assert_eq!(ribs.len(), 3);
        for (i, r) in ribs.iter().enumerate() {
            let dx = (r.p1[0] - r.p0[0]).abs();
            let dy = (r.p1[1] - r.p0[1]).abs();
            let deg = dy.atan2(dx).to_degrees();
            assert!((deg - 60.0).abs() < 0.1, "expected 60 deg, got {deg}");
            if i % 2 == 0 {
                assert!(r.p1[1] < lay.spine_y);
            } else {
                assert!(r.p1[1] > lay.spine_y);
            }
        }

        let twigs: Vec<_> = lay.segments.iter().filter(|s| s.depth == 2).collect();
        assert_eq!(twigs.len(), 4);
        for tw in twigs {
            assert!((tw.p1[1] - tw.p0[1]).abs() < 1e-3);
            assert!(tw.p1[0] < tw.p0[0]);
        }
    }

    #[test]
    fn causal_path_traces_leaf_to_subcause_to_major_rib() {
        let root = sample_fishbone();
        let lay = compute_fishbone_layout(&root, 60.0, &HashSet::new());
        let leaf = lay.nodes.iter().find(|n| n.id == "app1a").unwrap().idx;
        let sub = lay.nodes.iter().find(|n| n.id == "app1").unwrap().idx;
        let rib = lay.nodes.iter().find(|n| n.id == "app").unwrap().idx;
        let db = lay.nodes.iter().find(|n| n.id == "db").unwrap().idx;

        let path = compute_causal_path(&lay.nodes, leaf);
        assert!(path.contains(&leaf) && path.contains(&sub) && path.contains(&rib));
        assert!(!path.contains(&db));
    }

    #[test]
    fn collapsing_major_rib_hides_subcauses() {
        let root = sample_fishbone();
        let mut col_set = HashSet::new();
        col_set.insert("db".to_owned());
        let lay = compute_fishbone_layout(&root, 60.0, &col_set);
        let db_node = lay.nodes.iter().find(|n| n.id == "db").unwrap();
        assert_eq!(db_node.hidden_count, 2);
        assert!(lay.nodes.iter().all(|n| n.id != "db1" && n.id != "db2"));
    }

    #[test]
    fn zero_sibling_overlap_and_text_fit_across_zooms() {
        let root = sample_fishbone();
        let lay = compute_fishbone_layout(&root, 60.0, &HashSet::new());
        for zoom in [0.4_f32, 0.7, 1.0, 1.5, 2.0] {
            let zm = scaled_zoom_metrics(zoom);
            let mut boxes: Vec<(&str, [f32; 4])> = lay
                .nodes
                .iter()
                .map(|n| (n.id.as_str(), [n.x * zoom, n.y * zoom, n.w * zoom, n.h * zoom]))
                .collect();
            let hr = lay.head_rect;
            boxes.push(("fish-head", [hr[0] * zoom, hr[1] * zoom, hr[2] * zoom, hr[3] * zoom]));

            for n in &lay.nodes {
                let lh = (if n.depth == 1 { 13.0 } else { 12.0 } * zoom).clamp(4.6, 32.0);
                assert!(
                    lh <= n.h * zoom + 1e-2,
                    "zoom={zoom} node={} lh={lh:.2} > h={:.2}",
                    n.id,
                    n.h * zoom
                );
            }
            let head_text_h = if zm.show_secondary {
                (14.0 + 12.0) * zoom
            } else {
                14.0 * zoom
            };
            assert!(head_text_h <= hr[3] * zoom + 1e-2);

            for (i, (ia, a)) in boxes.iter().enumerate() {
                for (ib, b) in boxes.iter().skip(i + 1) {
                    let overlap = a[0] < b[0] + b[2] - 0.1
                        && a[0] + a[2] > b[0] + 0.1
                        && a[1] < b[1] + b[3] - 0.1
                        && a[1] + a[3] > b[1] + 0.1;
                    assert!(!overlap, "zoom={zoom} overlap between '{ia}' and '{ib}'");
                }
            }
        }
    }

    #[test]
    fn handles_empty_nan_and_renders_both_themes() {
        let node = FishboneNode::new("r", "Root").weight(f64::NAN);
        assert!(node.weight.is_none());
        let lay = compute_fishbone_layout(&node, f32::NAN, &HashSet::new());
        assert!(lay.bounds.iter().all(|v| v.is_finite()));

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = Fishbone::new("fb-empty", FishboneNode::new("", "")).build(&cx);
            let _ = FishboneGraph::new("fb-ok", sample_fishbone())
                .title("RCA")
                .default_minimap_open(true)
                .rib_angle_deg(f32::INFINITY)
                .build(&cx);
        }
    }
}
