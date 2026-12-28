//! Repeatable 100k-row performance benchmarks for the virtual data grid.
//!
//! Run explicitly (ignored in normal test sweeps):
//! `cargo test --profile test-quick -p antd-desktop data_grid::bench_tests -- --ignored --nocapture --test-threads=1`

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use antd_desktop::data_grid::{
    GridColumn, GridPin, GridRows, GridSortOrder,
    GridSortState, GridVisualCell, VirtualDataGrid,
};

#[derive(Clone)]
struct BenchRow {
    id: String,
    group: String,
    qps: f64,
    latency: f64,
}

fn make_rows(n: usize) -> Vec<BenchRow> {
    (0..n)
        .map(|i| BenchRow {
            id: format!("r{i}"),
            group: format!("group-{}", i % 1000),
            qps: ((i * 37) % 1000) as f64,
            latency: ((i * 13) % 150) as f64,
        })
        .collect()
}

fn bench_cols() -> Vec<GridColumn<BenchRow>> {
    vec![
        GridColumn::text("id", "ID", |r: &BenchRow| r.id.clone())
            .width(90.0)
            .fixed(GridPin::Left),
        GridColumn::text("group", "Group", |r: &BenchRow| r.group.clone())
            .width(110.0)
            .sorter(|a, b| a.group.cmp(&b.group))
            .filterable(true),
        GridColumn::text("qps", "QPS", |r: &BenchRow| format!("{:.0}", r.qps))
            .numeric(true)
            .width(120.0)
            .sorter(|a, b| a.qps.total_cmp(&b.qps))
            .visual(GridVisualCell::DataBar {
                max: 1000.0,
                color: rune::Color::srgb(0x1677FF),
            }),
        GridColumn::text("latency", "Latency", |r: &BenchRow| format!("{:.0}", r.latency))
            .numeric(true)
            .width(120.0)
            .sorter(|a, b| a.latency.total_cmp(&b.latency))
            .visual(GridVisualCell::HeatColor {
                min: 0.0,
                max: 150.0,
                low: rune::Color::srgb(0xD6E4FF),
                high: rune::Color::srgb(0xFF7876),
            }),
    ]
}

fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element {key}"))
        .rect
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

type CellRectTuple = ((usize, usize), (usize, usize));

#[allow(dead_code)]
fn naive_unique_cell_count(rects: &[CellRectTuple]) -> usize {
    let mut rows: std::collections::BTreeMap<usize, Vec<(usize, usize)>> =
        std::collections::BTreeMap::new();
    for &((r0, c0), (r1, c1)) in rects {
        for r in r0..=r1 {
            rows.entry(r).or_default().push((c0, c1));
        }
    }
    let mut total = 0usize;
    for intervals in rows.values_mut() {
        intervals.sort_unstable();
        let mut cur: Option<(usize, usize)> = None;
        for &(lo, hi) in intervals.iter() {
            match cur {
                Some((cl, ch)) if lo <= ch.saturating_add(1) => {
                    cur = Some((cl, ch.max(hi)));
                }
                Some((cl, ch)) => {
                    total += ch - cl + 1;
                    cur = Some((lo, hi));
                }
                None => cur = Some((lo, hi)),
            }
        }
        if let Some((cl, ch)) = cur {
            total += ch - cl + 1;
        }
    }
    total
}



#[test]
#[ignore = "100k-row full-chain export benchmark (run with --ignored --nocapture)"]
fn bench_100k_full_chain_exports_tsv_csv_xlsx_pdf() {
    use antd_desktop::data_grid::GridColumn;
    let copied = Rc::new(RefCell::new(0usize));
    let csv_bytes = Rc::new(RefCell::new(0usize));
    let xlsx_bytes = Rc::new(RefCell::new(0usize));
    let pdf_bytes = Rc::new(RefCell::new(0usize));
    let (c_copy, c_csv, c_xlsx, c_pdf) = (
        Rc::clone(&copied),
        Rc::clone(&csv_bytes),
        Rc::clone(&xlsx_bytes),
        Rc::clone(&pdf_bytes),
    );
    let data = Rc::new(make_rows(100_000));
    let sel_ids: Rc<[String]> = Rc::from((0..100_000).map(|i| format!("r{i}")).collect::<Vec<_>>());
    let mut h = RuneTestHarness::with_config(
        data,
        move |s, cx| {
            let cols = vec![
                GridColumn::text("id", "ID", |r: &BenchRow| r.id.clone()).width(90.0),
                GridColumn::text("group", "Group", |r: &BenchRow| r.group.clone()).width(110.0),
                GridColumn::text("qps", "QPS", |r: &BenchRow| format!("{:.0}", r.qps))
                    .width(100.0)
                    .numeric(true),
                GridColumn::text("latency", "Latency", |r: &BenchRow| format!("{:.0}", r.latency))
                    .width(100.0)
                    .numeric(true),
            ];
            VirtualDataGrid::new("benchexp", cols, GridRows::from(Rc::clone(s)), |r| r.id.clone())
                .selected_row_ids_shared(Rc::clone(&sel_ids))
                .width(520.0)
                .height(260.0)
                .row_height(24.0)
                .on_copy::<Rc<Vec<BenchRow>>>({
                    let c = Rc::clone(&c_copy);
                    move |_, tsv, _| *c.borrow_mut() = tsv.len()
                })
                .on_export_csv::<Rc<Vec<BenchRow>>>({
                    let c = Rc::clone(&c_csv);
                    move |_, csv, _| *c.borrow_mut() = csv.len()
                })
                .on_export_xlsx::<Rc<Vec<BenchRow>>>({
                    let c = Rc::clone(&c_xlsx);
                    move |_, bytes, _| *c.borrow_mut() = bytes.len()
                })
                .on_export_pdf::<Rc<Vec<BenchRow>>>({
                    let c = Rc::clone(&c_pdf);
                    move |_, bytes, _| *c.borrow_mut() = bytes.len()
                })
                .build(cx)
        },
        (560.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let tsv_start = Instant::now();
    h.click_key("benchexp-copy-btn");
    h.pump_frames(1, 1.0 / 60.0);
    let tsv_ms = ms(tsv_start.elapsed());
    assert!(*copied.borrow() > 1_000_000, "TSV full-grid copy bytes={}", copied.borrow());

    let open_menu = |h: &mut RuneTestHarness<Rc<Vec<BenchRow>>>, needle: &str| {
        h.right_click_key("benchexp-c-r0-id");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("benchexp-grid-ctx-menu/d0/ctx-export"))
            .expect("export submenu row")
            .rect;
        h.runtime_mut()
            .pointer_move(sub_rect[0] + sub_rect[2] * 0.5, sub_rect[1] + sub_rect[3] * 0.5);
        for _ in 0..6 {
            h.step(1.0 / 60.0);
        }
        let item = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.contains(needle)))
            .unwrap_or_else(|| panic!("missing export item {needle}"));
        h.click_at(item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
        h.pump_frames(1, 1.0 / 60.0);
    };

    let csv_start = Instant::now();
    open_menu(&mut h, "ctx-export-rows");
    let csv_ms = ms(csv_start.elapsed());
    assert!(*csv_bytes.borrow() > 1_000_000);
    let xlsx_start = Instant::now();
    open_menu(&mut h, "ctx-export-xlsx");
    let xlsx_ms = ms(xlsx_start.elapsed());
    assert!(*xlsx_bytes.borrow() > 1_000_000);
    let pdf_start = Instant::now();
    open_menu(&mut h, "ctx-export-pdf");
    let pdf_ms = ms(pdf_start.elapsed());
    assert!(*pdf_bytes.borrow() > 100_000);
    h.assert_no_duplicate_keys();

    println!(
        "[bench] 100k export TSV(copy) = {tsv_ms:.2} ms ({} bytes)",
        copied.borrow()
    );
    println!(
        "[bench] 100k export CSV(rows) = {csv_ms:.2} ms ({} bytes)",
        csv_bytes.borrow()
    );
    println!(
        "[bench] 100k export XLSX = {xlsx_ms:.2} ms ({} bytes)",
        xlsx_bytes.borrow()
    );
    println!(
        "[bench] 100k export PDF = {pdf_ms:.2} ms ({} bytes)",
        pdf_bytes.borrow()
    );
}

#[test]
#[ignore = "100k-row performance benchmark (run with --ignored --nocapture)"]
fn bench_100k_grouped_grid_projection() {
    let data = Rc::new(make_rows(100_000));
    let start = Instant::now();
    let mut h = RuneTestHarness::with_config(
        data,
        |s, cx| {
            let cols = bench_cols();
            VirtualDataGrid::new("gbench-grp", cols, GridRows::from(Rc::clone(s)), |r| r.id.clone())
                .group_by(
                    antd_desktop::data_grid::GridGroupConfig::new(["group"]).aggregations([
                        antd_desktop::data_grid::GridAggregation::new("qps", antd_desktop::data_grid::GridAggFunc::Sum),
                        antd_desktop::data_grid::GridAggregation::new("latency", antd_desktop::data_grid::GridAggFunc::Avg),
                    ]),
                )
                .width(560.0)
                .height(320.0)
                .row_height(28.0)
                .build(cx)
        },
        (600.0, 380.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    h.settle_all();
    let grouped_ms = ms(start.elapsed());
    let group_rows = h
        .elements()
        .iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.contains("row-grp:")))
        .count();
    assert!(group_rows > 0 && group_rows < 80, "grouped grid mounts bounded group rows: {group_rows}");
    let sort_start = Instant::now();
    h.click_key("gbench-grp-hdr-content-qps");
    h.pump_frames(3, 1.0 / 60.0);
    h.settle_all();
    let regroup_sort_ms = ms(sort_start.elapsed());
    h.assert_no_duplicate_keys();
    println!("[bench] 100k grouped grid mount (1000 groups + Sum/Avg) = {grouped_ms:.2} ms (mounted_groups={group_rows})");
    println!("[bench] 100k grouped grid re-sort = {regroup_sort_ms:.2} ms");
    assert!(grouped_ms < 4000.0);
    assert!(regroup_sort_ms < 2500.0);
    let _ = GridSortState::new("qps", GridSortOrder::Ascend);
}

#[test]
#[ignore = "nested outer-scroll multi-grid zero-spill benchmark (run with --ignored --nocapture)"]
fn bench_nested_outer_scroll_multi_grid_zero_spill() {
    use std::cell::Cell;
    use rune::{ScrollSpec, col, el, text};

    struct OuterSt {
        big: Rc<Vec<BenchRow>>,
        med: Rc<Vec<BenchRow>>,
        spy_rect: Rc<Cell<[f32; 4]>>,
    }
    let big = Rc::new(make_rows(100_000));
    let med = Rc::new(make_rows(2_000));
    let spy_rect = Rc::new(Cell::new([0.0f32; 4]));
    let sel_two: Rc<[String]> = Rc::from(["r0".to_owned(), "r1".to_owned()]);
    let mut h = RuneTestHarness::with_config(
        OuterSt { big, med, spy_rect },
        move |s, cx| {
            let outer_spy = Rc::clone(&s.spy_rect);
            let mut page = col().key("outer-page").w_full().gap(20.0).px(16.0).py(16.0);
            for gi in 0..7usize {
                let mut cols = bench_cols();
                cols.push(GridColumn::text("note", "Note", |r: &BenchRow| format!("note-{}", r.group)).width(160.0));
                cols.push(GridColumn::text("region", "Region", |r: &BenchRow| if r.qps > 500.0 { "East".into() } else { "West".into() }).width(110.0).fixed(GridPin::Right));
                let rows = if gi == 0 { GridRows::from(Rc::clone(&s.big)) } else { GridRows::from(Rc::clone(&s.med)) };
                let mut grid = VirtualDataGrid::new(format!("gstack-{gi}"), cols, rows, |r| r.id.clone())
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .striped(true)
                    .cell_selection(true)
                    .width(640.0)
                    .height(340.0)
                    .row_height(28.0);
                if gi == 0 {
                    grid = grid
                        .selected_row_ids_shared(Rc::clone(&sel_two))
                        .is_row_disabled(|_, i| i % 10 == 9);
                } else if gi == 2 {
                    grid = grid.floating_filters(true);
                } else if gi == 4 {
                    grid = grid.group_by(
                        antd_desktop::data_grid::GridGroupConfig::new(["group"]).aggregations([
                            antd_desktop::data_grid::GridAggregation::new("qps", antd_desktop::data_grid::GridAggFunc::Sum),
                        ]),
                    );
                }
                // CodeBox-like wrapper without clip_x on stage (matches Step 1.1 fix).
                let card = col()
                    .key(format!("card-{gi}"))
                    .w_full()
                    .gap(8.0)
                    .px(12.0)
                    .py(12.0)
                    .radius(8.0)
                    .border(1.0, cx.theme().color_border_secondary)
                    .fill(cx.theme().color_bg_container)
                    .child(text(format!("Grid Demo #{gi}")).font(cx.theme().font_strong()).color(cx.theme().color_text))
                    .child(el().key(format!("stage-{gi}")).w_full().child(grid.build(cx)));
                page = page.child(card);
            }
            // Simulate Anchor viewport spy pattern (`Rc<Cell<[f32; 4]>>` + `on_layout_any` + `tx.live_only()`).
            col()
                .key("outer-scroll")
                .w_full()
                .h_full()
                .scroll(ScrollSpec { stick_bottom: false })
                .on_layout_any(move |rect, tx| {
                    outer_spy.set(rect);
                    tx.live_only();
                })
                .child(page)
        },
        (1280.0, 800.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(4, 1.0 / 60.0);
    h.settle_all();
    let vp = rect_of(&h, "outer-scroll");
    // Place wheel near left margin (outside inner grid viewport) so the outer scroll container moves rapidly across all 7 grids.
    let (ox, oy) = (vp[0] + 8.0, vp[1] + vp[3] * 0.5);
    h.runtime_mut().pointer_move(ox, oy);
    h.step(1.0 / 60.0);
    let rebuilds0 = h.runtime().stats.rebuilds;
    let frames = 60usize;
    let mut max_spills = 0usize;
    let mut max_spatial_nodes = 0usize;
    let spill_keys_of = |rt: &rune::Runtime<OuterSt>| -> Vec<String> {
        let core = rt.core();
        let sp = &core.paint.spatial;
        sp.spilled_nodes
            .iter()
            .map(|s| {
                core.tree
                    .iter_nodes()
                    .find(|n| n.id == s.id)
                    .map(|n| format!("{:?}", n.key))
                    .unwrap_or_else(|| format!("id:{:?}", s.id))
            })
            .collect()
    };
    let mut first_spill_frame: Option<usize> = None;
    let mut first_spill_keys: Vec<String> = Vec::new();
    let pre_keys = spill_keys_of(h.runtime());
    if !pre_keys.is_empty() {
        first_spill_frame = Some(0);
        first_spill_keys = pre_keys;
    }
    let start = Instant::now();
    for frame in 1..=frames {
        h.runtime_mut().wheel(ox, oy, -180.0);
        h.step(1.0 / 60.0);
        let sp = &h.runtime().core().paint.spatial;
        if first_spill_frame.is_none() && !sp.spilled_nodes.is_empty() {
            first_spill_frame = Some(frame);
            first_spill_keys = spill_keys_of(h.runtime());
        }
        max_spills = max_spills.max(sp.spilled_nodes.len());
        max_spatial_nodes = max_spatial_nodes.max(sp.nodes.len());
    }
    let total_ms = ms(start.elapsed());
    let per_frame_ms = total_ms / frames as f64;
    let rebuilds = h.runtime().stats.rebuilds.saturating_sub(rebuilds0);
    h.assert_no_duplicate_keys();
    println!(
        "[bench] 7-grid outer scroll = {per_frame_ms:.3} ms/frame over {frames} frames (spills={max_spills}, spatial_nodes={max_spatial_nodes}, rebuilds={rebuilds}, first_spill_frame={first_spill_frame:?}, first_spill_keys={first_spill_keys:?})"
    );
    let budget = std::env::var("RUNE_BENCH_OUTER_SCROLL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4.0);
    assert_eq!(
        max_spills, 0,
        "outer scroll over 7 stacked grids must have 0 SpatialTree spills (first_spill_frame={first_spill_frame:?}, first_spill_keys={first_spill_keys:?})"
    );
    assert!(
        max_spatial_nodes > 0,
        "outer scroll over 7 stacked grids should keep active SpatialTree nodes"
    );
    assert!(
        per_frame_ms < budget,
        "outer scroll frame time {per_frame_ms:.3} ms exceeded {budget:.1} ms budget"
    );
}
