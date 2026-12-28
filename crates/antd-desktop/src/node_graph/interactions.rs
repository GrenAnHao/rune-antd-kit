//! Interactive border-mounted `Handle` sockets, edge endpoint reconnect handles, editable
//! edge waypoint handles, `EdgeLabelRenderer` floating capsules (with inline rename & custom
//! `edgeTypes`), and `key_layer_handler` / `key_layer_up_handler` shortcuts.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::store::WidgetStore;
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use rune::{
    Anim, Color, Cursor, Drag, DragHandler, El, Key, KeyEvent, KeyHandler, Mods, Phase, TextEdit,
    TextStyle, Transition, TxHandler, el, row, text,
};

use super::canvas::{
    ACTIVE_GRAPH_KEY, ActiveGraphRef, ConnectionDragState, EdgeGeomEntry, GraphDocumentChangeFn,
    GraphEscapeFn, InlineEditState, InlineEditTarget, NodeGraphUiState,
};
use super::chrome::{compute_auto_pan_delta, compute_canvas_fit_insets, duplicate_selection, ensure_aa};
use super::clipboard::{copy_selection_to_clipboard, paste_from_clipboard};
use super::custom::{EdgeRenderContext, EdgeRendererFn, flow_nodrag};
use super::edges::sample_polyline_at;
use super::model::{
    ConnectionCandidate, ConnectionValidatorFn, EDGE_CAPSULE_BTN_H, EDGE_CAPSULE_FONT,
    EDGE_CAPSULE_GAP, EDGE_CAPSULE_H, EDGE_CAPSULE_LH, EDGE_CAPSULE_PAD_X, EDGE_CAPSULE_RADIUS,
    EdgeType, GraphDocument, GraphEdge, GraphSelection, GraphViewport, HANDLE_DOT_SIZE,
    HANDLE_DOT_SNAP_SIZE, HANDLE_HIT_MIN_PX, HANDLE_HIT_WORLD, HANDLE_INNER_SIZE,
    HANDLE_INNER_SNAP_SIZE, HandlePosition, MarkerType, PortDirection, apply_scaled_shadow,
    clamp_viewport_pan, compute_fit_viewport_with_insets, rects_intersect, scale_font, scale_lh,
    snap_to_grid,
};
use super::quick_add::{ConnectEndEvent, ConnectEndFn, QuickAddMenuState};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};

/// Removes selected deletable nodes (detaching children from deleted groups + incident edges)
/// and selected edges.
pub(crate) fn delete_selection_from_doc(
    doc: &GraphDocument,
    selection: &GraphSelection,
) -> GraphDocument {
    let mut next = doc.clone();
    let del_nodes: Vec<String> = selection
        .selected_nodes()
        .into_iter()
        .filter(|id| doc.nodes.iter().any(|n| &n.id == id && n.deletable))
        .collect();
    let del_edges = selection.selected_edges();
    if !del_nodes.is_empty() {
        for n in &mut next.nodes {
            if let Some(pid) = &n.parent_id
                && del_nodes.contains(pid)
            {
                n.parent_id = None;
            }
        }
        next.nodes.retain(|n| !del_nodes.contains(&n.id));
        next.edges
            .retain(|e| !del_nodes.contains(&e.from_node) && !del_nodes.contains(&e.to_node));
    }
    if !del_edges.is_empty() {
        next.edges.retain(|e| !del_edges.contains(&e.id));
    }
    next
}

/// Finds the nearest compatible/incompatible opposite-direction Handle within `24px` screen distance.
pub(crate) fn find_snap_target(
    doc: &GraphDocument,
    vp: GraphViewport,
    cursor_screen: [f32; 2],
    drag: &ConnectionDragState,
    validator: Option<&ConnectionValidatorFn>,
) -> Option<(String, String, HandlePosition, [f32; 2], bool)> {
    let snap_radius = (24.0 * vp.zoom).clamp(20.0, 44.0);
    let mut best: Option<(f32, String, String, HandlePosition, [f32; 2], bool)> = None;
    for node in doc
        .nodes
        .iter()
        .filter(|n| !n.is_group() && n.connectable && !doc.is_node_effectively_hidden(&n.id))
    {
        for port in node.all_ports() {
            if port.direction == drag.anchor_dir {
                continue;
            }
            if node.id == drag.anchor_node && port.id == drag.anchor_port {
                continue;
            }
            let Some((sp, side, _, ptype)) = node.port_screen_pos_with_side(&port.id, vp) else {
                continue;
            };
            let dist = (sp[0] - cursor_screen[0]).hypot(sp[1] - cursor_screen[1]);
            if dist <= snap_radius && best.as_ref().is_none_or(|b| dist < b.0) {
                let cand = if drag.anchor_dir == PortDirection::Output {
                    ConnectionCandidate {
                        from_node: drag.anchor_node.clone(),
                        from_port: drag.anchor_port.clone(),
                        from_type: drag.anchor_type,
                        to_node: node.id.clone(),
                        to_port: port.id.clone(),
                        to_type: ptype,
                    }
                } else {
                    ConnectionCandidate {
                        from_node: node.id.clone(),
                        from_port: port.id.clone(),
                        from_type: ptype,
                        to_node: drag.anchor_node.clone(),
                        to_port: drag.anchor_port.clone(),
                        to_type: drag.anchor_type,
                    }
                };
                let ok = doc.validate_connection(&cand, drag.reconnect_edge_id.as_deref(), validator);
                best = Some((dist, node.id.clone(), port.id.clone(), side, sp, ok));
            }
        }
    }
    best.map(|(_, nid, pid, side, sp, ok)| (nid, pid, side, sp, ok))
}

/// Builds border-mounted circular `Handle` sockets (even-parity concentric borderless disks),
/// supporting auto-pan on connect and wire-drop Quick-Add node creation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_handle_sockets(
    graph_key: &str,
    theme: &AntTheme,
    panel_bg: Color,
    doc: &Rc<GraphDocument>,
    vp: GraphViewport,
    conn_drag: Option<&ConnectionDragState>,
    locked: bool,
    is_ctrl: bool,
    auto_pan_on_connect: bool,
    quick_add_on_wire_drop: bool,
    floating_mode: bool,
    validator: Option<&ConnectionValidatorFn>,
    on_change: Option<&GraphDocumentChangeFn>,
    on_connect_end: Option<&ConnectEndFn>,
    store: &WidgetStore,
    scope: &str,
    mark_active: &(impl Fn() + Clone + 'static),
    include_node: impl Fn(&str) -> bool,
) -> Vec<El> {
    let dark = theme.dark;
    let ok_col = theme.success.base;
    let err_col = theme.error.base;
    let mut out = Vec::new();
    let z = vp.zoom.clamp(0.25, 2.5);

    for node in doc.nodes.iter().filter(|n| !n.is_group()) {
        if !include_node(&node.id) {
            continue;
        }
        let node_connectable = node.connectable;
        for port in node.all_ports() {
            let Some((sp, side, dir, dtype)) = node.port_screen_pos_with_side(&port.id, vp) else {
                continue;
            };
            let is_snap_target = conn_drag
                .and_then(|cd| cd.snapped_target.as_ref())
                .is_some_and(|(tn, tp, _, _, _)| tn == &node.id && tp == &port.id);
            let snap_valid = conn_drag
                .and_then(|cd| cd.snapped_target.as_ref())
                .is_some_and(|(tn, tp, _, _, ok)| tn == &node.id && tp == &port.id && *ok);

            let outer_col = if !node_connectable {
                theme.color_text_disabled
            } else if is_snap_target {
                if snap_valid { ok_col } else { err_col }
            } else {
                dtype.color(dark)
            };
            let dot_sz = ((if is_snap_target {
                HANDLE_DOT_SNAP_SIZE
            } else {
                HANDLE_DOT_SIZE
            }) * z)
                .max(3.0);
            let inner_sz = ((if is_snap_target {
                HANDLE_INNER_SNAP_SIZE
            } else {
                HANDLE_INNER_SIZE
            }) * z)
                .max(1.2);
            let hit_sz = (HANDLE_HIT_WORLD * z).max(16.0).max(dot_sz + 6.0);
            let inner_col = alpha_over(panel_bg, panel_bg);

            let (st_h, sc_h, k_h) = (store.clone(), scope.to_owned(), graph_key.to_owned());
            let doc_h = Rc::clone(doc);
            let nid_h = node.id.clone();
            let pid_h = port.id.clone();
            let val_h = validator.cloned();
            let cb_h = on_change.cloned();
            let end_h = on_connect_end.cloned();
            let ma_h = mark_active.clone();

            let handle_drag = DragHandler::from_erased(move |mut sa, d: &mut Drag, tx| {
                if locked || !node_connectable {
                    return;
                }
                if d.cancelled() {
                    st_h.update(&sc_h, &k_h, NodeGraphUiState::default, |u| {
                        u.connection_drag = None;
                    });
                    return;
                }
                let ui_now = st_h
                    .get::<NodeGraphUiState>(&sc_h, &k_h)
                    .unwrap_or_default();
                let wp = d.window_point();
                let mut eff_vp = ui_now.viewport;
                let cursor_pt = if wp[0] != 0.0 || wp[1] != 0.0 {
                    [wp[0] - ui_now.canvas_origin.0, wp[1] - ui_now.canvas_origin.1]
                } else {
                    [sp[0] + d.dx, sp[1] + d.dy]
                };

                match d.phase {
                    Phase::Down => {
                        ma_h();
                        let reconnect_edge = if dir == PortDirection::Input {
                            doc_h
                                .edges
                                .iter()
                                .find(|e| e.to_node == nid_h && e.to_port == pid_h)
                                .cloned()
                        } else {
                            None
                        };
                        let (an, ap, aside, adir, atype, start_sc, rec_id) =
                            if let Some(ed) = reconnect_edge {
                                if let Some(src_n) =
                                    doc_h.nodes.iter().find(|n| n.id == ed.from_node)
                                    && let Some((w0, sd, dr, ty)) =
                                        src_n.port_world_pos_with_side(&ed.from_port)
                                {
                                    (
                                        ed.from_node,
                                        ed.from_port,
                                        sd,
                                        dr,
                                        ty,
                                        vp.world_to_screen(w0),
                                        Some(ed.id),
                                    )
                                } else {
                                    (nid_h.clone(), pid_h.clone(), side, dir, dtype, sp, None)
                                }
                            } else {
                                (nid_h.clone(), pid_h.clone(), side, dir, dtype, sp, None)
                            };
                        st_h.update(&sc_h, &k_h, NodeGraphUiState::default, |u| {
                            u.quick_add_menu = None;
                            u.connection_drag = Some(ConnectionDragState {
                                anchor_node: an,
                                anchor_port: ap,
                                anchor_side: aside,
                                anchor_dir: adir,
                                anchor_type: atype,
                                start_screen: start_sc,
                                cursor_screen: cursor_pt,
                                snapped_target: None,
                                reconnect_edge_id: rec_id,
                            });
                        });
                    }
                    Phase::Move => {
                        if auto_pan_on_connect {
                            let [apx, apy] = compute_auto_pan_delta(cursor_pt, ui_now.canvas_size);
                            if apx.abs() > 0.01 || apy.abs() > 0.01 {
                                eff_vp.pan_x += apx;
                                eff_vp.pan_y += apy;
                                tx.drag_repeat_after(Duration::from_millis(16));
                            }
                        }
                        st_h.update(&sc_h, &k_h, NodeGraphUiState::default, |u| {
                            u.viewport = eff_vp;
                            if let Some(cd) = &mut u.connection_drag {
                                if let Some(src_n) =
                                    doc_h.nodes.iter().find(|n| n.id == cd.anchor_node)
                                    && let Some((w0, _, _, _)) =
                                        src_n.port_world_pos_with_side(&cd.anchor_port)
                                {
                                    cd.start_screen = eff_vp.world_to_screen(w0);
                                }
                                cd.cursor_screen = cursor_pt;
                                cd.snapped_target =
                                    find_snap_target(&doc_h, eff_vp, cursor_pt, cd, val_h.as_ref());
                            }
                        });
                    }
                    Phase::Up => {
                        let cd_opt = st_h
                            .get::<NodeGraphUiState>(&sc_h, &k_h)
                            .and_then(|u| u.connection_drag.clone());
                        let mut committed: Option<(GraphDocument, String)> = None;
                        let mut open_quick_add: Option<QuickAddMenuState> = None;
                        if let Some(cd) = cd_opt {
                            if let Some((tn, tp, _, _, true)) =
                                find_snap_target(&doc_h, eff_vp, cursor_pt, &cd, val_h.as_ref())
                            {
                                let (fn_n, fp_p, dest_n, dest_p, dt) =
                                    if cd.anchor_dir == PortDirection::Output {
                                        (
                                            cd.anchor_node.clone(),
                                            cd.anchor_port.clone(),
                                            tn,
                                            tp,
                                            cd.anchor_type,
                                        )
                                    } else {
                                        (
                                            tn,
                                            tp,
                                            cd.anchor_node.clone(),
                                            cd.anchor_port.clone(),
                                            cd.anchor_type,
                                        )
                                    };
                                let mut next = (*doc_h).clone();
                                if let Some(rec_id) = cd.reconnect_edge_id {
                                    if let Some(ed) = next.edges.iter_mut().find(|e| e.id == rec_id) {
                                        ed.from_node = fn_n;
                                        ed.from_port = fp_p;
                                        ed.to_node = dest_n;
                                        ed.to_port = dest_p;
                                        committed = Some((next, rec_id));
                                    }
                                } else {
                                    let mut seq = 1usize;
                                    st_h.update(&sc_h, &k_h, NodeGraphUiState::default, |u| {
                                        seq = u.next_node_seq;
                                        u.next_node_seq += 1;
                                    });
                                    let new_eid = format!("edge-{seq}");
                                    next.edges.push(GraphEdge {
                                        id: new_eid.clone(),
                                        from_node: fn_n,
                                        from_port: fp_p,
                                        to_node: dest_n,
                                        to_port: dest_p,
                                        label: dt.label().to_lowercase(),
                                        data_type: dt,
                                        marker_end: MarkerType::ArrowClosed,
                                        ..GraphEdge::default()
                                    });
                                    committed = Some((next, new_eid));
                                }
                            } else if cd.reconnect_edge_id.is_none()
                                && (cursor_pt[0] - sp[0]).hypot(cursor_pt[1] - sp[1]) > 18.0
                                && find_snap_target(&doc_h, eff_vp, cursor_pt, &cd, val_h.as_ref())
                                    .is_none()
                            {
                                let over_std_node = doc_h.nodes.iter().any(|n| {
                                    if n.is_group() || doc_h.is_node_effectively_hidden(&n.id) {
                                        return false;
                                    }
                                    let [nx, ny, nw, nh] = n.rect_world();
                                    let p0 = eff_vp.world_to_screen([nx, ny]);
                                    let p1 = eff_vp.world_to_screen([nx + nw, ny + nh]);
                                    cursor_pt[0] >= p0[0]
                                        && cursor_pt[0] <= p1[0]
                                        && cursor_pt[1] >= p0[1]
                                        && cursor_pt[1] <= p1[1]
                                });
                                if !over_std_node {
                                    let drop_world = eff_vp.screen_to_world(cursor_pt);
                                    if let Some(f) = &end_h {
                                        f(
                                            sa.reborrow(),
                                            ConnectEndEvent {
                                                anchor_node: cd.anchor_node.clone(),
                                                anchor_port: cd.anchor_port.clone(),
                                                anchor_dir: cd.anchor_dir,
                                                anchor_type: cd.anchor_type,
                                                drop_screen: cursor_pt,
                                                drop_world,
                                            },
                                            tx,
                                        );
                                    }
                                    if quick_add_on_wire_drop {
                                        open_quick_add = Some(QuickAddMenuState {
                                            screen_pos: cursor_pt,
                                            world_pos: drop_world,
                                            anchor_node: cd.anchor_node,
                                            anchor_port: cd.anchor_port,
                                            anchor_dir: cd.anchor_dir,
                                            anchor_type: cd.anchor_type,
                                        });
                                    }
                                }
                            }
                        }
                        st_h.update(&sc_h, &k_h, NodeGraphUiState::default, |u| {
                            u.connection_drag = None;
                            if let Some((ref next, ref eid)) = committed {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(Rc::clone(&doc_h), prev_sel);
                                if !is_ctrl {
                                    u.doc = Some(Rc::new(next.clone()));
                                }
                                u.selection = GraphSelection::Edge(eid.clone());
                            } else if let Some(menu) = open_quick_add {
                                u.quick_add_menu = Some(menu);
                            }
                        });
                        if let (Some((next, _)), Some(f)) = (committed, &cb_h) {
                            f(sa, next, tx);
                        }
                    }
                }
            });

            let mut handle_el = el()
                .key(format!("{graph_key}/handle-{}-{}", node.id, port.id))
                .role("button")
                .label(format!("Handle {} {}", node.title, port.label))
                .pin(
                    Some(sp[0] - hit_sz * 0.5),
                    Some(sp[1] - hit_sz * 0.5),
                    None,
                    None,
                )
                .size(hit_sz, hit_sz)
                .cursor(if locked || !node_connectable {
                    Cursor::NotAllowed
                } else {
                    Cursor::Crosshair
                })
                .hover_scale(1.25)
                .center()
                .on_drag_handler(handle_drag);
            let mut dot_el = el()
                .key(format!("{graph_key}/handle-dot-{}-{}", node.id, port.id))
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .size(dot_sz, dot_sz)
                .radius(dot_sz * 0.5)
                .fill(outer_col)
                .center()
                .child(
                    el().size(inner_sz, inner_sz)
                        .radius(inner_sz * 0.5)
                        .fill(inner_col),
                );
            if floating_mode && conn_drag.is_none() && !is_snap_target {
                handle_el = handle_el.hover_group();
                dot_el = dot_el.opacity(0.24).group_opacity(0.24, 1.0);
            }
            out.push(handle_el.child(dot_el));
        }
    }
    out
}

/// Builds draggable start/end reconnect handles for a single selected edge.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_edge_reconnect_handles(
    graph_key: &str,
    doc: &Rc<GraphDocument>,
    edge_geoms: &[EdgeGeomEntry],
    selection: &GraphSelection,
    vp: GraphViewport,
    locked: bool,
    is_ctrl: bool,
    validator: Option<&ConnectionValidatorFn>,
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
) -> Vec<El> {
    let mut out = Vec::new();
    if locked {
        return out;
    }
    let Some(sel_eid) = selection.single_edge() else {
        return out;
    };
    let Some(entry) = edge_geoms.iter().find(|e| e.edge.id == sel_eid) else {
        return out;
    };
    for (is_end, pt) in [(false, entry.p0), (true, entry.p1)] {
        let (st_re, sc_re, k_re) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let doc_re = Rc::clone(doc);
        let edge_re = entry.edge.clone();
        let val_re = validator.cloned();
        let cb_re = on_change.cloned();
        let anchor_pt = if is_end { entry.p0 } else { entry.p1 };
        let suffix = if is_end { "end" } else { "start" };
        let rec_drag = DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            if d.cancelled() {
                st_re.update(&sc_re, &k_re, NodeGraphUiState::default, |u| {
                    u.connection_drag = None;
                });
                return;
            }
            let cursor_pt = [pt[0] + d.dx, pt[1] + d.dy];
            match d.phase {
                Phase::Down => {
                    let (an, ap, adir) = if is_end {
                        (
                            edge_re.from_node.clone(),
                            edge_re.from_port.clone(),
                            PortDirection::Output,
                        )
                    } else {
                        (
                            edge_re.to_node.clone(),
                            edge_re.to_port.clone(),
                            PortDirection::Input,
                        )
                    };
                    let aside = doc_re
                        .nodes
                        .iter()
                        .find(|n| n.id == an)
                        .and_then(|n| n.port_world_pos_with_side(&ap))
                        .map_or(HandlePosition::Right, |(_, s, _, _)| s);
                    st_re.update(&sc_re, &k_re, NodeGraphUiState::default, |u| {
                        u.connection_drag = Some(ConnectionDragState {
                            anchor_node: an,
                            anchor_port: ap,
                            anchor_side: aside,
                            anchor_dir: adir,
                            anchor_type: edge_re.data_type,
                            start_screen: anchor_pt,
                            cursor_screen: cursor_pt,
                            snapped_target: None,
                            reconnect_edge_id: Some(edge_re.id.clone()),
                        });
                    });
                }
                Phase::Move => {
                    st_re.update(&sc_re, &k_re, NodeGraphUiState::default, |u| {
                        if let Some(cd) = &mut u.connection_drag {
                            cd.cursor_screen = cursor_pt;
                            cd.snapped_target =
                                find_snap_target(&doc_re, vp, cursor_pt, cd, val_re.as_ref());
                        }
                    });
                }
                Phase::Up => {
                    let cd_opt = st_re
                        .get::<NodeGraphUiState>(&sc_re, &k_re)
                        .and_then(|u| u.connection_drag.clone());
                    let mut next_opt = None;
                    if let Some(cd) = cd_opt
                        && let Some((tn, tp, _, _, true)) =
                            find_snap_target(&doc_re, vp, cursor_pt, &cd, val_re.as_ref())
                    {
                        let mut next = (*doc_re).clone();
                        if let Some(ed) = next.edges.iter_mut().find(|e| e.id == edge_re.id) {
                            let same = if is_end {
                                ed.to_node == tn && ed.to_port == tp
                            } else {
                                ed.from_node == tn && ed.from_port == tp
                            };
                            if !same {
                                if is_end {
                                    ed.to_node = tn;
                                    ed.to_port = tp;
                                } else {
                                    ed.from_node = tn;
                                    ed.from_port = tp;
                                }
                                next_opt = Some(next);
                            }
                        }
                    }
                    st_re.update(&sc_re, &k_re, NodeGraphUiState::default, |u| {
                        u.connection_drag = None;
                        if let Some(ref next) = next_opt {
                            let prev_sel = u.selection.clone();
                            u.history.push_rc_with_selection(Rc::clone(&doc_re), prev_sel);
                            if !is_ctrl {
                                u.doc = Some(Rc::new(next.clone()));
                            }
                        }
                    });
                    if let (Some(next), Some(f)) = (next_opt, &cb_re) {
                        f(sa, next, tx);
                    }
                }
            }
        });
        let z = vp.zoom.clamp(0.25, 2.5);
        let dot_sz = (12.0 * z).max(5.0);
        let inner_sz = (6.0 * z).max(2.4);
        let hit_sz = (18.0 * z).max(HANDLE_HIT_MIN_PX).max(dot_sz + 4.0);
        out.push(
            el().key(format!("{graph_key}/edge-{suffix}-{}", entry.edge.id))
                .role("button")
                .label(format!("Reconnect edge {} {suffix}", entry.edge.id))
                .pin(
                    Some(pt[0] - hit_sz * 0.5),
                    Some(pt[1] - hit_sz * 0.5),
                    None,
                    None,
                )
                .size(hit_sz, hit_sz)
                .cursor(Cursor::Crosshair)
                .center()
                .on_drag_handler(rec_drag)
                .child(
                    el().size(dot_sz, dot_sz)
                        .radius(dot_sz * 0.5)
                        .fill(entry.color)
                        .center()
                        .child(
                            el().size(inner_sz, inner_sz)
                                .radius(inner_sz * 0.5)
                                .fill(Color::WHITE),
                        ),
                ),
        );
    }
    out
}

/// Builds draggable waypoint control handles for a single selected edge (double-click to remove).
/// When an edge has zero waypoints, displays one subtle bend handle at `t = 0.28` that creates a
/// waypoint on drag.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_edge_waypoint_handles(
    graph_key: &str,
    doc: &Rc<GraphDocument>,
    edge_geoms: &[EdgeGeomEntry],
    selection: &GraphSelection,
    vp: GraphViewport,
    locked: bool,
    is_ctrl: bool,
    dragging_bend: bool,
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
) -> Vec<El> {
    let mut out = Vec::new();
    if locked {
        return out;
    }
    let Some(sel_eid) = selection.single_edge() else {
        return out;
    };
    let Some(entry) = edge_geoms.iter().find(|e| e.edge.id == sel_eid) else {
        return out;
    };
    let z = vp.zoom.clamp(0.25, 2.5);
    let dot_sz = (10.0 * z).clamp(6.0, 14.0);
    let hit_sz = (16.0 * z).max(HANDLE_HIT_MIN_PX);

    // Keep the bend-creator handle mounted while dragging it so adding a waypoint never triggers
    // an unmount-cancellation mid-gesture.
    if entry.edge.waypoints.is_empty() || dragging_bend {
        let (bend_pt, _) = sample_polyline_at(&entry.geom.points, 0.28);
        let start_w = vp.screen_to_world(bend_pt);
        let (st_b, sc_b, k_b) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let doc_b = Rc::clone(doc);
        let eid_b = entry.edge.id.clone();
        let cb_b = on_change.cloned();
        let bend_drag = DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            if d.cancelled() {
                let prev_opt = st_b
                    .get::<NodeGraphUiState>(&sc_b, &k_b)
                    .and_then(|u| u.waypoint_start_doc.clone());
                st_b.update(&sc_b, &k_b, NodeGraphUiState::default, |u| {
                    u.waypoint_start_doc = None;
                    u.dragging_bend = false;
                    if let Some(prev) = &prev_opt
                        && !is_ctrl
                    {
                        u.doc = Some(Rc::clone(prev));
                    }
                });
                if let (Some(prev), Some(f)) = (prev_opt, &cb_b) {
                    f(sa, (*prev).clone(), tx);
                }
                return;
            }
            match d.phase {
                Phase::Down => {
                    st_b.update(&sc_b, &k_b, NodeGraphUiState::default, |u| {
                        u.waypoint_start_doc = Some(Rc::clone(&doc_b));
                        u.dragging_bend = true;
                    });
                }
                Phase::Move | Phase::Up => {
                    let prev = st_b
                        .get::<NodeGraphUiState>(&sc_b, &k_b)
                        .and_then(|u| u.waypoint_start_doc.clone())
                        .unwrap_or_else(|| Rc::clone(&doc_b));
                    let wx = snap_to_grid(start_w[0] + d.dx / vp.zoom.max(0.25), vp.snap_grid, vp.grid_size);
                    let wy = snap_to_grid(start_w[1] + d.dy / vp.zoom.max(0.25), vp.snap_grid, vp.grid_size);
                    let mut next = (*prev).clone();
                    if let Some(ed) = next.edges.iter_mut().find(|e| e.id == eid_b)
                        && (d.dx.abs() > 2.0 || d.dy.abs() > 2.0 || !ed.waypoints.is_empty())
                    {
                        ed.waypoints = vec![[wx, wy]];
                    }
                    let next_rc = Rc::new(next.clone());
                    st_b.update(&sc_b, &k_b, NodeGraphUiState::default, |u| {
                        if !is_ctrl {
                            u.doc = Some(next_rc);
                        }
                        if d.phase == Phase::Up {
                            if next != *prev {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(prev, prev_sel);
                            }
                            u.waypoint_start_doc = None;
                            u.dragging_bend = false;
                        }
                    });
                    if let Some(f) = &cb_b {
                        f(sa, next, tx);
                    }
                }
            }
        });
        out.push(
            el().key(format!("{graph_key}/edge-bend-{}", entry.edge.id))
                .role("button")
                .label(format!("Add waypoint on {}", entry.edge.id))
                .pin(
                    Some(bend_pt[0] - hit_sz * 0.5),
                    Some(bend_pt[1] - hit_sz * 0.5),
                    None,
                    None,
                )
                .size(hit_sz, hit_sz)
                .cursor(Cursor::Move)
                .center()
                .on_drag_handler(bend_drag)
                .child(
                    el().size(dot_sz * 0.85, dot_sz * 0.85)
                        .radius(dot_sz * 0.45)
                        .fill(Color::WHITE)
                        .border((1.5 * z).max(1.0), entry.color),
                ),
        );
    }

    for (wi, &wp_w) in entry.edge.waypoints.iter().enumerate() {
        let wp_sc = vp.world_to_screen(wp_w);
        let (st_w, sc_w, k_w) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let doc_w = Rc::clone(doc);
        let eid_w = entry.edge.id.clone();
        let cb_w = on_change.cloned();

        let (st_d, sc_d, k_d) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let doc_d = Rc::clone(doc);
        let eid_d = entry.edge.id.clone();
        let cb_d = on_change.cloned();

        let wp_drag = DragHandler::from_erased(move |sa, d: &mut Drag, tx| {
            if d.cancelled() {
                let prev_opt = st_w
                    .get::<NodeGraphUiState>(&sc_w, &k_w)
                    .and_then(|u| u.waypoint_start_doc.clone());
                st_w.update(&sc_w, &k_w, NodeGraphUiState::default, |u| {
                    u.waypoint_start_doc = None;
                    if let Some(prev) = &prev_opt
                        && !is_ctrl
                    {
                        u.doc = Some(Rc::clone(prev));
                    }
                });
                if let (Some(prev), Some(f)) = (prev_opt, &cb_w) {
                    f(sa, (*prev).clone(), tx);
                }
                return;
            }
            match d.phase {
                Phase::Down => {
                    st_w.update(&sc_w, &k_w, NodeGraphUiState::default, |u| {
                        u.waypoint_start_doc = Some(Rc::clone(&doc_w));
                    });
                }
                Phase::Move | Phase::Up => {
                    if d.dx.abs() <= 1.5 && d.dy.abs() <= 1.5 {
                        if d.phase == Phase::Up {
                            st_w.update(&sc_w, &k_w, NodeGraphUiState::default, |u| {
                                u.waypoint_start_doc = None;
                            });
                        }
                        return;
                    }
                    let prev = st_w
                        .get::<NodeGraphUiState>(&sc_w, &k_w)
                        .and_then(|u| u.waypoint_start_doc.clone())
                        .unwrap_or_else(|| Rc::clone(&doc_w));
                    let wx = snap_to_grid(wp_w[0] + d.dx / vp.zoom.max(0.25), vp.snap_grid, vp.grid_size);
                    let wy = snap_to_grid(wp_w[1] + d.dy / vp.zoom.max(0.25), vp.snap_grid, vp.grid_size);
                    let mut next = (*prev).clone();
                    if let Some(ed) = next.edges.iter_mut().find(|e| e.id == eid_w)
                        && wi < ed.waypoints.len()
                    {
                        ed.waypoints[wi] = [wx, wy];
                    }
                    let next_rc = Rc::new(next.clone());
                    st_w.update(&sc_w, &k_w, NodeGraphUiState::default, |u| {
                        if !is_ctrl {
                            u.doc = Some(next_rc);
                        }
                        if d.phase == Phase::Up {
                            if next != *prev {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(prev, prev_sel);
                            }
                            u.waypoint_start_doc = None;
                        }
                    });
                    if let Some(f) = &cb_w {
                        f(sa, next, tx);
                    }
                }
            }
        });

        out.push(
            el().key(format!("{graph_key}/edge-wp-{}-{wi}", entry.edge.id))
                .role("button")
                .label(format!("Waypoint {wi} on {}", entry.edge.id))
                .pin(
                    Some(wp_sc[0] - hit_sz * 0.5),
                    Some(wp_sc[1] - hit_sz * 0.5),
                    None,
                    None,
                )
                .size(hit_sz, hit_sz)
                .cursor(Cursor::Move)
                .center()
                .on_drag_handler(wp_drag)
                .on_double_press(TxHandler::from_erased(move |sa, tx| {
                    let mut next = (*doc_d).clone();
                    if let Some(ed) = next.edges.iter_mut().find(|e| e.id == eid_d)
                        && wi < ed.waypoints.len()
                    {
                        ed.waypoints.remove(wi);
                    }
                    let next_rc = Rc::new(next.clone());
                    st_d.update(&sc_d, &k_d, NodeGraphUiState::default, |u| {
                        let prev_sel = u.selection.clone();
                        u.history.push_rc_with_selection(Rc::clone(&doc_d), prev_sel);
                        if !is_ctrl {
                            u.doc = Some(next_rc);
                        }
                    });
                    if let Some(f) = &cb_d {
                        f(sa, next, tx);
                    }
                }))
                .child(
                    el().size(dot_sz, dot_sz)
                        .radius(dot_sz * 0.5)
                        .fill(entry.color)
                        .border((1.5 * z).max(1.0), Color::WHITE),
                ),
        );
    }
    out
}

fn rect_overlap_area(a: [f32; 4], b: [f32; 4]) -> f32 {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    (x1 - x0).max(0.0) * (y1 - y0).max(0.0)
}

/// Precomputes stable collision-avoided screen rects for every rendered edge label capsule so
/// hovering an edge elevates it cleanly without causing any sibling capsule to jump.
pub(crate) fn compute_edge_capsule_rects(
    cw: f32,
    ch: f32,
    doc: &GraphDocument,
    vp: GraphViewport,
    edge_geoms: &[EdgeGeomEntry],
    locked: bool,
) -> Vec<[f32; 4]> {
    let z = vp.zoom.clamp(0.25, 2.5);
    let cap_h = EDGE_CAPSULE_H * z;
    let obs_pad = 6.0 * z;
    let pill_pad = 4.0 * z;
    let inflate_rect = |r: [f32; 4], pad: f32| -> [f32; 4] {
        [r[0] - pad, r[1] - pad, r[2] + pad * 2.0, r[3] + pad * 2.0]
    };
    let node_obstacles: Vec<[f32; 4]> = doc
        .nodes
        .iter()
        .filter(|n| !n.is_group() && !doc.is_node_effectively_hidden(&n.id))
        .map(|n| {
            let [nx, ny, nw, nh] = n.rect_world();
            let p0 = vp.world_to_screen([nx, ny]);
            let p1 = vp.world_to_screen([nx + nw, ny + nh]);
            [
                p0[0] - obs_pad,
                p0[1] - obs_pad,
                (p1[0] - p0[0]) + obs_pad * 2.0,
                (p1[1] - p0[1]) + obs_pad * 2.0,
            ]
        })
        .collect();
    let mut placed_rects: Vec<[f32; 4]> = Vec::with_capacity(edge_geoms.len());
    for entry in edge_geoms {
        let txt = if entry.edge.label.is_empty() {
            "→"
        } else {
            entry.edge.label.as_str()
        };
        let w_est_world = if entry.is_selected && !locked {
            116.0
        } else {
            (txt.chars().count() as f32 * 6.0 + 14.0).clamp(32.0, 82.0)
        };
        let w_est = w_est_world * z;
        let label_in_view = entry.geom.label_pos[0] >= 0.0
            && entry.geom.label_pos[0] <= cw
            && entry.geom.label_pos[1] >= 0.0
            && entry.geom.label_pos[1] <= ch;
        let make_rect = |cx: f32, cy: f32| -> [f32; 4] {
            [cx - w_est * 0.5, cy - cap_h * 0.5, w_est, cap_h]
        };

        let mut best_rect = make_rect(entry.geom.label_pos[0], entry.geom.label_pos[1]);
        if label_in_view {
            let mut best_score = f32::INFINITY;
            let fracs = [0.5_f32, 0.42, 0.58, 0.34, 0.66];
            let normals = [0.0_f32, 16.0 * z, -16.0 * z, 26.0 * z, -26.0 * z];
            'search: for &n_off in &normals {
                for &frac in &fracs {
                    let (pt, tan) = if (frac - 0.5).abs() < 1e-4 && n_off == 0.0 {
                        (
                            entry.geom.label_pos,
                            sample_polyline_at(&entry.geom.points, 0.5).1,
                        )
                    } else {
                        sample_polyline_at(&entry.geom.points, frac)
                    };
                    let nx = -tan[1];
                    let ny = tan[0];
                    let cand = make_rect(pt[0] + nx * n_off, pt[1] + ny * n_off);
                    let hits_node = node_obstacles
                        .iter()
                        .map(|&r| rect_overlap_area(cand, r))
                        .sum::<f32>();
                    let hits_pill = placed_rects
                        .iter()
                        .map(|&r| rect_overlap_area(cand, inflate_rect(r, pill_pad)))
                        .sum::<f32>();
                    let oob_pen = ((4.0 - cand[0]).max(0.0)
                        + (cand[0] + cand[2] - (cw - 4.0)).max(0.0)
                        + (4.0 - cand[1]).max(0.0)
                        + (cand[1] + cand[3] - (ch - 4.0)).max(0.0))
                        * cap_h
                        * 2.0;
                    let total = hits_node + hits_pill * 1.2 + oob_pen;
                    if total < best_score {
                        best_score = total;
                        best_rect = cand;
                    }
                    if hits_node <= 0.1
                        && oob_pen <= 0.1
                        && !placed_rects
                            .iter()
                            .any(|&r| rects_intersect(cand, inflate_rect(r, pill_pad)))
                    {
                        best_rect = cand;
                        break 'search;
                    }
                }
            }
        }
        placed_rects.push(best_rect);
    }
    placed_rects
}

#[allow(clippy::too_many_arguments)]
fn build_inline_edge_input(
    cx: &UiCtx,
    graph_key: &str,
    edge_id: &str,
    draft: &TextEdit,
    doc: &Rc<GraphDocument>,
    z: f32,
    is_ctrl: bool,
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
) -> El {
    let seed = draft.clone();
    let commit = {
        let (st, sc, k, d_base, cb, eid) = (
            store.clone(),
            scope.to_owned(),
            graph_key.to_owned(),
            Rc::clone(doc),
            on_change.cloned(),
            edge_id.to_owned(),
        );
        Rc::new(move |sa: rune::StateAccess<'_>, tx: &mut rune::Tx| {
            let new_lbl = st
                .get::<NodeGraphUiState>(&sc, &k)
                .and_then(|u| u.inline_edit.as_ref().map(|ie| ie.draft.text.trim().to_owned()));
            let mut next_opt = None;
            if let Some(lbl) = new_lbl {
                let mut next = (*d_base).clone();
                if let Some(ed) = next.edges.iter_mut().find(|x| x.id == eid)
                    && ed.label != lbl
                {
                    ed.label = lbl;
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
    let (st_k, sc_k, k_k) = (store.clone(), scope.to_owned(), graph_key.to_owned());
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
        cx,
        format!("{graph_key}/inline-edit-input"),
        "Rename edge".into(),
        draft,
        TextStyle::new(scale_font(EDGE_CAPSULE_FONT, z), 600.0)
            .mono()
            .lh(scale_lh(EDGE_CAPSULE_LH, z)),
        None,
        false,
        false,
    )
    .on_input_key_handler(key_h)
    .on_focus_lost_handler(TxHandler::from_erased(move |sa, tx| {
        commit(sa, tx);
    }));
    flow_nodrag(
        build_inline_chrome(
            cx,
            InlineChromeSpec {
                key: format!("{graph_key}/inline-edit-chrome"),
                height: (EDGE_CAPSULE_H * z).max(18.0),
                disabled: false,
                read_only: false,
                status: None,
                focused: Some(true),
            },
            field,
        )
        .w((84.0 * z).max(64.0)),
    )
}

/// Builds interactive midpoint `EdgeLabelRenderer` floating capsules.
/// - Layer 4 (`filter_elevated == false`): `!is_selected && !is_hovered`
/// - Layer 8 (`filter_elevated == true`): `is_selected || is_hovered` (only `is_selected` expands `⌘ / ~ / ×`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_edge_label_capsules(
    graph_key: &str,
    cx: &UiCtx,
    rec: Color,
    doc: &Rc<GraphDocument>,
    vp: GraphViewport,
    edge_geoms: &[EdgeGeomEntry],
    capsule_rects: &[[f32; 4]],
    hovered_edge_id: Option<&str>,
    default_edge_type: EdgeType,
    locked: bool,
    is_ctrl: bool,
    inline_edit: Option<&InlineEditState>,
    edge_renderers: &HashMap<String, EdgeRendererFn>,
    only_render_visible: bool,
    vis_screen: [f32; 4],
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
    mark_active: &(impl Fn() + Clone + 'static),
    filter_elevated: bool,
) -> Vec<El> {
    let theme = cx.theme();
    let dark = theme.dark;
    let z = vp.zoom.clamp(0.25, 2.5);
    let cap_h = EDGE_CAPSULE_H * z;
    let cap_px = EDGE_CAPSULE_PAD_X * z;
    let cap_gap = EDGE_CAPSULE_GAP * z;
    let cap_radius = EDGE_CAPSULE_RADIUS * z;
    let cap_border = (1.0 * z).max(0.75);
    let elevated = Color {
        a: 1.0,
        ..theme.color_bg_elevated
    };
    let mut out = Vec::with_capacity(edge_geoms.len());

    for (idx, entry) in edge_geoms.iter().enumerate() {
        let is_hovered = hovered_edge_id == Some(entry.edge.id.as_str());
        let is_elevated = entry.is_selected || is_hovered;
        if is_elevated != filter_elevated {
            continue;
        }
        let best_rect = capsule_rects[idx];
        if only_render_visible && !is_elevated && !rects_intersect(best_rect, vis_screen) {
            continue;
        }

        let is_editing = inline_edit
            .is_some_and(|ie| matches!(&ie.target, InlineEditTarget::EdgeLabel(id) if id == &entry.edge.id));
        let pill_bg = Color {
            a: 1.0,
            ..alpha_over(
                if entry.is_selected {
                    entry.color.alpha(if dark { 0.24 } else { 0.14 })
                } else if is_hovered {
                    entry.color.alpha(if dark { 0.18 } else { 0.10 })
                } else {
                    elevated
                },
                elevated,
            )
        };
        let pill_fg = ensure_aa(
            if entry.is_selected || is_hovered {
                entry.color
            } else {
                theme.color_text_secondary
            },
            pill_bg,
            dark,
        );
        let (st_e, sc_e, k_e) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let (st_es, sc_es, k_es) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let (st_ec, sc_ec, k_ec) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let (st_dbl, sc_dbl, k_dbl) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let eid_p = entry.edge.id.clone();
        let eid_shift = entry.edge.id.clone();
        let eid_ctrl = entry.edge.id.clone();
        let eid_dbl = entry.edge.id.clone();
        let lbl_dbl = entry.edge.label.clone();
        let ma_e = mark_active.clone();
        let txt = if entry.edge.label.is_empty() {
            "→".to_owned()
        } else {
            entry.edge.label.clone()
        };

        let custom_body = entry
            .edge
            .edge_renderer_type
            .as_deref()
            .and_then(|t| edge_renderers.get(t))
            .map(|renderer| {
                renderer(&EdgeRenderContext {
                    graph_key,
                    edge: &entry.edge,
                    color: entry.color,
                    zoom: z,
                    selected: entry.is_selected,
                    hovered: is_hovered,
                    locked,
                    dark,
                    theme,
                    cx,
                    store,
                    scope,
                })
            });

        let mut capsule = row()
            .key(format!("{graph_key}/edge-{}", entry.edge.id))
            .role("button")
            .label(format!("Edge {txt}"))
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .pin(Some(best_rect[0]), Some(best_rect[1]), None, None)
            .px(cap_px)
            .h(cap_h)
            .gap(cap_gap)
            .radius(cap_radius)
            .fill(pill_bg)
            .border(
                cap_border,
                if entry.is_selected || is_hovered {
                    entry.color
                } else {
                    theme.color_border
                },
            )
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center_y()
            .on_press(TxHandler::from_erased(move |_, _| {
                ma_e();
                st_e.update(&sc_e, &k_e, NodeGraphUiState::default, |u| {
                    u.selection = GraphSelection::Edge(eid_p.clone());
                });
            }))
            .on_press_with(
                Mods::SHIFT,
                TxHandler::from_erased(move |_, _| {
                    st_es.update(&sc_es, &k_es, NodeGraphUiState::default, |u| {
                        u.selection.toggle_edge(&eid_shift);
                    });
                }),
            )
            .on_press_with(
                Mods::CTRL,
                TxHandler::from_erased(move |_, _| {
                    st_ec.update(&sc_ec, &k_ec, NodeGraphUiState::default, |u| {
                        u.selection.toggle_edge(&eid_ctrl);
                    });
                }),
            );

        if !locked {
            capsule = capsule.on_double_press(TxHandler::from_erased(move |_, tx| {
                st_dbl.update(&sc_dbl, &k_dbl, NodeGraphUiState::default, |u| {
                    u.inline_edit = Some(InlineEditState {
                        target: InlineEditTarget::EdgeLabel(eid_dbl.clone()),
                        draft: TextEdit::new(lbl_dbl.clone()),
                    });
                });
                tx.focus(format!("{k_dbl}/inline-edit-input"), false);
            }));
        }

        if is_editing && let Some(ie) = inline_edit {
            capsule = capsule.child(build_inline_edge_input(
                cx,
                graph_key,
                &entry.edge.id,
                &ie.draft,
                doc,
                z,
                is_ctrl,
                on_change,
                store,
                scope,
            ));
        } else if let Some(custom) = custom_body {
            capsule = capsule.child(custom);
        } else {
            capsule = capsule.child(
                text(txt)
                    .key(format!("{graph_key}/edge-lbl-{}", entry.edge.id))
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .font(
                        TextStyle::new(scale_font(EDGE_CAPSULE_FONT, z), 600.0)
                            .mono()
                            .lh(scale_lh(EDGE_CAPSULE_LH, z)),
                    )
                    .color(pill_fg),
            );
        }

        // Only `is_selected` expands `⌘ / ~ / ×`; hovered-only remains compact above `edges_fg_layer`.
        if entry.is_selected && !locked && !is_editing {
            let btn_h = EDGE_CAPSULE_BTN_H * z;
            let btn_px = 3.0 * z;
            let btn_r = 4.0 * z;
            let eff_t = entry.edge.edge_type.unwrap_or(default_edge_type);
            let (st_st, sc_st, k_st, doc_st, cb_st) = (
                store.clone(), scope.to_owned(), graph_key.to_owned(), Rc::clone(doc), on_change.cloned(),
            );
            let eid_st = entry.edge.id.clone();
            let (st_ea, sc_ea, k_ea, doc_ea, cb_ea) = (
                store.clone(), scope.to_owned(), graph_key.to_owned(), Rc::clone(doc), on_change.cloned(),
            );
            let eid_ea = entry.edge.id.clone();
            let (st_dx, sc_dx, k_dx, doc_dx, cb_dx) = (
                store.clone(), scope.to_owned(), graph_key.to_owned(), Rc::clone(doc), on_change.cloned(),
            );
            let eid_dx = entry.edge.id.clone();

            capsule = capsule
                .child(
                    el().key(format!("{graph_key}/edge-style-{}", entry.edge.id))
                        .role("button")
                        .label(format!("Cycle edge style {}", entry.edge.id))
                        .px(btn_px)
                        .h(btn_h)
                        .radius(btn_r)
                        .fill(rec)
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut next = (*doc_st).clone();
                            if let Some(ed) = next.edges.iter_mut().find(|x| x.id == eid_st) {
                                ed.edge_type = Some(eff_t.next_cycle());
                            }
                            let next_rc = Rc::new(next.clone());
                            st_st.update(&sc_st, &k_st, NodeGraphUiState::default, |u| {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(Rc::clone(&doc_st), prev_sel);
                                if !is_ctrl {
                                    u.doc = Some(next_rc);
                                }
                            });
                            if let Some(f) = &cb_st {
                                f(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::SWAP)
                                .size((9.0 * z).max(4.5))
                                .color(ensure_aa(theme.color_text, rec, dark))
                                .build(cx),
                        ),
                )
                .child(
                    el().key(format!("{graph_key}/edge-anim-{}", entry.edge.id))
                        .role("button")
                        .label(format!("Toggle edge animation {}", entry.edge.id))
                        .px(btn_px)
                        .h(btn_h)
                        .radius(btn_r)
                        .fill(if entry.edge.animated { theme.primary.bg } else { rec })
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut next = (*doc_ea).clone();
                            if let Some(ed) = next.edges.iter_mut().find(|x| x.id == eid_ea) {
                                ed.animated = !ed.animated;
                            }
                            let next_rc = Rc::new(next.clone());
                            st_ea.update(&sc_ea, &k_ea, NodeGraphUiState::default, |u| {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(Rc::clone(&doc_ea), prev_sel);
                                if !is_ctrl {
                                    u.doc = Some(next_rc);
                                }
                            });
                            if let Some(f) = &cb_ea {
                                f(sa, next, tx);
                            }
                        }))
                        .child(
                            text("~")
                                .font(TextStyle::new(scale_font(9.5, z), 700.0).lh(scale_lh(10.0, z)))
                                .color(ensure_aa(
                                    if entry.edge.animated { theme.primary.text } else { theme.color_text },
                                    if entry.edge.animated { theme.primary.bg } else { rec },
                                    dark,
                                )),
                        ),
                )
                .child(
                    el().key(format!("{graph_key}/edge-del-{}", entry.edge.id))
                        .role("button")
                        .label(format!("Delete edge {}", entry.edge.id))
                        .size(btn_h, btn_h)
                        .radius(btn_h * 0.5)
                        .fill(theme.error.bg)
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut next = (*doc_dx).clone();
                            next.edges.retain(|x| x.id != eid_dx);
                            let next_rc = Rc::new(next.clone());
                            st_dx.update(&sc_dx, &k_dx, NodeGraphUiState::default, |u| {
                                let prev_sel = u.selection.clone();
                                u.history.push_rc_with_selection(Rc::clone(&doc_dx), prev_sel);
                                if !is_ctrl {
                                    u.doc = Some(next_rc);
                                }
                                u.selection = GraphSelection::None;
                            });
                            if let Some(f) = &cb_dx {
                                f(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::CLOSE)
                                .size((8.0 * z).max(4.0))
                                .color(ensure_aa(theme.error.text, theme.error.bg, dark))
                                .build(cx),
                        ),
                );
        }
        out.push(apply_scaled_shadow(capsule, &theme.box_shadow_tertiary, z));
    }
    out
}

/// Builds the non-focus-stealing `key_layer_handler` for Undo/Redo, Copy/Paste/Duplicate,
/// Select All, Delete, Space temporary pan, Arrow nudge, F2 rename, Tab cycling, Ctrl+F search,
/// +/-/0 zoom, and Escape dismissal.
pub(crate) fn build_key_layer_handler(
    store: WidgetStore,
    scope: String,
    key: String,
    doc: Rc<GraphDocument>,
    is_ctrl: bool,
    on_change: Option<GraphDocumentChangeFn>,
    on_escape: Option<GraphEscapeFn>,
) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev: &KeyEvent, tx| {
        let active = store
            .get::<ActiveGraphRef>("", ACTIVE_GRAPH_KEY)
            .is_some_and(|a| a.scope == scope && a.key == key);
        if !active {
            return false;
        }
        let Some(cur_ui) = store.get::<NodeGraphUiState>(&scope, &key) else {
            return false;
        };
        let editing_text =
            cur_ui.inline_edit.is_some() || cur_ui.search_open || cur_ui.inspector_input_focused;
        if editing_text {
            if cur_ui.space_pan_held || cur_ui.node_space_panning {
                store.update(&scope, &key, NodeGraphUiState::default, |u| {
                    u.clear_space_pan();
                });
            }
            return false;
        }

        let is_primary_mod = ev.mods.ctrl || ev.mods.cmd;
        let matches_char = |ch_target: char| -> bool {
            ev.is_command(ch_target)
                || matches!(&ev.key, Key::Command(c) if c.to_ascii_lowercase() == ch_target)
                || matches!(&ev.key, Key::Text(s) if is_primary_mod && s.eq_ignore_ascii_case(&ch_target.to_string()))
        };

        // Space held => temporary grab/pan mode (even in Select Box mode)
        if matches!(&ev.key, Key::Text(s) if s == " " && !is_primary_mod && !ev.mods.alt) {
            if !cur_ui.space_pan_held {
                store.update(&scope, &key, NodeGraphUiState::default, |u| {
                    u.space_pan_held = true;
                });
            }
            return true;
        }

        let any_active_drag = cur_ui.connection_drag.is_some()
            || cur_ui.drag_start_doc.is_some()
            || cur_ui.resize_start_doc.is_some()
            || cur_ui.waypoint_start_doc.is_some()
            || cur_ui.pan_start.is_some();
        if (cur_ui.space_pan_held || cur_ui.node_space_panning)
            && !matches!(ev.key, Key::Modifier { .. })
        {
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                u.clear_space_pan();
            });
            if ev.key == Key::Escape && !any_active_drag {
                return true;
            }
        }

        // Ctrl+F => in-canvas node search
        if is_primary_mod && matches_char('f') {
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                u.clear_space_pan();
                u.search_open = true;
                u.search_active_idx = 0;
            });
            tx.focus(format!("{key}/search-input"), false);
            return true;
        }

        // Undo / Redo
        if is_primary_mod && matches_char('z') && !ev.mods.shift && !cur_ui.locked {
            let mut restored = None;
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let cur_sel = u.selection.clone();
                if let Some((prev, sel)) = u.history.undo_rc_with_selection(Rc::clone(&doc), cur_sel) {
                    if !is_ctrl {
                        u.doc = Some(Rc::clone(&prev));
                    }
                    u.selection = sel;
                    restored = Some(prev);
                }
            });
            if let (Some(next), Some(f)) = (restored, &on_change) {
                f(sa, (*next).clone(), tx);
            }
            return true;
        }
        if is_primary_mod
            && (matches_char('y') || (matches_char('z') && ev.mods.shift))
            && !cur_ui.locked
        {
            let mut restored = None;
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let cur_sel = u.selection.clone();
                if let Some((next, sel)) = u.history.redo_rc_with_selection(Rc::clone(&doc), cur_sel) {
                    if !is_ctrl {
                        u.doc = Some(Rc::clone(&next));
                    }
                    u.selection = sel;
                    restored = Some(next);
                }
            });
            if let (Some(next), Some(f)) = (restored, &on_change) {
                f(sa, (*next).clone(), tx);
            }
            return true;
        }

        // Ctrl+A => Select all selectable visible nodes & edges
        if is_primary_mod && matches_char('a') {
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let all_nodes: Vec<String> = doc
                    .nodes
                    .iter()
                    .filter(|n| n.selectable && !doc.is_node_effectively_hidden(&n.id))
                    .map(|n| n.id.clone())
                    .collect();
                let all_edges: Vec<String> = doc
                    .edges
                    .iter()
                    .filter(|e| {
                        !doc.is_node_effectively_hidden(&e.from_node)
                            && !doc.is_node_effectively_hidden(&e.to_node)
                    })
                    .map(|e| e.id.clone())
                    .collect();
                u.selection = GraphSelection::from_sets(all_nodes, all_edges);
            });
            return true;
        }

        // Ctrl+C / Ctrl+V => true graph clipboard
        if is_primary_mod && matches_char('c') {
            return copy_selection_to_clipboard(&store, &doc, &cur_ui.selection);
        }
        if is_primary_mod && matches_char('v') && !cur_ui.locked {
            let mut seq = cur_ui.next_node_seq;
            let Some((next, new_nodes, new_edges)) = paste_from_clipboard(
                &store,
                &doc,
                cur_ui.viewport,
                [cur_ui.canvas_size.0, cur_ui.canvas_size.1],
                &mut seq,
            ) else {
                return false;
            };
            let next_rc = Rc::new(next.clone());
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let prev_sel = u.selection.clone();
                u.history.push_rc_with_selection(Rc::clone(&doc), prev_sel);
                u.next_node_seq = seq;
                if !is_ctrl {
                    u.doc = Some(next_rc);
                }
                u.selection = GraphSelection::from_sets(new_nodes, new_edges);
            });
            if let Some(f) = &on_change {
                f(sa, next, tx);
            }
            return true;
        }

        // Ctrl+D => Duplicate selection
        if is_primary_mod && matches_char('d') && !cur_ui.locked {
            let sel_n = cur_ui.selection.selected_nodes();
            if sel_n.is_empty() {
                return false;
            }
            let mut seq = cur_ui.next_node_seq;
            let (next, new_ids) = duplicate_selection(
                &doc,
                &sel_n,
                cur_ui.viewport,
                [cur_ui.canvas_size.0, cur_ui.canvas_size.1],
                &mut seq,
            );
            let next_rc = Rc::new(next.clone());
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let prev_sel = u.selection.clone();
                u.history.push_rc_with_selection(Rc::clone(&doc), prev_sel);
                u.next_node_seq = seq;
                if !is_ctrl {
                    u.doc = Some(next_rc);
                }
                u.selection = GraphSelection::from_sets(new_ids, Vec::new());
            });
            if let Some(f) = &on_change {
                f(sa, next, tx);
            }
            return true;
        }

        // Arrow keys => nudge selected draggable nodes (Shift = 1px fine)
        if matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down)
            && !is_primary_mod
            && !cur_ui.locked
        {
            let sel_n: Vec<String> = cur_ui
                .selection
                .selected_nodes()
                .into_iter()
                .filter(|id| doc.nodes.iter().any(|n| &n.id == id && n.draggable))
                .collect();
            if sel_n.is_empty() {
                return false;
            }
            let step = if ev.mods.shift {
                1.0
            } else {
                cur_ui.viewport.grid_size.max(1.0)
            };
            let (dx, dy) = match ev.key {
                Key::Left => (-step, 0.0),
                Key::Right => (step, 0.0),
                Key::Up => (0.0, -step),
                Key::Down => (0.0, step),
                _ => (0.0, 0.0),
            };
            let moving = doc.descendant_node_ids(&sel_n);
            let mut next = (*doc).clone();
            for mid in &moving {
                let mut moved_copy = None;
                if let Some(n) = next.nodes.iter_mut().find(|n| &n.id == mid) {
                    n.x += dx;
                    n.y += dy;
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
            let next_rc = Rc::new(next.clone());
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                let prev_sel = u.selection.clone();
                u.history.push_rc_with_selection(Rc::clone(&doc), prev_sel);
                if !is_ctrl {
                    u.doc = Some(next_rc);
                }
            });
            if let Some(f) = &on_change {
                f(sa, next, tx);
            }
            return true;
        }

        // Zoom shortcuts: +, =, -, 0 (FitView)
        if !is_primary_mod && !ev.mods.alt && let Key::Text(s) = &ev.key {
            match s.as_str() {
                "+" | "=" => {
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        let c = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                        let z = u.viewport.zoom_at_screen_point(c, u.viewport.zoom * 1.15);
                        u.viewport = clamp_viewport_pan(&doc, u.canvas_size.0, u.canvas_size.1, z);
                    });
                    tx.instant();
                    return true;
                }
                "-" => {
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        let c = [u.canvas_size.0 * 0.5, u.canvas_size.1 * 0.5];
                        let z = u.viewport.zoom_at_screen_point(c, u.viewport.zoom / 1.15);
                        u.viewport = clamp_viewport_pan(&doc, u.canvas_size.0, u.canvas_size.1, z);
                    });
                    tx.instant();
                    return true;
                }
                "0" => {
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        let insets = compute_canvas_fit_insets(
                            u.canvas_size.0,
                            u.canvas_size.1,
                            u.last_show_controls,
                            u.show_minimap,
                            u.last_has_top_right_panel,
                        );
                        u.viewport = compute_fit_viewport_with_insets(
                            &doc,
                            u.canvas_size.0,
                            u.canvas_size.1,
                            u.viewport,
                            &insets,
                        );
                    });
                    tx.instant();
                    return true;
                }
                _ => {}
            }
        }

        // Tab / Shift+Tab cycles selection across visible selectable nodes and edges
        if ev.key == Key::Tab && !is_primary_mod {
            let mut ring: Vec<GraphSelection> = doc
                .nodes
                .iter()
                .filter(|n| n.selectable && !doc.is_node_effectively_hidden(&n.id))
                .map(|n| GraphSelection::Node(n.id.clone()))
                .collect();
            for e in &doc.edges {
                if !doc.is_node_effectively_hidden(&e.from_node)
                    && !doc.is_node_effectively_hidden(&e.to_node)
                {
                    ring.push(GraphSelection::Edge(e.id.clone()));
                }
            }
            if ring.is_empty() {
                return false;
            }
            let next_sel = match ring.iter().position(|s| s == &cur_ui.selection) {
                Some(i) if ev.mods.shift => ring[(i + ring.len() - 1) % ring.len()].clone(),
                Some(i) => ring[(i + 1) % ring.len()].clone(),
                None if ev.mods.shift => ring.last().unwrap().clone(),
                None => ring[0].clone(),
            };
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                u.selection = next_sel;
            });
            return true;
        }

        match ev.key {
            // F2 => Inline rename single selected node or edge
            Key::Function(2) if !cur_ui.locked => {
                if let Some(nid) = cur_ui.selection.single_node()
                    && let Some(node) = doc.nodes.iter().find(|n| n.id == nid)
                {
                    let title = node.title.clone();
                    let nid_o = nid.to_owned();
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        u.clear_space_pan();
                        u.inline_edit = Some(InlineEditState {
                            target: InlineEditTarget::NodeTitle(nid_o),
                            draft: TextEdit::new(title),
                        });
                    });
                    tx.focus(format!("{key}/inline-edit-input"), false);
                    return true;
                }
                if let Some(eid) = cur_ui.selection.single_edge()
                    && let Some(edge) = doc.edges.iter().find(|e| e.id == eid)
                {
                    let lbl = edge.label.clone();
                    let eid_o = eid.to_owned();
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        u.clear_space_pan();
                        u.inline_edit = Some(InlineEditState {
                            target: InlineEditTarget::EdgeLabel(eid_o),
                            draft: TextEdit::new(lbl),
                        });
                    });
                    tx.focus(format!("{key}/inline-edit-input"), false);
                    return true;
                }
                false
            }
            Key::Delete | Key::Backspace if !cur_ui.locked && !cur_ui.selection.is_empty() => {
                let next = delete_selection_from_doc(&doc, &cur_ui.selection);
                if next == *doc {
                    return false;
                }
                let next_rc = Rc::new(next.clone());
                store.update(&scope, &key, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    u.selection = u.selection.retain_existing(&next);
                });
                if let Some(f) = &on_change {
                    f(sa, next, tx);
                }
                true
            }
            Key::Escape => {
                if cur_ui.layout_menu_open {
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        u.layout_menu_open = false;
                    });
                    tx.instant();
                    return true;
                }
                if cur_ui.quick_add_menu.is_some() {
                    store.update(&scope, &key, NodeGraphUiState::default, |u| {
                        u.quick_add_menu = None;
                    });
                    return true;
                }
                if cur_ui.connection_drag.is_none()
                    && cur_ui.drag_start_doc.is_none()
                    && cur_ui.resize_start_doc.is_none()
                    && cur_ui.waypoint_start_doc.is_none()
                    && cur_ui.pan_start.is_none()
                {
                    if let Some(f) = &on_escape {
                        f(sa, tx);
                        return true;
                    }
                    if !cur_ui.selection.is_empty() {
                        store.update(&scope, &key, NodeGraphUiState::default, |u| {
                            u.selection = GraphSelection::None;
                        });
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    })
}

/// Releases temporary `Space` grab/pan state on key-up.
pub(crate) fn build_key_layer_up_handler(
    store: WidgetStore,
    scope: String,
    key: String,
) -> KeyHandler {
    KeyHandler::from_erased(move |_, ev: &KeyEvent, tx| {
        let is_space = matches!(&ev.key, Key::Text(s) if s == " ")
            || matches!(&ev.key, Key::Command(' '))
            || tx.physical_key() == Some(rune::PhysicalKeyCode::Space);
        if is_space {
            let mut cleared = false;
            store.update(&scope, &key, NodeGraphUiState::default, |u| {
                if u.space_pan_held {
                    u.space_pan_held = false;
                    cleared = true;
                }
            });
            return cleared;
        }
        false
    })
}
