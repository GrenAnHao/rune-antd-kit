//! Intra-panel tab reordering and cross-panel dock drag-and-drop powered by
//! `antd_primitives::dnd` (`DndContext`, two-level custom `CollisionDetection`, and Portal
//! `DragOverlay`).

use std::rc::Rc;

use rune::{Color, Cursor, El, Shadow, StateAccess, Tx, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::dnd::{
    CollisionArgs, CollisionDetection, DndContext, DndData, DndHandle, DndId, DragEndEvent,
    DragOverlay, DragOverlayStyle,
};
use antd_tokens::theme::AntTheme;

/// State-erased callback invoked when standalone [`DockPanel`](super::DockPanel) tabs are reordered.
pub type TabReorderFn = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;

pub(crate) const ITEM_TYPE_PANEL: &str = "dock-panel";
pub(crate) const ITEM_TYPE_TAB: &str = "dock-tab";

/// Shared drag-and-drop binding passed from [`SplitWorkspace`](super::SplitWorkspace) into child
/// [`DockPanel`](super::DockPanel)s (or created locally for standalone draggable panels).
#[derive(Clone)]
pub(crate) struct DockDndCtx {
    pub dnd: DndHandle,
    pub dock_id: String,
    pub cross_panel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DockDropAction {
    Reorder {
        dock_id: String,
        from: usize,
        to: usize,
    },
    MoveAcross {
        src_dock_id: String,
        tab_id: String,
        dst_dock_id: String,
        insert_index: Option<usize>,
    },
}

pub(crate) fn panel_drop_id(dock_id: &str) -> String {
    format!("dock-panel-drop::{dock_id}")
}

pub(crate) fn tab_dnd_id(dock_id: &str, tab_id: &str) -> String {
    format!("dock-tab::{dock_id}::{tab_id}")
}

/// Two-level collision strategy:
/// 1. Match the smallest-area `dock-panel` containing `pointer`.
/// 2. Inside that panel, if `pointer` is near the tab bar Y-band, match the closest `dock-tab` by X
///    center distance; otherwise fall back to the panel drop target itself (supports empty panels
///    and body-area drops).
/// 3. For single-panel standalone strips, if `pointer` drifts slightly outside the panel, fall back
///    to closest `dock-tab` by X center distance.
pub(crate) fn dock_collision_detection(args: &CollisionArgs<'_>) -> Option<DndId> {
    let [px, py] = args.pointer;
    let mut best_panel: Option<(f32, &str, &str)> = None;
    let mut panel_count = 0usize;

    for entry in args.droppables {
        if entry.disabled || entry.data.item_type.as_deref() != Some(ITEM_TYPE_PANEL) {
            continue;
        }
        panel_count += 1;
        let r = entry.rect;
        if px >= r[0] && px <= r[0] + r[2].max(0.0) && py >= r[1] && py <= r[1] + r[3].max(0.0) {
            let area = r[2].max(0.0) * r[3].max(0.0);
            if let Some(dock_id) = entry.data.container_id.as_deref()
                && best_panel.is_none_or(|(b_area, _, _)| area < b_area)
            {
                best_panel = Some((area, dock_id, entry.id.as_str()));
            }
        }
    }

    if let Some((_, target_dock, panel_id)) = best_panel {
        let mut best_tab: Option<(f32, &str)> = None;
        let mut near_tab_bar = false;
        for entry in args.droppables {
            if entry.disabled
                || entry.data.item_type.as_deref() != Some(ITEM_TYPE_TAB)
                || entry.data.container_id.as_deref() != Some(target_dock)
            {
                continue;
            }
            let r = entry.rect;
            if py >= r[1] - 10.0 && py <= r[1] + r[3] + 10.0 {
                near_tab_bar = true;
            }
            let cx = r[0] + r[2] * 0.5;
            let dx = (px - cx).abs();
            if best_tab.is_none_or(|(bdx, _)| dx < bdx) {
                best_tab = Some((dx, entry.id.as_str()));
            }
        }
        if near_tab_bar && let Some((_, tid)) = best_tab {
            return Some(tid.to_owned());
        }
        return Some(panel_id.to_owned());
    }

    if panel_count <= 1 {
        let mut best_tab: Option<(f32, &str)> = None;
        for entry in args.droppables {
            if entry.disabled || entry.data.item_type.as_deref() != Some(ITEM_TYPE_TAB) {
                continue;
            }
            let cx = entry.rect[0] + entry.rect[2] * 0.5;
            let dx = (px - cx).abs();
            if best_tab.is_none_or(|(bdx, _)| dx < bdx) {
                best_tab = Some((dx, entry.id.as_str()));
            }
        }
        return best_tab.map(|(_, id)| id.to_owned());
    }

    None
}

/// Resolves a completed [`DragEndEvent`] into a pure [`DockDropAction`], if valid.
pub(crate) fn resolve_dock_drop(ev: &DragEndEvent) -> Option<DockDropAction> {
    let over = ev.over.as_ref()?;
    let src_dock = ev.active.data.container_id.as_deref()?;
    let src_tab = ev.active.data.tag.as_deref()?;
    let src_idx = ev.active.data.index?;

    match over.data.item_type.as_deref()? {
        ITEM_TYPE_TAB => {
            let dst_dock = over.data.container_id.as_deref()?;
            let dst_idx = over.data.index?;
            let place_after = ev.pointer[0] > over.rect[0] + over.rect[2] * 0.5;
            if src_dock == dst_dock {
                if over.data.tag.as_deref() == Some(src_tab) {
                    return None;
                }
                let insert_pos = dst_idx + usize::from(place_after);
                let to = if src_idx < insert_pos {
                    insert_pos.saturating_sub(1)
                } else {
                    insert_pos
                };
                (src_idx != to).then(|| DockDropAction::Reorder {
                    dock_id: src_dock.to_owned(),
                    from: src_idx,
                    to,
                })
            } else {
                Some(DockDropAction::MoveAcross {
                    src_dock_id: src_dock.to_owned(),
                    tab_id: src_tab.to_owned(),
                    dst_dock_id: dst_dock.to_owned(),
                    insert_index: Some(dst_idx + usize::from(place_after)),
                })
            }
        }
        ITEM_TYPE_PANEL => {
            let dst_dock = over.data.container_id.as_deref()?;
            if src_dock == dst_dock {
                return None;
            }
            Some(DockDropAction::MoveAcross {
                src_dock_id: src_dock.to_owned(),
                tab_id: src_tab.to_owned(),
                dst_dock_id: dst_dock.to_owned(),
                insert_index: None,
            })
        }
        _ => None,
    }
}

pub(crate) fn open_dock_dnd(
    cx: &UiCtx,
    dnd_id: String,
    on_drop: impl Fn(StateAccess<'_>, DockDropAction, &mut Tx) + 'static,
) -> DndHandle {
    DndContext::new(dnd_id)
        .activation_distance(6.0)
        .collision_detection(CollisionDetection::Custom(Rc::new(dock_collision_detection)))
        .on_drag_end_erased(move |s, ev, tx| {
            if let Some(action) = resolve_dock_drop(ev) {
                on_drop(s, action, tx);
            }
        })
        .open(cx)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn decorate_dock_tab_dnd(
    tab_btn: El,
    pill: El,
    panel_key: &str,
    tab_id: &str,
    tab_title: &str,
    idx: usize,
    disabled: bool,
    ctx: &DockDndCtx,
    theme: &AntTheme,
) -> (El, El, Option<El>) {
    let dnd_id = tab_dnd_id(&ctx.dock_id, tab_id);
    let data = DndData::container(ctx.dock_id.clone())
        .with_type(ITEM_TYPE_TAB)
        .with_tag(tab_id.to_owned())
        .with_index(idx)
        .with_extra(tab_title.to_owned());

    let draggable = ctx
        .dnd
        .draggable(dnd_id.clone())
        .data(data.clone())
        .disabled(disabled)
        .cursor(Cursor::Pointer, Cursor::Grabbing);
    let tab_btn = if disabled {
        tab_btn
    } else {
        draggable.attach_listeners(tab_btn.selectable(false))
    };

    let droppable = ctx.dnd.droppable(dnd_id.clone()).data(data).disabled(disabled);
    let mut pill = droppable.attach(pill);
    let mut indicator = None;

    if let Some(active) = ctx.dnd.active().filter(|a| a.active) {
        if active.id == dnd_id {
            pill = pill.opacity(0.40);
        } else if active.over_id.as_deref() == Some(dnd_id.as_str())
            && let Some(rect) = ctx.dnd.snapshot_rect_of(&dnd_id)
        {
            let on_right = active.pointer[0] > rect[0] + rect[2] * 0.5;
            let mut bar = el()
                .key(format!("{panel_key}/tab-drop/{tab_id}"))
                .w(2.0)
                .fill(theme.primary.base)
                .inert()
                .instant_changes();
            bar = if on_right {
                bar.pin(None, Some(2.0), Some(0.0), Some(2.0))
            } else {
                bar.pin(Some(0.0), Some(2.0), None, Some(2.0))
            };
            indicator = Some(bar);
        }
    }
    (tab_btn, pill, indicator)
}

pub(crate) fn attach_panel_drop_zone(
    root: El,
    panel_key: &str,
    ctx: &DockDndCtx,
    theme: &AntTheme,
) -> El {
    let pid = panel_drop_id(&ctx.dock_id);
    let droppable = ctx
        .dnd
        .droppable(pid.clone())
        .data(DndData::container(ctx.dock_id.clone()).with_type(ITEM_TYPE_PANEL));
    let mut out = droppable.attach(root);

    if ctx.cross_panel
        && let Some(active) = ctx.dnd.active().filter(|a| a.active)
        && active.over_id.as_deref() == Some(pid.as_str())
        && active.data.container_id.as_deref() != Some(ctx.dock_id.as_str())
    {
        out = out.child(
            el().key(format!("{panel_key}/panel-drop-highlight"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .border(2.0, theme.primary.base)
                .fill(theme.primary.bg.alpha(0.24))
                .inert()
                .instant_changes(),
        );
    }
    out
}

pub(crate) fn push_dock_drag_overlay(cx: &UiCtx, dnd: &DndHandle, overlay_key: String) {
    let theme = cx.theme();
    let tab_font = if theme.compact {
        theme.font_sm()
    } else {
        theme.font_base()
    };
    DragOverlay::new(dnd)
        .key(overlay_key)
        .style(DragOverlayStyle::Raw)
        .push(cx, |active| {
            let label = active
                .data
                .extra::<String>()
                .cloned()
                .or_else(|| active.data.tag.clone())
                .unwrap_or_else(|| active.id.clone());
            let shadow_c = Color::BLACK.alpha(if theme.dark { 0.45 } else { 0.16 });
            row()
                .w_full()
                .h_full()
                .px(theme.padding_xs.max(8.0))
                .center_y()
                .fill(theme.color_bg_elevated)
                .border(1.0, theme.primary.border)
                .radius(theme.border_radius_xs)
                .box_shadow(Shadow {
                    y: 6.0,
                    blur: 14.0,
                    color: shadow_c,
                    ..Shadow::default()
                })
                .child(
                    text(label)
                        .font(tab_font)
                        .color(theme.color_text)
                        .truncate(),
                )
        });
}

#[cfg(test)]
mod tests {
    use rune::{Key, KeyEvent, Mods};

    use antd_primitives::testing::drivers::key_center;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};

    use crate::dock::{DockPanel, DockTab, DockTabState, SplitAxis, SplitWorkspace, WorkspaceNode};

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing key {key}"))
            .rect
    }

    #[test]
    fn workspace_node_reorder_and_move_tab_preserve_active_invariants() {
        let mut ws = WorkspaceNode::split(
            "root",
            SplitAxis::Horizontal,
            vec![
                WorkspaceNode::dock(
                    "left",
                    vec![DockTabState::new("a", "A"), DockTabState::new("b", "B")],
                ),
                WorkspaceNode::dock("right", vec![]),
            ],
        );
        assert!(ws.reorder_tab("left", 0, 1));
        if let Some(WorkspaceNode::Dock { tabs, .. }) = ws.find("left") {
            assert_eq!(tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["b", "a"]);
        }

        // Move active tab "a" into empty "right" dock -> left activates "b", right activates "a"
        assert!(ws.move_tab("left", "a", "right", None));
        if let Some(WorkspaceNode::Dock { tabs, active_tab, .. }) = ws.find("left") {
            assert_eq!(tabs.len(), 1);
            assert_eq!(active_tab, "b");
        }
        if let Some(WorkspaceNode::Dock { tabs, active_tab, .. }) = ws.find("right") {
            assert_eq!(tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
            assert_eq!(active_tab, "a");
        }
    }

    #[test]
    fn standalone_dock_panel_drag_reorder_escape_and_click_switch() {
        #[derive(Default)]
        struct St {
            orders: Vec<Vec<String>>,
        }

        let mut h = RuneTestHarness::new(
            St::default(),
            |_, cx| {
                DockPanel::new("solo")
                    .draggable_tabs(true)
                    .tabs([
                        DockTab::new("t1", "Alpha", "Body 1"),
                        DockTab::new("t2", "Beta", "Body 2"),
                        DockTab::new("t3", "Gamma", "Body 3"),
                    ])
                    .on_tab_reorder::<St>(|s, ids, _| s.orders.push(ids.to_vec()))
                    .build(cx)
            },
            (480.0, 220.0),
        );
        h.settle_all();
        assertions::assert_no_duplicate_keys(h.runtime());

        // Short click switches active tab without reordering
        h.click_key("dock-panel-solo/tab/t2");
        h.settle_all();
        assert!(has_key(&h, "dock-panel-solo/content/t2"));
        assert!(h.state().orders.is_empty());

        // Escape cancels drag
        let (x1, y1) = key_center(h.runtime(), "dock-panel-solo/tab/t1");
        let r3 = rect_of(&h, "dock-panel-solo/tab-pill/t3");
        let target_x = r3[0] + r3[2] * 0.85;
        h.drag_and_cancel_with_escape("dock-panel-solo/tab/t1", (target_x - x1, 0.0), 6);
        h.settle_all();
        assert!(h.state().orders.is_empty());

        // Committed drag past right half of t3 reorders t1 to end
        h.drag_key("dock-panel-solo/tab/t1", (target_x - x1, 0.0), 6);
        h.settle_all();
        assert_eq!(
            h.state().orders.last().map(Vec::as_slice),
            Some(["t2", "t3", "t1"].map(str::to_owned).as_slice())
        );
        assert!(y1 > 0.0);
        h.runtime_mut().pointer_leave();
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn split_workspace_cross_panel_drag_overlay_escape_empty_drop_and_matrix() {
        let init = WorkspaceNode::split(
            "root",
            SplitAxis::Horizontal,
            vec![
                WorkspaceNode::dock(
                    "left",
                    vec![DockTabState::new("files", "Files"), DockTabState::new("search", "Search")],
                ),
                WorkspaceNode::split(
                    "right",
                    SplitAxis::Vertical,
                    vec![
                        WorkspaceNode::dock("editor", vec![DockTabState::new("main", "main.rs")]),
                        WorkspaceNode::dock("empty", vec![]),
                    ],
                )
                .with_ratios(vec![0.5, 0.5]),
            ],
        )
        .with_ratios(vec![0.4, 0.6]);

        let mut h = RuneTestHarness::new(
            init.clone(),
            |layout, cx| {
                SplitWorkspace::controlled("ide", layout.clone())
                    .draggable_tabs(true)
                    .tab_content("files", "Files body")
                    .tab_content("search", "Search body")
                    .tab_content("main", "Main body")
                    .on_change::<WorkspaceNode>(|s, next, _| *s = next)
                    .build(cx)
            },
            (720.0, 420.0),
        );
        h.settle_all();
        assertions::assert_no_duplicate_keys(h.runtime());

        // 1. Mid-drag across split into editor shows Portal DragOverlay & drop bar, Escape cancels
        let (sx, sy) = key_center(h.runtime(), "dock-panel-ide/left/tab/files");
        let ed_r = rect_of(&h, "dock-panel-ide/editor/tab-pill/main");
        let ex = ed_r[0] + ed_r[2] * 0.85;
        let ey = ed_r[1] + ed_r[3] * 0.5;
        h.runtime_mut().pointer_move(sx, sy);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_down(sx, sy);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_move(ex, ey);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "ws-ide/tab-drag-overlay"), "Portal DragOverlay must mount across panels");
        assert!(has_key(&h, "dock-panel-ide/editor/tab-drop/main"), "Drop indicator bar must render");

        let esc = KeyEvent { key: Key::Escape, mods: Mods::default() };
        h.runtime_mut().key(esc.clone());
        let _ = h.runtime_mut().key_up(esc);
        h.pump_frames(1, 1.0 / 60.0);
        h.runtime_mut().pointer_up(ex, ey);
        h.settle_all();
        assert!(!has_key(&h, "ws-ide/tab-drag-overlay"));
        assert!(has_key(&h, "dock-panel-ide/left/tab/files"), "Escape must keep files in left dock");

        // 2. Commit cross-panel drag: files -> editor after main.rs
        h.drag_key("dock-panel-ide/left/tab/files", (ex - sx, ey - sy), 8);
        h.settle_all();
        if let Some(WorkspaceNode::Dock { tabs, active_tab, .. }) = h.state().find("editor") {
            assert_eq!(tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["main", "files"]);
            assert_eq!(active_tab, "files");
        } else {
            panic!("missing editor dock");
        }

        // 3. Drag search into empty bottom-right dock panel body
        let (sx2, sy2) = key_center(h.runtime(), "dock-panel-ide/left/tab/search");
        let (emx, emy) = key_center(h.runtime(), "dock-panel-ide/empty");
        h.drag_key("dock-panel-ide/left/tab/search", (emx - sx2, emy - sy2), 8);
        h.settle_all();
        if let Some(WorkspaceNode::Dock { tabs, active_tab, .. }) = h.state().find("empty") {
            assert_eq!(tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["search"]);
            assert_eq!(active_tab, "search");
        } else {
            panic!("missing empty dock");
        }
        assert!(h.next_wake().is_none());

        // 4. 8-way theme/density/locale matrix sanity check
        run_matrix(
            (640.0, 360.0),
            move || init.clone(),
            |layout, cx| {
                SplitWorkspace::controlled("ide-m", layout.clone())
                    .draggable_tabs(true)
                    .build(cx)
            },
            |harness, _case| {
                harness.settle_all();
                assertions::assert_no_duplicate_keys(harness.runtime());
                assert!(harness.next_wake().is_none());
            },
        );
    }
}
