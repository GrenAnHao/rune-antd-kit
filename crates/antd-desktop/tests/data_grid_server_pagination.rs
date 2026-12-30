//! Infinite row model, server-side grouped rows, and pagination tests.

mod infinite_row_model {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridInfiniteRequest, GridInfiniteResponse, GridRows, GridSortOrder, GridSortState,
        VirtualDataGrid, infinite_refresh, infinite_stats,
    };

    #[derive(Clone, Debug)]
    struct Item {
        id: String,
        name: String,
        score: f64,
    }

    fn cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(90.0),
            GridColumn::text("name", "Name", |r: &Item| r.name.clone())
                .width(130.0)
                .filterable(true),
            GridColumn::text("score", "Score", |r: &Item| format!("{:.0}", r.score))
                .width(90.0)
                .numeric(true)
                .sortable(true)
                .sorter(|a, b| a.score.total_cmp(&b.score)),
        ]
    }

    fn dataset(version: &str, n: usize) -> Vec<Item> {
        (0..n)
            .map(|i| Item {
                id: format!("{version}-r{i}"),
                name: format!("Name-{i}"),
                score: i as f64 * 10.0,
            })
            .collect()
    }

    type Requests = Rc<RefCell<Vec<GridInfiniteRequest>>>;

    /// Builds a server-side data source over `data` honoring sort and filter request models.
    fn server_source(
        data: Vec<Item>,
        log: Requests,
    ) -> impl Fn(&GridInfiniteRequest) -> GridInfiniteResponse<Item> + 'static {
        move |req| {
            log.borrow_mut().push(req.clone());
            let mut filtered: Vec<Item> = data
                .iter()
                .filter(|item| {
                    let f = &req.filter_model;
                    if !f.quick_filter.is_empty()
                        && !item.name.to_ascii_lowercase().contains(&f.quick_filter.to_ascii_lowercase())
                        && !item.id.to_ascii_lowercase().contains(&f.quick_filter.to_ascii_lowercase())
                    {
                        return false;
                    }
                    for (col, needle) in &f.floating_filters {
                        let n = needle.to_ascii_lowercase();
                        match col.as_str() {
                            "name" => {
                                if !item.name.to_ascii_lowercase().contains(&n) {
                                    return false;
                                }
                            }
                            "score" => {
                                if let Some(rest) = needle.trim().strip_prefix('>')
                                    && let Ok(limit) = rest.trim().parse::<f64>()
                                    && item.score <= limit
                                {
                                    return false;
                                }
                            }
                            _ => {}
                        }
                    }
                    for (col, values) in &f.filters {
                        if col == "name" && !values.is_empty() && !values.contains(&item.name) {
                            return false;
                        }
                    }
                    true
                })
                .cloned()
                .collect();
            for sort in &req.sort_model {
                if sort.column_id == "score" {
                    filtered.sort_by(|a, b| match sort.order {
                        GridSortOrder::Ascend => a.score.total_cmp(&b.score),
                        GridSortOrder::Descend => b.score.total_cmp(&a.score),
                    });
                }
            }
            let total = filtered.len();
            let start = req.start_row.min(total);
            let end = req.end_row.min(total);
            let rows = filtered[start..end].to_vec();
            GridInfiniteResponse::new(rows)
                .with_row_count(total)
                .last_block(end >= total)
        }
    }

    #[derive(Default)]
    struct St {
        version: u64,
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_row<S: 'static>(h: &RuneTestHarness<S>, grid: &str, index: usize) -> bool {
        let key = format!("{grid}-c-i{index}-id");
        h.elements().iter().any(|e| e.key.as_deref() == Some(key.as_str()))
    }

    fn cell_at<S: 'static>(h: &RuneTestHarness<S>, grid: &str, index: usize, col: &str) -> Option<String> {
        let key = format!("{grid}-c-i{index}-{col}");
        let els = h.elements();
        let cell = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key.as_str()))?;
        let r = cell.rect;
        let (cx, cy) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        els.into_iter()
            .find(|e| {
                !e.exiting
                    && e.text.is_some()
                    && cx >= e.rect[0]
                    && cx <= e.rect[0] + e.rect[2]
                    && cy >= e.rect[1]
                    && cy <= e.rect[1] + e.rect[3]
            })
            .and_then(|e| e.text)
    }

    #[test]
    fn infinite_row_model_lazily_fetches_blocks_sorts_filters_and_caches() {
        let log: Requests = Rc::new(RefCell::new(Vec::new()));
        let log_src = Rc::clone(&log);
        let data = dataset("r", 250);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let fetch = server_source(data.clone(), Rc::clone(&log_src));
                VirtualDataGrid::new("g15a", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .server_side_row_model(40, fetch)
                    .floating_filters(true)
                    .row_height(30.0)
                    .width(360.0)
                    .height(220.0)
                    .build(cx)
            },
            (400.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_row(&h, "g15a", 0), "first server block rendered");
        assert_eq!(cell_at(&h, "g15a", 0, "id").as_deref(), Some("r-r0"));
        assert!(!has_row(&h, "g15a", 100), "far rows stay unloaded");
        let cx = cx_of(&h);
        let stats = infinite_stats(&cx, "g15a");
        assert_eq!(stats.loaded_blocks, 1, "only block 0 loaded initially");
        assert_eq!(stats.loaded_rows, 40);
        assert_eq!(stats.fetch_count, 1);
        assert_eq!(stats.total_rows, Some(250));
        {
            let reqs = log.borrow();
            assert_eq!(reqs.len(), 1);
            assert_eq!((reqs[0].start_row, reqs[0].end_row), (0, 40));
            assert!(reqs[0].sort_model.is_empty());
        }

        // Scroll to row ~100: block 2 is fetched once, then cached on scroll-back.
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g15a-viewport", 0.0, 100.0 * 30.0));
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_row(&h, "g15a", 100), "row 100 fetched lazily");
        assert_eq!(cell_at(&h, "g15a", 100, "id").as_deref(), Some("r-r100"));
        let stats = infinite_stats(&cx, "g15a");
        assert_eq!(stats.loaded_blocks, 2);
        assert_eq!(stats.fetch_count, 2);
        assert_eq!((log.borrow()[1].start_row, log.borrow()[1].end_row), (80, 120));

        h.update_state(|_, tx| tx.scroll_to_instant_f64("g15a-viewport", 0.0, 0.0));
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_row(&h, "g15a", 0));
        assert_eq!(cell_at(&h, "g15a", 0, "id").as_deref(), Some("r-r0"));
        assert_eq!(infinite_stats(&cx, "g15a").fetch_count, 2, "cached blocks do not refetch");
        assert_eq!(log.borrow().len(), 2);

        // Sort ascending then descending through header clicks: each model change refetches block 0.
        h.click_key("g15a-hdr-content-score");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g15a-hdr-content-score");
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = log.borrow();
            let last = reqs.last().expect("sorted fetch");
            assert_eq!(last.start_row, 0);
            assert_eq!(
                last.sort_model,
                vec![GridSortState::new("score", GridSortOrder::Descend)]
            );
        }
        assert_eq!(cell_at(&h, "g15a", 0, "id").as_deref(), Some("r-r249"), "descending sort returns highest score first");
        let sorted_stats = infinite_stats(&cx, "g15a");
        assert_eq!(sorted_stats.loaded_blocks, 1, "model change resets block cache");
        assert_eq!(sorted_stats.total_rows, Some(250));

        // Floating filter is forwarded in the request model and narrows server rows.
        h.click_key("g15a-ff-input-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("Name-24");
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = log.borrow();
            let last = reqs.last().expect("filtered fetch");
            assert_eq!(
                last.filter_model.floating_filters.get("name").map(String::as_str),
                Some("Name-24")
            );
        }
        assert_eq!(cell_at(&h, "g15a", 0, "id").as_deref(), Some("r-r249"), "Name-240..249 sorted descending; r249 first");
        assert_eq!(infinite_stats(&cx, "g15a").total_rows, Some(11), "Name-24 + 240..249 = 11 rows");
        h.click_key("g15a-ff-clear-name");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(infinite_stats(&cx, "g15a").total_rows, Some(250));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn infinite_row_model_refresh_version_and_explicit_count() {
        let calls = Rc::new(RefCell::new(0usize));
        let calls_src = Rc::clone(&calls);
        let mut h = RuneTestHarness::with_config(
            St::default(),
            move |s, cx| {
                let calls = Rc::clone(&calls_src);
                VirtualDataGrid::new("g15b", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(30, move |req| {
                        *calls.borrow_mut() += 1;
                        // No row_count supplied: the explicit builder count governs total rows.
                        let all = dataset(&format!("v{}", "x"), 75);
                        let start = req.start_row.min(all.len());
                        let end = req.end_row.min(all.len());
                        GridInfiniteResponse::new(all[start..end].to_vec())
                    })
                    .infinite_row_count(75)
                    .rows_version(s.version)
                    .row_height(28.0)
                    .width(340.0)
                    .height(220.0)
                    .build(cx)
            },
            (380.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert!(has_row(&h, "g15b", 0));
        assert_eq!(cell_at(&h, "g15b", 0, "id").as_deref(), Some("vx-r0"));
        let first = infinite_stats(&cx, "g15b");
        assert_eq!(first.total_rows, Some(75));
        assert_eq!(first.loaded_blocks, 1);
        assert_eq!(first.fetch_count, calls.borrow().clone(), "one lazy fetch for block 0");

        h.update_state(|_, tx| infinite_refresh(&cx, "g15b", tx));
        h.pump_frames(3, 1.0 / 60.0);
        let after_refresh = infinite_stats(&cx, "g15b");
        assert!(after_refresh.fetch_count > first.fetch_count, "refresh refetches block 0");
        assert_eq!(after_refresh.total_rows, Some(75));

        // Changing rows_version invalidates the cache (new dataset ids).
        let calls2 = Rc::new(RefCell::new(0usize));
        let calls2_src = Rc::clone(&calls2);
        let mut h2 = RuneTestHarness::with_config(
            St::default(),
            move |s, cx| {
                let calls = Rc::clone(&calls2_src);
                let v = s.version;
                VirtualDataGrid::new("g15c", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(30, move |req| {
                        *calls.borrow_mut() += 1;
                        let all = dataset(&format!("v{v}"), 75);
                        let start = req.start_row.min(all.len());
                        let end = req.end_row.min(all.len());
                        GridInfiniteResponse::new(all[start..end].to_vec()).with_row_count(75)
                    })
                    .rows_version(s.version)
                    .row_height(28.0)
                    .width(340.0)
                    .height(220.0)
                    .build(cx)
            },
            (380.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_at(&h2, "g15c", 0, "id").as_deref(), Some("v0-r0"));
        let cx2 = cx_of(&h2);
        let before = infinite_stats(&cx2, "g15c");
        assert_eq!(before.fetch_count, 1);
        h2.update_state(|s, _| s.version = 1);
        h2.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_at(&h2, "g15c", 0, "id").as_deref(), Some("v1-r0"), "rows_version change refetches new dataset");
        assert_eq!(infinite_stats(&cx2, "g15c").total_rows, Some(75));
        h.assert_no_duplicate_keys();
        h2.assert_no_duplicate_keys();
    }

    #[test]
    fn infinite_row_model_empty_short_last_block_and_malformed_short_blocks() {
        // Empty server result renders the empty state without panics.
        let mut h_empty = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g15e", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(25, |_| GridInfiniteResponse::new(Vec::<Item>::new()).with_row_count(0))
                    .row_height(28.0)
                    .width(320.0)
                    .height(200.0)
                    .build(cx)
            },
            (360.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h_empty.pump_frames(3, 1.0 / 60.0);
        assert!(h_empty.elements().iter().any(|e| e.key.as_deref() == Some("g15e-empty")));
        let cx = cx_of(&h_empty);
        let stats = infinite_stats(&cx, "g15e");
        assert_eq!(stats.total_rows, Some(0));
        assert_eq!(stats.loaded_rows, 0);
        assert_eq!(infinite_stats(&cx, "missing-grid").total_rows, None);

        // Unknown count with a final short block (< block_size) infers the total.
        let mut h_short = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g15s", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(10, |req| {
                        let all = dataset("s", 5);
                        GridInfiniteResponse::new(all[req.start_row.min(5)..req.end_row.min(5)].to_vec())
                            .last_block(true)
                    })
                    .row_height(28.0)
                    .width(320.0)
                    .height(240.0)
                    .build(cx)
            },
            (360.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h_short.pump_frames(3, 1.0 / 60.0);
        assert!(has_row(&h_short, "g15s", 4));
        assert_eq!(cell_at(&h_short, "g15s", 4, "id").as_deref(), Some("s-r4"));
        assert_eq!(infinite_stats(&cx_of(&h_short), "g15s").total_rows, Some(5));

        // Malformed server returning a short middle block must not panic or produce duplicate keys.
        let mut h_bad = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g15m", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(20, |req| {
                        if req.start_row == 0 {
                            GridInfiniteResponse::new(dataset("b", 20)).with_row_count(100)
                        } else {
                            // Empty block for indices >= 20 while row_count claims 100 rows.
                            GridInfiniteResponse::new(Vec::new())
                        }
                    })
                    .row_height(28.0)
                    .width(320.0)
                    .height(240.0)
                    .build(cx)
            },
            (360.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h_bad.pump_frames(3, 1.0 / 60.0);
        h_bad.update_state(|_, tx| tx.scroll_to_instant_f64("g15m-viewport", 0.0, 25.0 * 28.0));
        h_bad.pump_frames(3, 1.0 / 60.0);
        h_bad.assert_no_duplicate_keys();
        let total = infinite_stats(&cx_of(&h_bad), "g15m").total_rows;
        assert_eq!(total, Some(20), "short/empty trailing block clamps inferred total");
    }

    #[test]
    fn infinite_row_model_passes_eight_way_matrix() {
        run_matrix(
            (640.0, 420.0),
            || (),
            |_, cx| {
                let data = dataset("m", 120);
                VirtualDataGrid::new("g15m8", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(25, move |req| {
                        let total = data.len();
                        let start = req.start_row.min(total);
                        let end = req.end_row.min(total);
                        let mut rows = data[start..end].to_vec();
                        for sort in &req.sort_model {
                            if sort.column_id == "score" {
                                rows.sort_by(|a, b| match sort.order {
                                    GridSortOrder::Ascend => a.score.total_cmp(&b.score),
                                    GridSortOrder::Descend => b.score.total_cmp(&a.score),
                                });
                            }
                        }
                        GridInfiniteResponse::new(rows).with_row_count(total)
                    })
                    .row_height(28.0)
                    .width(360.0)
                    .height(220.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has_row(h, "g15m8", 0), "{}: first server row rendered", case.id());
                h.update_state(|_, tx| tx.scroll_to_instant_f64("g15m8-viewport", 0.0, 30.0 * 28.0));
                h.pump_frames(3, 1.0 / 60.0);
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has_row(h, "g15m8", 30), "{}: scrolled server block loaded", case.id());
                assert_eq!(cell_at(h, "g15m8", 30, "id").as_deref(), Some("m-r30"));
                let cx = UiCtx::new(
                    h.theme(),
                    AntLocale::en_us(),
                    h.store(),
                    h.host(),
                );
                let stats = infinite_stats(&cx, "g15m8");
                assert_eq!(stats.total_rows, Some(120), "{}: total rows", case.id());
                assert!(stats.loaded_blocks >= 2, "{}: second block loaded", case.id());
            },
        );
    }

    #[test]
    fn infinite_stats_default_for_non_infinite_grid() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g15n", cols(), GridRows::from(dataset("n", 2)), |r| r.id.clone())
                    .row_height(28.0)
                    .width(300.0)
                    .height(180.0)
                    .build(cx)
            },
            (340.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert_eq!(infinite_stats(&cx, "g15n"), Default::default());
        assert_eq!(infinite_stats(&cx, "g15n-absent"), Default::default());
    }
}

mod server_side_grouping {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridAggFunc, GridAggregation, GridColumn, GridGroupConfig, GridInfiniteEntry,
        GridInfiniteGroup, GridInfiniteGroupedResponse, GridInfiniteRequest, GridRows,
        VirtualDataGrid, server_group_keys, set_server_group_keys,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        name: String,
        region: String,
        amount: f64,
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
            GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(120.0),
            GridColumn::text("region", "Region", |r: &Row| r.region.clone()).width(90.0),
            GridColumn::text("amount", "Amount", |r: &Row| format!("{:.0}", r.amount))
                .width(90.0)
                .numeric(true),
        ]
    }

    fn grouped_response(req: &GridInfiniteRequest) -> GridInfiniteGroupedResponse<Row> {
        let keys: Vec<&str> = req.group_keys.iter().map(String::as_str).collect();
        match keys.as_slice() {
            [] => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(
                    GridInfiniteGroup::new(vec!["East".into()], "East", 2).agg("amount", "150"),
                ),
                GridInfiniteEntry::Group(
                    GridInfiniteGroup::new(vec!["West".into()], "West", 1).agg("amount", "50"),
                ),
            ])
            .with_row_count(2)
            .last_block(true),
            ["East"] => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(
                    GridInfiniteGroup::new(vec!["East".into()], "East", 2).agg("amount", "150"),
                ),
                GridInfiniteEntry::Row(Row {
                    id: "a".into(),
                    name: "Alpha".into(),
                    region: "East".into(),
                    amount: 100.0,
                }),
                GridInfiniteEntry::Row(Row {
                    id: "b".into(),
                    name: "Beta".into(),
                    region: "East".into(),
                    amount: 50.0,
                }),
            ])
            .with_row_count(3)
            .last_block(true),
            ["West"] => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(
                    GridInfiniteGroup::new(vec!["West".into()], "West", 1).agg("amount", "50"),
                ),
                GridInfiniteEntry::Row(Row {
                    id: "c".into(),
                    name: "Gamma".into(),
                    region: "West".into(),
                    amount: 50.0,
                }),
            ])
            .with_row_count(2)
            .last_block(true),
            _ => GridInfiniteGroupedResponse::new(Vec::new()).with_row_count(0).last_block(true),
        }
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn cell_text<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        let els = h.elements();
        let cell = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))?;
        let r = cell.rect;
        let (cx, cy) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        els.into_iter()
            .find(|e| {
                !e.exiting
                    && e.text.is_some()
                    && cx >= e.rect[0]
                    && cx <= e.rect[0] + e.rect[2]
                    && cy >= e.rect[1]
                    && cy <= e.rect[1] + e.rect[3]
            })
            .and_then(|e| e.text)
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> antd_primitives::context::UiCtx {
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[test]
    fn server_side_grouped_row_model_sends_group_protocol_expands_and_collapses() {
        let log: Rc<RefCell<Vec<GridInfiniteRequest>>> = Rc::new(RefCell::new(Vec::new()));
        let log_src = Rc::clone(&log);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let log = Rc::clone(&log_src);
                VirtualDataGrid::new("g23", cols(), GridRows::from(Vec::<Row>::new()), |r| r.id.clone())
                    .group_by(
                        GridGroupConfig::new(["region"])
                            .aggregations([GridAggregation::new("amount", GridAggFunc::Sum)]),
                    )
                    .server_side_grouped_row_model(50, move |req| {
                        log.borrow_mut().push(req.clone());
                        grouped_response(req)
                    })
                    .row_height(26.0)
                    .width(460.0)
                    .height(240.0)
                    .build(cx)
            },
            (500.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert_eq!(server_group_keys(&cx, "g23"), Vec::<String>::new());
        assert!(has(&h, &antd_desktop::data_grid::grid_row_element_key("g23", "i0")) && has(&h, &antd_desktop::data_grid::grid_row_element_key("g23", "i1")));
        assert!(has(&h, "g23-grp-lbl-grp:East") && has(&h, "g23-grp-lbl-grp:West"));
        assert!(!has(&h, "g23-c-i0-id"), "group row renders as a group, not a data row");
        {
            let reqs = log.borrow();
            assert_eq!(reqs.len(), 1, "root probe fetch only");
            assert_eq!(reqs[0].group_by, vec!["region".to_owned()]);
            assert!(reqs[0].group_keys.is_empty());
            assert_eq!(reqs[0].start_row, 0);
        }
        // Group aggregation text from the server response is rendered.
        let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts.iter().any(|t| t.contains("Amount: 150")), "group agg label: {texts:?}");

        // Expand East group via row click: groupKeys ["East"], server refetches children.
        h.click_key("g23-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(server_group_keys(&cx, "g23"), vec!["East".to_owned()]);
        {
            let reqs = log.borrow();
            let last = reqs.last().expect("child fetch");
            assert_eq!(last.group_by, vec!["region".to_owned()]);
            assert_eq!(last.group_keys, vec!["East".to_owned()]);
        }
        assert!(has(&h, &antd_desktop::data_grid::grid_row_element_key("g23", "i0")) && has(&h, &antd_desktop::data_grid::grid_row_element_key("g23", "i1")) && has(&h, &antd_desktop::data_grid::grid_row_element_key("g23", "i2")));
        assert_eq!(cell_text(&h, "g23-c-i1-name").as_deref(), Some("Alpha"));
        assert_eq!(cell_text(&h, "g23-c-i2-name").as_deref(), Some("Beta"));
        assert!(has(&h, "g23-grp-lbl-grp:East"));

        // Collapse by clicking the expanded group row again.
        h.click_key("g23-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(server_group_keys(&cx, "g23").is_empty());
        assert!(log.borrow().last().unwrap().group_keys.is_empty());
        assert!(!has(&h, "g23-c-i1-name"), "children removed after collapse");
        assert!(has(&h, "g23-grp-lbl-grp:West"));

        // Programmatic groupKeys API expands West directly.
        h.update_state(|_, tx| {
            set_server_group_keys(&cx, "g23", &["West".to_owned()], tx);
        });
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(server_group_keys(&cx, "g23"), vec!["West".to_owned()]);
        assert_eq!(log.borrow().last().unwrap().group_keys, vec!["West".to_owned()]);
        assert_eq!(cell_text(&h, "g23-c-i1-name").as_deref(), Some("Gamma"));
        assert!(!has(&h, "g23-c-i2-name"));
        h.assert_no_duplicate_keys();
        assertions::assert_no_duplicate_keys(h.runtime());
    }

    #[test]
    fn server_side_grouping_passes_eight_way_matrix() {
        run_matrix(
            (760.0, 500.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g23m", cols(), GridRows::from(Vec::<Row>::new()), |r| r.id.clone())
                    .group_by(GridGroupConfig::new(["region"]))
                    .server_side_grouped_row_model(50, grouped_response)
                    .row_height(26.0)
                    .width(460.0)
                    .height(220.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has(h, "g23m-grp-lbl-grp:East"), "{}: root group rendered", case.id());
                h.click_key("g23m-grp-lbl-grp:West");
                h.pump_frames(3, 1.0 / 60.0);
                assertions::assert_no_duplicate_keys(h.runtime());
                assert_eq!(cell_text(h, "g23m-c-i1-name").as_deref(), Some("Gamma"));
                assert!(h.next_wake().is_none(), "{}: grouped grid returns to 0-FPS idle", case.id());
            },
        );
    }
}

mod infinite_cache_and_grouped_find {
    // Adversarial row-model cache and server-side grouped Find integration tests.

    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridInfiniteEntry, GridInfiniteGroup, GridInfiniteGroupedResponse,
        GridInfiniteResponse, GridRows, VirtualDataGrid, find_set_search_value, find_total_matches,
        infinite_stats,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        name: String,
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0),
            GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(140.0),
        ]
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn cell_text<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        let els = h.elements();
        let cell = els
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))?;
        let r = cell.rect;
        let (cx, cy) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        els.into_iter()
            .find(|e| {
                !e.exiting
                    && e.text.is_some()
                    && cx >= e.rect[0]
                    && cx <= e.rect[0] + e.rect[2]
                    && cy >= e.rect[1]
                    && cy <= e.rect[1] + e.rect[3]
            })
            .and_then(|e| e.text)
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> antd_primitives::context::UiCtx {
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[derive(Default)]
    struct Mode {
        grouped: bool,
    }

    #[test]
    fn infinite_cache_does_not_reuse_flat_blocks_after_switching_to_grouped_model() {
        let flat_calls = Rc::new(RefCell::new(0usize));
        let grouped_calls = Rc::new(RefCell::new(0usize));
        let (flat_src, grouped_src) = (Rc::clone(&flat_calls), Rc::clone(&grouped_calls));
        let mut h = RuneTestHarness::with_config(
            Mode::default(),
            move |s, cx| {
                let flat = Rc::clone(&flat_src);
                let grouped = Rc::clone(&grouped_src);
                let grid = VirtualDataGrid::new(
                    "g25m",
                    cols(),
                    GridRows::from(Vec::<Row>::new()),
                    |r| r.id.clone(),
                );
                let grid = if s.grouped {
                    grid.server_side_grouped_row_model(4, move |_req| {
                        *grouped.borrow_mut() += 1;
                        GridInfiniteGroupedResponse::new(vec![
                            GridInfiniteEntry::Group(GridInfiniteGroup::new(
                                vec!["G".into()],
                                "G",
                                1,
                            )),
                            GridInfiniteEntry::Row(Row {
                                id: "grouped".into(),
                                name: "Grouped".into(),
                            }),
                        ])
                        .with_row_count(2)
                        .last_block(true)
                    })
                } else {
                    grid.infinite_row_model(4, move |_req| {
                        *flat.borrow_mut() += 1;
                        GridInfiniteResponse::new(vec![
                            Row { id: "flat0".into(), name: "Flat0".into() },
                            Row { id: "flat1".into(), name: "Flat1".into() },
                        ])
                        .with_row_count(2)
                        .last_block(true)
                    })
                };
                grid.infinite_row_count(2)
                    .row_height(26.0)
                    .width(340.0)
                    .height(180.0)
                    .build(cx)
            },
            (380.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g25m-c-i0-id").as_deref(), Some("flat0"));
        assert_eq!(*flat_calls.borrow(), 1);
        assert_eq!(*grouped_calls.borrow(), 0);

        // Same grid key/type/block size/model/version, only the model kind changes. The cached
        // flat blocks contain `Row` entries and must not satisfy the grouped lookup/row getter.
        h.update_state(|s, _| s.grouped = true);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(*grouped_calls.borrow(), 1, "grouped fetch must replace flat cache");
        assert!(has(&h, "g25m-grp-lbl-grp:G"), "group header rendered from grouped entry");
        assert_eq!(cell_text(&h, "g25m-c-i1-id").as_deref(), Some("grouped"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn server_grouped_find_scans_only_loaded_rows_skips_group_headers_and_never_probes() {
        let calls = Rc::new(RefCell::new(0usize));
        let calls_src = Rc::clone(&calls);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let calls = Rc::clone(&calls_src);
                VirtualDataGrid::new(
                    "g25f",
                    cols(),
                    GridRows::from(Vec::<Row>::new()),
                    |r| r.id.clone(),
                )
                .server_side_grouped_row_model(10, move |req| {
                    *calls.borrow_mut() += 1;
                    let base = req.start_row;
                    let mut entries = Vec::with_capacity(10);
                    if base == 0 {
                        entries.push(GridInfiniteEntry::Group(GridInfiniteGroup::new(
                            vec!["G".into()],
                            "G",
                            9,
                        )));
                    }
                    let count = if base == 0 { 9 } else { 10 };
                    for i in 0..count {
                        let idx = base + i + usize::from(base == 0);
                        let name = if base == 0 && idx == 1 {
                            "Needle One".to_owned()
                        } else if base == 0 && idx == 3 {
                            "needle two".to_owned()
                        } else if base == 0 {
                            format!("Other {idx}")
                        } else {
                            "Needle tail".to_owned()
                        };
                        entries.push(GridInfiniteEntry::Row(Row {
                            id: format!("d{idx}"),
                            name,
                        }));
                    }
                    GridInfiniteGroupedResponse::new(entries).with_row_count(100)
                })
                .row_height(26.0)
                .width(360.0)
                .height(140.0)
                .build(cx)
            },
            (400.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g25f-grp-lbl-grp:G"));
        assert_eq!(cell_text(&h, "g25f-c-i1-id").as_deref(), Some("d1"));
        assert_eq!(*calls.borrow(), 1, "only initial visible block fetched");

        let cx = cx_of(&h);
        h.update_state(|_, tx| find_set_search_value(&cx, "g25f", "needle", tx));
        h.pump_frames(3, 1.0 / 60.0);
        // Matches: d1 ("Needle One") and d3 ("needle two") in loaded block 0. Group row 0 is
        // skipped, unloaded blocks 1..9 are never fetched and their 90 rows are not scanned.
        assert_eq!(find_total_matches(&cx, "g25f"), 2);
        let stats = infinite_stats(&cx, "g25f");
        assert_eq!(stats.loaded_blocks, 1);
        assert_eq!(stats.loaded_rows, 10);
        assert_eq!(stats.fetch_count, 1);
        assert_eq!(*calls.borrow(), 1);
        h.assert_no_duplicate_keys();
    }
}

mod server_grouped_protocol_and_charts {
    // Adversarial SSRM protocol and Pivot -> Integrated Charts interaction tests.

    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridAggFunc, GridChartKind, GridChartModel, GridColumn, GridGroupConfig, GridInfiniteEntry,
        GridInfiniteGroup, GridInfiniteGroupedResponse, GridInfiniteRequest, GridPivotSpec,
        GridPivotValue, GridRows, GridSortOrder, GridSortState, GridToolbarItem, VirtualDataGrid,
        build_pivot, render_grid_chart,
    };

    #[derive(Clone)]
    struct SrvRow {
        id: String,
        name: String,
        region: String,
    }

    fn grouped_srv_response(req: &GridInfiniteRequest) -> GridInfiniteGroupedResponse<SrvRow> {
        match req.group_keys.as_slice() {
            [] => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(GridInfiniteGroup::new(vec!["East".into()], "East", 1)),
                GridInfiniteEntry::Group(GridInfiniteGroup::new(vec!["West".into()], "West", 1)),
            ])
            .with_row_count(2)
            .last_block(true),
            _ => GridInfiniteGroupedResponse::new(vec![GridInfiniteEntry::Row(SrvRow {
                id: "r0".into(),
                name: "Alpha".into(),
                region: "East".into(),
            })])
            .with_row_count(1)
            .last_block(true),
        }
    }

    #[test]
    fn server_grouped_protocol_forwards_sort_floating_filter_and_quick_filter() {
        let requests: Rc<RefCell<Vec<GridInfiniteRequest>>> = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&requests);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let log = Rc::clone(&log);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &SrvRow| r.id.clone())
                        .width(80.0)
                        .sorter(|a: &SrvRow, b: &SrvRow| a.id.cmp(&b.id)),
                    GridColumn::text("name", "Name", |r: &SrvRow| r.name.clone()).width(120.0),
                    GridColumn::text("region", "Region", |r: &SrvRow| r.region.clone()).width(90.0),
                ];
                VirtualDataGrid::new("g27s", cols, GridRows::from(Vec::<SrvRow>::new()), |r| r.id.clone())
                    .group_by(GridGroupConfig::new(["region"]))
                    .server_side_grouped_row_model(4, move |req| {
                        log.borrow_mut().push(req.clone());
                        grouped_srv_response(req)
                    })
                    .floating_filters(true)
                    .toolbar([GridToolbarItem::quick_filter()])
                    .row_height(26.0)
                    .width(380.0)
                    .height(200.0)
                    .build(cx)
            },
            (420.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = requests.borrow();
            assert!(!reqs.is_empty(), "initial grouped block request");
            assert_eq!(reqs[0].group_by, vec!["region".to_owned()]);
            assert!(reqs[0].sort_model.is_empty());
            assert!(reqs[0].filter_model.is_empty());
        }

        h.click_key("g27s-hdr-content-id");
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = requests.borrow();
            let last = reqs.last().expect("sorted grouped request");
            assert_eq!(
                last.sort_model,
                vec![GridSortState::new("id", GridSortOrder::Ascend)]
            );
        }

        h.click_key("g27s-ff-input-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("Alpha");
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = requests.borrow();
            let last = reqs.last().expect("floating filtered grouped request");
            assert_eq!(
                last.filter_model.floating_filters.get("name").map(String::as_str),
                Some("Alpha")
            );
        }

        h.click_key("g27s-toolbar-quick-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("Al");
        h.pump_frames(3, 1.0 / 60.0);
        {
            let reqs = requests.borrow();
            let last = reqs.last().expect("quick filtered grouped request");
            assert_eq!(last.filter_model.quick_filter, "Al");
            assert_eq!(last.group_by, vec!["region".to_owned()]);
        }
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct Sale {
        region: String,
        quarter: String,
        amount: f64,
    }

    #[test]
    fn pivot_filtered_result_feeds_stacked_bar_chart_interaction() {
        let data = vec![
            Sale { region: "East".into(), quarter: "Q1".into(), amount: 100.0 },
            Sale { region: "East".into(), quarter: "Q2".into(), amount: 200.0 },
            Sale { region: "West".into(), quarter: "Q1".into(), amount: 80.0 },
        ];
        let spec = GridPivotSpec::new()
            .row_field("region", "Region", |s: &Sale| s.region.clone())
            .pivot_field("quarter", "Quarter", |s: &Sale| s.quarter.clone())
            .value(GridPivotValue::new(
                "sum",
                "Sum",
                |s: &Sale| Some(s.amount),
                GridAggFunc::Sum,
            ))
            .filter(|s: &Sale| s.region == "East")
            .totals(true);
        let result = build_pivot(&spec, &data);
        assert_eq!(result.rows.len(), 2, "East + Total");
        let chart = GridChartModel::from_pivot(&result, "East Sales")
            .width(420.0)
            .height(190.0);
        assert_eq!(chart.categories, vec!["East".to_owned()]);
        assert_eq!(chart.series.len(), 2);
        assert_eq!(chart.series[0].values, vec![100.0]);
        assert_eq!(chart.series[1].values, vec![200.0]);

        let mut h = RuneTestHarness::with_config(
            chart,
            |s, cx| {
                rune::col()
                    .key("g27p-root")
                    .child(render_grid_chart(cx, "g27p", s, GridChartKind::StackedBar))
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        for key in [
            "g27p-stack-0",
            "g27p-stack-bar-0-0",
            "g27p-stack-bar-1-0",
            "g27p-title",
        ] {
            assert!(
                h.elements().iter().any(|e| e.key.as_deref() == Some(key)),
                "missing {key}"
            );
        }
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }
}

mod server_grouped_keyboard {
    // Adversarial server-side grouped row model keyboard expand/collapse tests.

    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::Key;

    use antd_desktop::data_grid::{
        GridColumn, GridGroupConfig, GridInfiniteEntry, GridInfiniteGroup,
        GridInfiniteGroupedResponse, GridInfiniteRequest, GridRows, VirtualDataGrid,
        server_group_keys,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        name: String,
        region: String,
    }

    fn response(req: &GridInfiniteRequest) -> GridInfiniteGroupedResponse<Row> {
        match req.group_keys.as_slice() {
            [] => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(GridInfiniteGroup::new(vec!["East".into()], "East", 1)),
                GridInfiniteEntry::Group(GridInfiniteGroup::new(vec!["West".into()], "West", 1)),
            ])
            .with_row_count(2)
            .last_block(true),
            _ => GridInfiniteGroupedResponse::new(vec![
                GridInfiniteEntry::Group(GridInfiniteGroup::new(req.group_keys.clone(), "East", 1)),
                GridInfiniteEntry::Row(Row {
                    id: "r0".into(),
                    name: "Alpha".into(),
                    region: "East".into(),
                }),
            ])
            .with_row_count(2)
            .last_block(true),
        }
    }

    #[test]
    fn server_side_grouped_rows_expand_and_collapse_with_keyboard() {
        let log: Rc<RefCell<Vec<GridInfiniteRequest>>> = Rc::new(RefCell::new(Vec::new()));
        let log_src = Rc::clone(&log);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let log = Rc::clone(&log_src);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(110.0),
                    GridColumn::text("region", "Region", |r: &Row| r.region.clone()).width(90.0),
                ];
                VirtualDataGrid::new("g32", cols, GridRows::from(Vec::<Row>::new()), |r| r.id.clone())
                    .group_by(GridGroupConfig::new(["region"]))
                    .server_side_grouped_row_model(50, move |req| {
                        log.borrow_mut().push(req.clone());
                        response(req)
                    })
                    .row_height(26.0)
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        assert!(server_group_keys(&cx, "g32").is_empty());

        h.update_state(|_, tx| tx.focus("g32-frame", false));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Right);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(server_group_keys(&cx, "g32"), vec!["East".to_owned()]);
        let last_keys = log.borrow().last().expect("expand fetch").group_keys.clone();
        assert_eq!(last_keys, vec!["East".to_owned()]);

        h.press_key(Key::Left);
        h.pump_frames(3, 1.0 / 60.0);
        assert!(server_group_keys(&cx, "g32").is_empty(), "Left collapses server group");
        let last_keys = log.borrow().last().expect("collapse fetch").group_keys.clone();
        assert!(last_keys.is_empty());
        h.assert_no_duplicate_keys();
    }
}

mod pagination {
    // Batch 37 headless tests: Pagination slicing, paging bar controls, page size selector,
    // suppress_pagination_panel, sort/filter auto-clamp, row-number offsets, programmatic APIs,
    // 8-way Light/Dark x Standard/IdeDense x en-US/zh-CN matrix, and 0-FPS idle.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::view::pagination::{
        pagination_current_page, pagination_go_to_next_page, pagination_go_to_page,
        pagination_go_to_previous_page, pagination_page_size, pagination_set_page_size,
        pagination_total_pages,
    };
    use antd_desktop::data_grid::{GridColumn, GridRows, GridToolbarItem, VirtualDataGrid};

    #[derive(Clone)]
    struct Row {
        id: String,
        group: String,
        val: u32,
    }

    fn make_rows(n: usize) -> Vec<Row> {
        (0..n)
            .map(|i| Row {
                id: format!("r{i:02}"),
                group: if i < 15 { "Alpha".into() } else { "Beta".into() },
                val: (n - i) as u32,
            })
            .collect()
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0),
            GridColumn::text("group", "Group", |r: &Row| r.group.clone())
                .width(100.0)
                .sortable(true),
            GridColumn::text("val", "Value", |r: &Row| r.val.to_string())
                .width(80.0)
                .numeric(true)
                .sortable(true),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn text_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some(key)).and_then(|e| e.text)
    }

    #[derive(Default)]
    struct St {
        events: Vec<(usize, usize)>,
        quick_filter: String,
    }

    #[test]
    fn pagination_controls_slice_offset_row_numbers_and_callbacks() {
        let mut h = RuneTestHarness::with_config(
            St::default(),
            |s, cx| {
                let (cx1, cx2, cx3, cx4) = (cx.clone(), cx.clone(), cx.clone(), cx.clone());
                VirtualDataGrid::new("g37", cols(), GridRows::from(make_rows(55)), |r| r.id.clone())
                    .pagination(true)
                    .pagination_page_size(10)
                    .pagination_page_size_selector([10, 25, 50])
                    .show_row_numbers(true)
                    .quick_filter(s.quick_filter.clone())
                    .toolbar([
                        GridToolbarItem::from(GridToolbarItem::button().key("api-go99").label("G99").on_action(move |_, tx| {
                            let _ = pagination_go_to_page(&cx1, "g37", 99, tx);
                        })),
                        GridToolbarItem::from(GridToolbarItem::button().key("api-prev").label("P").on_action(move |_, tx| {
                            let _ = pagination_go_to_previous_page(&cx2, "g37", tx);
                        })),
                        GridToolbarItem::from(GridToolbarItem::button().key("api-next").label("N").on_action(move |_, tx| {
                            let _ = pagination_go_to_next_page(&cx3, "g37", tx);
                        })),
                        GridToolbarItem::from(GridToolbarItem::button().key("api-s50").label("S50").on_action(move |_, tx| {
                            pagination_set_page_size(&cx4, "g37", 50, tx);
                        })),
                    ])
                    .on_pagination_change::<St>(|st, page, size, _| st.events.push((page, size)))
                    .width(440.0)
                    .height(380.0)
                    .row_height(26.0)
                    .build(cx)
            },
            (520.0, 420.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert_eq!(pagination_current_page(&cx, "g37"), 0);
        assert_eq!(pagination_total_pages(&cx, "g37"), 6);
        assert_eq!(pagination_page_size(&cx, "g37"), 10);
        assert!(has_key(&h, "g37-c-r00-id"));
        assert!(!has_key(&h, "g37-c-r10-id"));
        assert!(text_of(&h, "g37-page-summary").is_some_and(|t| t.contains("1") && t.contains("6")));

        // Navigate next -> page 1 (rows 10..20, row number 11 visible).
        h.click_key("g37-page-next");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 1);
        assert_eq!(h.state().events.last().copied(), Some((1, 10)));
        assert!(has_key(&h, "g37-c-r10-id"));
        assert!(!has_key(&h, "g37-c-r00-id"));
        assert!(
            h.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("11")),
            "row number offsets by page * page_size"
        );

        // Jump last -> page 5 (5 rows: 50..54).
        h.click_key("g37-page-last");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 5);
        assert!(has_key(&h, "g37-c-r50-id"));

        // Filtering shrinks rows from 55 -> 15 ("Alpha"), auto-clamping page 5 -> page 1 (of 2).
        h.state_mut().quick_filter = "Alpha".into();
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(pagination_total_pages(&cx_of(&h), "g37"), 2);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 1);

        // Page size selector 25 resets to page 0 and yields 1 page.
        h.click_key("g37-page-size-25");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(pagination_page_size(&cx_of(&h), "g37"), 25);
        assert_eq!(pagination_total_pages(&cx_of(&h), "g37"), 1);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 0);

        // Clear filter and verify programmatic navigation APIs.
        h.state_mut().quick_filter.clear();
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(pagination_total_pages(&cx_of(&h), "g37"), 3);
        h.click_key("g37-toolbar-api-go99");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 2);
        h.click_key("g37-toolbar-api-prev");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 1);
        h.click_key("g37-toolbar-api-next");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 2);
        h.click_key("g37-toolbar-api-s50");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(pagination_page_size(&cx_of(&h), "g37"), 50);
        assert_eq!(pagination_total_pages(&cx_of(&h), "g37"), 2);
        assert_eq!(pagination_current_page(&cx_of(&h), "g37"), 0);

        // Verify no sticky focus and idle 0 FPS.
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn pagination_suppress_panel_hides_bar_while_slicing() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g37s", cols(), GridRows::from(make_rows(25)), |r| r.id.clone())
                    .pagination(true)
                    .pagination_page_size(10)
                    .suppress_pagination_panel(true)
                    .width(400.0)
                    .height(300.0)
                    .build(cx)
            },
            (460.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has_key(&h, "g37s-pagination"));
        assert!(has_key(&h, "g37s-c-r00-id"));
        assert!(!has_key(&h, "g37s-c-r10-id"));
    }

    #[test]
    fn pagination_passes_eight_way_matrix() {
        run_matrix(
            (680.0, 440.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g37m", cols(), GridRows::from(make_rows(32)), |r| r.id.clone())
                    .pagination(true)
                    .pagination_page_size(10)
                    .pagination_page_size_selector([10, 20])
                    .width(480.0)
                    .height(320.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has_key(h, "g37m-pagination"), "{}: paging bar visible", case.id());
                h.click_key("g37m-page-next");
                h.pump_frames(3, 1.0 / 60.0);
                assert_eq!(pagination_current_page(&cx_of(h), "g37m"), 1, "{}: page advanced", case.id());
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(h.next_wake().is_none(), "{}: idle 0 FPS", case.id());
            },
        );
    }
}
