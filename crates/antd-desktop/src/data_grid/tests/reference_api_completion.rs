//! Comprehensive tests covering AG Grid Reference API completion across:
//! - Unified `GridHandle`, runtime inspection structs, master-detail registry, and `GridSchema`
//! - `read_only_edit` + `on_cell_edit_request` interception across edit sources
//! - Granular lifecycle & interaction callbacks (`on_row_click`, `on_cell_click`, edit start/stop, etc.)
//! - `column_types`, `data_type_definitions` (`extends`), `ref_data`, `default_col_group_def`,
//!   `lock_visible`, `header_value_getter`, `cell_editor_selector`, `auto_size_strategy`,
//!   `auto_group_column_def`, `include_hidden_columns_in_quick_filter`, `get_find_text`
//! - Keyboard interception hooks (`suppress_keyboard_event`, `navigate_to_next_cell`, `tab_to_next_cell`)
//! - Row-number click-to-select
//! - Tree-mode `is_row_master` + `detail_height_fn` parity
//! - SSRM pivot params, failed-block retry, route refresh, `pinned_bottom_totals`, and in-place transactions
//! - Async transaction `flush_async_if_due` auto-flush window
//! - Cross-grid `GridRowDropZone` registry & dispatch
//! - `GridChartKind::Combo` rendering and Excel `auto_filter` / `as_table` / `column_widths` OOXML
//! - 100k-row `GridHandle` O(1) lazy inspection sanity check

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{Key, Tx, TxHandler, col, el, text};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use crate::data_grid::export::excel::{GridExcelExportOptions, build_xlsx_with_options};
use crate::data_grid::state::GridStoreState;
use crate::data_grid::{
    GridAutoGroupColumnDef, GridAutoSizeStrategy, GridCellDataType, GridCellEditEvent,
    GridCellEditRequest, GridCellEditorKind, GridCellValue, GridChartEventKind, GridChartKind,
    GridChartModel, GridColumn, GridColumnGroup, GridDataTypeDef, GridDefaultColDef,
    GridDefaultColGroupDef, GridEditSource, GridEditType, GridHandle, GridInfiniteRequest,
    GridInfiniteResponse, GridMutableRows, GridNavDecision, GridNavigateCellParams, GridPin,
    GridPinnedRow, GridRowDropZone, GridRowPin, GridRows, GridSelectAllScope, GridSortOrder,
    GridSortState, GridTransaction, GridTransactionResult, VirtualDataGrid,
    apply_server_side_transaction, dispatch_row_drop_to_zone, refresh_server_side,
    render_grid_chart, retry_server_side_loads,
};

#[derive(Clone, Debug)]
struct Row {
    id: String,
    name: String,
    code: String,
    score: f64,
    group: String,
    parent: Option<String>,
    master: bool,
}

fn sample_rows() -> Vec<Row> {
    vec![
        Row { id: "r0".into(), name: "Alpha".into(), code: "US".into(), score: 10.0, group: "G1".into(), parent: None, master: true },
        Row { id: "r1".into(), name: "Beta".into(), code: "JP".into(), score: 20.0, group: "G1".into(), parent: Some("r0".into()), master: false },
        Row { id: "r2".into(), name: "Gamma".into(), code: "DE".into(), score: 30.0, group: "G2".into(), parent: None, master: true },
        Row { id: "r3".into(), name: "Delta".into(), code: "US".into(), score: 40.0, group: "G2".into(), parent: Some("r2".into()), master: false },
    ]
}

fn base_cols() -> Vec<GridColumn<Row>> {
    vec![
        GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0).fixed(GridPin::Left),
        GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(140.0).editable(true)
            .value_setter(|r: &mut Row, v: &GridCellValue| { r.name = v.as_text(); true }),
        GridColumn::text("code", "Country", |r: &Row| r.code.clone()).width(120.0).editable(true),
        GridColumn::number("score", "Score", |r: &Row| Some(r.score)).width(100.0).editable(true).fixed(GridPin::Right)
            .value_setter(|r: &mut Row, v: &GridCellValue| {
                if let Some(n) = v.as_number() { r.score = n; true } else { false }
            }),
    ]
}

fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
    let host: Rc<dyn DesktopHost> = h.host();
    UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
}

#[derive(Default)]
struct St {
    _unused: u8,
}

fn action_btn(key: &'static str, f: impl Fn(rune::StateAccess<'_>, &mut Tx) + 'static) -> rune::El {
    el().key(key).size(16.0, 16.0).role("button").label(key).on_press(TxHandler::from_erased(f))
}

#[test]
fn handle_inspection_columns_locking_and_schema() {
    let mut ref_map = HashMap::new();
    ref_map.insert("US".to_owned(), "United States".to_owned());
    ref_map.insert("JP".to_owned(), "Japan".to_owned());
    ref_map.insert("DE".to_owned(), "Germany".to_owned());

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let mut cols = base_cols();
            cols[0] = cols[0].clone().lock_visible(true).lock_pinned(true);
            cols[1] = cols[1].clone().header_value_getter(|id| format!("Dyn:{id}"));
            cols[2] = cols[2].clone().ref_data(ref_map.clone());
            VirtualDataGrid::new("g", cols, sample_rows(), |r| r.id.clone())
                .width(900.0)
                .height(320.0)
                .column_groups(vec![GridColumnGroup::new("grp-main", "Main").columns(["name", "code"])])
                .default_col_group_def(GridDefaultColGroupDef::new().open_by_default(true).marry_children(true))
                .show_side_bar(true)
                .build(cx)
        },
        (960.0, 520.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "g");
    assert_eq!(handle.displayed_row_count(), 4);
    assert_eq!(handle.displayed_row_at(0).unwrap().id, "r0");
    assert_eq!(handle.row_node("r2").unwrap().display_index, 2);
    assert_eq!(handle.cell_value(0, "code").as_deref(), Some("United States"));

    // For-each iteration & leaf iteration.
    let mut ids = Vec::new();
    handle.for_each_node_after_filter_and_sort(|n| ids.push(n.id.clone()));
    assert_eq!(ids, vec!["r0", "r1", "r2", "r3"]);
    let mut leaf_count = 0;
    handle.for_each_leaf_node(|_| leaf_count += 1);
    assert_eq!(leaf_count, 4);

    // Column groups & displayed pane splits.
    assert_eq!(handle.displayed_left_columns().len(), 1);
    assert_eq!(handle.displayed_center_columns().len(), 2);
    assert_eq!(handle.displayed_right_columns().len(), 1);
    assert_eq!(handle.column("name").unwrap().title, "Dyn:name");
    assert_eq!(handle.column_groups().len(), 1);
    assert_eq!(handle.column_groups()[0].group_id, "grp-main");
    assert!(handle.is_side_bar_visible());

    // Schema JSON export.
    let schema = handle.schema();
    assert_eq!(schema.row_count, 4);
    assert_eq!(schema.columns.len(), 4);
    let json = schema.to_json();
    assert!(json.contains("\"Dyn:name\""));
    assert!(json.contains("\"locked_visible\": true"));

    // lock_visible and lock_pinned enforcement.
    let mut tx = Tx::default();
    assert!(!handle.set_column_visible("id", false, &mut tx));
    assert!(!handle.set_column_pinned("id", GridPin::Right, &mut tx));
    assert!(handle.set_column_visible("code", false, &mut tx));
    assert!(handle.set_column_pinned("code", GridPin::Left, &mut tx));
    handle.select_all(GridSelectAllScope::All, &mut tx);
    assert_eq!(handle.selected_row_ids().len(), 4);
    assert_eq!(handle.selected_nodes().len(), 4);
    handle.deselect_all(&mut tx);
    assert!(handle.selected_row_ids().is_empty());
    handle.set_row_selected("r1", true, &mut tx);
    assert_eq!(handle.selected_row_ids(), vec!["r1"]);

    // Vertical pixel range & rendered nodes.
    let (y0, y1) = handle.vertical_pixel_range();
    assert!(y1 >= y0);
    assert!(!handle.rendered_nodes().is_empty());
}

#[test]
fn master_detail_auto_registration_and_tree_master_parity() {
    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            VirtualDataGrid::new("master", base_cols(), sample_rows(), |r| r.id.clone())
                .width(860.0)
                .height(480.0)
                .tree_parent_id(|r: &Row, _| r.parent.clone())
                .default_expanded_depth(2)
                .is_row_master(|r: &Row, _| r.master)
                .get_detail_row_height(|r: &Row, _| if r.id == "r0" { 110.0 } else { 90.0 })
                .detail_render(|item: &Row, _oi, dcx| {
                    let child_rows = vec![item.clone()];
                    VirtualDataGrid::new(format!("child-{}", item.id), base_cols(), child_rows, |r| r.id.clone())
                        .width(600.0)
                        .height(80.0)
                        .build(dcx)
                })
                .build(cx)
        },
        (900.0, 560.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "master");
    // Expand detail for r0 (master=true) and r1 (master=false) using the real harness tx.
    let h_exp = handle.clone();
    h.update_state(move |_, tx| {
        h_exp.set_row_expanded("r0", true, tx);
        h_exp.set_row_expanded("r1", true, tx);
    });
    h.pump_frames(3, 1.0 / 60.0);

    // Only r0 should emit a Detail row, with custom height 110.0.
    let mut details = Vec::new();
    handle.for_each_node_after_filter_and_sort(|n| {
        if n.is_detail { details.push((n.id.clone(), n.row_height)); }
    });
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].0, "detail-0");
    assert!((details[0].1 - 110.0).abs() < 0.01);

    // Child grid auto-registered under parent detail_grids.
    let info = handle.detail_grid_info("r0").expect("detail grid auto-registered");
    assert_eq!(info.master_row_id, "r0");
    assert_eq!(info.handle.displayed_row_count(), 1);
    let mut found = 0;
    handle.for_each_detail_grid_info(|_| found += 1);
    assert_eq!(found, 1);
}

#[test]
fn read_only_edit_intercepts_all_sources_without_mutating_rows() {
    let mutable = GridMutableRows::new(sample_rows());
    let requests: Rc<RefCell<Vec<GridCellEditRequest>>> = Rc::new(RefCell::new(Vec::new()));
    let changes: Rc<RefCell<Vec<(usize, String, String)>>> = Rc::new(RefCell::new(Vec::new()));
    let ed_events: Rc<RefCell<Vec<(&'static str, GridCellEditEvent)>>> = Rc::new(RefCell::new(Vec::new()));

    let m_build = mutable.clone();
    let req_cb = Rc::clone(&requests);
    let chg_cb = Rc::clone(&changes);
    let ed_s = Rc::clone(&ed_events);
    let ed_e = Rc::clone(&ed_events);

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            VirtualDataGrid::new("ro", base_cols(), GridRows::from(m_build.clone()), |r| r.id.clone())
                .width(860.0)
                .height(320.0)
                .cell_selection(true)
                .read_only_edit(true)
                .on_cell_edit_request_erased(Rc::new({
                    let req_cb = Rc::clone(&req_cb);
                    move |_sa, req: &GridCellEditRequest, _tx| req_cb.borrow_mut().push(req.clone())
                }))
                .on_cell_change_erased(Rc::new({
                    let chg_cb = Rc::clone(&chg_cb);
                    move |_sa, r, c, v, _tx| chg_cb.borrow_mut().push((r, c.to_owned(), v.to_owned()))
                }))
                .on_cell_editing_started_erased(Rc::new({
                    let ed_s = Rc::clone(&ed_s);
                    move |_sa, ev, _tx| ed_s.borrow_mut().push(("start", ev.clone()))
                }))
                .on_cell_editing_stopped_erased(Rc::new({
                    let ed_e = Rc::clone(&ed_e);
                    move |_sa, ev, _tx| ed_e.borrow_mut().push(("stop", ev.clone()))
                }))
                .build(cx)
        },
        (900.0, 480.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    // Focus r0/name, start inline edit via Enter, type replacement, commit with Enter.
    h.click_key("ro-c-r0-name");
    h.pump_frames(1, 1.0 / 60.0);
    h.press_key(Key::Enter);
    h.pump_frames(1, 1.0 / 60.0);
    h.type_text("Edited");
    h.press_key(Key::Enter);
    h.pump_frames(2, 1.0 / 60.0);

    assert!(changes.borrow().is_empty(), "on_cell_change must NOT fire in read_only_edit mode");
    let mut name_after = String::new();
    mutable.with_row(0, |r| name_after = r.name.clone());
    assert_eq!(name_after, "Alpha", "backing mutable rows must NOT mutate in read_only_edit mode");

    let reqs = requests.borrow();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].row_id, "r0");
    assert_eq!(reqs[0].column_id, "name");
    assert_eq!(reqs[0].old_value, "Alpha");
    assert_eq!(reqs[0].source, GridEditSource::Inline);

    let evs = ed_events.borrow();
    assert!(evs.iter().any(|(k, _)| *k == "start"));
    assert!(evs.iter().any(|(k, _)| *k == "stop"));
}

#[test]
fn column_types_data_type_extends_ref_data_and_dynamic_editor() {
    let mut data_types = HashMap::new();
    data_types.insert(
        "baseNum".to_owned(),
        GridDataTypeDef::<Row>::new(GridCellDataType::Number)
            .editor(GridCellEditorKind::Number),
    );
    data_types.insert(
        "currency".to_owned(),
        GridDataTypeDef::<Row>::new(GridCellDataType::Number)
            .extends("baseNum")
            .value_formatter(|v, _r, _| format!("${:.2}", v.as_number().unwrap_or(0.0))),
    );
    let mut col_types = HashMap::new();
    col_types.insert("wide".to_owned(), GridDefaultColDef::<Row>::new().width(210.0));
    let mut ref_data = HashMap::new();
    ref_data.insert("US".to_owned(), "United States".to_owned());
    ref_data.insert("JP".to_owned(), "Japan".to_owned());

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &Row| r.id.clone()).col_type("wide"),
                GridColumn::text("code", "Code", |r: &Row| r.code.clone()).ref_data(ref_data.clone())
                    .cell_editor_selector(|r: &Row, _| Some(if r.master { GridCellEditorKind::Select } else { GridCellEditorKind::Text })),
                GridColumn::number("score", "Score", |r: &Row| Some(r.score)).data_type_name("currency"),
            ];
            VirtualDataGrid::new("comp", cols, sample_rows(), |r| r.id.clone())
                .width(860.0)
                .height(300.0)
                .column_types(col_types.clone())
                .data_type_definitions(data_types.clone())
                .auto_size_strategy(GridAutoSizeStrategy::None)
                .auto_group_column_def(GridAutoGroupColumnDef::new().header_name("Group").show_leaf_count(false))
                .build(cx)
        },
        (900.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "comp");
    assert!((handle.column("id").unwrap().width - 210.0).abs() < 0.1);
    assert_eq!(handle.cell_value(0, "code").as_deref(), Some("United States"));
    assert_eq!(handle.cell_value(1, "score").as_deref(), Some("$20.00"));
    assert_eq!(handle.column("score").unwrap().data_type, GridCellDataType::Number);
}

#[test]
fn keyboard_hooks_row_number_select_quick_filter_hidden_and_find_text() {
    let suppressed = Rc::new(RefCell::new(0usize));
    let nav_calls = Rc::new(RefCell::new(0usize));
    let tab_calls = Rc::new(RefCell::new(0usize));
    let click_log = Rc::new(RefCell::new(Vec::new()));

    let sup_c = Rc::clone(&suppressed);
    let nav_c = Rc::clone(&nav_calls);
    let tab_c = Rc::clone(&tab_calls);
    let cl_row = Rc::clone(&click_log);
    let cl_cell = Rc::clone(&click_log);

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0),
                GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(140.0),
                GridColumn::text("group", "Group", |r: &Row| r.group.clone()).width(120.0),
            ];
            let sup_c = Rc::clone(&sup_c);
            let nav_c = Rc::clone(&nav_c);
            let tab_c = Rc::clone(&tab_c);
            VirtualDataGrid::new("kb", cols, sample_rows(), |r| r.id.clone())
                .width(860.0)
                .height(300.0)
                .selectable(true)
                .cell_selection(true)
                .show_row_numbers(true)
                .hidden_columns(["group"])
                .include_hidden_columns_in_quick_filter(true)
                .quick_filter("G2")
                .get_find_text(|r: &Row, _, cid| if cid == "name" { format!("FIND:{}", r.name) } else { r.id.clone() })
                .suppress_keyboard_event(move |ev, _, _| {
                    if matches!(ev.key, Key::Function(9)) { *sup_c.borrow_mut() += 1; true } else { false }
                })
                .navigate_to_next_cell(move |_p: &GridNavigateCellParams| {
                    *nav_c.borrow_mut() += 1;
                    GridNavDecision::Redirect(1, 1)
                })
                .tab_to_next_cell(move |_p: &GridNavigateCellParams| {
                    *tab_c.borrow_mut() += 1;
                    GridNavDecision::Suppress
                })
                .on_row_click_erased(Rc::new({
                    let cl_row = Rc::clone(&cl_row);
                    move |_sa, ev, _tx| cl_row.borrow_mut().push(format!("row:{}", ev.row_id))
                }))
                .on_cell_click_erased(Rc::new({
                    let cl_cell = Rc::clone(&cl_cell);
                    move |_sa, ev, _tx| cl_cell.borrow_mut().push(format!("cell:{}:{}", ev.row_id, ev.column_id))
                }))
                .build(cx)
        },
        (900.0, 460.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "kb");
    // Hidden column "group" matched quick filter "G2" -> r2, r3 remain.
    assert_eq!(handle.displayed_row_count(), 2);
    assert_eq!(handle.displayed_row_at(0).unwrap().id, "r2");

    // Click row number for r3 selects r3.
    h.click_key("kb-rn-r3");
    h.pump_frames(1, 1.0 / 60.0);
    assert_eq!(handle.selected_row_ids(), vec!["r3"]);

    // Cell click fires both cell and row click callbacks.
    h.click_key("kb-c-r2-name");
    h.pump_frames(1, 1.0 / 60.0);
    let logs = click_log.borrow().clone();
    assert!(logs.iter().any(|l| l == "cell:r2:name"));
    assert!(logs.iter().any(|l| l == "row:r2"));

    // Keyboard hooks.
    h.press_key(Key::Function(9));
    assert_eq!(*suppressed.borrow(), 1);
    h.press_key(Key::Down);
    assert_eq!(*nav_calls.borrow(), 1);
    assert_eq!(handle.focused_cell().map(|(r, _)| r), Some(1));
    h.press_key(Key::Tab);
    assert_eq!(*tab_calls.borrow(), 1);
    assert_eq!(handle.focused_cell().map(|(r, _)| r), Some(1));

    // Custom get_find_text matches "FIND:Gamma".
    let (h_find, cx_find) = (handle.clone(), cx.clone());
    h.update_state(move |_, tx| {
        h_find.find_set_query(&cx_find, "FIND:Gamma", tx);
    });
    h.pump_frames(2, 1.0 / 60.0);
    assert_eq!(handle.find_state(&cx).total_matches, 1);
}

#[test]
fn ssrm_pivot_retry_refresh_totals_and_transaction() {
    let seen_reqs: Rc<RefCell<Vec<GridInfiniteRequest>>> = Rc::new(RefCell::new(Vec::new()));
    let fail_once = Rc::new(RefCell::new(true));
    let refreshed_routes: Rc<RefCell<Vec<Option<Vec<String>>>>> = Rc::new(RefCell::new(Vec::new()));

    let req_log = Rc::clone(&seen_reqs);
    let fo = Rc::clone(&fail_once);
    let rr = Rc::clone(&refreshed_routes);

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let req_log = Rc::clone(&req_log);
            let fo = Rc::clone(&fo);
            let rr = Rc::clone(&rr);
            let cx_ref = cx.clone();
            let trigger = action_btn("ssrm-refresh-btn", move |sa, tx| {
                let route = vec!["G1".to_owned()];
                refresh_server_side(&cx_ref, "ssrm", Some(&route), true, sa, tx);
            });
            let grid = VirtualDataGrid::new("ssrm", base_cols(), GridRows::from(Vec::new()), |r: &Row| r.id.clone())
                .width(860.0)
                .height(300.0)
                .infinite_row_count(4)
                .server_side_row_model(2, move |req| {
                    req_log.borrow_mut().push(req.clone());
                    if req.start_row == 2 && *fo.borrow() {
                        *fo.borrow_mut() = false;
                        return GridInfiniteResponse::new(vec![]).failed(true);
                    }
                    let mut totals = HashMap::new();
                    totals.insert("id".to_owned(), "TOTAL".to_owned());
                    totals.insert("score".to_owned(), "100".to_owned());
                    GridInfiniteResponse::new(sample_rows()[req.start_row..req.end_row].to_vec())
                        .with_row_count(4)
                        .pinned_bottom_totals(totals)
                        .pivot_result_columns(vec!["Q1".to_owned(), "Q2".to_owned()])
                })
                .on_store_refreshed_erased(Rc::new(move |_sa, route, _tx| {
                    rr.borrow_mut().push(route.map(<[String]>::to_vec));
                }))
                .build(cx);
            col().child(trigger).child(grid)
        },
        (900.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "ssrm");
    let stats = handle.server_side_stats(&cx);
    assert!(stats.has_pinned_bottom_totals);
    assert_eq!(stats.pivot_result_columns, vec!["Q1", "Q2"]);

    // Enable pivot flags and trigger SSRM route refresh through real UI StateAccess.
    let mut tx = Tx::default();
    handle.set_pivot_mode(&cx, true, &mut tx);
    handle.set_pivot_columns(&cx, vec!["group".to_owned()], &mut tx);
    h.pump_frames(2, 1.0 / 60.0);
    h.click_key("ssrm-refresh-btn");
    h.pump_frames(2, 1.0 / 60.0);
    assert_eq!(refreshed_routes.borrow().as_slice(), &[Some(vec!["G1".to_owned()])]);

    let _retried = retry_server_side_loads(&cx, "ssrm", &mut tx);
    h.pump_frames(2, 1.0 / 60.0);
    assert!(seen_reqs.borrow().iter().any(|r| r.pivot_mode && r.pivot_cols == vec!["group"]));

    // Apply in-place SSRM transaction.
    let tx_res = apply_server_side_transaction(
        &cx,
        "ssrm",
        GridTransaction::new().add([Row {
            id: "r99".into(), name: "Omega".into(), code: "US".into(), score: 99.0, group: "G3".into(), parent: None, master: false,
        }]),
        |r: &Row| r.id.clone(),
        &mut tx,
    );
    assert_eq!(tx_res.added_ids, vec!["r99"]);
}

#[test]
fn async_transaction_auto_flush_and_drop_zone_registry() {
    let mutable = GridMutableRows::new(sample_rows());
    mutable.set_async_wait_ms(40);
    mutable.apply_async_at(
        GridTransaction::new().add([Row {
            id: "r10".into(), name: "Async".into(), code: "US".into(), score: 50.0, group: "G1".into(), parent: None, master: false,
        }]),
        1000.0,
    );
    assert!(mutable.has_pending_async());
    assert_eq!(mutable.pending_async_len(), 1);
    assert!(mutable.flush_async_if_due(1020.0, &|r| r.id.clone()).is_none());
    let flushed = mutable.flush_async_if_due(1050.0, &|r| r.id.clone()).expect("due flush");
    assert_eq!(flushed.added_ids, vec!["r10"]);
    assert!(!mutable.has_pending_async());
    assert!(mutable.flush_async_if_due(2000.0, &|r| r.id.clone()).is_none());

    // Cross-grid drop zone registration & dispatch via WidgetStore (zero thread_local!).
    let dropped: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let dropped_cb = Rc::clone(&dropped);
    let dispatch_ok: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let dispatch_log = Rc::clone(&dispatch_ok);
    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let store = cx.store().clone();
            let dl = Rc::clone(&dispatch_log);
            let btn = action_btn("drop-dispatch-btn", move |sa, tx| {
                let ok = dispatch_row_drop_to_zone(
                    &store, "src", "dst", &["r0".to_owned(), "r2".to_owned()], sa, tx,
                );
                dl.borrow_mut().push(ok);
            });
            let grid = VirtualDataGrid::new("src", base_cols(), sample_rows(), |r| r.id.clone())
                .row_drop_zones([GridRowDropZone::new("dst", {
                    let d = Rc::clone(&dropped_cb);
                    move |_sa, ids, _tx| d.borrow_mut().extend(ids.iter().cloned())
                })])
                .build(cx);
            col().child(btn).child(grid)
        },
        (640.0, 360.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);
    h.click_key("drop-dispatch-btn");
    assert_eq!(*dispatch_ok.borrow(), vec![true]);
    assert_eq!(*dropped.borrow(), vec!["r0", "r2"]);

    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "src");
    handle.unregister_row_drop_zone("dst");
    h.click_key("drop-dispatch-btn");
    assert_eq!(*dispatch_ok.borrow(), vec![true, false]);
}

#[test]
fn combo_chart_and_excel_autofilter_table_widths() {
    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let model = GridChartModel::new("Revenue vs Margin")
                .categories(["Q1", "Q2", "Q3"])
                .series("Revenue", [100.0, 140.0, 120.0])
                .series("Margin", [20.0, 35.0, 28.0])
                .width(500.0)
                .height(200.0);
            el().child(render_grid_chart(cx, "combo", &model, GridChartKind::Combo))
                .child(text("ok"))
        },
        (700.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("combo-combo-bar-0-0")));
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("combo-combo-dot-2")));

    // Verify Excel OOXML contains <cols>, <autoFilter>, <tableParts>, and xl/tables/table1.xml.
    let mut grid_h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| VirtualDataGrid::new("xl", base_cols(), sample_rows(), |r| r.id.clone()).build(cx),
        (800.0, 400.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    grid_h.pump_frames(2, 1.0 / 60.0);
    let cx = cx_of(&grid_h);
    let st = cx.store().get::<GridStoreState>(cx.scope(), "xl").unwrap();
    let shared = crate::data_grid::types::GridShared {
        cfg: crate::data_grid::types::GridConfig::default(),
        key: "xl".into(),
        scope: cx.scope().to_owned(),
        store: cx.store().clone(),
        host: cx.host().clone(),
        overlay_target: rune::OverlayTarget::owned("xl-ov"),
        rows: GridRows::from(sample_rows()),
        data_identity_hash: 1,
        display: crate::data_grid::model::row_model::ProjectedRows::identity(1, 4),
        projection_hash: 1,
        row_key: Rc::new(|r: &Row| r.id.clone()),
        columns: base_cols().into_iter().enumerate().map(|(i, d)| crate::data_grid::ResolvedColumn { width: d.width, pin: d.fixed, visual_col: i, def: d }).collect(),
        all_columns: base_cols(),
        left_count: 1,
        center_count: 2,
        right_count: 1,
        left_pinned_width: 80.0,
        right_pinned_width: 100.0,
        resolved_total_width: 440.0,
        col_dnd: None,
        row_height: 28.0,
        header_height: 32.0,
        font_size: 13.0,
        font_size_sm: 12.0,
        cell_pad_x: 8.0,
        allow_h: false,
        sys_w: 0.0,
        has_render_cols: false,
        row_render_snap: RefCell::new(None),
        center_lead_w: 0.0,
        center_trail_w: 0.0,
        center_visible_start: 0,
        center_visible_end: 2,
        col_window_anchor_x: 0.0,
        pinned_active_column: None,
        pinned_top_rows: Vec::new(),
        pinned_bottom_rows: Vec::new(),
        pinned_bottom_h: 0.0,
        group_row_height: 32.0,
        has_auto_height_cols: false,
        pinned_top_data_orig: Vec::new(),
        pinned_bottom_data_orig: Vec::new(),
        invalid_number_msg: "bad num".into(),
        invalid_date_msg: "bad date".into(),
        number_range_msg: "range".into(),
        cell_changes: st.cell_changes.clone(),
        copy_flash: st.copy_flash.clone(),
        batch_edits: st.batch_edits.clone(),
        search_cache: st.search_cache.clone(),
        search_cache_key: 0,
        is_infinite: false,
        infinite_cache: None,
        find: None,
        notes: st.notes.clone(),
        formula_eval: None,
        effective_group_columns: Vec::new(),
        effective_aggregations: Vec::new(),
        pagination_page_offset: 0,
        pagination_data_offset: 0,
        pagination_total_nodes: 4,
        pagination_current_page: 0,
        pagination_total_pages: 1,
        pagination_page_size: 100,
        parts: antd_primitives::primitives::PartModifiers::default(),
        row_dnd: None,
    };
    let opts = GridExcelExportOptions {
        auto_filter: true,
        as_table: true,
        column_widths: Some(vec![100.0, 200.0, 140.0, 120.0]),
        ..GridExcelExportOptions::default()
    };
    let bytes = build_xlsx_with_options(&shared, &st, &opts);
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("xl/tables/table1.xml"));
    assert!(raw.contains("<autoFilter ref=\"A1:D5\"/>"));
    assert!(raw.contains("<tableParts count=\"1\">"));
    assert!(raw.contains("customWidth=\"1\""));
}

#[test]
fn handle_100k_rows_stays_lazy_o1() {
    let n = 100_000usize;
    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let rows = GridRows::lazy(n, |i| Row {
                id: format!("r{i}"),
                name: format!("Item {i}"),
                code: "US".into(),
                score: i as f64,
                group: "G".into(),
                parent: None,
                master: false,
            })
            .with_key_fn(|i, out| {
                use std::fmt::Write as _;
                let _ = write!(out, "r{i}");
            });
            VirtualDataGrid::new("big", base_cols(), rows, |r| r.id.clone())
                .width(860.0)
                .height(400.0)
                .build(cx)
        },
        (900.0, 500.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);
    let cx = cx_of(&h);
    let handle = GridHandle::new(&cx, "big");
    assert_eq!(handle.displayed_row_count(), n);
    assert_eq!(handle.displayed_row_at(50_000).unwrap().id, "r50000");
    assert_eq!(handle.cell_value(50_000, "name").as_deref(), Some("Item 50000"));
    assert!(handle.rendered_nodes().len() < 100);
}

#[test]
fn read_only_edit_full_row_clear_and_handle_with_sa_events() {
    let mutable = GridMutableRows::new(sample_rows());
    let reqs: Rc<RefCell<Vec<GridEditSource>>> = Rc::new(RefCell::new(Vec::new()));
    let events: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    let m_build = mutable.clone();
    let req_cb = Rc::clone(&reqs);
    let ev_vis = Rc::clone(&events);
    let ev_grp = Rc::clone(&events);
    let ev_rgrp = Rc::clone(&events);
    let ev_pin = Rc::clone(&events);
    let ev_bs = Rc::clone(&events);
    let ev_be = Rc::clone(&events);
    let ev_ch = Rc::clone(&events);
    let ev_st = Rc::clone(&events);
    let ev_af = Rc::clone(&events);
    let ev_find = Rc::clone(&events);
    let ev_scroll = Rc::clone(&events);
    let ev_trigger = Rc::clone(&events);

    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let mut cols = base_cols();
            cols[1] = cols[1].clone().header_value_getter(|_| "VeryVeryVeryLongDynamicHeaderTitleForAutoSize".to_owned());
            let cx_ref = cx.clone();
            let ev_check = Rc::clone(&ev_trigger);
            let run_btn = action_btn("ev-run-btn", move |mut sa, tx| {
                let handle = GridHandle::new(&cx_ref, "ev");
                handle.auto_size_columns(&["name".to_owned()], true, tx);
                let w_skip = handle.column("name").unwrap().width;
                handle.auto_size_columns(&["name".to_owned()], false, tx);
                let w_with_hdr = handle.column("name").unwrap().width;
                assert!(w_with_hdr > w_skip, "skip_header=false should widen ({w_with_hdr} vs {w_skip})");

                handle.move_columns(&["code".to_owned()], 0, tx);
                handle.size_columns_to_fit(tx);
                handle.set_pinned_top_rows(vec![GridPinnedRow::new().cell("id", "TOP")], tx);
                handle.set_pinned_bottom_rows(vec![GridPinnedRow::new().cell("id", "BOT")], tx);
                handle.set_sort_model(vec![GridSortState::new("score", GridSortOrder::Descend)], tx);
                assert_eq!(handle.sort_model().len(), 1);
                handle.set_filter_model(HashMap::new(), tx);
                assert!(handle.filter_model().is_empty());
                handle.reset_row_heights(tx);

                assert!(handle.start_editing_cell(0, "name", Some("Tmp"), sa.reborrow(), tx));
                assert!(handle.is_editing());
                assert!(handle.stop_editing(true, sa.reborrow(), tx));
                assert!(!handle.is_editing());

                assert!(handle.set_column_visible_with_sa("code", false, sa.reborrow(), tx));
                handle.set_column_group_opened_with_sa(&cx_ref, "g1", false, sa.reborrow(), tx);
                handle.set_row_expanded_with_sa("r0", true, sa.reborrow(), tx);
                handle.set_row_pinned_with_sa("r2", Some(GridRowPin::Top), sa.reborrow(), tx);
                handle.start_batch_edit_with_sa(&cx_ref, sa.reborrow(), tx);
                handle.commit_batch_edit(&cx_ref, sa.reborrow(), tx);
                handle.create_range_chart_with_sa(&cx_ref, GridChartKind::Combo, sa.reborrow(), tx);
                let snap = handle.snapshot_state(&cx_ref);
                handle.apply_state_with_sa(&cx_ref, &snap, sa.reborrow(), tx);
                handle.find_set_query_with_sa(&cx_ref, "Alpha", sa.reborrow(), tx);
                handle.notify_async_flushed(
                    &GridTransactionResult { added_ids: vec!["x".to_owned()], ..Default::default() },
                    sa.reborrow(),
                    tx,
                );
                ev_check.borrow_mut().push("ran".to_owned());
            });
            let grid = VirtualDataGrid::new("ev", cols, GridRows::from(m_build.clone()), |r| r.id.clone())
                .width(860.0)
                .height(300.0)
                .cell_selection(true)
                .read_only_edit(true)
                .edit_type(GridEditType::FullRow)
                .column_groups(vec![GridColumnGroup::new("g1", "Top").columns(["name", "code"])])
                .on_cell_edit_request_erased(Rc::new({
                    let req_cb = Rc::clone(&req_cb);
                    move |_sa, req, _tx| req_cb.borrow_mut().push(req.source)
                }))
                .on_column_visible_erased(Rc::new({
                    let ev = Rc::clone(&ev_vis);
                    move |_sa, cid, vis, _tx| ev.borrow_mut().push(format!("vis:{cid}:{vis}"))
                }))
                .on_column_group_opened_erased(Rc::new({
                    let ev = Rc::clone(&ev_grp);
                    move |_sa, gid, open, _tx| ev.borrow_mut().push(format!("cg:{gid}:{open}"))
                }))
                .on_row_group_opened_erased(Rc::new({
                    let ev = Rc::clone(&ev_rgrp);
                    move |_sa, gk, open, _tx| ev.borrow_mut().push(format!("rg:{gk}:{open}"))
                }))
                .on_pinned_rows_changed_erased(Rc::new({
                    let ev = Rc::clone(&ev_pin);
                    move |_sa, rid, pin, _tx| ev.borrow_mut().push(format!("pin:{rid}:{pin:?}"))
                }))
                .on_batch_editing_started_erased(Rc::new({
                    let ev = Rc::clone(&ev_bs);
                    move |_sa, _tx| ev.borrow_mut().push("batch:start".to_owned())
                }))
                .on_batch_editing_stopped_erased(Rc::new({
                    let ev = Rc::clone(&ev_be);
                    move |_sa, _tx| ev.borrow_mut().push("batch:stop".to_owned())
                }))
                .on_chart_event_erased(Rc::new({
                    let ev = Rc::clone(&ev_ch);
                    move |_sa, cev, _tx| {
                        if cev.kind == GridChartEventKind::Created {
                            ev.borrow_mut().push(format!("chart:{:?}", cev.chart_kind));
                        }
                    }
                }))
                .on_state_updated_erased(Rc::new({
                    let ev = Rc::clone(&ev_st);
                    move |_sa, _st, _tx| ev.borrow_mut().push("state:updated".to_owned())
                }))
                .on_async_transactions_flushed_erased(Rc::new({
                    let ev = Rc::clone(&ev_af);
                    move |_sa, res, _tx| ev.borrow_mut().push(format!("async:{}", res.added_ids.len()))
                }))
                .on_find_changed_erased(Rc::new({
                    let ev = Rc::clone(&ev_find);
                    move |_sa, fs, _tx| ev.borrow_mut().push(format!("find:{}", fs.search_value))
                }))
                .on_body_scroll_erased(Rc::new({
                    let ev = Rc::clone(&ev_scroll);
                    move |_sa, _sx, _sy, _tx| ev.borrow_mut().push("scroll".to_owned())
                }))
                .build(cx);
            col().child(run_btn).child(grid)
        },
        (920.0, 480.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);

    // Clear (Delete) and FullRow edit under read_only_edit(true).
    h.click_key("ev-c-r0-name");
    h.pump_frames(1, 1.0 / 60.0);
    h.press_key(Key::Delete);
    h.pump_frames(1, 1.0 / 60.0);
    h.press_key(Key::Enter);
    h.pump_frames(1, 1.0 / 60.0);
    h.type_text("RowEdit");
    h.press_key(Key::Enter);
    h.pump_frames(2, 1.0 / 60.0);

    assert!(reqs.borrow().contains(&GridEditSource::Clear));
    assert!(reqs.borrow().contains(&GridEditSource::FullRow));
    let mut name_after = String::new();
    mutable.with_row(0, |r| name_after = r.name.clone());
    assert_eq!(name_after, "Alpha");

    h.click_key("ev-run-btn");
    h.pump_frames(2, 1.0 / 60.0);

    let evs = events.borrow();
    for expected in [
        "ran",
        "vis:code:false",
        "cg:g1:false",
        "rg:r0:true",
        "pin:r2:Some(Top)",
        "batch:start",
        "batch:stop",
        "chart:Combo",
        "state:updated",
        "find:Alpha",
        "async:1",
    ] {
        assert!(evs.iter().any(|e| e == expected), "missing event {expected} in {evs:?}");
    }
}
