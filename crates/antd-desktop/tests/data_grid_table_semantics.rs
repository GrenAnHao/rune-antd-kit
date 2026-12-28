//! Comprehensive unit, interaction, PDF-subsetter, XLSX, snapshot, and 8-way matrix tests
//! covering the pure-table semantics implemented in `VirtualDataGrid`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use rune::Key;

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
use antd_tokens::locale::AntLocale;

use antd_desktop::data_grid::export::xlsx::{GridXlsxSheet, export_xlsx_multi_sheet};
use antd_desktop::data_grid::query::filter_builder::{FilterBuilderNode, FilterBuilderOp};
use antd_desktop::data_grid::query::filter_expr::GridFilterLogic;
use antd_desktop::data_grid::query::regex_lite::{SafeRegex, is_whole_word_boundary};
use antd_desktop::data_grid::state::GridStoreState;
use antd_desktop::data_grid::{
    A1Coord, FormulaError, GridAggFunc, GridCellValue,
    GridChartKind, GridChartModel, GridChartSeries, GridColumn,
    GridFindOptions, GridGroupSelects,
    GridMutableRows, GridPanelTab, GridPivotSpec, GridPivotValue,
    GridRowPin, GridRowSelection, GridRows, GridSelectAllScope, GridSideBarPanel, GridSortOrder,
    GridSortState, GridState, GridStatusBarItem, GridTransaction, GridViewportFeed,
    GridVisualCell, VirtualDataGrid, apply_grid_state, build_pivot, evaluate_formula_dag,
    extract_referenced_ranges, find_set_options, find_set_search_value, find_total_matches, render_grid_chart, snapshot_grid_state,
    suggest_formula_completions,
};

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct Item {
    id: String,
    name: String,
    group: String,
    sub: String,
    date: String,
    amount: Option<f64>,
    active: bool,
    note: String,
    parent_id: Option<String>,
}

fn sample_items() -> Vec<Item> {
    vec![
        Item {
            id: "r0".into(),
            name: "Alpha".into(),
            group: "East".into(),
            sub: "Q1".into(),
            date: "2026-01-10".into(),
            amount: Some(10.0),
            active: true,
            note: "short".into(),
            parent_id: None,
        },
        Item {
            id: "r1".into(),
            name: "Beta".into(),
            group: "East".into(),
            sub: "Q2".into(),
            date: "2026-03-15".into(),
            amount: None,
            active: false,
            note: "a very long wrapped note spanning multiple lines in narrow column".into(),
            parent_id: Some("r0".into()),
        },
        Item {
            id: "r2".into(),
            name: "Gamma".into(),
            group: "West".into(),
            sub: "Q1".into(),
            date: "2026-02-20".into(),
            amount: Some(30.0),
            active: true,
            note: "cat concatenate".into(),
            parent_id: Some("r1".into()),
        },
        Item {
            id: "r3".into(),
            name: "Delta".into(),
            group: "West".into(),
            sub: "Q2".into(),
            date: "2026-04-05".into(),
            amount: Some(50.0),
            active: true,
            note: "中文测试数据".into(),
            parent_id: None,
        },
    ]
}

fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
    let host: Rc<dyn DesktopHost> = h.host();
    UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
}


#[test]
fn row_id_selection_survives_transactions_and_select_all_scopes() {
    let mut sel = GridRowSelection::new(SelectionMode::Multiple);
    let ordered = vec!["r0".to_owned(), "r1".to_owned(), "r2".to_owned()];
    let disabled = std::collections::HashSet::from(["r1".to_owned()]);
    assert!(sel.click("r0", false, false, &ordered, &disabled));
    assert!(sel.click("r2", false, true, &ordered, &disabled));
    assert!(sel.is_selected("r0"));
    assert!(!sel.is_selected("r1"), "disabled row skipped in shift range");
    assert!(sel.is_selected("r2"));
    assert_eq!(sel.selected_ids().len(), 2);

    // Select-all scope behavior is controlled via builder + store.
    let mutable = GridMutableRows::new(sample_items());
    let tx_res = mutable.apply(
        GridTransaction::new()
            .add_at(
                0,
                [Item {
                    id: "r_new".into(),
                    name: "NewTop".into(),
                    group: "North".into(),
                    sub: "Q1".into(),
                    date: "2026-05-01".into(),
                    amount: Some(99.0),
                    active: true,
                    note: "added".into(),
                    parent_id: None,
                }],
            )
            .remove_ids(["r3"]),
        &|r| r.id.clone(),
    );
    assert_eq!(tx_res.added_ids, vec!["r_new"]);
    assert_eq!(tx_res.removed_ids, vec!["r3"]);
    assert_eq!(mutable.len(), 4);
    assert_eq!(mutable.with_row(0, |r| r.id.clone()).as_deref(), Some("r_new"));

    // Async batch queue.
    mutable.apply_async(GridTransaction::new().remove_ids(["r_new"]));
    assert_eq!(mutable.len(), 4, "async tx waits for flush");
    let flushed = mutable.flush_async(&|r| r.id.clone());
    assert_eq!(flushed.removed_ids, vec!["r_new"]);
    assert_eq!(mutable.len(), 3);

    // Viewport feed tracks visible window notifications.
    let seen = Rc::new(RefCell::new((0usize, 0usize)));
    let seen_cb = Rc::clone(&seen);
    let feed = GridViewportFeed::<Item>::new(1_000).on_range_change(move |a, b| {
        *seen_cb.borrow_mut() = (a, b);
    });
    feed.notify_viewport(12, 48);
    assert_eq!(*seen.borrow(), (12, 48));
    assert_eq!(feed.last_range(), (12, 48));
    feed.push_rows(12, [sample_items()[0].clone()]);
    assert_eq!(feed.with_row(12, |r| r.id.clone()).as_deref(), Some("r0"));
    feed.evict_outside(100, 120);
    assert!(feed.with_row(12, |r| r.id.clone()).is_none());

    // Builder accepts select_all_scope and group_selects.
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(80.0),
                GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(120.0),
            ];
            VirtualDataGrid::new("gsel_scope", cols, GridRows::from(sample_items()), |r| r.id.clone())
                .select_all_scope(GridSelectAllScope::Filtered)
                .group_selects(GridGroupSelects::FilteredDescendants)
                .selected_row_ids(["r0", "r2"])
                .build(cx)
        },
        (400.0, 260.0),
    );
    h.pump_frames(2, 0.016);
    let st = h.store().get::<GridStoreState>("", "gsel_scope").expect("state");
    assert!(st.row_selection.is_selected("r0"));
    assert!(st.row_selection.is_selected("r2"));
    assert!(!st.row_selection.is_selected("r1"));
}

#[test]
fn filter_builder_round_trip_and_safe_regex_linear_time() {
    let node = FilterBuilderNode::Group {
        logic: GridFilterLogic::And,
        negated: false,
        children: vec![
            FilterBuilderNode::Rule {
                column: "group".into(),
                op: FilterBuilderOp::Eq,
                value: "East".into(),
            },
            FilterBuilderNode::Rule {
                column: "amount".into(),
                op: FilterBuilderOp::Gt,
                value: "5".into(),
            },
            FilterBuilderNode::Rule {
                column: "note".into(),
                op: FilterBuilderOp::IsNotBlank,
                value: String::new(),
            },
        ],
    };
    let expr = node.to_expression();
    assert_eq!(expr, "([group] = \"East\" AND [amount] > 5 AND [note] IS NOT BLANK)");
    let parsed = FilterBuilderNode::from_expression(&expr);
    let expr2 = parsed.to_expression();
    assert_eq!(expr2, expr);

    // Adversarial ReDoS pattern must run in linear time via Thompson NFA.
    let re = SafeRegex::compile("(a+)+$", true).expect("valid regex");
    let evil = format!("{}!", "a".repeat(30));
    let t0 = Instant::now();
    assert!(re.find_all(&evil).is_empty());
    assert!(t0.elapsed().as_millis() < 50, "SafeRegex took too long: {:?}", t0.elapsed());

    // Whole-word boundary check.
    let hay = "cat concatenate Cat";
    let re_cat = SafeRegex::compile("cat", false).expect("cat regex");
    let hits: Vec<(usize, usize)> = re_cat
        .find_all(hay)
        .into_iter()
        .filter(|&(a, b)| is_whole_word_boundary(hay, a, b))
        .collect();
    assert_eq!(hits, vec![(0, 3), (16, 19)]);
}

#[test]
fn find_options_group_pinned_and_server_hook() {
    let hook_called = Rc::new(RefCell::new(None::<GridFindOptions>));
    let hook_cb = Rc::clone(&hook_called);
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let hc = Rc::clone(&hook_cb);
            let cols = vec![
                GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(80.0),
                GridColumn::text("note", "Note", |r: &Item| r.note.clone()).width(220.0),
            ];
            VirtualDataGrid::new("gfind", cols, GridRows::from(sample_items()), |r| r.id.clone())
                .on_server_find(move |q, opts| {
                    *hc.borrow_mut() = Some(*opts);
                    if q == "cat" {
                        vec![antd_desktop::data_grid::GridFindMatch {
                            display_row: 2,
                            orig_index: 2,
                            col_index: 1,
                            column_id: "note".into(),
                            row_id: "r2".into(),
                            num_in_match: 1,
                            num_overall: 1,
                        }]
                    } else {
                        Vec::new()
                    }
                })
                .build(cx)
        },
        (460.0, 260.0),
    );
    h.pump_frames(2, 0.016);
    let cx = cx_of(&h);
    h.update_state(|_, tx| {
        find_set_options(
            &cx,
            "gfind",
            GridFindOptions::default()
                .whole_word(true)
                .regex(true)
                .include_group_rows(true)
                .include_pinned_rows(true),
            tx,
        );
        find_set_search_value(&cx, "gfind", "cat", tx);
    });
    h.pump_frames(2, 0.016);
    assert_eq!(find_total_matches(&cx, "gfind"), 1);
    let opts = (*hook_called.borrow()).expect("server find called");
    assert!(opts.whole_word && opts.regex && opts.include_group_rows && opts.include_pinned_rows);
}


#[test]
fn formula_dag_eval_errors_refs_and_autocomplete() {
    let mut formulas = HashMap::new();
    formulas.insert(A1Coord { row: 0, col: 2 }, "=A1+B1".to_owned());
    formulas.insert(A1Coord { row: 1, col: 2 }, "=$C$1*2".to_owned());
    formulas.insert(A1Coord { row: 2, col: 2 }, "=SUM(C1:C2)".to_owned());
    formulas.insert(A1Coord { row: 3, col: 2 }, "=1/0".to_owned());
    formulas.insert(A1Coord { row: 4, col: 2 }, "=NO_SUCH_FN(1)".to_owned());
    formulas.insert(A1Coord { row: 5, col: 2 }, "=Z99".to_owned());
    formulas.insert(A1Coord { row: 6, col: 2 }, "=C8".to_owned());
    formulas.insert(A1Coord { row: 7, col: 2 }, "=C7".to_owned());

    let col_map = HashMap::from([("a".into(), 0usize), ("b".into(), 1), ("c".into(), 2)]);
    let out = evaluate_formula_dag(&formulas, &col_map, 8, 3, |coord| match (coord.row, coord.col) {
        (0, 0) => GridCellValue::Number(10.0),
        (0, 1) => GridCellValue::Number(5.0),
        _ => GridCellValue::Number(0.0),
    });
    assert_eq!(out[&A1Coord { row: 0, col: 2 }], Ok(GridCellValue::Number(15.0)));
    assert_eq!(out[&A1Coord { row: 1, col: 2 }], Ok(GridCellValue::Number(30.0)));
    assert_eq!(out[&A1Coord { row: 2, col: 2 }], Ok(GridCellValue::Number(45.0)));
    assert_eq!(out[&A1Coord { row: 3, col: 2 }], Err(FormulaError::DivZero));
    assert_eq!(out[&A1Coord { row: 4, col: 2 }], Err(FormulaError::Name));
    assert_eq!(out[&A1Coord { row: 5, col: 2 }], Err(FormulaError::Ref));
    assert_eq!(out[&A1Coord { row: 6, col: 2 }], Err(FormulaError::Circ));
    assert_eq!(out[&A1Coord { row: 7, col: 2 }], Err(FormulaError::Circ));

    let refs = extract_referenced_ranges("=SUM(A1:B3)+$C$5");
    assert_eq!(refs.len(), 2);
    let sugs = suggest_formula_completions("=SU", &["sum_col".into(), "name".into()]);
    assert!(sugs.iter().any(|s| s.label.starts_with("SUM")));
    assert!(sugs.iter().any(|s| s.label == "[sum_col]"));
}



#[test]
fn multi_sheet_xlsx_and_grid_state_json_round_trip() {
    let mut formulas = HashMap::new();
    formulas.insert((0, 1), "=SUM(A1:A1)".to_owned());
    let mut notes = HashMap::new();
    notes.insert((0, 0), "Check this value".to_owned());
    let bytes = export_xlsx_multi_sheet(&[
        GridXlsxSheet {
            name: "Summary".into(),
            headers: vec!["Item".into(), "Total".into()],
            rows: vec![vec!["10".into(), "10".into()]],
            formulas,
            notes,
        },
        GridXlsxSheet {
            name: "Details".into(),
            headers: vec!["Note".into()],
            rows: vec![vec!["ok".into()]],
            ..Default::default()
        },
    ]);
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("xl/worksheets/sheet1.xml"));
    assert!(s.contains("xl/worksheets/sheet2.xml"));
    assert!(s.contains("<f>SUM(A2:A2)</f>"));
    assert!(s.contains("xl/comments1.xml"));
    assert!(s.contains("Check this value"));

    let gs = GridState {
        sorts: vec![GridSortState::new("amount", GridSortOrder::Descend)],
        quick_filter: "alpha".into(),
        pivot_mode: true,
        pivot_columns: vec!["sub".into()],
        selected_row_ids: vec!["r0".into(), "r2".into()],
        active_chart: Some(GridChartKind::Scatter),
        ..Default::default()
    };
    let json = gs.to_json().expect("serialize GridState");
    let decoded = GridState::from_json(&json).expect("deserialize GridState");
    assert_eq!(decoded, gs);

    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            let cols = vec![GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(80.0)];
            VirtualDataGrid::new("gsnap", cols, GridRows::from(sample_items()), |r| r.id.clone())
                .build(cx)
        },
        (400.0, 260.0),
    );
    h.pump_frames(2, 0.016);
    let cx = cx_of(&h);
    h.update_state(|_, tx| apply_grid_state(&cx, "gsnap", &gs, tx));
    let snap = snapshot_grid_state(&cx, "gsnap");
    assert_eq!(snap.quick_filter, "alpha");
    assert!(snap.pivot_mode);
    assert_eq!(snap.selected_row_ids, vec!["r0".to_owned(), "r2".to_owned()]);
}

#[test]
fn custom_chrome_charts_sparkline_matrix_and_idle() {
    let model = GridChartModel {
        title: "Metrics".into(),
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into()],
        series: vec![GridChartSeries {
            name: "Rev".into(),
            values: vec![10.0, 25.0, 18.0],
        }],
        width: 320.0,
        height: 180.0,
    };
    let mut h_charts = RuneTestHarness::new(
        (),
        move |_, cx| {
            let area = render_grid_chart(cx, "c-area", &model, GridChartKind::Area);
            let scatter = render_grid_chart(cx, "c-scat", &model, GridChartKind::Scatter);
            rune::col().child(area).child(scatter)
        },
        (400.0, 420.0),
    );
    h_charts.pump_frames(2, 1.0 / 60.0);
    assertions::assert_no_duplicate_keys(h_charts.runtime());
    let _ = GridPanelTab::Custom("inspector".into());
    let _ = GridRowPin::Top;

    run_matrix(
        (680.0, 440.0),
        || (),
        |_, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(80.0),
                GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(110.0),
                GridColumn::text("trend", "Trend", |_| "10,20,15,30".to_owned())
                    .width(120.0)
                    .visual(GridVisualCell::SparklineArea {
                        color: rune::Color::srgb(0x1677FF),
                        baseline: Some(15.0),
                        highlight_extrema: true,
                    }),
            ];
            VirtualDataGrid::new("ag_full", cols, GridRows::from(sample_items()), |r| r.id.clone())
                .status_bar([
                    GridStatusBarItem::TotalRowCount,
                    GridStatusBarItem::FilteredRowCount,
                    GridStatusBarItem::SelectedRowCount,
                    GridStatusBarItem::SelectionAggregations,
                ])
                .side_bar_panels([GridSideBarPanel::Custom {
                    id: "info".into(),
                    title: "Info".into(),
                    render: Rc::new(|pcx| rune::text("custom").font(pcx.theme().font_sm())),
                }])
                .show_side_bar(true)
                .enable_row_pinning(true)
                .build(cx)
        },
        |h, _cfg| {
            h.pump_frames(3, 1.0 / 60.0);
            assertions::assert_no_duplicate_keys(h.runtime());
            h.press_key(Key::Escape);
            h.pump_until_idle(1.0 / 60.0, 60);
            assert!(h.next_wake().is_none(), "grid must settle to 0-FPS idle");
        },
    );
}

#[test]
fn pivot_100k_high_cardinality_caps_and_stays_fast() {
    struct Row {
        grp: u8,
        id: String,
        val: f64,
    }
    let data: Vec<Row> = (0..100_000usize)
        .map(|i| Row {
            grp: (i % 4) as u8,
            id: format!("node-{i:06}"),
            val: (i % 50) as f64,
        })
        .collect();
    let spec = GridPivotSpec::new()
        .row_field("grp", "Group", |r: &Row| format!("g-{}", r.grp))
        .pivot_field("id", "Node ID", |r: &Row| r.id.clone())
        .value(GridPivotValue::new("val", "Val", |r: &Row| Some(r.val), GridAggFunc::Sum))
        .max_generated_columns(Some(64));
    let t0 = Instant::now();
    let result = build_pivot(&spec, &data);
    let elapsed = t0.elapsed();
    assert!(
        elapsed.as_millis() < 1000,
        "100k high-cardinality capped pivot took too long: {elapsed:?}"
    );
    assert!(
        result.columns.len() <= 64 + 1,
        "expected <= 65 columns (1 row + 64 pivot), got {}",
        result.columns.len()
    );
    assert_eq!(result.truncated_pivot_keys, 1000);
    assert!(result.truncated_pivot_keys_capped);
}

