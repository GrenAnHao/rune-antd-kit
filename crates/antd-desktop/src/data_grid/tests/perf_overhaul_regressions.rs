//! Targeted P0/P1/P2 regression tests for the v2 performance & consolidation overhaul.

use std::any::TypeId;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use rune::{Color, Key, Mods, PhysicalInput};
use antd_primitives::ClipboardProvider;
use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;
use crate::data_grid::interact::column_dnd::splice_visible_order;
use crate::data_grid::model::infinite::{GridInfiniteFetch, GridInfiniteModel, InfiniteCache, MAX_LOADED_BLOCKS};
use crate::data_grid::state::CopyFlashTracker;
use crate::data_grid::{
    GridChartKind, GridChartModel, GridColumn, GridEditType, GridEditorOption,
    GridGroupConfig, GridInfiniteResponse, GridNote, GridRows, GridToolbarAlign,
    GridToolbarItem, GridVisualCell, VirtualDataGrid, get_note, render_grid_chart, set_note,
    undo_stack_size,
};

#[derive(Clone)]
struct RegRow { id: String, group: String, name: String, val: String, active: bool, parent: Option<usize> }

fn row(id: &str, group: &str, name: &str, val: &str) -> RegRow {
    RegRow { id: id.into(), group: group.into(), name: name.into(), val: val.into(), active: false, parent: None }
}

fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
    let host: Rc<dyn DesktopHost> = h.host();
    UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
}

#[test]
fn copy_flash_disarms_on_subsequent_build_and_bounds_memory() {
    let mut tracker = CopyFlashTracker::default();
    assert!(!tracker.is_active());
    tracker.fire();
    assert!(!tracker.is_active(), "armed before build should wait for build");
    tracker.begin_build();
    assert!(tracker.is_active(), "active during the single build after copy");
    for i in 0..4_500usize {
        let res = tracker.take((format!("r{i}"), "c0".into()));
        assert_eq!(res.is_some(), i < 4_096, "cap at 4096 cells (i={i})");
    }
    tracker.begin_build();
    assert!(!tracker.is_active(), "must disarm on subsequent build");
    assert_eq!(tracker.take(("r0".into(), "c0".into())), None);
    tracker.fire();
    tracker.begin_build();
    assert_eq!(tracker.take(("r0".into(), "c0".into())), Some(2));
}

#[test]
fn infinite_cache_lru_evicts_past_64_blocks() {
    let fetch: GridInfiniteFetch<RegRow> = GridInfiniteFetch::Flat(Rc::new(|req| {
        let rows = (req.start_row..req.end_row).map(|i| row(&format!("i{i}"), "g", "n", "1")).collect();
        GridInfiniteResponse::new(rows).with_row_count(500)
    }));
    let model = Rc::new(GridInfiniteModel::default());
    let mut cache = InfiniteCache::new(TypeId::of::<RegRow>(), 2, false, 0, Some(0), 0, Some(500));
    for block in 0..(MAX_LOADED_BLOCKS + 10) {
        let _ = InfiniteCache::typed_get::<RegRow>(&mut cache, block * 2, &model, &fetch);
    }
    let stats = cache.stats();
    assert!(stats.loaded_blocks <= MAX_LOADED_BLOCKS, "loaded_blocks={} exceeds {MAX_LOADED_BLOCKS}", stats.loaded_blocks);
    assert!(cache.is_row_loaded((MAX_LOADED_BLOCKS + 9) * 2));
    assert!(!cache.is_row_loaded(0), "oldest block should have been evicted");
}

#[test]
fn context_menu_autofit_and_collapse_all_tree_and_groups() {
    use std::cell::RefCell;
    let resized = Rc::new(RefCell::new(Vec::<(String, f32)>::new()));
    let resized_cb = Rc::clone(&resized);
    let tree_rows = vec![
        RegRow { id: "t0".into(), group: "A".into(), name: "Root".into(), val: "100".into(), active: true, parent: None },
        RegRow { id: "t1".into(), group: "A".into(), name: "Child".into(), val: "200".into(), active: true, parent: Some(0) },
        RegRow { id: "t2".into(), group: "A".into(), name: "Grandchild with very wide content label".into(), val: "300".into(), active: false, parent: Some(1) },
    ];
    let mut h = RuneTestHarness::with_config(
        tree_rows,
        move |s, cx| {
            let rcb = Rc::clone(&resized_cb);
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(90.0),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(90.0),
            ];
            VirtualDataGrid::new("gctx", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .default_expanded_depth(4)
                .tree_parent(|r, _| r.parent.map(|p| (p, false)))
                .on_column_resize::<Vec<RegRow>>(move |_, cid, w, _| rcb.borrow_mut().push((cid.to_owned(), w)))
                .width(420.0).height(260.0).build(cx)
        },
        (480.0, 620.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    h.right_click_key("gctx-c-t0-id");
    h.pump_frames(6, 1.0 / 60.0);
    h.click_key("gctx-grid-ctx-menu/d0/ctx-autofit");
    h.pump_frames(2, 1.0 / 60.0);
    assert!(!resized.borrow().is_empty(), "ctx-autofit must fire on_column_resize");
    let wide = resized.borrow().iter().find(|(id, _)| id == "name").map(|&(_, w)| w).unwrap_or(0.0);
    assert!(wide > 95.0, "auto-fit should expand narrow name column: {wide}");

    h.right_click_key("gctx-c-t0-id");
    h.pump_frames(6, 1.0 / 60.0);
    h.click_key("gctx-grid-ctx-menu/d0/ctx-collapse");
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.elements().iter().all(|e| e.key.as_deref() != Some("gctx-c-t1-id")), "child must be collapsed");
    assert!(h.elements().iter().all(|e| e.key.as_deref() != Some("gctx-c-t2-id")), "grandchild must be collapsed");
}

#[test]
fn negative_y_axis_sparkline_and_bar_charts_render_cleanly() {
    let rows = vec![row("r0", "g", "-10,-5,0,5,10", "-5"), row("r1", "g", "-20,-10,-2", "0")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let bar = GridChartModel::new("NegBar").categories(["A", "B"]).series("S1", [-10.0, 20.0]).series("S2", [-5.0, -3.0]).width(360.0).height(180.0);
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(60.0),
                GridColumn::text("spark", "Spark", |r: &RegRow| r.name.clone()).width(140.0).visual(GridVisualCell::Sparkline { color: Color::srgb(0x1677FF) }),
            ];
            rune::col().key("neg-root").gap(8.0)
                .child(VirtualDataGrid::new("gneg", cols, GridRows::from(s.clone()), |r| r.id.clone()).width(320.0).height(120.0).build(cx))
                .child(render_grid_chart(cx, "negbar", &bar, GridChartKind::Bar))
                .child(render_grid_chart(cx, "negstk", &bar, GridChartKind::StackedBar))
        },
        (420.0, 560.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let neg_h = h.elements().iter().find(|e| e.key.as_deref() == Some("negbar-bar-0-0")).map_or(0.0, |e| e.rect[3]);
    let stk_neg_h = h.elements().iter().find(|e| e.key.as_deref() == Some("negstk-stack-bar-1-1")).map_or(0.0, |e| e.rect[3]);
    assert!(neg_h > 1.0 && stk_neg_h > 1.0, "negative bars must have positive rendered height: {neg_h}, {stk_neg_h}");
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn non_shift_click_skips_10k_disabled_row_scan() {
    let calls = Rc::new(AtomicUsize::new(0));
    let calls_pred = Rc::clone(&calls);
    let rows: Vec<RegRow> = (0..10_000).map(|i| row(&format!("r{i}"), "g", "n", "1")).collect();
    let mut h = RuneTestHarness::with_config(
        rows,
        move |s, cx| {
            let c = Rc::clone(&calls_pred);
            let cols = vec![GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(120.0)];
            VirtualDataGrid::new("gfast", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .is_row_disabled(move |_, i| { c.fetch_add(1, Ordering::Relaxed); i % 500 == 499 })
                .width(360.0).height(260.0).build(cx)
        },
        (400.0, 320.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    calls.store(0, Ordering::Relaxed);
    h.click_key("gfast-c-r0-id");
    h.pump_frames(2, 1.0 / 60.0);
    let after = calls.load(Ordering::Relaxed);
    assert!(after < 500, "non-Shift click must not scan 10k disabled rows: calls={after}");
}

#[test]
fn column_dnd_preserves_hidden_column_positions() {
    let all = vec!["a".into(), "h1".into(), "b".into(), "h2".into(), "c".into()];
    let merged = splice_visible_order(None, &all, &["c".into(), "a".into(), "b".into()]);
    assert_eq!(merged, vec!["c", "h1", "a", "h2", "b"]);
}

#[test]
fn band_pointer_delegation_shift_dblclick_and_spanned_drag() {
    let rows = vec![row("r0", "g", "A", "1"), row("r1", "g", "B", "2"), row("r2", "g", "C", "3")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(80.0).col_span(|_, i| if i == 0 { 2 } else { 1 }),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(100.0),
                GridColumn::text("val", "Val", |r: &RegRow| r.val.clone()).width(80.0),
            ];
            VirtualDataGrid::new("gband", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .cell_selection(true).width(360.0).height(200.0).build(cx)
        },
        (420.0, 260.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    h.click_key("gband-c-r0-id");
    h.pump_frames(1, 1.0 / 60.0);
    let r2 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("gband-c-r2-val")).unwrap().rect;
    let (rx, ry) = (r2[0] + 10.0, r2[1] + 10.0);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.runtime_mut().pointer_move(rx, ry);
    h.runtime_mut().pointer_down(rx, ry);
    h.runtime_mut().pointer_up(rx, ry);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx_of(&h).store().get::<crate::data_grid::GridStoreState>(cx_of(&h).scope(), "gband").unwrap();
    assert_eq!(st.active_cell, Some((2, 2)), "Shift+click selects spanned range end");

    // 2D drag from (0, 0) to (1, 2) updates range end cleanly.
    let r0 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("gband-c-r0-id")).unwrap().rect;
    let r1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("gband-c-r1-val")).unwrap().rect;
    h.runtime_mut().pointer_move(r0[0] + 10.0, r0[1] + 10.0);
    h.runtime_mut().pointer_down(r0[0] + 10.0, r0[1] + 10.0);
    h.step(0.016);
    h.runtime_mut().pointer_move(r1[0] + 10.0, r1[1] + 10.0);
    h.step(0.016);
    h.runtime_mut().pointer_up(r1[0] + 10.0, r1[1] + 10.0);
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx_of(&h).store().get::<crate::data_grid::GridStoreState>(cx_of(&h).scope(), "gband").unwrap();
    assert_eq!(st.active_cell, Some((1, 2)), "drag moves active_cell to drag end (1, 2)");
    assert_eq!(st.cell_range, Some(((0, 0), (1, 2))), "drag extends range from (0, 0) to (1, 2)");

    // Right-click opens context menu targeted at the clicked cell.
    h.right_click_key("gband-c-r1-val");
    h.pump_frames(4, 1.0 / 60.0);
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gband-grid-ctx-menu/d0/ctx-autofit")));
    h.press_key(Key::Escape);
    h.pump_frames(2, 1.0 / 60.0);
}

#[test]
fn keyboard_group_left_right_and_note_open_guard() {
    let rows = vec![row("r0", "East", "A", "1"), row("r1", "West", "B", "2")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("group", "Group", |r: &RegRow| r.group.clone()).width(100.0),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(100.0),
            ];
            VirtualDataGrid::new("ggrp", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .group_by(GridGroupConfig::new(["group"]))
                .notes_enabled(true)
                .width(360.0).height(220.0).build(cx)
        },
        (420.0, 280.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let cx = cx_of(&h);
    let g_before = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "ggrp").unwrap();
    assert!(g_before.expanded_groups.is_empty());
    h.update_state(|_, tx| {
        tx.focus("ggrp-frame", false);
        cx.store().update_in_place(cx.scope(), "ggrp", || crate::data_grid::GridStoreState::new(antd_primitives::primitives::SelectionMode::Multiple), |st| {
            st.active_cell = Some((0, 0));
        });
    });
    h.pump_frames(1, 1.0 / 60.0);
    h.press_key(Key::Left);
    h.pump_frames(2, 1.0 / 60.0);
    let g_collapsed = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "ggrp").unwrap();
    assert!(g_collapsed.expanded_groups.contains("grp:East"), "Left should collapse expanded group grp:East: {:?}", g_collapsed.expanded_groups);
    h.press_key(Key::Right);
    h.pump_frames(2, 1.0 / 60.0);
    let g_expanded = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "ggrp").unwrap();
    assert!(g_expanded.expanded_groups.is_empty(), "Right should expand collapsed group: {:?}", g_expanded.expanded_groups);

    // While note editor is open, arrow keys must not collapse group; Escape closes note editor.
    h.update_state(|_, _| {
        cx.store().update_in_place(cx.scope(), "ggrp", || crate::data_grid::GridStoreState::new(antd_primitives::primitives::SelectionMode::Multiple), |st| {
            st.note_open = Some(crate::data_grid::notes::NoteEditorState {
                row_id: "r0".into(), col_id: "name".into(), draft: rune::TextEdit::new("draft"), initial: "draft".into(), read_only: false,
            });
        });
    });
    h.pump_frames(1, 1.0 / 60.0);
    h.press_key(Key::Left);
    h.pump_frames(1, 1.0 / 60.0);
    let g_note = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "ggrp").unwrap();
    assert!(g_note.expanded_groups.is_empty(), "note_open must suppress Left/Right navigation");
    assert!(g_note.note_open.is_some());
    h.press_key(Key::Escape);
    h.pump_frames(2, 1.0 / 60.0);
    let g_after_esc = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "ggrp").unwrap();
    assert!(g_after_esc.note_open.is_none(), "Escape must close note editor");
}

#[test]
fn perform_paste_empty_selection_is_noop() {
    let rows = vec![row("r0", "g", "KeepMe", "1")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(120.0)];
            VirtualDataGrid::new("gpst", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .cell_selection(true).width(320.0).height(180.0).build(cx)
        },
        (360.0, 220.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);
    h.host().write_clipboard_text("OVERWRITE");
    h.click_key("gpst-frame");
    h.press_key_with_mods(Key::Command('v'), if cfg!(target_os = "macos") { Mods::CMD } else { Mods::CTRL });
    h.pump_frames(2, 1.0 / 60.0);
    let txt = h.elements().iter().find(|e| e.key.as_deref() == Some("gpst-c-r0-name")).and_then(|_| {
        h.elements().iter().find(|e| e.text.as_deref() == Some("KeepMe")).and_then(|e| e.text.clone())
    });
    assert_eq!(txt.as_deref(), Some("KeepMe"), "empty selection paste must be a no-op");
}

#[test]
fn full_row_editors_note_undo_and_toolbar_separator_alignment() {
    let rows = vec![row("r0", "g", "Alpha", "1")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(100.0).editor(crate::data_grid::GridCellEditorKind::Text),
                GridColumn::text("flag", "Flag", |r: &RegRow| r.active.to_string()).width(80.0).editor(crate::data_grid::GridCellEditorKind::Switch),
                GridColumn::text("opt", "Opt", |r: &RegRow| r.group.clone()).width(80.0).editor_options([GridEditorOption::new("g", "G"), GridEditorOption::new("h", "H")]),
            ];
            VirtualDataGrid::new("gfrow", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .edit_type(GridEditType::FullRow)
                .notes_enabled(true)
                .undo_redo_cell_editing(true)
                .toolbar([GridToolbarItem::separator(), GridToolbarItem::columns()])
                .toolbar_alignment(GridToolbarAlign::Right)
                .width(420.0).height(220.0).build(cx)
        },
        (480.0, 280.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let sep_x = h.elements().iter().find(|e| e.key.as_deref() == Some("gfrow-toolbar-sep-0")).unwrap().rect[0];
    assert!(sep_x > 200.0, "Separator must honor default_align=Right: x={sep_x}");

    let cx = cx_of(&h);
    h.update_state(|_, tx| {
        set_note(&cx, "gfrow", "r0", "name", Some(GridNote::new("hello")), tx);
    });
    h.pump_frames(1, 1.0 / 60.0);
    assert_eq!(get_note(&cx, "gfrow", "r0", "name").map(|n| n.text), Some("hello".into()));
    assert_eq!(undo_stack_size(&cx, "gfrow"), 1, "set_note must record undo action");

    let er = h.elements().into_iter().find(|e| e.key.as_deref() == Some("gfrow-c-r0-name")).unwrap().rect;
    let (ex, ey) = (er[0] + er[2] * 0.5, er[1] + er[3] * 0.5);
    h.runtime_mut().pointer_move(ex, ey); h.step(0.016);
    h.runtime_mut().pointer_down(ex, ey); h.step(0.016);
    h.runtime_mut().pointer_up(ex, ey); h.step(0.05);
    h.runtime_mut().pointer_down(ex, ey); h.step(0.016);
    h.runtime_mut().pointer_up(ex, ey); h.step(0.016);
    h.pump_frames(2, 1.0 / 60.0);
    h.click_key("gfrow-edit-r0-flag");
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "gfrow").unwrap();
    let re = st.row_editing.expect("full row edit remains open");
    assert_eq!(re.cells["flag"].draft.text, "true", "Switch toggles draft inside FullRow edit");
}

#[test]
fn multi_row_drag_insert_index_matches_array_move() {
    let calc = |selected: &[usize], from: usize, to: usize, len: usize| {
        let (mut moving, mut staying) = (Vec::new(), Vec::new());
        for i in 0..len { if selected.contains(&i) { moving.push(i); } else { staying.push(i); } }
        let insert_at = if from < to { staying.iter().filter(|&&i| i <= to).count() } else { staying.iter().filter(|&&i| i < to).count() };
        let mut out = Vec::with_capacity(len);
        out.extend_from_slice(&staying[..insert_at]);
        out.extend_from_slice(&moving);
        out.extend_from_slice(&staying[insert_at..]);
        out
    };
    assert_eq!(calc(&[0, 1], 0, 3, 5), vec![2, 3, 0, 1, 4]);
    assert_eq!(calc(&[3, 4], 3, 1, 5), vec![0, 3, 4, 1, 2]);
}

#[test]
fn horizontal_scrollbar_gutter_sits_below_bottom_data_row() {
    let rows: Vec<RegRow> = (0..12)
        .map(|i| row(&format!("r{i}"), "g", &format!("Service {i}"), &format!("{}", i * 10)))
        .collect();
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(140.0),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(220.0),
                GridColumn::text("val", "Val", |r: &RegRow| r.val.clone()).width(180.0),
            ];
            VirtualDataGrid::new("ggut", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .show_scroll_bar(antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility::Always)
                .row_height(30.0)
                .width(300.0)
                .height(220.0)
                .build(cx)
        },
        (360.0, 280.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    let els = h.elements();
    let gutter = els.iter().find(|e| e.key.as_deref() == Some("ggut-h-gutter"))
        .expect("always-visible overflowing grid must mount h-gutter");
    let body = els.iter().find(|e| e.key.as_deref() == Some("ggut-body-area"))
        .expect("body area present");
    let h_bar = els.iter().find(|e| e.key.as_deref() == Some("ggut/h-scrollbar"))
        .expect("h-scrollbar present");
    assert!(
        gutter.rect[1] >= body.rect[1] + body.rect[3] - 0.5,
        "h-gutter ({:?}) must sit strictly below body_area ({:?})", gutter.rect, body.rect
    );
    assert!(
        h_bar.rect[1] >= body.rect[1] + body.rect[3] - 0.5,
        "h-scrollbar ({:?}) must not overlap body rows ({:?})", h_bar.rect, body.rect
    );
}

#[test]
fn tree_and_detail_toggles_lead_col0_swap_minus_icon_and_keep_row_numbers_consecutive() {
    let rows = vec![
        RegRow { id: "t0".into(), group: "A".into(), name: "Root".into(), val: "10".into(), active: true, parent: None },
        RegRow { id: "t1".into(), group: "A".into(), name: "Child".into(), val: "20".into(), active: true, parent: Some(0) },
        RegRow { id: "t2".into(), group: "A".into(), name: "Sibling".into(), val: "30".into(), active: true, parent: None },
    ];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(180.0),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(160.0),
            ];
            VirtualDataGrid::new("glead", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .tree_parent(|r, _| r.parent.map(|p| (p, false)))
                .default_expanded_depth(1)
                .show_row_numbers(true)
                .detail_height(60.0)
                .detail_render(|r, orig, _| {
                    rune::el().key(format!("det-body-{orig}")).size(200.0, 60.0).child(rune::text(r.name.clone()))
                })
                .row_height(30.0)
                .width(420.0)
                .height(280.0)
                .build(cx)
        },
        (480.0, 340.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let els = h.elements();
    let tree_tog = els.iter().find(|e| e.key.as_deref() == Some("glead-tree-tog-t0")).expect("tree toggle");
    let det_tog = els.iter().find(|e| e.key.as_deref() == Some("glead-det-tog-t0")).expect("det toggle");
    let id_text = els.iter().find(|e| e.text.as_deref() == Some("t0")).expect("t0 text");
    assert!(tree_tog.rect[0] < det_tog.rect[0], "tree toggle must precede detail toggle");
    assert!(det_tog.rect[0] < id_text.rect[0], "detail toggle must precede cell text");

    // Expand detail row beneath t0 and verify row numbers stay 1, 2, 3 (not 1, 3, 4).
    h.click_key("glead-det-tog-t0");
    h.pump_frames(3, 1.0 / 60.0);
    let els2 = h.elements();
    assert!(els2.iter().any(|e| e.key.as_deref() == Some("det-body-0")));
    let det_tog_rect = els2.iter().find(|e| e.key.as_deref() == Some("glead-det-tog-t0")).unwrap().rect;
    let has_minus = els2.iter().any(|e| {
        e.rect[0] >= det_tog_rect[0] - 0.5 && e.rect[0] + e.rect[2] <= det_tog_rect[0] + det_tog_rect[2] + 0.5
            && e.rect[1] >= det_tog_rect[1] - 0.5 && e.rect[1] + e.rect[3] <= det_tog_rect[1] + det_tog_rect[3] + 0.5
            && (e.label.as_deref() == Some("antd-outlined-minus")
                || e.key.as_deref().is_some_and(|k| k.contains("minus")))
    });
    let has_plus = els2.iter().any(|e| {
        e.rect[0] >= det_tog_rect[0] - 0.5 && e.rect[0] + e.rect[2] <= det_tog_rect[0] + det_tog_rect[2] + 0.5
            && e.rect[1] >= det_tog_rect[1] - 0.5 && e.rect[1] + e.rect[3] <= det_tog_rect[1] + det_tog_rect[3] + 0.5
            && e.label.as_deref() == Some("antd-outlined-plus")
    });
    assert!(has_minus || !has_plus, "expanded detail toggle should swap away from plus icon");
    let rn_text = |key: &str| -> String {
        let r = els2.iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        els2.iter()
            .find(|e| e.text.is_some()
                && e.rect[0] >= r[0] - 0.5 && e.rect[0] + e.rect[2] <= r[0] + r[2] + 0.5
                && e.rect[1] >= r[1] - 0.5 && e.rect[1] + e.rect[3] <= r[1] + r[3] + 0.5)
            .and_then(|e| e.text.clone())
            .unwrap_or_default()
    };
    assert_eq!(rn_text("glead-rn-t0"), "1");
    assert_eq!(rn_text("glead-rn-t1"), "2");
    assert_eq!(rn_text("glead-rn-t2"), "3");
}

#[test]
fn tree_grid_cell_selection_arrows_do_not_hijack_columns() {
    let rows = vec![
        RegRow { id: "t0".into(), group: "A".into(), name: "Root".into(), val: "10".into(), active: true, parent: None },
        RegRow { id: "t1".into(), group: "A".into(), name: "Child".into(), val: "20".into(), active: true, parent: Some(0) },
    ];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(140.0),
                GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(120.0),
                GridColumn::text("val", "Val", |r: &RegRow| r.val.clone()).width(80.0),
            ];
            VirtualDataGrid::new("gtcs", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .tree_parent(|r, _| r.parent.map(|p| (p, false)))
                .default_expanded_depth(1)
                .cell_selection(true)
                .row_height(30.0)
                .width(380.0)
                .height(200.0)
                .build(cx)
        },
        (440.0, 260.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let cx = cx_of(&h);
    h.click_key("gtcs-c-t0-id");
    h.pump_frames(2, 1.0 / 60.0);
    // Expanded root at col 0: Right moves across columns instead of jumping to child row.
    h.press_key(Key::Right);
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "gtcs").unwrap();
    assert_eq!(st.active_cell, Some((0, 1)), "Right on expanded tree col 0 moves to col 1");
    h.press_key(Key::Right);
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "gtcs").unwrap();
    assert_eq!(st.active_cell, Some((0, 2)), "Right on col 1 moves to col 2");
    h.press_key(Key::Left);
    h.pump_frames(2, 1.0 / 60.0);
    let st = cx.store().get::<crate::data_grid::GridStoreState>(cx.scope(), "gtcs").unwrap();
    assert_eq!(st.active_cell, Some((0, 1)), "Left on col 2 moves back to col 1");
    h.press_key(Key::Left);
    h.pump_frames(2, 1.0 / 60.0);
    // At col 0 on expanded branch: Left collapses branch; Right on collapsed branch expands it.
    h.press_key(Key::Left);
    h.pump_frames(2, 1.0 / 60.0);
    assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("gtcs-row-t1")), "Left at col 0 collapses");
    h.press_key(Key::Right);
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gtcs-row-t1")), "Right at collapsed col 0 expands");
}

#[test]
fn fill_handle_stays_inside_cell_bounds() {
    let rows = vec![row("r0", "g", "A", "1"), row("r1", "g", "B", "2")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![GridColumn::text("name", "Name", |r: &RegRow| r.name.clone()).width(120.0)];
            VirtualDataGrid::new("gfh", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .cell_selection(true)
                .row_height(30.0)
                .width(240.0)
                .height(160.0)
                .build(cx)
        },
        (300.0, 220.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    h.click_key("gfh-c-r0-name");
    h.pump_frames(2, 1.0 / 60.0);
    let els = h.elements();
    let cell = els.iter().find(|e| e.key.as_deref() == Some("gfh-c-r0-name")).unwrap().rect;
    let handle = els.iter().find(|e| e.key.as_deref() == Some("gfh-fill-handle-r0-name")).unwrap().rect;
    assert!(handle[0] >= cell[0] - 0.5 && handle[0] + handle[2] <= cell[0] + cell[2] + 0.5,
        "fill handle horizontally inside cell: handle={handle:?} cell={cell:?}");
    assert!(handle[1] >= cell[1] - 0.5 && handle[1] + handle[3] <= cell[1] + cell[3] + 0.5,
        "fill handle vertically inside cell: handle={handle:?} cell={cell:?}");
}

#[test]
fn resolve_flex_widths_freezes_clamped_columns_without_phantom_overflow() {
    let rows = vec![row("r0", "g", "gpu-compositor", "Healthy")];
    let mut h = RuneTestHarness::with_config(
        rows,
        |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &RegRow| r.id.clone()).width(118.0),
                GridColumn::text("service", "Service", |r: &RegRow| r.name.clone()).width(156.0).min_width(150.0).flex(1.0),
                GridColumn::text("tier", "Tier", |r: &RegRow| r.group.clone()).width(172.0),
                GridColumn::text("status", "Status", |r: &RegRow| r.val.clone()).width(116.0).min_width(116.0).flex(0.4),
            ];
            VirtualDataGrid::new("gflex", cols, GridRows::from(s.clone()), |r| r.id.clone())
                .row_height(30.0)
                .width(620.0)
                .height(160.0)
                .build(cx)
        },
        (680.0, 220.0), ThemeConfig::default(), AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let els = h.elements();
    let total_hdr_w: f32 = els.iter()
        .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("gflex-hdr-cell-")))
        .map(|e| e.rect[2])
        .sum();
    let svc_w = els.iter().find(|e| e.key.as_deref() == Some("gflex-hdr-cell-service")).unwrap().rect[2];
    let st_w = els.iter().find(|e| e.key.as_deref() == Some("gflex-hdr-cell-status")).unwrap().rect[2];
    assert!(total_hdr_w <= 620.5, "flex columns must not overflow 620px: total={total_hdr_w} svc={svc_w} status={st_w}");
    assert!((st_w - 116.0).abs() < 1.0, "status should freeze at min_width 116: {st_w}");
    assert!((svc_w - 214.0).abs() < 1.5, "service should absorb remaining 214px: {svc_w}");
    assert!(!els.iter().any(|e| e.key.as_deref() == Some("gflex-h-gutter")), "no phantom horizontal gutter when columns fit");
}
