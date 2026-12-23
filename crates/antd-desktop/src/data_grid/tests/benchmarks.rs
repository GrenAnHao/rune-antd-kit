//! Repeatable 100k-row performance benchmarks for the virtual data grid.
//!
//! Run explicitly (ignored in normal test sweeps):
//! `cargo test --profile test-quick -p antd-desktop data_grid::bench_tests -- --ignored --nocapture --test-threads=1`

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hint::black_box;
use std::rc::Rc;
use std::time::{Duration, Instant};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use crate::data_grid::interact::ranges::unique_cell_count;
use crate::data_grid::model::row_model::contains_ascii_ci;
use crate::data_grid::{
    GridColumn, GridColumnGroup, GridInfiniteResponse, GridPin, GridRows, GridSortOrder,
    GridSortState, GridVisualCell, VirtualDataGrid, find_set_search_value, find_total_matches,
    infinite_stats,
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

fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
    let host: Rc<dyn DesktopHost> = h.host();
    UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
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

fn naive_unique_cell_count(rects: &[((usize, usize), (usize, usize))]) -> usize {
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

struct BenchSt {
    rows: Rc<Vec<BenchRow>>,
    query: String,
}

impl Default for BenchSt {
    fn default() -> Self {
        Self { rows: Rc::new(make_rows(100_000)), query: String::new() }
    }
}

#[test]
#[ignore = "100k-row performance benchmark (run with --ignored --nocapture)"]
fn bench_100k_grid_mount_scroll_sort_filter_find() {
    let mount_start = Instant::now();
    let mut h = RuneTestHarness::with_config(
        BenchSt::default(),
        move |s, cx| {
            let cols = bench_cols();
            VirtualDataGrid::new("gbench", cols, GridRows::from(Rc::clone(&s.rows)), |r| r.id.clone())
                .column_groups(vec![
                    GridColumnGroup::new("identity", "Identity").columns(["id", "group"]),
                    GridColumnGroup::new("telemetry", "Telemetry").columns(["qps", "latency"]),
                ])
                .floating_filters(true)
                .quick_filter(s.query.clone())
                .show_checkbox_col(true)
                .show_row_numbers(true)
                .cell_selection(true)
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
    let mount_ms = ms(mount_start.elapsed());

    let mounted = h
        .elements()
        .iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("gbench-row-")))
        .count();
    assert!(mounted > 0 && mounted < 60, "mounted rows bounded: {mounted}");

    let vp = rect_of(&h, "gbench-viewport");
    let (cx, cy) = (vp[0] + vp[2] * 0.5, vp[1] + vp[3] * 0.5);
    h.runtime_mut().pointer_move(cx, cy);
    h.step(1.0 / 60.0);
    for _ in 0..6 {
        h.runtime_mut().wheel(cx, cy, -220.0);
        h.step(1.0 / 60.0);
    }
    h.settle_all();
    let rebuilds0 = h.runtime().stats.rebuilds;
    let frames = 60usize;
    let scroll_start = Instant::now();
    for _ in 0..frames {
        h.runtime_mut().wheel(cx, cy, -260.0);
        h.step(1.0 / 60.0);
    }
    h.settle_all();
    let scroll_total_ms = ms(scroll_start.elapsed());
    let scroll_per_frame = scroll_total_ms / frames as f64;
    let scroll_rebuilds = h.runtime().stats.rebuilds.saturating_sub(rebuilds0);

    // Sort 100k rows by QPS (clickable column header).
    let sort_start = Instant::now();
    h.click_key("gbench-hdr-content-qps");
    h.pump_frames(3, 1.0 / 60.0);
    h.settle_all();
    let sort_ms = ms(sort_start.elapsed());

    // Controlled Quick Filter projection recomputes over all 100k rows: cold (build cache) vs warm.
    h.update_state(|s, _| s.query = "group-999".into());
    let filter_start = Instant::now();
    h.pump_frames(2, 1.0 / 60.0);
    h.settle_all();
    let quick_filter_cold_ms = ms(filter_start.elapsed());
    h.update_state(|s, _| s.query = "group-777".into());
    let filter_warm_start = Instant::now();
    h.pump_frames(2, 1.0 / 60.0);
    h.settle_all();
    let quick_filter_warm_ms = ms(filter_warm_start.elapsed());
    h.update_state(|s, _| s.query.clear());
    h.pump_frames(2, 1.0 / 60.0);

    // Find across all 100k rows and 4 columns: cold rebuild vs warm cached search texts.
    let cx_handle = cx_of(&h);
    {
        let state = cx_handle
            .store()
            .get::<crate::data_grid::GridStoreState>(cx_handle.scope(), "gbench")
            .expect("grid state");
        state.search_cache.borrow_mut().invalidate();
    }
    let find_start = Instant::now();
    h.update_state(|_, tx| {
        find_set_search_value(&cx_handle, "gbench", "group-777", tx);
    });
    h.pump_frames(3, 1.0 / 60.0);
    h.settle_all();
    let find_cold_ms = ms(find_start.elapsed());
    let find_matches = find_total_matches(&cx_handle, "gbench");
    assert_eq!(find_matches, 100, "group-777 matches 100 of 100k rows");
    h.update_state(|_, tx| {
        find_set_search_value(&cx_handle, "gbench", "group-778", tx);
    });
    let find_warm_start = Instant::now();
    h.pump_frames(3, 1.0 / 60.0);
    h.settle_all();
    let find_warm_ms = ms(find_warm_start.elapsed());
    assert_eq!(find_total_matches(&cx_handle, "gbench"), 100);
    h.assert_no_duplicate_keys();

    println!("[bench] 100k grid mount+3frames = {mount_ms:.2} ms (mounted_rows={mounted})");
    println!(
        "[bench] 100k scroll = {scroll_per_frame:.3} ms/frame over {frames} frames (rebuilds={scroll_rebuilds})"
    );
    println!("[bench] 100k sort by QPS = {sort_ms:.2} ms");
    println!(
        "[bench] 100k quick-filter cold = {quick_filter_cold_ms:.2} ms, warm = {quick_filter_warm_ms:.2} ms (speedup {:.1}x)",
        quick_filter_cold_ms / quick_filter_warm_ms.max(0.000_001)
    );
    println!(
        "[bench] 100k find cold = {find_cold_ms:.2} ms, warm = {find_warm_ms:.2} ms (speedup {:.1}x, {find_matches} matches)",
        find_cold_ms / find_warm_ms.max(0.000_001)
    );

    // Generous cross-machine guardrails (env override supported).
    let budget = |name: &str, default_ms: f64| -> f64 {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default_ms)
    };
    assert!(mount_ms < budget("RUNE_BENCH_MOUNT_MS", 4000.0));
    assert!(scroll_per_frame < budget("RUNE_BENCH_SCROLL_MS", 16.0));
    assert!(sort_ms < budget("RUNE_BENCH_SORT_MS", 2500.0));
    assert!(quick_filter_cold_ms < budget("RUNE_BENCH_FILTER_MS", 3000.0));
    assert!(quick_filter_warm_ms < budget("RUNE_BENCH_FILTER_WARM_MS", 1500.0));
    assert!(find_cold_ms < budget("RUNE_BENCH_FIND_MS", 6000.0));
    assert!(find_warm_ms < budget("RUNE_BENCH_FIND_WARM_MS", 3000.0));
}

#[test]
#[ignore = "100k-row performance benchmark (run with --ignored --nocapture)"]
fn bench_100k_grouping_and_micro_hot_paths_prove_speedups() {
    // 1) Grouping bucket assignment: naive linear Vec scan vs HashMap index (row_group.rs path).
    let labels: Vec<String> = (0..100_000).map(|i| format!("group-{}", i % 1000)).collect();
    let runs = 5usize;
    let mut naive_group_total = 0.0f64;
    let mut naive_buckets_len = 0usize;
    for _ in 0..runs {
        let naive_start = Instant::now();
        let mut naive_buckets: Vec<(String, usize)> = Vec::new();
        for label in &labels {
            if let Some((_, n)) = naive_buckets.iter_mut().find(|(k, _)| k == label) {
                *n += 1;
            } else {
                naive_buckets.push((label.clone(), 1));
            }
        }
        naive_group_total += ms(naive_start.elapsed());
        naive_buckets_len = black_box(naive_buckets.len());
    }
    let naive_group_ms = naive_group_total / runs as f64;
    let mut hash_group_total = 0.0f64;
    let mut buckets_len = 0usize;
    for _ in 0..runs {
        let hash_start = Instant::now();
        let mut buckets: Vec<(String, usize)> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for label in &labels {
            if let Some(&i) = index.get(label.as_str()) {
                buckets[i].1 += 1;
            } else {
                let i = buckets.len();
                index.insert(label.clone(), i);
                buckets.push((label.clone(), 1));
            }
        }
        hash_group_total += ms(hash_start.elapsed());
        buckets_len = black_box(buckets.len());
    }
    let hash_group_ms = hash_group_total / runs as f64;
    let group_speedup = naive_group_ms / hash_group_ms.max(0.000_001);
    assert_eq!(naive_buckets_len, buckets_len);

    // 2) Selection union counting: sweep-line O(R^2 log R) vs old per-row expansion.
    let huge_range = [((0usize, 0usize), (99_999usize, 7usize))];
    let mut naive_union_total = 0.0f64;
    let mut naive_count = 0usize;
    for _ in 0..runs {
        let naive_union_start = Instant::now();
        naive_count = naive_unique_cell_count(black_box(&huge_range));
        naive_union_total += ms(naive_union_start.elapsed());
    }
    let naive_union_ms = naive_union_total / runs as f64;
    let sweep_iters = 500_000usize;
    let sweep_start = Instant::now();
    for _ in 0..sweep_iters {
        black_box(unique_cell_count(black_box(&huge_range)));
    }
    let sweep_avg_ms = ms(sweep_start.elapsed()) / sweep_iters as f64;
    let sweep_count = unique_cell_count(&huge_range);
    assert_eq!(naive_count, sweep_count);
    assert_eq!(sweep_count, 800_000);
    let union_speedup = naive_union_ms / sweep_avg_ms.max(0.000_001);

    // 3) Case-insensitive substring filter over 100k strings: allocate-free ASCII scan vs naive lowercase.
    let haystack: Vec<String> = (0..100_000)
        .map(|i| format!("Service-Node-{i}-eu-central"))
        .collect();
    let needle = "node-54321";
    let naive_fold = needle.to_ascii_lowercase();
    let fold_runs = 5usize;
    let mut naive_fold_total = 0.0f64;
    let mut naive_hits = 0usize;
    for _ in 0..fold_runs {
        let fold_start = Instant::now();
        let source = black_box(&haystack);
        naive_hits = source
            .iter()
            .filter(|s| s.to_ascii_lowercase().contains(&naive_fold))
            .count();
        naive_fold_total += ms(fold_start.elapsed());
        black_box(naive_hits);
    }
    let naive_fold_ms = naive_fold_total / fold_runs as f64;
    let mut fast_fold_total = 0.0f64;
    let mut fast_hits = 0usize;
    for _ in 0..fold_runs {
        let fast_start = Instant::now();
        let source = black_box(&haystack);
        fast_hits = source
            .iter()
            .filter(|s| contains_ascii_ci(s, needle))
            .count();
        fast_fold_total += ms(fast_start.elapsed());
        black_box(fast_hits);
    }
    let fast_fold_ms = fast_fold_total / fold_runs as f64;
    assert_eq!(naive_hits, fast_hits);
    assert_eq!(fast_hits, 1);
    let fold_speedup = naive_fold_ms / fast_fold_ms.max(0.000_001);

    // 4) Infinite/server-side lazy loading: visiting row 50k must fetch only its block, not 100k rows.
    let fetched_blocks = Rc::new(RefCell::new(VecDeque::<usize>::new()));
    let blocks_src = Rc::clone(&fetched_blocks);
    let mut h = RuneTestHarness::with_config(
        (),
        move |_, cx| {
            let blocks = Rc::clone(&blocks_src);
            VirtualDataGrid::new("gbench-inf", bench_cols(), GridRows::from(Vec::<BenchRow>::new()), |r| r.id.clone())
                .server_side_row_model(100, move |req| {
                    blocks.borrow_mut().push_back(req.start_row);
                    let total = 100_000usize;
                    let start = req.start_row.min(total);
                    let end = req.end_row.min(total);
                    let rows: Vec<BenchRow> = (start..end)
                        .map(|i| BenchRow {
                            id: format!("r{i}"),
                            group: format!("group-{}", i % 1000),
                            qps: i as f64,
                            latency: (i % 150) as f64,
                        })
                        .collect();
                    GridInfiniteResponse::new(rows).with_row_count(total)
                })
                .row_height(24.0)
                .width(520.0)
                .height(320.0)
                .build(cx)
        },
        (560.0, 380.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(3, 1.0 / 60.0);
    let host: Rc<dyn DesktopHost> = h.host();
    let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
    let initial = infinite_stats(&cx, "gbench-inf");
    let scroll_start = Instant::now();
    h.update_state(|_, tx| tx.scroll_to_instant_f64("gbench-inf-viewport", 0.0, 50_000.0 * 24.0));
    h.pump_frames(3, 1.0 / 60.0);
    let scroll_ms = ms(scroll_start.elapsed());
    let stats = infinite_stats(&cx, "gbench-inf");
    assert_eq!(stats.total_rows, Some(100_000));
    assert!(
        stats.loaded_blocks <= 4 && stats.fetch_count <= 4,
        "lazy scroll to row 50k must fetch only nearby blocks: {stats:?}"
    );
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gbench-inf-c-i50000-id")));
    h.update_state(|_, tx| tx.scroll_to_instant_f64("gbench-inf-viewport", 0.0, 0.0));
    h.pump_frames(3, 1.0 / 60.0);
    let after_back = infinite_stats(&cx, "gbench-inf");
    assert_eq!(after_back.fetch_count, stats.fetch_count, "cached blocks reused on scroll back");
    h.update_state(|_, tx| tx.scroll_to_instant_f64("gbench-inf-viewport", 0.0, 50_000.0 * 24.0));
    h.pump_frames(2, 1.0 / 60.0);
    let inf_find_start = Instant::now();
    h.update_state(|_, tx| {
        crate::data_grid::find_set_search_value(&cx, "gbench-inf", "r50000", tx);
    });
    h.pump_frames(2, 1.0 / 60.0);
    let inf_find_ms = ms(inf_find_start.elapsed());
    let inf_find_stats = infinite_stats(&cx, "gbench-inf");
    assert_eq!(crate::data_grid::find_total_matches(&cx, "gbench-inf"), 1);
    assert_eq!(
        inf_find_stats.fetch_count, stats.fetch_count,
        "loaded-only infinite find must not fetch additional blocks"
    );

    println!("[bench] grouping buckets: naive={naive_group_ms:.2}ms hash={hash_group_ms:.2}ms speedup={group_speedup:.1}x");
    println!("[bench] selection union: naive={naive_union_ms:.3}ms sweep={sweep_avg_ms:.6}ms speedup={union_speedup:.1}x");
    println!("[bench] case-insensitive filter: naive={naive_fold_ms:.2}ms ascii-ci={fast_fold_ms:.2}ms speedup={fold_speedup:.2}x");
    println!(
        "[bench] infinite model: initial loaded={} fetch={} -> after row50k loaded={} fetch={} scroll={scroll_ms:.2}ms",
        initial.loaded_blocks, initial.fetch_count, stats.loaded_blocks, stats.fetch_count
    );
    println!("[bench] infinite loaded-only find r50000 = {inf_find_ms:.2} ms (fetch={})", inf_find_stats.fetch_count);

    assert!(group_speedup > 5.0, "HashMap grouping should beat linear bucket scan: {group_speedup:.1}x");
    assert!(union_speedup > 20.0, "sweep union should beat per-row expansion: {union_speedup:.1}x");
    assert!(fold_speedup > 1.2, "ASCII CI filter should beat allocating lowercase: {fold_speedup:.2}x");
}

#[test]
#[ignore = "100k-row full-chain export benchmark (run with --ignored --nocapture)"]
fn bench_100k_full_chain_exports_tsv_csv_xlsx_pdf() {
    use crate::data_grid::GridColumn;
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
                .on_export_excel::<Rc<Vec<BenchRow>>>({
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
                    crate::data_grid::GridGroupConfig::new(["group"]).aggregations([
                        crate::data_grid::GridAggregation::new("qps", crate::data_grid::GridAggFunc::Sum),
                        crate::data_grid::GridAggregation::new("latency", crate::data_grid::GridAggFunc::Avg),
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
                        crate::data_grid::GridGroupConfig::new(["group"]).aggregations([
                            crate::data_grid::GridAggregation::new("qps", crate::data_grid::GridAggFunc::Sum),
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
                    .nodes
                    .iter()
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
