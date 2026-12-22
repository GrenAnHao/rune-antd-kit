//! Integration tests proving `antd_rune::dnd` composes cleanly around real Ant Design
//! components (`Card` 2D grid, `Tabs::render_tab_node`, and `Tag` -> `Card` with portal `DragOverlay`).

#![forbid(unsafe_code)]

use antd_rune::dnd::{
    CollisionDetection, DndContext, DragModifier, DragOverlay, SortableDragStyle, SortingStrategy,
    array_move,
};
use antd_rune::prelude::*;
use antd_rune::testing::drivers::key_center;
use antd_rune::testing::{RuneTestHarness, assertions};
use rune::{Cursor, ElementInfo, Key, KeyEvent, Mods, col, el, row, text};

fn find_el<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> ElementInfo {
    h.runtime()
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element `{key}`"))
}

fn has_live<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
    h.runtime()
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.key.as_deref() == Some(key))
}

#[test]
fn card_2d_grid_composes_rect_sorting() {
    #[derive(Clone)]
    struct St {
        cards: Vec<String>,
    }

    let init = St {
        cards: (1..=6).map(|i| format!("c{i}")).collect(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            let theme = cx.theme();
            let ids = s.cards.clone();
            DndContext::new("card-grid-dnd")
                .collision_detection(CollisionDetection::ClosestCenter)
                .on_drag_end(|st: &mut St, ev, _| {
                    if let Some((from, to)) = ev.sortable_indices(&st.cards) {
                        array_move(&mut st.cards, from, to);
                    }
                })
                .build(cx, |dnd| {
                    let sortable = dnd.sortable(ids).strategy(SortingStrategy::RectSorting);
                    row()
                        .padding(16.0)
                        .w(420.0)
                        .gap(12.0)
                        .flex_wrap()
                        .children(s.cards.iter().map(|id| {
                            let item = sortable.item(id).drag_style(SortableDragStyle::Lift);
                            let card = Card::new()
                                .key(format!("card-{id}"))
                                .size(ComponentSize::Small)
                                .title(format!("Card {id}"))
                                .child(item.wrap_content(
                                    text(format!("Body {id}")).font(theme.font_base()),
                                ))
                                .build(cx);
                            item.attach_draggable_node(el().key(format!("slot-{id}")).w(116.0).child(card), theme)
                        }))
                })
        },
        (480.0, 320.0),
    );
    h.settle_all();
    assertions::assert_no_duplicate_keys(h.runtime());

    let s1 = find_el(&h, "slot-c1").rect;
    let s4 = find_el(&h, "slot-c4").rect;
    assert!(s1[1] < s4[1], "Expected 2-row Card grid");

    let (x1, y1) = key_center(h.runtime(), "slot-c1");
    let (x5, y5) = key_center(h.runtime(), "slot-c5");
    h.drag_key("slot-c1", (x5 - x1, y5 - y1), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().cards, vec!["c2", "c3", "c4", "c5", "c1", "c6"]);
    assert!(!h.runtime().animating());
    assert!(h.runtime().next_wake().is_none());
}

#[test]
fn tabs_render_tab_node_click_switches_and_drag_reorders() {
    #[derive(Clone)]
    struct St {
        order: Vec<String>,
        active: String,
    }

    let init = St {
        order: vec!["n1".into(), "n2".into(), "n3".into()],
        active: "n1".into(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            let ids = s.order.clone();
            let dnd = DndContext::new("tabs-dnd")
                .activation_distance(8.0)
                .collision_detection(CollisionDetection::ClosestCenterX)
                .modifier(DragModifier::RestrictToHorizontalAxis)
                .on_drag_end(|st: &mut St, ev, _| {
                    if let Some((from, to)) = ev.sortable_indices(&st.order) {
                        array_move(&mut st.order, from, to);
                    }
                })
                .open(cx);
            let sortable = dnd
                .sortable(ids)
                .strategy(SortingStrategy::HorizontalList);

            let panes: Vec<TabPane> = s
                .order
                .iter()
                .map(|k| TabPane::new(k.clone(), format!("Tab {k}"), text(format!("Panel {k}"))))
                .collect();

            col().padding(16.0).w(480.0).child(
                Tabs::new("comp-tabs", s.active.clone(), panes)
                    .on_change(|st: &mut St, k, _| st.active = k.to_owned())
                    .render_tab_node(move |key, node, cx| {
                        let th = cx.theme();
                        let item = sortable
                            .item(key)
                            .drag_style(SortableDragStyle::TranslateOnly)
                            .cursor(Cursor::Grab, Cursor::Grabbing);
                        let tab_btn = item.attach_listeners(node);
                        let wrap = row()
                            .key(format!("comp-tabs/wrap-{key}"))
                            .center_y()
                            .child(item.wrap_content(tab_btn));
                        item.attach_node(wrap, th)
                    })
                    .build(cx),
            )
        },
        (520.0, 240.0),
    );
    h.settle_all();
    assertions::assert_no_duplicate_keys(h.runtime());

    // 1. Clicking Tab n2 activates n2 without triggering drag
    h.click_key("comp-tabs/tab-n2");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().active, "n2");
    assert_eq!(h.state().order, vec!["n1", "n2", "n3"]);

    // 2. Dragging Tab n1 + Escape cancels cleanly without reordering
    let t1_x0 = find_el(&h, "comp-tabs/wrap-n1").rect[0];
    let t3_x0 = find_el(&h, "comp-tabs/wrap-n3").rect[0];
    let (x1, y1) = key_center(h.runtime(), "comp-tabs/tab-n1");
    let (x3, _) = key_center(h.runtime(), "comp-tabs/tab-n3");
    h.runtime_mut().pointer_move(x1, y1);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_down(x1, y1);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(x3, y1);
    h.pump_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    let t3_shifted = find_el(&h, "comp-tabs/wrap-n3").rect[0];
    assert!(
        t3_shifted < t3_x0 - 20.0,
        "Sibling tab n3 must vacate slot mid-drag: {t3_x0} -> {t3_shifted}"
    );
    let esc = KeyEvent { key: Key::Escape, mods: Mods::default() };
    h.runtime_mut().key(esc.clone());
    let _ = h.runtime_mut().key_up(esc);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(x3, y1);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().order, vec!["n1", "n2", "n3"]);
    assert!((find_el(&h, "comp-tabs/wrap-n1").rect[0] - t1_x0).abs() < 1.0);

    // 3. Committed drag moves n1 -> slot n3
    h.drag_key("comp-tabs/tab-n1", (x3 - x1, 0.0), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().order, vec!["n2", "n3", "n1"]);
    assert_eq!(h.state().active, "n2");
}

#[test]
fn tag_to_card_drop_zone_with_portal_drag_overlay() {
    #[derive(Clone)]
    struct St {
        available: Vec<String>,
        assigned: Vec<String>,
    }

    let init = St {
        available: vec!["Urgent".into(), "Backend".into()],
        assigned: Vec::new(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            let theme = cx.theme();
            DndContext::new("tag-assign")
                .collision_detection(CollisionDetection::PointerWithin)
                .on_drag_end(|st: &mut St, ev, _| {
                    if let Some(over) = &ev.over
                        && over.id == "drop-card"
                        && !st.assigned.contains(&ev.active.id)
                    {
                        st.available.retain(|t| t != &ev.active.id);
                        st.assigned.push(ev.active.id.clone());
                    }
                })
                .build(cx, |dnd| {
                    let drop_card = dnd.droppable("drop-card");
                    let drop_bg = if drop_card.is_over() {
                        theme.primary.bg
                    } else {
                        theme.color_bg_container
                    };

                    let source_row = row().gap(8.0).children(s.available.iter().map(|id| {
                        let d_item = dnd.draggable(id);
                        let tag_el = Tag::new(id.clone())
                            .key(format!("src-tag-{id}"))
                            .build(cx);
                        d_item.attach_with_transform(tag_el, theme)
                    }));

                    let assigned_labels = if s.assigned.is_empty() {
                        "Drop tags here".to_owned()
                    } else {
                        s.assigned.join(", ")
                    };
                    let target_card = drop_card.attach(
                        el().key("drop-card-box").fill(drop_bg).child(
                            Card::new()
                                .key("assigned-card")
                                .title("Assigned Tags")
                                .child(text(assigned_labels))
                                .build(cx),
                        ),
                    );

                    DragOverlay::new(dnd)
                        .key("tag-portal-overlay")
                        .push(cx, |active| {
                            Tag::new(active.id.clone())
                                .color(TagColor::Processing)
                                .build(cx)
                        });

                    row()
                        .padding(16.0)
                        .gap(24.0)
                        .child(source_row)
                        .child(el().w(220.0).child(target_card))
                })
        },
        (520.0, 220.0),
    );
    h.settle_all();
    assertions::assert_no_duplicate_keys(h.runtime());

    let (tx, ty) = key_center(h.runtime(), "src-tag-Urgent");
    let (cx_drop, cy_drop) = key_center(h.runtime(), "drop-card-box");

    h.runtime_mut().pointer_move(tx, ty);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_down(tx, ty);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(cx_drop, cy_drop);
    h.pump_frames(2, 1.0 / 60.0);
    assert!(has_live(&h, "tag-portal-overlay"));
    h.runtime_mut().pointer_up(cx_drop, cy_drop);
    h.pump_frames(2, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 30);

    assert!(!has_live(&h, "tag-portal-overlay"));
    assert_eq!(h.state().available, vec!["Backend"]);
    assert_eq!(h.state().assigned, vec!["Urgent"]);
    assert!(!h.runtime().animating());
    assert!(h.runtime().next_wake().is_none());
}

#[test]
fn upload_draggable_list_text_and_picture_reorder_escape_and_click_preview() {
    #[derive(Clone)]
    struct St {
        text_files: Vec<UploadFile>,
        reorders: Vec<Vec<String>>,
        previews: Vec<String>,
    }

    let init = St {
        text_files: vec![
            UploadFile { uid: "u1".into(), name: "one.png".into(), status: UploadStatus::Done },
            UploadFile { uid: "u2".into(), name: "two.png".into(), status: UploadStatus::Done },
            UploadFile { uid: "u3".into(), name: "three.png".into(), status: UploadStatus::Error },
        ],
        reorders: Vec::new(),
        previews: Vec::new(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            col()
                .padding(16.0)
                .gap(16.0)
                .w(420.0)
                .child(
                    Upload::new("up-sort", s.text_files.clone())
                        .draggable_list(true)
                        .on_file_reorder(|st: &mut St, files, _| {
                            st.reorders.push(files.iter().map(|f| f.uid.clone()).collect());
                        })
                        .on_change(|st: &mut St, files, _| st.text_files = files.to_vec())
                        .on_preview(|st: &mut St, uid, _| st.previews.push(uid.to_owned()))
                        .build(cx),
                )
                .child(
                    Upload::new(
                        "up-pic-sort",
                        vec![
                            UploadFile { uid: "p1".into(), name: "a.png".into(), status: UploadStatus::Done },
                            UploadFile { uid: "p2".into(), name: "b.png".into(), status: UploadStatus::Done },
                        ],
                    )
                    .picture()
                    .draggable_list(true)
                    .build(cx),
                )
        },
        (480.0, 480.0),
    );
    h.settle_all();
    assertions::assert_no_duplicate_keys(h.runtime());

    // Short click on filename opens preview without dragging
    h.click_key("up-sort/name-u1");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().previews, vec!["u1"]);
    assert!(h.state().reorders.is_empty());

    // Escape cancels drag without mutating order
    let (_, y1) = key_center(h.runtime(), "up-sort/file-u1");
    let (_, y3) = key_center(h.runtime(), "up-sort/file-u3");
    h.drag_and_cancel_with_escape("up-sort/file-u1", (0.0, y3 - y1), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(h.state().reorders.is_empty());

    // Commit drag moves u1 to slot u3
    h.drag_key("up-sort/file-u1", (0.0, y3 - y1), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(
        h.state().text_files.iter().map(|f| f.uid.as_str()).collect::<Vec<_>>(),
        vec!["u2", "u3", "u1"]
    );
    assert_eq!(h.state().reorders.last().unwrap(), &vec!["u2", "u3", "u1"]);

    // Uncontrolled Picture list drag also reorders in place
    let (_, py1) = key_center(h.runtime(), "up-pic-sort/file-p1");
    let (_, py2) = key_center(h.runtime(), "up-pic-sort/file-p2");
    assert!(py1 < py2);
    h.drag_key("up-pic-sort/file-p1", (0.0, py2 - py1), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(find_el(&h, "up-pic-sort/file-p2").rect[1] < find_el(&h, "up-pic-sort/file-p1").rect[1]);
    assertions::assert_no_sticky_mouse_focus(h.runtime());
    assert!(h.runtime().next_wake().is_none());
}

#[test]
fn tabs_builtin_draggable_tabs_horizontal_vertical_and_escape() {
    #[derive(Clone)]
    struct St {
        order: Vec<String>,
        active: String,
    }

    let init = St {
        order: vec!["a".into(), "b".into(), "c".into()],
        active: "a".into(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            let panes: Vec<TabPane> = s
                .order
                .iter()
                .map(|k| TabPane::new(k.clone(), format!("Tab {k}"), text(format!("Body {k}"))))
                .collect();
            let v_panes = vec![
                TabPane::new("v1", "V1", text("V1")),
                TabPane::new("v2", "V2", text("V2")),
            ];
            col()
                .padding(16.0)
                .gap(16.0)
                .w(460.0)
                .child(
                    Tabs::new("htabs", s.active.clone(), panes)
                        .draggable_tabs(true)
                        .on_change(|st: &mut St, k, _| st.active = k.to_owned())
                        .on_tab_reorder(|st: &mut St, keys, _| st.order = keys.to_vec())
                        .build(cx),
                )
                .child(
                    Tabs::new("vtabs", "v1", v_panes)
                        .position(TabPosition::Left)
                        .draggable_tabs(true)
                        .build(cx),
                )
        },
        (520.0, 340.0),
    );
    h.settle_all();
    assertions::assert_no_duplicate_keys(h.runtime());

    // Click switches tab cleanly
    h.click_key("htabs/tab-b");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().active, "b");

    // Escape cancels horizontal drag
    let (xa, _) = key_center(h.runtime(), "htabs/tab-a");
    let (xc, _) = key_center(h.runtime(), "htabs/tab-c");
    h.drag_and_cancel_with_escape("htabs/tab-a", (xc - xa, 0.0), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().order, vec!["a", "b", "c"]);

    // Commit horizontal drag reorders a -> c
    h.drag_key("htabs/tab-a", (xc - xa, 0.0), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().order, vec!["b", "c", "a"]);

    // Vertical uncontrolled drag reorders v1 -> v2
    let (_, yv1) = key_center(h.runtime(), "vtabs/tab-v1");
    let (_, yv2) = key_center(h.runtime(), "vtabs/tab-v2");
    assert!(yv1 < yv2);
    h.drag_key("vtabs/tab-v1", (0.0, yv2 - yv1), 8);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(find_el(&h, "vtabs/tab-v2").rect[1] < find_el(&h, "vtabs/tab-v1").rect[1]);
    assert!(h.runtime().next_wake().is_none());
}

#[test]
fn modal_and_float_button_dnd_cumulative_clamping_and_tree_zones() {
    #[derive(Clone)]
    struct St {
        modal_open: bool,
        fb_clicks: usize,
        tree_drops: Vec<(String, String, TreeDropPosition)>,
        tree_events: Vec<String>,
    }

    let init = St {
        modal_open: true,
        fb_clicks: 0,
        tree_drops: Vec::new(),
        tree_events: Vec::new(),
    };

    let mut h = RuneTestHarness::new(
        init,
        |s: &St, cx: &UiCtx| {
            Modal::new("clamp-dlg", s.modal_open, "Drag Me", text("Body"))
                .width(300.0)
                .centered(true)
                .draggable(true)
                .on_cancel(|st: &mut St, _| st.modal_open = false)
                .build(cx);

            let tree_nodes = vec![
                TreeNode::new("t0", "Node 0"),
                TreeNode::new("t1", "Node 1"),
                TreeNode::new("t2", "Node 2"),
            ];
            col()
                .w_full()
                .h_full()
                .padding(24.0)
                .gap(16.0)
                .child(
                    Tree::new("dnd-tree", tree_nodes)
                        .draggable(true)
                        .on_drag_start(|st: &mut St, info| st.tree_events.push(format!("S:{}", info.key)))
                        .on_drag_enter(|st: &mut St, info| st.tree_events.push(format!("E:{}", info.key)))
                        .on_drag_end(|st: &mut St, info| st.tree_events.push(format!("X:{}", info.key)))
                        .on_drop(|st: &mut St, info| {
                            st.tree_drops.push((info.drag_key.clone(), info.drop_key.clone(), info.drop_position));
                        })
                        .build(cx),
                )
                .child(
                    FloatButton::new()
                        .key("fb-multi")
                        .draggable(true)
                        .on_press(|st: &mut St| st.fb_clicks += 1)
                        .build(cx),
                )
        },
        (600.0, 420.0),
    );
    h.settle_all();

    // 1. Modal cumulative drag clamped cleanly within [0..600, 0..420] viewport bounds
    h.drag_key("clamp-dlg/title", (400.0, 300.0), 8);
    h.settle_all();
    let clamped = find_el(&h, "clamp-dlg").rect;
    assert!(
        clamped[0] >= -0.5 && clamped[0] + clamped[2] <= 600.5,
        "Modal X must clamp inside viewport [0, 600]: {clamped:?}"
    );
    assert!(
        clamped[1] >= -0.5 && clamped[1] + clamped[3] <= 420.5,
        "Modal Y must clamp inside viewport [0, 420]: {clamped:?}"
    );

    // Close modal to interact with Tree and FloatButton underneath
    h.update_state(|st, _| st.modal_open = false);
    h.settle_all();

    // 2. FloatButton short click fires on_press, cumulative drag moves twice without drift
    h.click_key("fb-multi");
    h.settle_all();
    assert_eq!(h.state().fb_clicks, 1);
    let fb0 = find_el(&h, "fb-multi").rect;
    h.drag_key("fb-multi", (40.0, 20.0), 6);
    h.settle_all();
    h.drag_key("fb-multi", (30.0, -10.0), 6);
    h.settle_all();
    let fb2 = find_el(&h, "fb-multi").rect;
    assert!((fb2[0] - (fb0[0] + 70.0)).abs() < 2.5, "cumulative X drift: {fb0:?} -> {fb2:?}");
    assert!((fb2[1] - (fb0[1] + 10.0)).abs() < 2.5, "cumulative Y drift: {fb0:?} -> {fb2:?}");

    // 3. Tree drop Inside center band of t1 + lifecycle callbacks + 0-FPS idle
    let (tx0, ty0) = key_center(h.runtime(), "dnd-tree/node-t0");
    let (_, ty1) = key_center(h.runtime(), "dnd-tree/node-t1");
    h.drag_key("dnd-tree/node-t0", (0.0, ty1 - ty0), 8);
    h.settle_all();
    assert_eq!(
        h.state().tree_drops,
        vec![("t0".to_owned(), "t1".to_owned(), TreeDropPosition::Inside)]
    );
    assert!(h.state().tree_events.iter().any(|e| e == "S:t0"));
    assert!(h.state().tree_events.iter().any(|e| e == "X:t0"));
    assert!(tx0 > 0.0);
    assert!(h.runtime().next_wake().is_none());
}
