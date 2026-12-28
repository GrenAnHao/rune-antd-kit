//! Scrollable right-side Inspector panel with real-time bidirectional node/edge editing,
//! typed port management, waypoint cleanup, virtualization stats, and JSON snapshot tools.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use rune::{
    BoolHandler, Color, Cursor, El, Key, KeyHandler, TextEdit, TextStyle, TxHandler, col, el, row,
    text,
};

use super::canvas::{GraphDocumentChangeFn, NodeGraphPart, NodeGraphUiState};
use super::chrome::ensure_aa;
use super::model::{
    EdgeType, GraphDocument, GraphSelection, NodePort, NodeStatus, PortDataType, PortDirection,
};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::NodeGraphLocale;

fn next_port_type(dt: PortDataType) -> PortDataType {
    match dt {
        PortDataType::Text => PortDataType::Vector,
        PortDataType::Vector => PortDataType::Json,
        PortDataType::Json => PortDataType::Signal,
        PortDataType::Signal => PortDataType::Analog,
        PortDataType::Analog => PortDataType::Digital,
        PortDataType::Digital => PortDataType::Control,
        PortDataType::Control => PortDataType::Alarm,
        PortDataType::Alarm => PortDataType::Text,
    }
}

/// Helper wrapping a live-editing `text_input` that pushes one Undo entry per edit burst and
/// notifies `u.inspector_input_focused` so canvas shortcuts never steal keystrokes.
#[allow(clippy::too_many_arguments)]
fn build_live_text_field(
    cx: &UiCtx,
    graph_key: &str,
    field_id: &str,
    label: &str,
    current_value: &str,
    doc: &Rc<GraphDocument>,
    is_ctrl: bool,
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
    apply_value: impl Fn(&mut GraphDocument, &str) + Clone + 'static,
) -> El {
    let draft_key = format!("{graph_key}/insp-draft-{field_id}");
    let cached = store
        .get::<TextEdit>(scope, &draft_key)
        .filter(|d| d.text == current_value)
        .unwrap_or_else(|| TextEdit::new(current_value.to_owned()));

    let (st_f, sc_f, k_f) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let (st_k, sc_k, k_k, dk_k) = (
        store.clone(),
        scope.to_owned(),
        graph_key.to_owned(),
        draft_key.clone(),
    );
    let doc_k = Rc::clone(doc);
    let cb_k = on_change.cloned();
    let seed = cached.clone();
    let fid_owned = field_id.to_owned();

    let key_handler = KeyHandler::from_erased(move |sa, ev, tx| {
        if ev.key == Key::Tab || ev.key == Key::Escape {
            st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                u.inspector_input_focused = false;
                u.insp_edit_session_key = None;
            });
            tx.blur();
            return ev.key == Key::Escape;
        }
        let mut next_draft = st_k
            .get::<TextEdit>(&sc_k, &dk_k)
            .unwrap_or_else(|| seed.clone());
        next_draft.set_return_inserts_newline(false);
        let prev_txt = next_draft.text.clone();
        let (pa, pf) = (next_draft.anchor, next_draft.focus);
        let _ = next_draft.key(ev, None);
        let text_changed = next_draft.text != prev_txt;
        if text_changed || next_draft.anchor != pa || next_draft.focus != pf {
            let new_val = next_draft.text.clone();
            st_k.set(&sc_k, &dk_k, next_draft);
            if text_changed {
                let mut next_doc = (*doc_k).clone();
                apply_value(&mut next_doc, &new_val);
                let next_rc = Rc::new(next_doc.clone());
                st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                    if u.insp_edit_session_key.as_deref() != Some(fid_owned.as_str()) {
                        let prev_sel = u.selection.clone();
                        u.history.push_rc_with_selection(Rc::clone(&doc_k), prev_sel);
                        u.insp_edit_session_key = Some(fid_owned.clone());
                    }
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                });
                if let Some(f) = &cb_k {
                    f(sa, next_doc, tx);
                }
            }
            true
        } else {
            false
        }
    });

    let input_key = format!("{graph_key}/insp-edit-{field_id}");
    let field = build_inline_text_input(
        cx,
        input_key.clone(),
        label.to_owned(),
        &cached,
        cx.theme().font_sm(),
        Some(label),
        false,
        false,
    )
    .on_input_key_handler(key_handler)
    .on_focus_change_handler(BoolHandler::from_erased(move |_, focused, tx| {
        st_f.update(&sc_f, &k_f, NodeGraphUiState::default, |u| {
            u.inspector_input_focused = focused;
            if !focused {
                u.insp_edit_session_key = None;
            }
        });
        tx.live_only();
    }));

    build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{graph_key}/insp-chrome-{field_id}"),
            height: 24.0,
            disabled: false,
            read_only: false,
            status: None,
            focused: None,
        },
        field,
    )
}

/// Builds the scrollable right-side Inspector panel with bidirectional Node/Edge editing and
/// JSON Snapshot export/restore tools.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_inspector(
    key: &str,
    cx: &UiCtx,
    loc: &NodeGraphLocale,
    panel_bg: Color,
    rec: Color,
    ch: f32,
    doc: &Rc<GraphDocument>,
    selection: &GraphSelection,
    default_edge_type: EdgeType,
    locked: bool,
    only_render_visible: bool,
    visible_node_count: usize,
    total_node_count: usize,
    new_port_type: PortDataType,
    saved_json: Option<&str>,
    status_toast: Option<&str>,
    is_ctrl: bool,
    on_change: Option<GraphDocumentChangeFn>,
    store: WidgetStore,
    scope: String,
    parts: &PartModifiers<NodeGraphPart>,
) -> El {
    let theme = cx.theme();
    let dark = theme.dark;
    let host = cx.host().clone();

    let kv_line = |k: &str, v: String| {
        row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .gap(6.0)
            .child(
                text(k.to_owned())
                    .font(TextStyle::new(11.0, 500.0).lh(15.0))
                    .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark))
                    .shrink_by(0.0),
            )
            .child(
                text(v)
                    .font(theme.font_tabular(11.0).lh(15.0))
                    .color(ensure_aa(theme.color_text, panel_bg, dark))
                    .truncate(),
            )
    };

    let mini_btn = |sub: &str, lbl: String, active: bool, handler: TxHandler| {
        let fill = if active { theme.primary.bg } else { rec };
        let fg = if active {
            ensure_aa(theme.primary.text, fill, dark)
        } else {
            ensure_aa(theme.color_text, fill, dark)
        };
        el().key(format!("{key}/{sub}"))
            .role("button")
            .label(lbl.clone())
            .px(6.0)
            .h(22.0)
            .radius(theme.border_radius_xs)
            .fill(fill)
            .border(
                1.0,
                if active {
                    theme.primary.border
                } else {
                    theme.color_border_secondary
                },
            )
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(text(lbl).font(TextStyle::new(10.0, 500.0).lh(12.0)).color(fg))
    };

    let insp = col()
        .key(format!("{key}/inspector"))
        .w(248.0)
        .h(ch)
        .min_h(0.0)
        .shrink_by(0.0)
        .padding(10.0)
        .gap(6.0)
        .fill(panel_bg)
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.color_split)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(loc.inspector_title.clone())
                        .key(format!("{key}/insp-title"))
                        .font(theme.font_strong())
                        .color(ensure_aa(theme.color_text, panel_bg, dark)),
                )
                .child(if only_render_visible {
                    text(format!("{}: {visible_node_count}/{total_node_count}", loc.viewport_visible_label))
                        .key(format!("{key}/insp-vis-count"))
                        .font(theme.font_tabular(9.5).lh(12.0))
                        .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark))
                } else {
                    el().w(1.0)
                }),
        );

    let mut body = col()
        .key(format!("{key}/insp-body"))
        .w_full()
        .min_w(0.0)
        .gap(4.0);

    match selection {
        GraphSelection::Node(nid) => {
            if let Some(n) = doc.nodes.iter().find(|n| &n.id == nid) {
                body = body
                    .key(format!("{key}/insp-mode-node"))
                    .child(
                        row()
                            .key(format!("{key}/insp-node-hdr"))
                            .w_full()
                            .min_w(0.0)
                            .gap(6.0)
                            .center_y()
                            .child(el().size(8.0, 8.0).radius(4.0).fill(n.accent).shrink_by(0.0))
                            .child(
                                text(n.title.clone())
                                    .font(TextStyle::new(13.0, 600.0).lh(17.0))
                                    .color(ensure_aa(theme.color_text, panel_bg, dark))
                                    .truncate(),
                            ),
                    )
                    .child(kv_line("ID", n.id.clone()).key(format!("{key}/insp-kv-id")))
                    .child(kv_line(&loc.inspector_category, n.category.clone()).key(format!("{key}/insp-kv-cat")))
                    .child(kv_line(&loc.inspector_status, n.status.label().into()).key(format!("{key}/insp-kv-status")))
                    .child(
                        kv_line(&loc.inspector_position, format!("({:.0}, {:.0})", n.x, n.y))
                            .key(format!("{key}/insp-kv-pos")),
                    )
                    .child(
                        kv_line(&loc.inspector_size, format!("{:.0}×{:.0}", n.width(), n.height()))
                            .key(format!("{key}/insp-kv-size")),
                    );
                if let Some(pid) = &n.parent_id {
                    body = body.child(
                        kv_line(&loc.inspector_parent, pid.clone()).key(format!("{key}/insp-kv-parent")),
                    );
                }

                if !locked {
                    let nid_t = n.id.clone();
                    let nid_s = n.id.clone();
                    body = body
                        .child(
                            text(loc.inspector_title_field.clone())
                                .font(TextStyle::new(10.0, 500.0).lh(12.0))
                                .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                        )
                        .child(build_live_text_field(
                            cx,
                            key,
                            "title",
                            &loc.inspector_title_field,
                            &n.title,
                            doc,
                            is_ctrl,
                            on_change.as_ref(),
                            &store,
                            &scope,
                            move |d, val| {
                                if let Some(node) = d.nodes.iter_mut().find(|x| x.id == nid_t) {
                                    node.title = val.to_owned();
                                }
                            },
                        ))
                        .child(
                            text(loc.inspector_subtitle_field.clone())
                                .font(TextStyle::new(10.0, 500.0).lh(12.0))
                                .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                        )
                        .child(build_live_text_field(
                            cx,
                            key,
                            "subtitle",
                            &loc.inspector_subtitle_field,
                            &n.subtitle,
                            doc,
                            is_ctrl,
                            on_change.as_ref(),
                            &store,
                            &scope,
                            move |d, val| {
                                if let Some(node) = d.nodes.iter_mut().find(|x| x.id == nid_s) {
                                    node.subtitle = val.to_owned();
                                }
                            },
                        ));

                    // Status chips
                    let mut st_row = row().key(format!("{key}/insp-status-row")).w_full().gap(3.0).flex_wrap();
                    for st in [
                        NodeStatus::Idle,
                        NodeStatus::Running,
                        NodeStatus::Success,
                        NodeStatus::Warning,
                        NodeStatus::Error,
                    ] {
                        let (st_u, sc_u, k_u, doc_u, cb_u) = (
                            store.clone(),
                            scope.clone(),
                            key.to_owned(),
                            Rc::clone(doc),
                            on_change.clone(),
                        );
                        let nid_st = n.id.clone();
                        st_row = st_row.child(mini_btn(
                            &format!("insp-status-{st:?}"),
                            st.label().to_owned(),
                            n.status == st,
                            TxHandler::from_erased(move |sa, tx| {
                                let mut next = (*doc_u).clone();
                                if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_st) {
                                    node.status = st;
                                }
                                let next_rc = Rc::new(next.clone());
                                st_u.update(&sc_u, &k_u, NodeGraphUiState::default, |u| {
                                    let prev_sel = u.selection.clone();
                                    u.history.push_rc_with_selection(Rc::clone(&doc_u), prev_sel);
                                    if !is_ctrl {
                                        u.doc = Some(next_rc);
                                    }
                                });
                                if let Some(f) = &cb_u {
                                    f(sa, next, tx);
                                }
                            }),
                        ));
                    }
                    body = body.child(st_row);
                }

                // Inputs / Outputs & dynamic port manager (standard nodes)
                body = body
                    .child(kv_line(&loc.inspector_inputs, n.inputs.len().to_string()).key(format!("{key}/insp-kv-in")))
                    .child(kv_line(&loc.inspector_outputs, n.outputs.len().to_string()).key(format!("{key}/insp-kv-out")));

                if !locked && !n.is_group() {
                    let (st_pt, sc_pt, k_pt) = (store.clone(), scope.clone(), key.to_owned());
                    let (st_ai, sc_ai, k_ai, doc_ai, cb_ai) = (
                        store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                    );
                    let (st_ao, sc_ao, k_ao, doc_ao, cb_ao) = (
                        store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                    );
                    let nid_ai = n.id.clone();
                    let nid_ao = n.id.clone();
                    body = body.child(
                        row()
                            .key(format!("{key}/insp-port-actions"))
                            .w_full()
                            .gap(4.0)
                            .flex_wrap()
                            .child(mini_btn(
                                "insp-port-type",
                                new_port_type.label().to_owned(),
                                false,
                                TxHandler::from_erased(move |_, _| {
                                    st_pt.update(&sc_pt, &k_pt, NodeGraphUiState::default, |u| {
                                        u.insp_new_port_type = next_port_type(u.insp_new_port_type);
                                    });
                                }),
                            ))
                            .child(mini_btn(
                                "insp-port-add-in",
                                loc.inspector_add_input.clone(),
                                false,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut seq = 1usize;
                                    st_ai.update(&sc_ai, &k_ai, NodeGraphUiState::default, |u| {
                                        seq = u.next_node_seq;
                                        u.next_node_seq += 1;
                                    });
                                    let mut next = (*doc_ai).clone();
                                    if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_ai) {
                                        let pid = format!("in_{seq}");
                                        node.inputs.push(NodePort::input(pid.clone(), pid, new_port_type));
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_ai.update(&sc_ai, &k_ai, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_ai), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_ai {
                                        f(sa, next, tx);
                                    }
                                }),
                            ))
                            .child(mini_btn(
                                "insp-port-add-out",
                                loc.inspector_add_output.clone(),
                                false,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut seq = 1usize;
                                    st_ao.update(&sc_ao, &k_ao, NodeGraphUiState::default, |u| {
                                        seq = u.next_node_seq;
                                        u.next_node_seq += 1;
                                    });
                                    let mut next = (*doc_ao).clone();
                                    if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_ao) {
                                        let pid = format!("out_{seq}");
                                        node.outputs.push(NodePort::output(pid.clone(), pid, new_port_type));
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_ao.update(&sc_ao, &k_ao, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_ao), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_ao {
                                        f(sa, next, tx);
                                    }
                                }),
                            )),
                    );

                    for p in n.all_ports() {
                        let (st_dp, sc_dp, k_dp, doc_dp, cb_dp) = (
                            store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                        );
                        let nid_dp = n.id.clone();
                        let pid_dp = p.id.clone();
                        let dir_tag = if p.direction == PortDirection::Input { "IN" } else { "OUT" };
                        body = body.child(
                            row()
                                .key(format!("{key}/insp-port-row-{}", p.id))
                                .w_full()
                                .justify_between()
                                .center_y()
                                .gap(4.0)
                                .child(
                                    row()
                                        .gap(4.0)
                                        .center_y()
                                        .min_w(0.0)
                                        .grow(1.0)
                                        .child(if p.is_exec {
                                            AntIcon::new(&core_icons::CARET_RIGHT)
                                                .size(9.5)
                                                .color(ensure_aa(
                                                    p.data_type.color(dark),
                                                    panel_bg,
                                                    dark,
                                                ))
                                                .build(cx)
                                                .shrink_by(0.0)
                                        } else {
                                            el().size(6.0, 6.0)
                                                .radius(3.0)
                                                .fill(p.data_type.color(dark))
                                                .shrink_by(0.0)
                                        })
                                        .child(
                                            text(format!("{dir_tag} · {}", p.label))
                                                .font(TextStyle::new(10.0, 500.0).lh(13.0))
                                                .color(ensure_aa(theme.color_text_secondary, panel_bg, dark))
                                                .truncate(),
                                        ),
                                )
                                .child(mini_btn(
                                    &format!("insp-port-del-{}", p.id),
                                    "×".into(),
                                    false,
                                    TxHandler::from_erased(move |sa, tx| {
                                        let mut next = (*doc_dp).clone();
                                        if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_dp) {
                                            node.inputs.retain(|x| x.id != pid_dp);
                                            node.outputs.retain(|x| x.id != pid_dp);
                                        }
                                        next.edges.retain(|e| {
                                            !(e.from_node == nid_dp && e.from_port == pid_dp)
                                                && !(e.to_node == nid_dp && e.to_port == pid_dp)
                                        });
                                        let next_rc = Rc::new(next.clone());
                                        st_dp.update(&sc_dp, &k_dp, NodeGraphUiState::default, |u| {
                                            let prev_sel = u.selection.clone();
                                            u.history.push_rc_with_selection(Rc::clone(&doc_dp), prev_sel);
                                            if !is_ctrl {
                                                u.doc = Some(next_rc);
                                            }
                                        });
                                        if let Some(f) = &cb_dp {
                                            f(sa, next, tx);
                                        }
                                    }),
                                )),
                        );
                    }
                }

                // Editable Parameters section
                let (st_ap, sc_ap, k_ap, doc_ap, cb_ap) = (
                    store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                );
                let nid_ap = n.id.clone();
                body = body.child(
                    row()
                        .key(format!("{key}/insp-params-hdr"))
                        .w_full()
                        .pt(4.0)
                        .justify_between()
                        .center_y()
                        .child(
                            text(loc.inspector_params.clone())
                                .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                .color(ensure_aa(theme.color_text_secondary, panel_bg, dark)),
                        )
                        .child(if !locked {
                            mini_btn(
                                "insp-param-add",
                                loc.inspector_add_param.clone(),
                                false,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut next = (*doc_ap).clone();
                                    if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_ap) {
                                        let idx = node.params.len() + 1;
                                        node.params.push((format!("param_{idx}"), "value".into()));
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_ap.update(&sc_ap, &k_ap, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_ap), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_ap {
                                        f(sa, next, tx);
                                    }
                                }),
                            )
                        } else {
                            el().w(1.0)
                        }),
                );
                for (pi, (pk, pv)) in n.params.iter().enumerate() {
                    if locked {
                        body = body.child(kv_line(pk, pv.clone()).key(format!("{key}/insp-param-{pi}")));
                    } else {
                        let nid_pv = n.id.clone();
                        let (st_rm, sc_rm, k_rm, doc_rm, cb_rm) = (
                            store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                        );
                        let nid_rm = n.id.clone();
                        body = body.child(
                            row()
                                .key(format!("{key}/insp-param-{pi}"))
                                .w_full()
                                .gap(4.0)
                                .center_y()
                                .child(
                                    text(pk.clone())
                                        .w(68.0)
                                        .shrink_by(0.0)
                                        .font(TextStyle::new(10.0, 500.0).lh(13.0))
                                        .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark))
                                        .truncate(),
                                )
                                .child(
                                    el().grow(1.0).min_w(0.0).child(build_live_text_field(
                                        cx,
                                        key,
                                        &format!("param-val-{pi}"),
                                        pk,
                                        pv,
                                        doc,
                                        is_ctrl,
                                        on_change.as_ref(),
                                        &store,
                                        &scope,
                                        move |d, val| {
                                            if let Some(node) = d.nodes.iter_mut().find(|x| x.id == nid_pv)
                                                && let Some(entry) = node.params.get_mut(pi)
                                            {
                                                entry.1 = val.to_owned();
                                            }
                                        },
                                    )),
                                )
                                .child(mini_btn(
                                    &format!("insp-param-del-{pi}"),
                                    "×".into(),
                                    false,
                                    TxHandler::from_erased(move |sa, tx| {
                                        let mut next = (*doc_rm).clone();
                                        if let Some(node) = next.nodes.iter_mut().find(|x| x.id == nid_rm)
                                            && pi < node.params.len()
                                        {
                                            node.params.remove(pi);
                                        }
                                        let next_rc = Rc::new(next.clone());
                                        st_rm.update(&sc_rm, &k_rm, NodeGraphUiState::default, |u| {
                                            let prev_sel = u.selection.clone();
                                            u.history.push_rc_with_selection(Rc::clone(&doc_rm), prev_sel);
                                            if !is_ctrl {
                                                u.doc = Some(next_rc);
                                            }
                                        });
                                        if let Some(f) = &cb_rm {
                                            f(sa, next, tx);
                                        }
                                    }),
                                )),
                        );
                    }
                }
            }
        }
        GraphSelection::Edge(eid) => {
            if let Some(e) = doc.edges.iter().find(|e| &e.id == eid) {
                let eff_type = e.edge_type.unwrap_or(default_edge_type);
                let (st_t, sc_t, k_t, doc_t, cb_t) = (
                    store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                );
                let eid_t = e.id.clone();
                let (st_a, sc_a, k_a, doc_a, cb_a) = (
                    store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                );
                let eid_a = e.id.clone();

                body = body
                    .key(format!("{key}/insp-mode-edge"))
                    .child(
                        text(loc.inspector_edge.clone())
                            .key(format!("{key}/insp-edge-hdr"))
                            .font(TextStyle::new(13.0, 600.0).lh(17.0))
                            .color(ensure_aa(theme.color_text, panel_bg, dark)),
                    )
                    .child(kv_line("ID", e.id.clone()).key(format!("{key}/insp-edge-id")))
                    .child(
                        kv_line(&loc.inspector_source, format!("{}.{}", e.from_node, e.from_port))
                            .key(format!("{key}/insp-edge-src")),
                    )
                    .child(
                        kv_line(&loc.inspector_target, format!("{}.{}", e.to_node, e.to_port))
                            .key(format!("{key}/insp-edge-dst")),
                    )
                    .child(
                        kv_line(&loc.inspector_data_type, e.data_type.label().into())
                            .key(format!("{key}/insp-edge-dt")),
                    );

                if !locked {
                    let eid_l = e.id.clone();
                    body = body
                        .child(
                            text(loc.inspector_label_field.clone())
                                .font(TextStyle::new(10.0, 500.0).lh(12.0))
                                .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                        )
                        .child(build_live_text_field(
                            cx,
                            key,
                            "edge-label",
                            &loc.inspector_label_field,
                            &e.label,
                            doc,
                            is_ctrl,
                            on_change.as_ref(),
                            &store,
                            &scope,
                            move |d, val| {
                                if let Some(ed) = d.edges.iter_mut().find(|x| x.id == eid_l) {
                                    ed.label = val.to_owned();
                                }
                            },
                        ));
                }

                body = body
                    .child(
                        row()
                            .key(format!("{key}/insp-edge-type-row"))
                            .w_full()
                            .justify_between()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(loc.inspector_edge_type.clone())
                                    .font(TextStyle::new(11.0, 500.0).lh(15.0))
                                    .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                            )
                            .child(mini_btn(
                                "insp-edge-type",
                                eff_type.short_label().to_owned(),
                                false,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut next = (*doc_t).clone();
                                    if let Some(edge) = next.edges.iter_mut().find(|x| x.id == eid_t) {
                                        edge.edge_type = Some(eff_type.next_cycle());
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_t.update(&sc_t, &k_t, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_t), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_t {
                                        f(sa, next, tx);
                                    }
                                }),
                            )),
                    )
                    .child(
                        row()
                            .key(format!("{key}/insp-edge-anim-row"))
                            .w_full()
                            .justify_between()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(loc.inspector_animated.clone())
                                    .font(TextStyle::new(11.0, 500.0).lh(15.0))
                                    .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                            )
                            .child(mini_btn(
                                "insp-edge-anim",
                                if e.animated { "ON" } else { "OFF" }.to_owned(),
                                e.animated,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut next = (*doc_a).clone();
                                    if let Some(edge) = next.edges.iter_mut().find(|x| x.id == eid_a) {
                                        edge.animated = !edge.animated;
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_a.update(&sc_a, &k_a, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_a), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_a {
                                        f(sa, next, tx);
                                    }
                                }),
                            )),
                    );

                if !e.waypoints.is_empty() && !locked {
                    let (st_wp, sc_wp, k_wp, doc_wp, cb_wp) = (
                        store.clone(), scope.clone(), key.to_owned(), Rc::clone(doc), on_change.clone(),
                    );
                    let eid_wp = e.id.clone();
                    body = body.child(
                        row()
                            .key(format!("{key}/insp-edge-wp-row"))
                            .w_full()
                            .justify_between()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(format!("{}: {}", loc.inspector_waypoints, e.waypoints.len()))
                                    .font(TextStyle::new(11.0, 500.0).lh(15.0))
                                    .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
                            )
                            .child(mini_btn(
                                "insp-edge-clear-wp",
                                loc.inspector_clear_waypoints.clone(),
                                false,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut next = (*doc_wp).clone();
                                    if let Some(edge) = next.edges.iter_mut().find(|x| x.id == eid_wp) {
                                        edge.waypoints.clear();
                                    }
                                    let next_rc = Rc::new(next.clone());
                                    st_wp.update(&sc_wp, &k_wp, NodeGraphUiState::default, |u| {
                                        let prev_sel = u.selection.clone();
                                        u.history.push_rc_with_selection(Rc::clone(&doc_wp), prev_sel);
                                        if !is_ctrl {
                                            u.doc = Some(next_rc);
                                        }
                                    });
                                    if let Some(f) = &cb_wp {
                                        f(sa, next, tx);
                                    }
                                }),
                            )),
                    );
                }
            }
        }
        GraphSelection::Multi { nodes, edges } => {
            body = body
                .key(format!("{key}/insp-mode-multi"))
                .child(
                    text(loc.inspector_multi.clone())
                        .key(format!("{key}/insp-multi-hdr"))
                        .font(TextStyle::new(13.0, 600.0).lh(17.0))
                        .color(ensure_aa(theme.color_text, panel_bg, dark)),
                )
                .child(kv_line(&loc.inspector_nodes_count, nodes.len().to_string()).key(format!("{key}/insp-multi-n")))
                .child(kv_line(&loc.inspector_edges_count, edges.len().to_string()).key(format!("{key}/insp-multi-e")));
        }
        GraphSelection::None => {
            body = body
                .key(format!("{key}/insp-mode-none"))
                .child(
                    text(loc.inspector_empty.clone())
                        .key(format!("{key}/insp-empty-txt"))
                        .font(theme.font_sm())
                        .color(ensure_aa(theme.color_text_secondary, panel_bg, dark))
                        .wrap(),
                )
                .child(kv_line(&loc.inspector_nodes_count, doc.nodes.len().to_string()).key(format!("{key}/insp-none-n")))
                .child(kv_line(&loc.inspector_edges_count, doc.edges.len().to_string()).key(format!("{key}/insp-none-e")));
        }
    }
    let scroll_body = col()
        .key(format!("{key}/insp-scroll"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .child(body);

    // ── Pinned JSON Snapshot Export / Import Footer ──
    let json_text = doc.to_json_pretty().unwrap_or_default();
    let preview: String = json_text.lines().take(5).collect::<Vec<_>>().join("\n");
    let (st_cp, sc_cp, k_cp) = (store.clone(), scope.clone(), key.to_owned());
    let json_cp = json_text.clone();
    let copied_lbl = loc.json_copied.clone();

    let (st_sv, sc_sv, k_sv) = (store.clone(), scope.clone(), key.to_owned());
    let json_sv = json_text;

    let (st_rs, sc_rs, k_rs) = (store, scope, key.to_owned());
    let doc_rs = Rc::clone(doc);
    let restored_lbl = loc.json_restored.clone();
    let saved_clone = saved_json.map(str::to_owned);
    let can_restore = saved_clone.is_some();

    let mut json_btns = row()
        .w_full()
        .gap(5.0)
        .flex_wrap()
        .child(mini_btn(
            "json-copy",
            loc.json_copy.clone(),
            false,
            TxHandler::from_erased(move |_, tx| {
                let _ = host.request_write_clipboard(&json_cp, tx);
                st_cp.update(&sc_cp, &k_cp, NodeGraphUiState::default, |u| {
                    u.json_status_toast = Some(copied_lbl.clone());
                });
            }),
        ))
        .child(mini_btn(
            "json-snapshot",
            loc.json_snapshot.clone(),
            false,
            TxHandler::from_erased(move |_, _| {
                st_sv.update(&sc_sv, &k_sv, NodeGraphUiState::default, |u| {
                    u.saved_json_snapshot = Some(json_sv.clone());
                    u.json_status_toast = Some("Saved".into());
                });
            }),
        ));

    if can_restore {
        json_btns = json_btns.child(mini_btn(
            "json-restore",
            loc.json_restore.clone(),
            true,
            TxHandler::from_erased(move |sa, tx| {
                let Some(raw) = &saved_clone else {
                    return;
                };
                if let Ok(restored) = GraphDocument::from_json(raw) {
                    let restored_rc = Rc::new(restored.clone());
                    st_rs.update(&sc_rs, &k_rs, NodeGraphUiState::default, |u| {
                        let prev_sel = u.selection.clone();
                        u.history.push_rc_with_selection(Rc::clone(&doc_rs), prev_sel);
                        if !is_ctrl {
                            u.doc = Some(restored_rc);
                        }
                        u.selection = GraphSelection::None;
                        u.json_status_toast = Some(restored_lbl.clone());
                    });
                    if let Some(f) = &on_change {
                        f(sa, restored, tx);
                    }
                }
            }),
        ));
    }

    let insp = insp
        .child(scroll_body)
        .child(el().key(format!("{key}/insp-div")).w_full().h(1.0).fill(theme.color_split).shrink_by(0.0))
        .child(
            row()
                .key(format!("{key}/insp-json-hdr"))
                .w_full()
                .shrink_by(0.0)
                .justify_between()
                .center_y()
                .child(
                    text(loc.json_title.clone())
                        .font(TextStyle::new(11.0, 600.0).lh(14.0))
                        .color(ensure_aa(theme.color_text_secondary, panel_bg, dark)),
                )
                .child(if let Some(msg) = status_toast {
                    text(msg.to_owned())
                        .font(TextStyle::new(10.0, 500.0).lh(13.0))
                        .color(ensure_aa(theme.success.text, panel_bg, dark))
                } else {
                    el().w(1.0)
                }),
        )
        .child(json_btns.key(format!("{key}/insp-json-btns")).shrink_by(0.0))
        .child(
            el().key(format!("{key}/insp-json-box"))
                .w_full()
                .shrink_by(0.0)
                .padding(6.0)
                .radius(theme.border_radius_xs)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .clip_x()
                .child(
                    text(preview)
                        .font(TextStyle::new(9.5, 400.0).mono().lh(13.0))
                        .color(ensure_aa(theme.color_text_secondary, rec, dark))
                        .wrap(),
                ),
        );

    parts.apply_part(NodeGraphPart::Inspector, insp, theme)
}
