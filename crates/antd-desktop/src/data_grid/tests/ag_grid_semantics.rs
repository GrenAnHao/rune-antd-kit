//! Comprehensive unit, interaction, PDF-subsetter, Excel, snapshot, and 8-way matrix tests
//! covering the full AG Grid pure-table semantics implemented in `VirtualDataGrid`.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Instant;

use rune::Key;

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use crate::data_grid::export::excel::{GridExcelSheet, export_excel_multi_sheet};
use crate::data_grid::export::pdf_font::{GridPdfFont, sfnt_checksum, subset_ttf_for_pdf};
use crate::data_grid::model::row_group::distribute_agg_edit;
use crate::data_grid::model::row_heights::estimate_wrapped_row_height;
use crate::data_grid::model::tree_model::{
    GridTreeFilterMode, flatten_nested_tree, would_create_tree_cycle,
};
use crate::data_grid::query::filter_builder::{FilterBuilderNode, FilterBuilderOp};
use crate::data_grid::query::filter_expr::GridFilterLogic;
use crate::data_grid::query::regex_lite::{SafeRegex, is_whole_word_boundary};
use crate::data_grid::state::GridStoreState;
use crate::data_grid::{
    A1Coord, FormulaError, GridAggEditStrategy, GridAggFunc, GridCellDataType, GridCellValue,
    GridChartKind, GridChartModel, GridChartSeries, GridColumn, GridDefaultColDef,
    GridFindOptions, GridGroupDisplayType, GridGroupSelects,
    GridMutableRows, GridNullsOrder, GridPanelTab, GridPivotField, GridPivotSpec, GridPivotValue,
    GridRowPin, GridRowSelection, GridRows, GridSelectAllScope, GridSideBarPanel, GridSortOrder,
    GridSortState, GridState, GridStatusBarItem, GridTransaction, GridViewportFeed,
    GridVisualCell, VirtualDataGrid, apply_grid_state, build_pivot, evaluate_formula_dag,
    extract_referenced_ranges, find_set_options, find_set_search_value, find_total_matches,
    infer_data_type, parse_iso_date, render_grid_chart, snapshot_grid_state,
    suggest_formula_completions,
};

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
fn value_pipeline_and_data_type_inference() {
    assert_eq!(parse_iso_date(&sample_items()[0].date), Some((2026, 1, 10)));
    assert_eq!(parse_iso_date("2026-04-19"), Some((2026, 4, 19)));
    assert_eq!(parse_iso_date("bad"), None);
    assert_eq!(
        infer_data_type(&[GridCellValue::Number(1.0), GridCellValue::Number(2.5)]),
        GridCellDataType::Number
    );
    assert_eq!(
        infer_data_type(&[GridCellValue::Bool(true), GridCellValue::Blank]),
        GridCellDataType::Boolean
    );
    assert_eq!(
        infer_data_type(&[GridCellValue::Date("2026-01-01".into())]),
        GridCellDataType::Date
    );
    assert_eq!(
        infer_data_type(&[GridCellValue::Text("a".into())]),
        GridCellDataType::Text
    );
    assert_eq!(
        GridCellValue::Blank.compare_for_sort(
            &GridCellValue::Number(5.0),
            GridSortOrder::Ascend,
            GridNullsOrder::Last,
            false
        ),
        std::cmp::Ordering::Greater
    );
    assert_eq!(
        GridCellValue::Blank.compare_for_sort(
            &GridCellValue::Number(5.0),
            GridSortOrder::Ascend,
            GridNullsOrder::First,
            false
        ),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        GridCellValue::Text("alpha".into()).compare_for_sort(
            &GridCellValue::Text("Beta".into()),
            GridSortOrder::Ascend,
            GridNullsOrder::Last,
            false
        ),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        GridCellValue::Text("Alpha".into()).compare_for_sort(
            &GridCellValue::Text("beta".into()),
            GridSortOrder::Ascend,
            GridNullsOrder::Last,
            true
        ),
        std::cmp::Ordering::Less
    );

    let default_def = GridDefaultColDef::<Item>::new()
        .sorting_order([Some(GridSortOrder::Descend), Some(GridSortOrder::Ascend), None])
        .editable_fn(|r: &Item, _| r.active);
    let col = GridColumn::number("amount", "Amount", |r: &Item| r.amount);
    let mut cols = vec![col];
    crate::data_grid::model::column::apply_default_col_def_and_infer_types(
        &mut cols,
        Some(&default_def),
        &GridRows::from(sample_items()),
    );
    assert_eq!(cols[0].sorting_order.as_ref().map(Vec::len), Some(3));
    assert!(cols[0].is_editable_at(&sample_items()[0], 0));
    assert!(!cols[0].is_editable_at(&sample_items()[1], 1));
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
                        vec![crate::data_grid::GridFindMatch {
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
fn wrapped_heights_pivot_tree_cycle_and_agg_distribution() {
    let h_short = estimate_wrapped_row_height("hi", 200.0, 8.0, 14.0, 28.0);
    let h_long = estimate_wrapped_row_height(&sample_items()[1].note, 80.0, 8.0, 14.0, 28.0);
    assert!(h_long > h_short, "wrapped long text must grow row height: {h_long} vs {h_short}");

    // Multi-level pivot.
    let spec = GridPivotSpec::new()
        .row_field("group", "Group", |r: &Item| r.group.clone())
        .pivot_field("sub", "Sub", |r: &Item| r.sub.clone())
        .value(GridPivotValue::new("amt", "Amt", |r: &Item| r.amount, GridAggFunc::Sum))
        .totals(true);
    let pivot = build_pivot(&spec, &sample_items());
    assert!(!pivot.columns.is_empty());
    assert!(pivot.rows.len() >= 2);
    let _ = GridPivotField::<Item>::new("sub", "Sub", |r: &Item| r.sub.clone());

    // Nested tree flatten + cycle guard.
    #[derive(Clone)]
    struct Node {
        id: String,
        kids: Vec<Node>,
    }
    let roots = vec![Node {
        id: "root".into(),
        kids: vec![Node { id: "child".into(), kids: Vec::new() }],
    }];
    let (flat, parents) = flatten_nested_tree(roots, |n: &Node| n.kids.clone());
    assert_eq!(flat.len(), 2);
    assert_eq!(flat[0].id, "root");
    assert_eq!(flat[1].id, "child");
    assert_eq!(parents, vec![None, Some(0)]);

    let rows = GridRows::from(sample_items());
    let tree_fn: crate::data_grid::GridTreeParentFn<Item> = Rc::new(|r, _| {
        match r.parent_id.as_deref() {
            Some("r0") => Some((0, true)),
            Some("r1") => Some((1, false)),
            _ => None,
        }
    });
    assert!(would_create_tree_cycle(&rows, &tree_fn, 0, Some(2)), "r0 under descendant r2 is a cycle");
    assert!(!would_create_tree_cycle(&rows, &tree_fn, 2, Some(3)), "r2 under r3 is valid");
    let _ = GridTreeFilterMode::IncludeAncestors;

    // Aggregate edit distribution strategies.
    let vals = vec![10.0, 30.0];
    let eq = distribute_agg_edit(&GridAggEditStrategy::Equal, &[0, 1], "amount", 100.0, &vals);
    assert_eq!(eq, vec![50.0, 50.0]);
    let prop = distribute_agg_edit(&GridAggEditStrategy::Proportional, &[0, 1], "amount", 80.0, &vals);
    assert!((prop[0] - 20.0).abs() < 1e-6 && (prop[1] - 60.0).abs() < 1e-6);
    let delta = distribute_agg_edit(&GridAggEditStrategy::DeltaToFirst, &[0, 1], "amount", 100.0, &vals);
    assert_eq!(delta, vec![70.0, 30.0]);
    let _ = GridGroupDisplayType::MultipleColumns;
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

/// Builds a minimal valid SFNT TrueType font containing:
/// - GID 0: `.notdef` empty glyph
/// - GID 1: component simple glyph (mapped to `'A'` U+0041)
/// - GID 2: composite glyph referencing GID 1 (mapped to `'中'` U+4E2D)
fn build_synthetic_composite_ttf() -> Vec<u8> {
    let simple_glyph: Vec<u8> = vec![
        0, 1, // numberOfContours = 1
        0, 0, 0, 0, 0, 100, 0, 100, // bbox
        0, 2, // endPtsOfContours[0] = 2 (3 points)
        0, 0, // instructionLength = 0
        0x01, 0x01, 0x01, // flags: on-curve
        0, 50, 50, // x deltas (byte-sized? wait, mark SHORT_VECTOR flags below)
    ];
    let _ = simple_glyph;
    // Proper minimal simple glyph with 1 contour of 3 points using SHORT_VECTOR flags.
    let mut g1 = Vec::new();
    g1.extend_from_slice(&1i16.to_be_bytes());
    g1.extend_from_slice(&0i16.to_be_bytes());
    g1.extend_from_slice(&0i16.to_be_bytes());
    g1.extend_from_slice(&100i16.to_be_bytes());
    g1.extend_from_slice(&100i16.to_be_bytes());
    g1.extend_from_slice(&2u16.to_be_bytes());
    g1.extend_from_slice(&0u16.to_be_bytes());
    g1.extend_from_slice(&[0x33, 0x33, 0x33]); // on-curve + positive 1-byte x & y
    g1.extend_from_slice(&[0, 50, 50]);
    g1.extend_from_slice(&[0, 0, 100]);
    while g1.len() % 4 != 0 {
        g1.push(0);
    }
    // Composite glyph referencing GID 1 (no MORE_COMPONENTS, byte args 0,0).
    let mut g2 = Vec::new();
    g2.extend_from_slice(&(-1i16).to_be_bytes());
    g2.extend_from_slice(&0i16.to_be_bytes());
    g2.extend_from_slice(&0i16.to_be_bytes());
    g2.extend_from_slice(&100i16.to_be_bytes());
    g2.extend_from_slice(&100i16.to_be_bytes());
    g2.extend_from_slice(&0u16.to_be_bytes()); // flags
    g2.extend_from_slice(&1u16.to_be_bytes()); // component glyphIndex = 1
    g2.extend_from_slice(&[0, 0]); // arg1, arg2
    while g2.len() % 4 != 0 {
        g2.push(0);
    }

    let mut glyf = Vec::new();
    let off0 = glyf.len() as u32;
    let off1 = glyf.len() as u32;
    glyf.extend_from_slice(&g1);
    let off2 = glyf.len() as u32;
    glyf.extend_from_slice(&g2);
    let off3 = glyf.len() as u32;

    let mut loca = Vec::new();
    for off in [off0, off1, off2, off3] {
        loca.extend_from_slice(&off.to_be_bytes());
    }

    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes()); // unitsPerEm
    head[50..52].copy_from_slice(&1u16.to_be_bytes()); // indexToLocFormat = long

    let mut hhea = vec![0u8; 36];
    hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
    hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
    hhea[34..36].copy_from_slice(&3u16.to_be_bytes());

    let mut maxp = vec![0u8; 6];
    maxp[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    maxp[4..6].copy_from_slice(&3u16.to_be_bytes());

    let mut hmtx = Vec::new();
    for adv in [500u16, 600, 1000] {
        hmtx.extend_from_slice(&adv.to_be_bytes());
        hmtx.extend_from_slice(&0i16.to_be_bytes());
    }

    // cmap format 4 mapping U+0041 ('A') -> GID 1 and U+4E2D ('中') -> GID 2.
    let mut sub = Vec::new();
    sub.extend_from_slice(&4u16.to_be_bytes()); // format
    sub.extend_from_slice(&0u16.to_be_bytes()); // length patched below
    sub.extend_from_slice(&0u16.to_be_bytes()); // language
    sub.extend_from_slice(&6u16.to_be_bytes()); // segCountX2 = 3 * 2
    sub.extend_from_slice(&4u16.to_be_bytes()); // searchRange
    sub.extend_from_slice(&1u16.to_be_bytes()); // entrySelector
    sub.extend_from_slice(&2u16.to_be_bytes()); // rangeShift
    for v in [0x0041u16, 0x4E2D, 0xFFFF] {
        sub.extend_from_slice(&v.to_be_bytes()); // endCode
    }
    sub.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
    for v in [0x0041u16, 0x4E2D, 0xFFFF] {
        sub.extend_from_slice(&v.to_be_bytes()); // startCode
    }
    for v in [(1i16 - 0x0041i16), (2i16 - 0x4E2Di16), 1i16] {
        sub.extend_from_slice(&v.to_be_bytes()); // idDelta
    }
    for _ in 0..3 {
        sub.extend_from_slice(&0u16.to_be_bytes()); // idRangeOffset
    }
    let slen = sub.len() as u16;
    sub[2..4].copy_from_slice(&slen.to_be_bytes());

    let mut cmap = Vec::new();
    cmap.extend_from_slice(&0u16.to_be_bytes());
    cmap.extend_from_slice(&1u16.to_be_bytes());
    cmap.extend_from_slice(&3u16.to_be_bytes()); // platformID Windows
    cmap.extend_from_slice(&1u16.to_be_bytes()); // encodingID Unicode BMP
    cmap.extend_from_slice(&12u32.to_be_bytes());
    cmap.extend_from_slice(&sub);

    let mut tables = vec![
        (*b"cmap", cmap),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"loca", loca),
        (*b"maxp", maxp),
    ];
    tables.sort_by_key(|(t, _)| *t);
    let n = tables.len() as u16;
    let header_len = 12 + n as usize * 16;
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&64u16.to_be_bytes());
    out.extend_from_slice(&2u16.to_be_bytes());
    out.extend_from_slice(&(n * 16 - 64).to_be_bytes());
    let mut cursor = header_len;
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&sfnt_checksum(data).to_be_bytes());
        out.extend_from_slice(&(cursor as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        cursor += (data.len() + 3) & !3;
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    out
}

#[test]
fn pdf_subsetter_synthetic_composite_cff_reject_and_windows_cjk() {
    let synth = build_synthetic_composite_ttf();
    // Request only '中' (U+4E2D); composite closure must pull in component GID 1 too.
    let used = BTreeSet::from(['中']);
    let emb = subset_ttf_for_pdf(&synth, 0, &used).expect("synthetic TTF subsets");
    assert_eq!(
        sfnt_checksum(&emb.subset_ttf),
        0xB1B0_AFBA,
        "SFNT checkSumAdjustment invariant"
    );
    assert!(emb.char_to_new_gid.contains_key(&'中'));
    // .notdef + component GID 1 + composite GID 2 => 3 glyphs.
    assert_eq!(emb.widths_1000.len(), 3, "composite glyph closure must include component GID");
    let cmap = emb.to_unicode_cmap();
    assert!(cmap.contains("4E2D"), "ToUnicode CMap must map U+4E2D");

    // CFF-only font (missing glyf/loca) must be rejected cleanly.
    let mut cff_font = vec![0u8; 12 + 16];
    cff_font[0..4].copy_from_slice(b"OTTO");
    cff_font[4..6].copy_from_slice(&1u16.to_be_bytes());
    cff_font[12..16].copy_from_slice(b"CFF ");
    cff_font[20..24].copy_from_slice(&28u32.to_be_bytes());
    assert!(subset_ttf_for_pdf(&cff_font, 0, &used).is_none());

    // Real system CJK font test (guarded by existence for CI portability).
    #[cfg(target_os = "windows")]
    for path in ["C:\\Windows\\Fonts\\simhei.ttf", "C:\\Windows\\Fonts\\msyh.ttc"] {
        let p = std::path::Path::new(path);
        if p.exists() {
            let orig = std::fs::read(p).expect("read windows font");
            let chars: BTreeSet<char> = "中文测试数据123".chars().collect();
            let sub = subset_ttf_for_pdf(&orig, 0, &chars).expect("subset windows CJK font");
            assert_eq!(sfnt_checksum(&sub.subset_ttf), 0xB1B0_AFBA);
            assert!(
                sub.subset_ttf.len() < orig.len() / 2,
                "subset {} bytes must be much smaller than original {} bytes",
                sub.subset_ttf.len(),
                orig.len()
            );
            break;
        }
    }

    // End-to-end PDF export checks via real VirtualDataGrid context menu:
    // 1) pure ASCII fast path (/Helvetica, no /CIDFontType2)
    // 2) AsciiOnly fallback on CJK text (/Helvetica, no /CIDFontType2)
    // 3) Bytes Type0/CIDFontType2/Identity-H/FontFile2/ToUnicode embedding on CJK text
    fn export_pdf_via_grid(
        grid_key: &'static str,
        use_cjk: bool,
        pdf_font: GridPdfFont,
    ) -> String {
        let out = Rc::new(RefCell::new(Vec::<u8>::new()));
        let out_cb = Rc::clone(&out);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let col = if use_cjk {
                    GridColumn::text("note", "Note", |r: &Item| r.note.clone()).width(180.0)
                } else {
                    GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(120.0)
                };
                let cb = Rc::clone(&out_cb);
                VirtualDataGrid::new(grid_key, vec![col], GridRows::from(sample_items()), |r| r.id.clone())
                    .cell_selection(true)
                    .pdf_font(pdf_font.clone())
                    .width(360.0)
                    .height(240.0)
                    .on_export_pdf::<()>(move |_, data, _| *cb.borrow_mut() = data.to_vec())
                    .build(cx)
            },
            (460.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cell_key = format!("{grid_key}-c-r0-{}", if use_cjk { "note" } else { "name" });
        h.right_click_key(&cell_key);
        h.pump_frames(20, 1.0 / 60.0);
        let sub_key = format!("{grid_key}-grid-ctx-menu/d0/ctx-export");
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(sub_key.as_str()))
            .expect("export submenu row")
            .rect;
        h.runtime_mut().pointer_move(sub_rect[0] + sub_rect[2] * 0.5, sub_rect[1] + sub_rect[3] * 0.5);
        for _ in 0..6 {
            h.step(1.0 / 60.0);
        }
        let item = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.contains("ctx-export-pdf")))
            .expect("PDF export item");
        h.click_at(item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
        h.pump_frames(3, 1.0 / 60.0);
        String::from_utf8_lossy(&out.borrow()).into_owned()
    }

    let ascii_txt = export_pdf_via_grid("gpdf_a", false, GridPdfFont::SystemFallback);
    assert!(ascii_txt.starts_with("%PDF-1.4\n"));
    assert!(ascii_txt.contains("/Helvetica"));
    assert!(!ascii_txt.contains("/CIDFontType2"));

    let fb_txt = export_pdf_via_grid("gpdf_fb", true, GridPdfFont::AsciiOnly);
    assert!(fb_txt.contains("/Helvetica"));
    assert!(!fb_txt.contains("/CIDFontType2"));

    let emb_txt = export_pdf_via_grid(
        "gpdf_emb",
        true,
        GridPdfFont::Bytes {
            data: Rc::from(synth.as_slice()),
            face_index: 0,
        },
    );
    assert!(emb_txt.contains("/Subtype /Type0"));
    assert!(emb_txt.contains("/Subtype /CIDFontType2"));
    assert!(emb_txt.contains("/Encoding /Identity-H"));
    assert!(emb_txt.contains("/FontFile2"));
    assert!(emb_txt.contains("/ToUnicode"));
}

#[test]
fn multi_sheet_excel_and_grid_state_json_round_trip() {
    let mut formulas = HashMap::new();
    formulas.insert((0, 1), "=SUM(A1:A1)".to_owned());
    let mut notes = HashMap::new();
    notes.insert((0, 0), "Check this value".to_owned());
    let bytes = export_excel_multi_sheet(&[
        GridExcelSheet {
            name: "Summary".into(),
            headers: vec!["Item".into(), "Total".into()],
            rows: vec![vec!["10".into(), "10".into()]],
            formulas,
            notes,
        },
        GridExcelSheet {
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

#[test]
fn live_pivot_100k_high_cardinality_no_freeze_caches_and_honors_filters() {
    #[derive(Clone)]
    struct BigRow {
        id: String,
        service: String,
        region: String,
        amount: f64,
    }
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            let rows = GridRows::lazy(100_000, |i| BigRow {
                id: format!("node-{i:06}"),
                service: format!("svc-{}", i % 4),
                region: format!("r-{}", (i / 4) % 4),
                amount: (i % 100) as f64,
            })
            .with_key_fn(|i, buf| {
                use std::fmt::Write;
                let _ = write!(buf, "node-{i:06}");
            });
            let cols = vec![
                GridColumn::text("id", "Node ID", |r: &BigRow| r.id.clone()).width(110.0),
                GridColumn::text("service", "Service", |r: &BigRow| r.service.clone()).width(100.0),
                GridColumn::text("region", "Region", |r: &BigRow| r.region.clone()).width(100.0),
                GridColumn::text("amount", "Amount", |r: &BigRow| format!("{}", r.amount))
                    .numeric(true)
                    .numeric_value(|r: &BigRow, _| Some(r.amount))
                    .width(90.0),
            ];
            VirtualDataGrid::new("g100k", cols, rows, |r| r.id.clone())
                .show_side_bar(true)
                .pivot_max_generated_columns(16)
                .height(360.0)
                .build(cx)
        },
        (840.0, 440.0),
    );
    h.enable_key_warnings();
    h.pump_frames(2, 1.0 / 60.0);
    let cx = cx_of(&h);

    // 1) Open Pivot tab when no column sets enable_row_group: Row Groups fallback must list non-numeric columns.
    h.update_state(|_, tx| {
        crate::data_grid::state::update_grid_state(
            cx.store(),
            cx.scope(),
            "g100k",
            SelectionMode::Multiple,
            |st| {
                st.column_panel_open = true;
                st.panel_tab = GridPanelTab::Pivot;
            },
        );
        tx.instant();
    });
    h.pump_frames(2, 1.0 / 60.0);
    assert!(
        h.find("g100k-pv-rg-service").is_some(),
        "Pivot panel Row Groups must fall back to non-numeric columns when none set enable_row_group"
    );
    assert!(h.find("g100k-pv-rg-region").is_some());

    // 2) Pivot on high-cardinality `id` column (100k unique values) with Sum(amount).
    let t0 = Instant::now();
    h.update_state(|_, tx| {
        crate::data_grid::set_pivot_columns(&cx, "g100k", vec!["id".into()], tx);
        crate::data_grid::set_value_columns(
            &cx,
            "g100k",
            vec![crate::data_grid::GridAggregation::new("amount", GridAggFunc::Sum)],
            tx,
        );
        crate::data_grid::set_pivot_mode(&cx, "g100k", true, tx);
    });
    h.pump_frames(1, 1.0 / 60.0);
    let first_elapsed = t0.elapsed();
    assert!(
        first_elapsed.as_millis() < 2000,
        "100k live pivot first frame took too long: {first_elapsed:?}"
    );
    assert!(
        h.find("g100k-live-pivot-trunc-banner").is_some(),
        "truncation warning banner must render when pivot keys exceed pivot_max_generated_columns"
    );
    let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(
        texts.iter().any(|t| t.contains("capped at 16")),
        "truncation banner text must mention cap: {texts:?}"
    );
    assertions::assert_no_duplicate_keys(h.runtime());

    // 3) Second rebuild hits pivot_cache cleanly and stays fast.
    let t1 = Instant::now();
    h.update_state(|_, tx| {
        crate::data_grid::state::update_grid_state(
            cx.store(),
            cx.scope(),
            "g100k",
            SelectionMode::Multiple,
            |st| {
                st.column_panel_search = "a".into();
            },
        );
        tx.instant();
    });
    h.pump_frames(1, 1.0 / 60.0);
    let cached_elapsed = t1.elapsed();
    assert!(
        cached_elapsed.as_millis() < 100,
        "cached live pivot rebuild took too long: {cached_elapsed:?}"
    );

    // 4) Switch to row_group=service, pivot=region, empty values -> synthesizes default Count (6250 per cell).
    h.update_state(|_, tx| {
        crate::data_grid::state::update_grid_state(
            cx.store(),
            cx.scope(),
            "g100k",
            SelectionMode::Multiple,
            |st| {
                st.row_group_columns = Some(vec!["service".into()]);
                st.pivot_columns = vec!["region".into()];
                st.value_columns.clear();
                st.cached_projection = None;
            },
        );
        tx.instant();
    });
    h.pump_frames(2, 1.0 / 60.0);
    let count_texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(
        count_texts.iter().any(|t| t == "6250" || t == "6,250"),
        "default Count aggregation should display 6250 per (service, region): {count_texts:?}"
    );

    // 5) Active filter narrows live pivot results (keep only region == r-0).
    h.update_state(|_, tx| {
        crate::data_grid::state::update_grid_state(
            cx.store(),
            cx.scope(),
            "g100k",
            SelectionMode::Multiple,
            |st| {
                st.filters.insert("region".into(), vec!["r-0".into()]);
                st.cached_projection = None;
            },
        );
        tx.instant();
    });
    h.pump_frames(2, 1.0 / 60.0);
    let filtered_texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(
        filtered_texts.iter().any(|t| t == "r-0"),
        "filtered pivot must include r-0"
    );
    assert!(
        !filtered_texts.iter().any(|t| t == "r-1"),
        "filtered pivot must exclude r-1: {filtered_texts:?}"
    );
    assert!(
        filtered_texts.iter().any(|t| t == "6250" || t == "6,250"),
        "filtered pivot retains 6250 count for r-0"
    );
    assert!(h.find("g100k-live-pivot-trunc-banner").is_none());
    assertions::assert_no_duplicate_keys(h.runtime());
    h.press_key(Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.next_wake().is_none(), "live pivot grid must settle to 0-FPS idle");
}
