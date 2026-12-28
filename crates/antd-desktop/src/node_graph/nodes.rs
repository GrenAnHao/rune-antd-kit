//! Group container and standard node card builders for [`super::NodeGraph`], supporting
//! custom `nodeTypes` renderers, SubFlow collapse/expand, reparenting drop highlights,
//! `NodeExtent` clamping, auto-pan on drag, proximity connect, `Space+drag` pan, middle-mouse
//! pan, double-click inline rename, and fine-grained node permission flags.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Anim, Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Mods, Phase, PointerButton,
    Shadow, TextEdit, TextStyle, Transition, TxHandler, col, el, row, text,
};

use super::canvas::{
    GraphDocumentChangeFn, InlineEditState, InlineEditTarget, NodeGraphPart, NodeGraphUiState,
    ProximityCandidate,
};
use super::chrome::{compute_auto_pan_delta, ensure_aa};
use super::custom::{
    NodeMutateFn, NodeParamUpdateFn, NodeRenderContext, NodeRendererFn, flow_nodrag,
};
use super::layout::{compute_alignment_guides, expand_ancestor_groups_for_nodes};
use super::model::{
    ConnectionCandidate, ConnectionValidatorFn, GROUP_BADGE_FONT, GROUP_BADGE_LH,
    GROUP_HEADER_GAP, GROUP_HEADER_H, GROUP_HEADER_PAD_X, GROUP_TITLE_FONT, GROUP_TITLE_LH,
    GraphDocument, GraphEdge, GraphNode, GraphSelection, GraphViewport, HandlePosition, MarkerType,
    NODE_ACCENT_BAR_H, NODE_BODY_PAD_Y, NODE_BOTTOM_EXTRA_H, NODE_HEADER_GAP, NODE_HEADER_H,
    NODE_HEADER_PAD_X, NODE_HEADER_ROW_H, NODE_PORT_FONT, NODE_PORT_LH, NODE_PORT_ROW_GAP,
    NODE_PORT_ROW_H, NODE_PORT_ROW_PAD_X, NODE_STATUS_DOT, NODE_STATUS_FONT, NODE_STATUS_GAP,
    NODE_STATUS_H, NODE_STATUS_LH, NODE_STATUS_PAD_X, NODE_STATUS_RADIUS, NODE_SUBTITLE_FONT,
    NODE_SUBTITLE_LH, NODE_TITLE_FONT, NODE_TITLE_LH, NodeExtent, NodePort, NodeStatus,
    PortDirection, apply_scaled_shadow, clamp_viewport_pan, scale_font, scale_lh, snap_to_grid,
};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};

/// Bundled rendering/interaction configuration shared across all node cards in one build pass.
pub(crate) struct NodeBuildOpts<'a> {
    pub(crate) graph_key: &'a str,
    pub(crate) cx: &'a UiCtx,
    pub(crate) panel_bg: Color,
    pub(crate) canvas_bg: Color,
    pub(crate) doc: &'a Rc<GraphDocument>,
    pub(crate) vp: GraphViewport,
    pub(crate) selection: &'a GraphSelection,
    pub(crate) locked: bool,
    pub(crate) is_ctrl: bool,
    pub(crate) auto_pan_on_node_drag: bool,
    pub(crate) proximity_connect: bool,
    pub(crate) proximity_threshold: f32,
    pub(crate) drop_target_group: Option<&'a str>,
    pub(crate) space_pan_held: bool,
    pub(crate) inline_edit: Option<&'a InlineEditState>,
    pub(crate) trace_status_overrides: &'a HashMap<String, NodeStatus>,
    pub(crate) node_renderers: &'a HashMap<String, NodeRendererFn>,
    pub(crate) is_valid_connection: Option<&'a ConnectionValidatorFn>,
    pub(crate) on_change: Option<GraphDocumentChangeFn>,
    pub(crate) store: &'a WidgetStore,
    pub(crate) scope: &'a str,
    pub(crate) parts: &'a PartModifiers<NodeGraphPart>,
    pub(crate) collapsed_badge_label: &'a str,
}

fn find_deepest_group_under_rect(
    doc: &GraphDocument,
    excluded: &HashSet<String>,
    node_rect: [f32; 4],
) -> Option<String> {
    let cx = node_rect[0] + node_rect[2] * 0.5;
    let cy = node_rect[1] + node_rect[3] * 0.5;
    let mut best: Option<(usize, String)> = None;
    for g in &doc.nodes {
        if !g.is_group() || g.collapsed || excluded.contains(&g.id) || doc.is_node_effectively_hidden(&g.id) {
            continue;
        }
        let [gx, gy, gw, gh] = g.rect_world();
        if cx >= gx && cx <= gx + gw && cy >= gy && cy <= gy + gh {
            // Compute nesting depth.
            let mut depth = 0usize;
            let mut cur = g.parent_id.as_deref();
            let mut seen = HashSet::new();
            while let Some(pid) = cur {
                if !seen.insert(pid) {
                    break;
                }
                depth += 1;
                cur = doc
                    .nodes
                    .iter()
                    .find(|x| x.id == pid)
                    .and_then(|x| x.parent_id.as_deref());
            }
            if best.as_ref().is_none_or(|(d, _)| depth >= *d) {
                best = Some((depth, g.id.clone()));
            }
        }
    }
    best.map(|(_, id)| id)
}

fn find_proximity_candidate(
    doc: &GraphDocument,
    moved_node_id: &str,
    threshold_world: f32,
    validator: Option<&ConnectionValidatorFn>,
) -> Option<ProximityCandidate> {
    let moved = doc.nodes.iter().find(|n| n.id == moved_node_id)?;
    if moved.is_group() || !moved.connectable {
        return None;
    }
    let mut best: Option<(f32, ProximityCandidate)> = None;
    for p_m in moved.all_ports() {
        let Some((wm, _, dir_m, dt_m)) = moved.port_world_pos_with_side(&p_m.id) else {
            continue;
        };
        for other in &doc.nodes {
            if other.id == moved.id
                || other.is_group()
                || !other.connectable
                || doc.is_node_effectively_hidden(&other.id)
            {
                continue;
            }
            for p_o in other.all_ports() {
                if p_o.direction == dir_m {
                    continue;
                }
                let Some((wo, _, _, dt_o)) = other.port_world_pos_with_side(&p_o.id) else {
                    continue;
                };
                let dist = (wm[0] - wo[0]).hypot(wm[1] - wo[1]);
                if dist > threshold_world || best.as_ref().is_some_and(|(bd, _)| dist >= *bd) {
                    continue;
                }
                let (fn_n, fp_p, ft, tn_n, tp_p, tt) = if dir_m == PortDirection::Output {
                    (
                        moved.id.clone(),
                        p_m.id.clone(),
                        dt_m,
                        other.id.clone(),
                        p_o.id.clone(),
                        dt_o,
                    )
                } else {
                    (
                        other.id.clone(),
                        p_o.id.clone(),
                        dt_o,
                        moved.id.clone(),
                        p_m.id.clone(),
                        dt_m,
                    )
                };
                let cand = ConnectionCandidate {
                    from_node: fn_n.clone(),
                    from_port: fp_p.clone(),
                    from_type: ft,
                    to_node: tn_n.clone(),
                    to_port: tp_p.clone(),
                    to_type: tt,
                };
                if doc.validate_connection(&cand, None, validator) {
                    best = Some((
                        dist,
                        ProximityCandidate {
                            from_node: fn_n,
                            from_port: fp_p,
                            to_node: tn_n,
                            to_port: tp_p,
                            data_type: ft,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

fn rects_overlap_f(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
}

fn build_inline_title_input(
    opts: &NodeBuildOpts<'_>,
    node_id: &str,
    draft: &TextEdit,
    z: f32,
) -> El {
    let store = opts.store.clone();
    let scope = opts.scope.to_owned();
    let graph_key = opts.graph_key.to_owned();
    let doc_c = Rc::clone(opts.doc);
    let nid_c = node_id.to_owned();
    let cb_c = opts.on_change.clone();
    let is_ctrl = opts.is_ctrl;
    let seed = draft.clone();

    let commit = {
        let (st, sc, k, d_base, cb, nid) = (
            store.clone(),
            scope.clone(),
            graph_key.clone(),
            doc_c.clone(),
            cb_c.clone(),
            nid_c.clone(),
        );
        Rc::new(move |sa: rune::StateAccess<'_>, tx: &mut rune::Tx| {
            let new_title = st
                .get::<NodeGraphUiState>(&sc, &k)
                .and_then(|u| u.inline_edit.as_ref().map(|ie| ie.draft.text.trim().to_owned()));
            let mut next_opt = None;
            if let Some(title) = new_title
                && !title.is_empty()
            {
                let mut next = (*d_base).clone();
                if let Some(n) = next.nodes.iter_mut().find(|x| x.id == nid)
                    && n.title != title
                {
                    n.title = title;
                    next_opt = Some(next);
                }
            }
            st.update(&sc, &k, NodeGraphUiState::default, |u| {
                if let Some(ref next) = next_opt {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&d_base), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(Rc::new(next.clone()));
                    }
                }
                u.inline_edit = None;
            });
            if let (Some(next), Some(f)) = (next_opt, &cb) {
                f(sa, next, tx);
            }
            tx.blur();
        })
    };

    let commit_k = commit.clone();
    let (st_k, sc_k, k_k) = (store.clone(), scope.clone(), graph_key.clone());
    let key_h = KeyHandler::from_erased(move |sa, ev, tx| match ev.key {
        Key::Enter => {
            commit_k(sa, tx);
            true
        }
        Key::Escape => {
            st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                u.inline_edit = None;
            });
            tx.blur();
            true
        }
        _ => {
            let mut next = st_k
                .get::<NodeGraphUiState>(&sc_k, &k_k)
                .and_then(|u| u.inline_edit.map(|ie| ie.draft))
                .unwrap_or_else(|| seed.clone());
            next.set_return_inserts_newline(false);
            let prev = next.text.clone();
            let (pa, pf) = (next.anchor, next.focus);
            let _ = next.key(ev, None);
            if next.text != prev || next.anchor != pa || next.focus != pf {
                st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                    if let Some(ie) = &mut u.inline_edit {
                        ie.draft = next;
                    }
                });
                true
            } else {
                false
            }
        }
    });

    let field = build_inline_text_input(
        opts.cx,
        format!("{}/inline-edit-input", opts.graph_key),
        "Rename node".into(),
        draft,
        TextStyle::new(scale_font(NODE_TITLE_FONT, z), 600.0).lh(scale_lh(NODE_TITLE_LH, z)),
        None,
        false,
        false,
    )
    .on_input_key_handler(key_h)
    .on_focus_lost_handler(TxHandler::from_erased(move |sa, tx| {
        commit(sa, tx);
    }));

    flow_nodrag(build_inline_chrome(
        opts.cx,
        InlineChromeSpec {
            key: format!("{}/inline-edit-chrome", opts.graph_key),
            height: (20.0 * z).max(16.0),
            disabled: false,
            read_only: false,
            status: None,
            focused: Some(true),
        },
        field,
    ))
}

/// Builds either a SubFlow `Group` container node (collapsible, drop-highlighted) or an elevated
/// `Standard` node card (with optional custom `nodeTypes` body renderer).
pub(crate) fn build_node_card(
    opts: &NodeBuildOpts<'_>,
    node: &GraphNode,
    mark_active: &(impl Fn() + Clone + 'static),
) -> El {
    let theme = opts.cx.theme();
    let dark = theme.dark;
    let is_sel = opts.selection.contains_node(&node.id);
    let is_drop_target = opts.drop_target_group == Some(node.id.as_str());
    let z = opts.vp.zoom.clamp(0.25, 2.5);
    let [tlx, tly, nw_w, nh_w] = node.rect_world();
    let sp = opts.vp.world_to_screen([tlx, tly]);
    let nw = nw_w * z;
    let nh = nh_w * z;
    let eff_status = opts
        .trace_status_overrides
        .get(&node.id)
        .copied()
        .unwrap_or(node.status);
    let st_c = eff_status.color(dark);
    let is_editing_title = opts
        .inline_edit
        .is_some_and(|ie| matches!(&ie.target, InlineEditTarget::NodeTitle(id) if id == &node.id));

    let store = opts.store;
    let scope = opts.scope;
    let graph_key = opts.graph_key;
    let locked = opts.locked;
    let is_ctrl = opts.is_ctrl;
    let can_select = node.selectable;
    let can_drag = node.draggable && !locked;

    let nid_press = node.id.clone();
    let nid_shift = node.id.clone();
    let nid_ctrl = node.id.clone();
    let nid_cmd = node.id.clone();
    let (st_sel, sc_sel, k_sel) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let (st_sh, sc_sh, k_sh) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let (st_ct, sc_ct, k_ct) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let (st_cm, sc_cm, k_cm) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let ma_p = mark_active.clone();

    let nid_dbl = node.id.clone();
    let title_dbl = node.title.clone();
    let (st_dbl, sc_dbl, k_dbl) = (store.clone(), scope.to_owned(), graph_key.to_owned());

    let nid_drag = node.id.clone();
    let doc_drag = Rc::clone(opts.doc);
    let sel_drag = opts.selection.clone();
    let vp_drag = opts.vp;
    let cb_drag = opts.on_change.clone();
    let val_drag = opts.is_valid_connection.cloned();
    let auto_pan = opts.auto_pan_on_node_drag;
    let prox_on = opts.proximity_connect;
    let prox_thr = opts.proximity_threshold;
    let (st_dr, sc_dr, k_dr) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let ma_d = mark_active.clone();

    let drag_node = DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
        let is_middle = tx.button() == PointerButton::Middle;
        let cur_ui = st_dr
            .get::<NodeGraphUiState>(&sc_dr, &k_dr)
            .unwrap_or_default();
        if is_middle || cur_ui.node_space_panning || (d.phase == Phase::Down && cur_ui.space_pan_held) {
            if d.cancelled() {
                st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                    if let Some((sx, sy)) = u.pan_start.take() {
                        u.viewport.pan_x = sx;
                        u.viewport.pan_y = sy;
                    }
                    u.clear_space_pan();
                });
                return;
            }
            match d.phase {
                Phase::Down => {
                    ma_d();
                    st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                        u.pan_start = Some((u.viewport.pan_x, u.viewport.pan_y));
                        u.node_space_panning = true;
                    });
                }
                Phase::Move => {
                    st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                        if let Some((sx, sy)) = u.pan_start {
                            let cw = u.canvas_size.0.max(200.0);
                            let ch = u.canvas_size.1.max(200.0);
                            let panned = GraphViewport {
                                pan_x: sx + d.dx,
                                pan_y: sy + d.dy,
                                ..u.viewport
                            };
                            u.viewport = clamp_viewport_pan(&doc_drag, cw, ch, panned);
                        }
                    });
                }
                Phase::Up => {
                    st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                        u.pan_start = None;
                        u.node_space_panning = false;
                    });
                }
            }
            return;
        }
        if !can_drag {
            return;
        }
        if d.cancelled() {
            let (prev_opt, start_pan) = st_dr
                .get::<NodeGraphUiState>(&sc_dr, &k_dr)
                .map(|u| (u.drag_start_doc.clone(), u.drag_start_pan))
                .unwrap_or((None, None));
            st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                u.drag_start_doc = None;
                u.drag_start_positions.clear();
                u.drag_start_pan = None;
                u.active_guides.clear();
                u.drop_target_group = None;
                u.proximity_candidate = None;
                if let Some((px, py)) = start_pan {
                    u.viewport.pan_x = px;
                    u.viewport.pan_y = py;
                }
                if let Some(prev) = &prev_opt
                    && !is_ctrl
                {
                    u.doc = Some(Rc::clone(prev));
                }
            });
            if let (Some(prev), Some(f)) = (prev_opt, &cb_drag) {
                f(sa, (*prev).clone(), tx);
            }
            return;
        }
        match d.phase {
            Phase::Down => {
                ma_d();
                let roots: Vec<String> = if sel_drag.contains_node(&nid_drag) {
                    sel_drag
                        .selected_nodes()
                        .into_iter()
                        .filter(|id| doc_drag.nodes.iter().any(|n| &n.id == id && n.draggable))
                        .collect()
                } else {
                    vec![nid_drag.clone()]
                };
                let moving = doc_drag.descendant_node_ids(&roots);
                let starts: Vec<(String, f32, f32)> = doc_drag
                    .nodes
                    .iter()
                    .filter(|n| moving.contains(&n.id))
                    .map(|n| (n.id.clone(), n.x, n.y))
                    .collect();
                st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                    if can_select && !sel_drag.contains_node(&nid_drag) {
                        u.selection = GraphSelection::Node(nid_drag.clone());
                    }
                    u.drag_start_doc = Some(Rc::clone(&doc_drag));
                    u.drag_start_positions = starts;
                    u.drag_start_pan = Some((u.viewport.pan_x, u.viewport.pan_y));
                    u.active_guides.clear();
                    u.drop_target_group = None;
                    u.proximity_candidate = None;
                });
            }
            Phase::Move | Phase::Up => {
                let (base_doc, starts, start_pan, origin, csize, cur_pan) = st_dr
                    .get::<NodeGraphUiState>(&sc_dr, &k_dr)
                    .map(|u| {
                        (
                            u.drag_start_doc.clone(),
                            u.drag_start_positions.clone(),
                            u.drag_start_pan,
                            u.canvas_origin,
                            u.canvas_size,
                            (u.viewport.pan_x, u.viewport.pan_y),
                        )
                    })
                    .unwrap_or((None, Vec::new(), None, (0.0, 0.0), (720.0, 460.0), (0.0, 0.0)));
                let Some(prev) = base_doc else {
                    return;
                };

                // Edge auto-pan while dragging near canvas borders (strictly stops on Up/interior).
                let mut eff_pan = cur_pan;
                if d.phase == Phase::Move && auto_pan {
                    let wp = d.window_point();
                    let local_pt = [wp[0] - origin.0, wp[1] - origin.1];
                    let [apx, apy] = compute_auto_pan_delta(local_pt, csize);
                    if apx.abs() > 0.01 || apy.abs() > 0.01 {
                        eff_pan = (cur_pan.0 + apx, cur_pan.1 + apy);
                        tx.drag_repeat_after(Duration::from_millis(16));
                    }
                }

                let z_cur = vp_drag.zoom.max(0.25);
                let sp0 = start_pan.unwrap_or(cur_pan);
                let raw_dx = (d.dx - (eff_pan.0 - sp0.0)) / z_cur;
                let raw_dy = (d.dy - (eff_pan.1 - sp0.1)) / z_cur;
                let moving_ids: Vec<String> =
                    starts.iter().map(|(id, _, _)| id.clone()).collect();
                let moving_set: HashSet<String> = moving_ids.iter().cloned().collect();
                let anchor_start = starts
                    .iter()
                    .find(|(id, _, _)| id == &nid_drag)
                    .map_or((0.0, 0.0), |(_, sx, sy)| (*sx, *sy));
                let mut snapped_dx =
                    snap_to_grid(anchor_start.0 + raw_dx, vp_drag.snap_grid, vp_drag.grid_size)
                        - anchor_start.0;
                let mut snapped_dy =
                    snap_to_grid(anchor_start.1 + raw_dy, vp_drag.snap_grid, vp_drag.grid_size)
                        - anchor_start.1;

                let mut guides = Vec::new();
                if d.phase == Phase::Move {
                    let mut min_x = f32::INFINITY;
                    let mut min_y = f32::INFINITY;
                    let mut max_x = f32::NEG_INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for (mid, sx, sy) in &starts {
                        if let Some(n) = prev.nodes.iter().find(|n| &n.id == mid)
                            && !n.is_group()
                        {
                            let px = sx + snapped_dx;
                            let py = sy + snapped_dy;
                            min_x = min_x.min(px);
                            min_y = min_y.min(py);
                            max_x = max_x.max(px + n.width());
                            max_y = max_y.max(py + n.height());
                        }
                    }
                    if min_x.is_finite() {
                        let (ax, ay, g) = compute_alignment_guides(
                            &prev,
                            &moving_ids,
                            [min_x, min_y, max_x - min_x, max_y - min_y],
                            6.0,
                        );
                        snapped_dx += ax;
                        snapped_dy += ay;
                        guides = g;
                    }
                }

                let mut next = (*prev).clone();
                for (mid, sx, sy) in &starts {
                    let mut moved_copy = None;
                    if let Some(n) = next.nodes.iter_mut().find(|n| &n.id == mid) {
                        n.x = sx + snapped_dx;
                        n.y = sy + snapped_dy;
                        moved_copy = Some(n.clone());
                    }
                    if let Some(mut mc) = moved_copy {
                        next.clamp_node_to_extent(&mut mc);
                        if let Some(n) = next.nodes.iter_mut().find(|n| &n.id == mid) {
                            n.x = mc.x;
                            n.y = mc.y;
                        }
                    }
                }

                // Reparenting + auto-expand logic:
                // - Existing child still overlapping original parent -> expand parent (Sprint 15 invariant).
                // - Existing child completely outside original parent (and extent != Parent) -> detach or move to target group.
                // - Top-level node dropped over a group -> adopt into deepest group.
                let mut drop_target: Option<String> = None;
                let mut expand_ids: Vec<String> = Vec::new();
                if let Some(anchor_prev) = prev.nodes.iter().find(|n| n.id == nid_drag)
                    && !anchor_prev.is_group()
                    && anchor_prev.extent != NodeExtent::Parent
                    && let Some(anchor_now_rect) = next
                        .nodes
                        .iter()
                        .find(|n| n.id == nid_drag)
                        .map(|n| n.rect_world())
                {
                    if let Some(orig_pid) = &anchor_prev.parent_id {
                        if let Some(orig_parent) = prev.nodes.iter().find(|n| &n.id == orig_pid) {
                            let orig_rect = orig_parent.rect_world();
                            if moving_set.contains(orig_pid)
                                || rects_overlap_f(anchor_now_rect, orig_rect)
                            {
                                if !moving_set.contains(orig_pid) {
                                    expand_ids.push(nid_drag.clone());
                                }
                            } else {
                                // Detached from original parent; check if entering another group.
                                let candidate =
                                    find_deepest_group_under_rect(&next, &moving_set, anchor_now_rect)
                                        .filter(|gid| gid != orig_pid);
                                drop_target = candidate.clone();
                                if d.phase == Phase::Up {
                                    if let Some(n) = next.nodes.iter_mut().find(|n| n.id == nid_drag) {
                                        n.parent_id = candidate.clone();
                                    }
                                    if candidate.is_some() {
                                        expand_ids.push(nid_drag.clone());
                                    }
                                }
                            }
                        }
                    } else {
                        let candidate =
                            find_deepest_group_under_rect(&next, &moving_set, anchor_now_rect);
                        drop_target = candidate.clone();
                        if d.phase == Phase::Up && candidate.is_some() {
                            if let Some(n) = next.nodes.iter_mut().find(|n| n.id == nid_drag) {
                                n.parent_id = candidate;
                            }
                            expand_ids.push(nid_drag.clone());
                        }
                    }
                } else {
                    for (mid, _, _) in &starts {
                        if let Some(n) = next.nodes.iter().find(|n| &n.id == mid)
                            && let Some(pid) = &n.parent_id
                            && !moving_set.contains(pid)
                        {
                            expand_ids.push(mid.clone());
                        }
                    }
                }
                if !expand_ids.is_empty() {
                    expand_ancestor_groups_for_nodes(&mut next, &expand_ids);
                }

                // Optional Proximity Connect for single standard node drags.
                let prox_cand = if prox_on && starts.len() == 1 {
                    find_proximity_candidate(&next, &nid_drag, prox_thr, val_drag.as_ref())
                } else {
                    None
                };

                let mut seq_inc = false;
                if d.phase == Phase::Up
                    && let Some(ref pc) = prox_cand
                {
                    let mut seq = 1usize;
                    st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                        seq = u.next_node_seq;
                        u.next_node_seq += 1;
                    });
                    seq_inc = true;
                    next.edges.push(GraphEdge {
                        id: format!("prox-edge-{seq}"),
                        from_node: pc.from_node.clone(),
                        from_port: pc.from_port.clone(),
                        to_node: pc.to_node.clone(),
                        to_port: pc.to_port.clone(),
                        label: pc.data_type.label().to_lowercase(),
                        data_type: pc.data_type,
                        marker_end: MarkerType::ArrowClosed,
                        ..GraphEdge::default()
                    });
                }

                let changed = snapped_dx.abs() > 0.1 || snapped_dy.abs() > 0.1 || next != *prev || seq_inc;
                let next_rc = Rc::new(next.clone());
                st_dr.update(&sc_dr, &k_dr, NodeGraphUiState::default, |u| {
                    u.viewport.pan_x = eff_pan.0;
                    u.viewport.pan_y = eff_pan.1;
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    if d.phase == Phase::Up {
                        if changed {
                            let prev_sel = u.selection.clone();
                            u.history.push_rc_with_selection(prev, prev_sel);
                        }
                        u.drag_start_doc = None;
                        u.drag_start_positions.clear();
                        u.drag_start_pan = None;
                        u.active_guides.clear();
                        u.drop_target_group = None;
                        u.proximity_candidate = None;
                    } else {
                        u.active_guides = guides;
                        u.drop_target_group = drop_target;
                        u.proximity_candidate = prox_cand;
                    }
                });
                if let Some(f) = &cb_drag {
                    f(sa, next, tx);
                }
            }
        }
    });

    let sel_color = if dark { hex(0x4096FF) } else { theme.primary.base };

    let attach_common = |mut node_el: El| -> El {
        node_el = node_el
            .pointer_buttons([PointerButton::Middle])
            .on_drag_handler(drag_node);
        if can_select {
            node_el = node_el
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |_, _| {
                    ma_p();
                    st_sel.update(&sc_sel, &k_sel, NodeGraphUiState::default, |u| {
                        u.selection = GraphSelection::Node(nid_press.clone());
                    });
                }))
                .on_press_with(
                    Mods::SHIFT,
                    TxHandler::from_erased(move |_, _| {
                        st_sh.update(&sc_sh, &k_sh, NodeGraphUiState::default, |u| {
                            u.selection.toggle_node(&nid_shift);
                        });
                    }),
                )
                .on_press_with(
                    Mods::CTRL,
                    TxHandler::from_erased(move |_, _| {
                        st_ct.update(&sc_ct, &k_ct, NodeGraphUiState::default, |u| {
                            u.selection.toggle_node(&nid_ctrl);
                        });
                    }),
                )
                .on_press_with(
                    Mods::CMD,
                    TxHandler::from_erased(move |_, _| {
                        st_cm.update(&sc_cm, &k_cm, NodeGraphUiState::default, |u| {
                            u.selection.toggle_node(&nid_cmd);
                        });
                    }),
                );
        }
        if !locked {
            node_el = node_el.on_double_press(TxHandler::from_erased(move |_, tx| {
                st_dbl.update(&sc_dbl, &k_dbl, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                    u.inline_edit = Some(InlineEditState {
                        target: InlineEditTarget::NodeTitle(nid_dbl.clone()),
                        draft: TextEdit::new(title_dbl.clone()),
                    });
                });
                tx.focus(format!("{k_dbl}/inline-edit-input"), false);
            }));
        }
        node_el
    };

    let card = if node.is_group() {
        let group_bg = Color {
            a: 1.0,
            ..alpha_over(
                node.accent.alpha(if dark {
                    if is_drop_target { 0.24 } else { 0.14 }
                } else if is_drop_target {
                    0.16
                } else {
                    0.08
                }),
                opts.canvas_bg,
            )
        };
        let hdr_bg = Color {
            a: 1.0,
            ..alpha_over(node.accent.alpha(if dark { 0.24 } else { 0.14 }), opts.canvas_bg)
        };
        let child_cnt = if node.collapsed {
            opts.doc.collapsed_descendant_count(&node.id)
        } else {
            opts.doc
                .nodes
                .iter()
                .filter(|c| c.parent_id.as_deref() == Some(node.id.as_str()))
                .count()
        };
        let grp_radius = theme.border_radius_lg * z;
        let grp_border = ((if is_sel || is_drop_target { 2.2 } else { 1.2 }) * z).max(0.75);
        let border_col = if is_drop_target || is_sel {
            sel_color
        } else {
            node.accent.alpha(0.55)
        };

        let (st_col, sc_col, k_col, doc_col, cb_col) = (
            store.clone(),
            scope.to_owned(),
            graph_key.to_owned(),
            Rc::clone(opts.doc),
            opts.on_change.clone(),
        );
        let gid_col = node.id.clone();
        let collapse_btn = flow_nodrag(
            el().key(format!("{graph_key}/node-{}-collapse", node.id))
                .role("button")
                .label(if node.collapsed { "Expand group" } else { "Collapse group" })
                .size((18.0 * z).max(14.0), (18.0 * z).max(14.0))
                .radius(4.0 * z)
                .cursor(Cursor::Pointer)
                .shrink_by(0.0)
                .center()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let mut next = (*doc_col).clone();
                    if let Some(g) = next.nodes.iter_mut().find(|x| x.id == gid_col) {
                        g.collapsed = !g.collapsed;
                    }
                    let next_rc = Rc::new(next.clone());
                    st_col.update(&sc_col, &k_col, NodeGraphUiState::default, |u| {
                        let prev_sel = u.selection.clone();
                        u.history.push_rc_with_selection(Rc::clone(&doc_col), prev_sel);
                        if !is_ctrl {
                            u.doc = Some(next_rc);
                        }
                        // Prune newly hidden descendants from selection.
                        let ns: Vec<String> = u
                            .selection
                            .selected_nodes()
                            .into_iter()
                            .filter(|id| !next.is_node_effectively_hidden(id))
                            .collect();
                        let es = u.selection.selected_edges();
                        u.selection = GraphSelection::from_sets(ns, es);
                    });
                    if let Some(f) = &cb_col {
                        f(sa, next, tx);
                    }
                    tx.instant();
                }))
                .child(
                    AntIcon::new(if node.collapsed {
                        &core_icons::CARET_RIGHT
                    } else {
                        &core_icons::CARET_DOWN
                    })
                    .size((10.0 * z).max(5.0))
                    .color(ensure_aa(theme.color_text_secondary, hdr_bg, dark))
                    .build(opts.cx),
                ),
        );

        let title_el = if is_editing_title && let Some(ie) = opts.inline_edit {
            el().grow(1.0)
                .min_w(0.0)
                .child(build_inline_title_input(opts, &node.id, &ie.draft, z))
        } else {
            text(node.title.clone())
                .key(format!("{graph_key}/node-{}-title", node.id))
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(
                    TextStyle::new(scale_font(GROUP_TITLE_FONT, z), 600.0)
                        .lh(scale_lh(GROUP_TITLE_LH, z)),
                )
                .color(ensure_aa(theme.color_text, hdr_bg, dark))
                .grow(1.0)
                .min_w(0.0)
                .truncate()
        };

        let mut g_card = col()
            .key(format!("{graph_key}/node-{}", node.id))
            .role("button")
            .label(format!("{} (Group, {child_cnt} nodes)", node.title))
            .pin(Some(sp[0]), Some(sp[1]), None, None)
            .size(nw, nh)
            .radius(grp_radius)
            .fill(group_bg)
            .border(grp_border, border_col)
            .clip_rounded(grp_radius)
            .cursor(if !can_drag {
                Cursor::Default
            } else if opts.space_pan_held {
                Cursor::Grab
            } else {
                Cursor::Move
            })
            .child(
                row()
                    .key(format!("{graph_key}/node-{}-header", node.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .w_full()
                    .h(GROUP_HEADER_H * z)
                    .shrink_by(0.0)
                    .px(GROUP_HEADER_PAD_X * z)
                    .gap(GROUP_HEADER_GAP * z)
                    .justify_between()
                    .center_y()
                    .fill(hdr_bg)
                    .border_sides([0.0, 0.0, (1.0 * z).max(0.5), 0.0], node.accent.alpha(0.32))
                    .child(collapse_btn)
                    .child(title_el)
                    .child(
                        text(if node.collapsed {
                            format!("{child_cnt} {}", opts.collapsed_badge_label)
                        } else {
                            format!("{child_cnt}")
                        })
                        .key(format!("{graph_key}/node-{}-count", node.id))
                        .transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .font(
                            theme
                                .font_tabular(scale_font(GROUP_BADGE_FONT, z))
                                .lh(scale_lh(GROUP_BADGE_LH, z)),
                        )
                        .color(ensure_aa(theme.color_text_secondary, hdr_bg, dark))
                        .shrink_by(0.0),
                    ),
            );
        if is_sel || is_drop_target {
            g_card = g_card.box_shadow(Shadow {
                x: 0.0,
                y: 0.0,
                blur: 10.0 * z,
                spread: 2.0 * z,
                color: sel_color.alpha(if dark { 0.42 } else { 0.28 }),
                inset: false,
            });
        }
        attach_common(g_card)
    } else {
        let st_bg = Color {
            a: 1.0,
            ..alpha_over(st_c.alpha(0.18), opts.panel_bg)
        };
        let st_fg = ensure_aa(st_c, st_bg, dark);
        let hdr_tint = if is_sel {
            Color {
                a: 1.0,
                ..alpha_over(sel_color.alpha(if dark { 0.14 } else { 0.08 }), opts.panel_bg)
            }
        } else {
            opts.panel_bg
        };
        let card_radius = theme.border_radius * z;
        let card_border = ((if is_sel { 2.0 } else { 1.0 }) * z).max(0.75);
        let dot_sz = (NODE_STATUS_DOT * z).max(1.2);
        let left_ports: Vec<&NodePort> = node
            .all_ports()
            .filter(|p| p.resolved_position() == HandlePosition::Left)
            .collect();
        let right_ports: Vec<&NodePort> = node
            .all_ports()
            .filter(|p| p.resolved_position() == HandlePosition::Right)
            .collect();
        let ports_h_world = node.ports_section_height();
        let custom_renderer = node
            .node_type
            .as_deref()
            .and_then(|t| opts.node_renderers.get(t));

        let title_el = if is_editing_title && let Some(ie) = opts.inline_edit {
            build_inline_title_input(opts, &node.id, &ie.draft, z)
        } else {
            text(node.title.clone())
                .key(format!("{graph_key}/node-{}-title", node.id))
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(
                    TextStyle::new(scale_font(NODE_TITLE_FONT, z), 600.0)
                        .lh(scale_lh(NODE_TITLE_LH, z)),
                )
                .color(ensure_aa(theme.color_text, hdr_tint, dark))
                .truncate()
        };

        let mut c = col()
            .key(format!("{graph_key}/node-{}", node.id))
            .role("button")
            .label(format!("{} ({})", node.title, node.category))
            .pin(Some(sp[0]), Some(sp[1]), None, None)
            .size(nw, nh)
            .radius(card_radius)
            .fill(opts.panel_bg)
            .border(
                card_border,
                if is_sel {
                    sel_color
                } else {
                    theme.color_border
                },
            )
            .clip_rounded(card_radius)
            .cursor(if !can_drag {
                Cursor::Default
            } else if opts.space_pan_held {
                Cursor::Grab
            } else {
                Cursor::Move
            })
            .child(
                el().key(format!("{graph_key}/node-{}-accent", node.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .w_full()
                    .h(NODE_ACCENT_BAR_H * z)
                    .shrink_by(0.0)
                    .fill(node.accent),
            )
            .child(
                row()
                    .key(format!("{graph_key}/node-{}-header", node.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .w_full()
                    .h(NODE_HEADER_ROW_H * z)
                    .shrink_by(0.0)
                    .px(NODE_HEADER_PAD_X * z)
                    .justify_between()
                    .center_y()
                    .gap(NODE_HEADER_GAP * z)
                    .fill(hdr_tint)
                    .border_sides([0.0, 0.0, (1.0 * z).max(0.5), 0.0], theme.color_split)
                    .child(
                        col()
                            .min_w(0.0)
                            .grow(1.0)
                            .clip_x()
                            .child(title_el)
                            .child(
                                text(node.subtitle.clone())
                                    .key(format!("{graph_key}/node-{}-subtitle", node.id))
                                    .transition(Transition::none())
                                    .frame_motion(Anim::INSTANT)
                                    .font(
                                        TextStyle::new(scale_font(NODE_SUBTITLE_FONT, z), 400.0)
                                            .lh(scale_lh(NODE_SUBTITLE_LH, z)),
                                    )
                                    .color(ensure_aa(theme.color_text_tertiary, hdr_tint, dark))
                                    .truncate(),
                            ),
                    )
                    .child(
                        row()
                            .key(format!("{graph_key}/node-{}-status", node.id))
                            .transition(Transition::none())
                            .frame_motion(Anim::INSTANT)
                            .px(NODE_STATUS_PAD_X * z)
                            .h(NODE_STATUS_H * z)
                            .gap(NODE_STATUS_GAP * z)
                            .radius(NODE_STATUS_RADIUS * z)
                            .fill(st_bg)
                            .shrink_by(0.0)
                            .center_y()
                            .child(
                                el().size(dot_sz, dot_sz)
                                    .radius(dot_sz * 0.5)
                                    .fill(st_c)
                                    .shrink_by(0.0),
                            )
                            .child(
                                text(eff_status.label())
                                    .font(
                                        TextStyle::new(scale_font(NODE_STATUS_FONT, z), 700.0)
                                            .lh(scale_lh(NODE_STATUS_LH, z)),
                                    )
                                    .color(st_fg),
                            ),
                    ),
            );

        if ports_h_world > 0.0 {
            let port_rows = left_ports.len().max(right_ports.len()).max(1);
            let mut ports_body = col().w_full().py(NODE_BODY_PAD_Y * z).shrink_by(0.0);
            for pi in 0..port_rows {
                let mut prow = row()
                    .key(format!("{graph_key}/node-{}-port-row-{pi}", node.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .w_full()
                    .h(NODE_PORT_ROW_H * z)
                    .shrink_by(0.0)
                    .px(NODE_PORT_ROW_PAD_X * z)
                    .gap(NODE_PORT_ROW_GAP * z)
                    .justify_between()
                    .center_y();
                if let Some(lp) = left_ports.get(pi) {
                    prow = prow.child(build_port_label(opts, &node.id, lp, false, z));
                } else {
                    prow = prow.child(el().w(4.0 * z));
                }
                if let Some(rp) = right_ports.get(pi) {
                    prow = prow.child(build_port_label(opts, &node.id, rp, true, z));
                }
                ports_body = ports_body.child(prow);
            }
            c = c.child(ports_body);
        }

        if let Some(renderer) = custom_renderer {
            let body_h_world = (nh_w - NODE_HEADER_H - ports_h_world - NODE_BOTTOM_EXTRA_H).max(0.0);
            let (st_p, sc_p, k_p, doc_p, cb_p) = (
                store.clone(),
                scope.to_owned(),
                graph_key.to_owned(),
                Rc::clone(opts.doc),
                opts.on_change.clone(),
            );
            let nid_p = node.id.clone();
            let on_update_param: NodeParamUpdateFn = Rc::new(move |sa, pk, pv, tx| {
                let mut next = (*doc_p).clone();
                if let Some(n) = next.nodes.iter_mut().find(|x| x.id == nid_p) {
                    if let Some(entry) = n.params.iter_mut().find(|(k, _)| k == &pk) {
                        entry.1 = pv;
                    } else {
                        n.params.push((pk, pv));
                    }
                }
                let next_rc = Rc::new(next.clone());
                st_p.update(&sc_p, &k_p, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_p), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                });
                if let Some(f) = &cb_p {
                    f(sa, next, tx);
                }
            });

            let (st_m, sc_m, k_m, doc_m, cb_m) = (
                store.clone(),
                scope.to_owned(),
                graph_key.to_owned(),
                Rc::clone(opts.doc),
                opts.on_change.clone(),
            );
            let nid_m = node.id.clone();
            let on_update_node: NodeMutateFn = Rc::new(move |sa, mutator, tx| {
                let mut next = (*doc_m).clone();
                if let Some(n) = next.nodes.iter_mut().find(|x| x.id == nid_m) {
                    mutator(n);
                }
                let next_rc = Rc::new(next.clone());
                st_m.update(&sc_m, &k_m, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_m), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                });
                if let Some(f) = &cb_m {
                    f(sa, next, tx);
                }
            });

            let rctx = NodeRenderContext {
                graph_key,
                node,
                zoom: z,
                selected: is_sel,
                locked,
                dark,
                theme,
                cx: opts.cx,
                store,
                scope,
                body_width_world: nw_w,
                body_height_world: body_h_world,
                on_update_param,
                on_update_node,
            };
            let custom_el = renderer(&rctx);
            c = c.child(
                el().key(format!("{graph_key}/node-{}-custom-body", node.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .w_full()
                    .h(body_h_world * z)
                    .shrink_by(0.0)
                    .border_sides([if ports_h_world > 0.0 { (1.0 * z).max(0.5) } else { 0.0 }, 0.0, 0.0, 0.0], theme.color_split)
                    .clip_soft(0.0)
                    .child(custom_el),
            );
        }

        if is_sel {
            c = c.box_shadow(Shadow {
                x: 0.0,
                y: 0.0,
                blur: 10.0 * z,
                spread: 2.0 * z,
                color: sel_color.alpha(if dark { 0.46 } else { 0.30 }),
                inset: false,
            });
        } else {
            c = apply_scaled_shadow(c, &theme.box_shadow_tertiary, z);
        }
        attach_common(c)
    };
    opts.parts.apply_part(NodeGraphPart::Node, card, theme)
}

fn build_port_label(
    opts: &NodeBuildOpts<'_>,
    node_id: &str,
    port: &NodePort,
    is_right: bool,
    z: f32,
) -> El {
    let theme = opts.cx.theme();
    let dark = theme.dark;
    let lbl_key = format!("{}/node-{node_id}-port-lbl-{}", opts.graph_key, port.id);
    let txt_fg = ensure_aa(theme.color_text_secondary, opts.panel_bg, dark);
    let txt_el = text(port.label.clone())
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .font(
            TextStyle::new(scale_font(NODE_PORT_FONT, z), 500.0)
                .lh(scale_lh(NODE_PORT_LH, z)),
        )
        .color(txt_fg)
        .min_w(0.0)
        .truncate();

    if !port.is_exec {
        return txt_el.key(lbl_key);
    }
    let tri = AntIcon::new(&core_icons::CARET_RIGHT)
        .size((9.5 * z).max(4.0))
        .color(ensure_aa(port.data_type.color(dark), opts.panel_bg, dark))
        .build(opts.cx)
        .shrink_by(0.0);
    let mut r = row()
        .key(lbl_key)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .gap(3.0 * z)
        .center_y()
        .min_w(0.0);
    if is_right {
        r = r.child(txt_el).child(tri);
    } else {
        r = r.child(tri).child(txt_el);
    }
    r
}
