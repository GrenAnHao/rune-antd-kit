//! Row grouping, tree rows, pivot tables, search cache, and group subtotal tests.

mod grouping_tree_and_context_menu {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridAggFunc, GridAggregation, GridColumn, GridGroupConfig, GridPin,
        GridPinnedRow, GridRows, GridStoreState, VirtualDataGrid,
    };

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> GridStoreState {
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        cx.store().get::<GridStoreState>(cx.scope(), grid).expect("grid state")
    }

    #[derive(Clone)]
    struct Item {
        id: String,
        region: String,
        tier: String,
        qps: f64,
    }

    fn make_items(n: usize) -> Vec<Item> {
        let regions = ["East", "West", "North"];
        let tiers = ["pro", "free"];
        (0..n)
            .map(|i| Item {
                id: format!("r{i}"),
                region: regions[i % 3].to_owned(),
                tier: tiers[i % 2].to_owned(),
                qps: (i as f64 + 1.0) * 10.0,
            })
            .collect()
    }

    fn cols_wide() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(80.0).fixed(GridPin::Left),
            GridColumn::text("region", "Region", |r: &Item| r.region.clone()).width(160.0),
            GridColumn::text("tier", "Tier", |r: &Item| r.tier.clone()).width(70.0),
            GridColumn::text("latency", "Latency", |r: &Item| format!("{}", 50 + r.id.len())).width(160.0),
            GridColumn::text("qps", "QPS", |r: &Item| format!("{:.0}", r.qps)).numeric(true).width(120.0),
            GridColumn::text("act", "Act", |r: &Item| format!("act-{}", r.id)).width(90.0).fixed(GridPin::Right),
        ]
    }

    #[test]
    fn pinned_bottom_summary_row_stays_fixed_vertically_and_syncs_horizontally() {
        let rows = Rc::new(make_items(120));
        let bottom = GridPinnedRow::new().cell("id", "TOTAL").cell("region", "ALL").cell("qps", "9999");
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g5p", cols_wide(), GridRows::from(Rc::clone(&rows)), |r| r.id.clone())
                    .pinned_bottom_rows([bottom.clone()])
                    .row_height(28.0)
                    .width(460.0)
                    .height(260.0)
                    .build(cx)
            },
            (500.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let rect = |h: &RuneTestHarness<()>, k: &str| -> Option<[f32; 4]> {
            h.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.rect)
        };
        let vp = rect(&h, "g5p-viewport").unwrap();
        let prow = rect(&h, "g5p-prow-0").expect("pinned bottom row");
        assert!((prow[1] - (vp[1] + vp[3])).abs() < 2.0, "pinned bottom flush beneath viewport: prow={prow:?} vp={vp:?}");
        let y0 = prow[1];

        h.update_state(|_, tx| tx.scroll_to_instant_f64("g5p-viewport", 0.0, 800.0));
        for _ in 0..4 { h.step(1.0 / 60.0); }
        let prow_after_v = rect(&h, "g5p-prow-0").unwrap();
        assert!((prow_after_v[1] - y0).abs() < 1.0, "vertical scroll must not move pinned row");
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g5p-row-r40") || e.key.as_deref().is_some_and(|k| k.starts_with("g5p-row-r"))));

        let left_x0 = rect(&h, "g5p-prow-0-id").unwrap()[0];
        let center_x0 = rect(&h, "g5p-prow-0-region").unwrap()[0];
        let right_x0 = rect(&h, "g5p-prow-0-act").unwrap()[0];
        let hdr_x0 = rect(&h, "g5p-hdr-cell-region").unwrap()[0];
        h.update_state(|_, tx| tx.scroll_to_x("g5p-h-viewport", 140.0));
        for _ in 0..4 { h.step(1.0 / 60.0); }
        let left_x1 = rect(&h, "g5p-prow-0-id").unwrap()[0];
        let center_x1 = rect(&h, "g5p-prow-0-region").unwrap()[0];
        let right_x1 = rect(&h, "g5p-prow-0-act").unwrap()[0];
        let hdr_x1 = rect(&h, "g5p-hdr-cell-region").unwrap()[0];
        assert!((left_x1 - left_x0).abs() < 1.5, "left pinned summary cell locked: {left_x0} -> {left_x1}");
        assert!((right_x1 - right_x0).abs() < 1.5, "right pinned summary cell locked: {right_x0} -> {right_x1}");
        assert!((hdr_x1 - hdr_x0).abs() > 20.0, "header actually scrolled horizontally");
        assert!(
            ((center_x1 - center_x0) - (hdr_x1 - hdr_x0)).abs() < 1.5,
            "center summary cell tracks header scroll: summary {center_x0}->{center_x1}, header {hdr_x0}->{hdr_x1}"
        );
    }

    #[test]
    fn grouping_computes_aggregations_and_supports_collapse_expand_and_nested_groups() {
        #[derive(Default)]
        struct St {
            rows: Vec<Item>,
        }
        let mut h = RuneTestHarness::with_config(
            St { rows: make_items(9) },
            |s, cx| {
                let cfg = GridGroupConfig::new(["region"])
                    .aggregations([GridAggregation::new("qps", GridAggFunc::Sum)]);
                VirtualDataGrid::new("g5g", cols_wide(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .group_by(cfg)
                    .row_height(28.0)
                    .width(520.0)
                    .height(320.0)
                    .build(cx)
            },
            (560.0, 560.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let has = |h: &RuneTestHarness<St>, k: &str| h.elements().iter().any(|e| e.key.as_deref() == Some(k));
        assert!(has(&h, "g5g-row-grp:East"));
        assert!(has(&h, "g5g-row-grp:West"));
        let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        // East rows: i=0,3,6 => qps = 10 + 40 + 70 = 120.
        assert!(texts.iter().any(|t| t.contains("120")), "group sum 120 displayed: {texts:?}");

        // Click group label collapses East children.
        h.click_key("g5g-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g5g-row-r0"), "collapsed group hides child rows");
        assert!(has(&h, "g5g-row-grp:East"));
        h.click_key("g5g-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5g-row-r0"));

        // Right-click context menu collapse all / expand all.
        h.right_click_key("g5g-c-r0-region");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5g-grid-ctx-menu/menu"), "context menu opens");
        h.click_key("g5g-grid-ctx-menu/d0/ctx-collapse");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(
            !has(&h, "g5g-row-r0") && !has(&h, "g5g-row-r1"),
            "collapse-all hides data rows"
        );
        assert!(has(&h, "g5g-row-grp:East") && has(&h, "g5g-row-grp:West"));

        // Expand East by clicking its label, then reopen menu on a visible cell and expand all.
        h.click_key("g5g-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        h.right_click_key("g5g-c-r0-region");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g5g-grid-ctx-menu/d0/ctx-expand");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5g-row-r0") && has(&h, "g5g-row-r1"));

        // Nested grouping creates child group headers under a parent group key.
        #[derive(Default)]
        struct NSt {
            rows: Vec<Item>,
        }
        let mut hn = RuneTestHarness::with_config(
            NSt { rows: make_items(6) },
            |s, cx| {
                let cfg = GridGroupConfig::new(["region", "tier"])
                    .aggregations([GridAggregation::new("qps", GridAggFunc::Count)]);
                VirtualDataGrid::new("g5gn", cols_wide(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .group_by(cfg)
                    .width(500.0)
                    .height(320.0)
                    .build(cx)
            },
            (540.0, 380.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        hn.pump_frames(3, 1.0 / 60.0);
        let nkeys: Vec<String> = hn.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(nkeys.iter().any(|k| k == "g5gn-row-grp:East"), "parent group");
        assert!(nkeys.iter().any(|k| k.starts_with("g5gn-row-grp:East/")), "nested child group: {nkeys:?}");
    }

    #[test]
    fn tree_rows_expand_with_keyboard_and_mouse_and_navigate_parent_child() {
        #[derive(Clone)]
        struct TNode {
            id: String,
            name: String,
            parent: Option<usize>,
        }
        let rows = vec![
            TNode { id: "t0".into(), name: "Root A".into(), parent: None },
            TNode { id: "t1".into(), name: "Child A1".into(), parent: Some(0) },
            TNode { id: "t2".into(), name: "Grand A1a".into(), parent: Some(1) },
            TNode { id: "t3".into(), name: "Root B".into(), parent: None },
            TNode { id: "t4".into(), name: "Child B1".into(), parent: Some(3) },
        ];
        let cols = vec![
            GridColumn::text("name", "Name", |r: &TNode| r.name.clone()).width(220.0),
            GridColumn::text("id", "ID", |r: &TNode| r.id.clone()).width(80.0),
        ];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g5t", cols.clone(), GridRows::from(rows.clone()), |r| r.id.clone())
                    .tree_parent(|r: &TNode, _| r.parent.map(|p| (p, false)))
                    .row_height(30.0)
                    .width(360.0)
                    .height(260.0)
                    .build(cx)
            },
            (400.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let has = |h: &RuneTestHarness<()>, k: &str| h.elements().iter().any(|e| e.key.as_deref() == Some(k));
        assert!(has(&h, "g5t-row-t0") && has(&h, "g5t-row-t3"));
        assert!(!has(&h, "g5t-row-t1"), "children collapsed by default depth 0");

        // Click tree toggle button expands root.
        h.click_key("g5t-tree-tog-t0");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5t-row-t1") && has(&h, "g5t-c-t1-name"));

        // Right key on expanded root moves to first child; Right again on branch expands grandchild.
        h.click_key("g5t-c-t0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Right);
        h.pump_frames(2, 1.0 / 60.0);
        let frame = h.elements().into_iter().find(|e| e.key.as_deref() == Some("g5t-frame")).unwrap();
        assert!(frame.focused);
        // Row t1 is now current cursor; pressing Right expands t1 and mounts t2.
        h.press_key(Key::Right);
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5t-row-t2"), "Right key expands child branch");

        // Left key on t2 (leaf) moves back to parent t1, then Left on expanded t1 collapses it.
        h.click_key("g5t-c-t2-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Left);
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g5t-c-t1-name");
        h.press_key(Key::Left);
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g5t-row-t2"), "Left collapses expanded branch");
    }

    #[test]
    fn master_detail_expansion_uses_variable_row_height() {
        #[derive(Clone)]
        struct DRow {
            id: String,
            name: String,
        }
        let rows: Vec<DRow> = (0..12)
            .map(|i| DRow { id: format!("r{i}"), name: format!("Row {i}") })
            .collect();
        let cols = vec![
            GridColumn::text("id", "ID", |r: &DRow| r.id.clone()).width(70.0),
            GridColumn::text("name", "Name", |r: &DRow| r.name.clone()).width(160.0),
        ];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g5d", cols.clone(), GridRows::from(rows.clone()), |r| r.id.clone())
                    .row_height(30.0)
                    .detail_height(160.0)
                    .detail_render(|_r: &DRow, orig, _cx| {
                        rune::el()
                            .key(format!("detail-panel-{orig}"))
                            .size(240.0, 160.0)
                            .child(rune::text(format!("Detail for row {orig}")))
                    })
                    .width(420.0)
                    .height(300.0)
                    .build(cx)
            },
            (460.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g5d-det-tog-r0")));
        h.click_key("g5d-det-tog-r0");
        h.pump_frames(4, 1.0 / 60.0);
        let els = h.elements();
        let detail = els
            .iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("g5d-row-detail-")))
            .expect("detail row mounted");
        assert!((detail.rect[3] - 160.0).abs() < 2.0, "detail row height={}", detail.rect[3]);
        assert!(els.iter().any(|e| e.key.as_deref() == Some("detail-panel-0")), "custom detail content rendered");
        let r1 = els.iter().find(|e| e.key.as_deref() == Some("g5d-row-r1")).unwrap().rect;
        let r0 = els.iter().find(|e| e.key.as_deref() == Some("g5d-row-r0")).unwrap().rect;
        assert!((r1[1] - (r0[1] + 30.0 + 160.0)).abs() < 3.0, "rows below detail shifted by 160px: r0={r0:?} r1={r1:?}");
        // Scroll to bottom and back without panic or duplicate keys.
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g5d-viewport", 0.0, 300.0));
        h.pump_frames(4, 1.0 / 60.0);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn column_panel_toggles_visibility_pin_search_and_closes() {
        #[derive(Default)]
        struct St;
        let mut h = RuneTestHarness::with_config(
            St::default(),
            |_, cx| {
                VirtualDataGrid::new("g5c", cols_wide(), GridRows::from(make_items(6)), |r| r.id.clone())
                    .width(520.0)
                    .height(300.0)
                    .build(cx)
            },
            (760.0, 420.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let has = |h: &RuneTestHarness<St>, k: &str| h.elements().iter().any(|e| e.key.as_deref() == Some(k));
        assert!(!has(&h, "g5c-column-panel"));
        h.click_key("g5c-columns-btn");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5c-column-panel"));

        // Hide region column via checkbox.
        h.click_key("g5c-cp-chk-region");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g5c-hdr-cell-region"), "hidden column removed from header");
        assert!(!has(&h, "g5c-c-r0-region"), "hidden column removed from rows");
        assert!(has(&h, "g5c-cp-chk-region"), "hidden column remains listed in panel");

        // Pin qps to right via panel button.
        h.click_key("g5c-cp-pin-right-qps");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5c-hdr-right"));
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g5c-hdr-cell-qps")));

        // Search filters panel list.
        h.click_key("g5c-cp-search-input");
        h.type_text("qps");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g5c-cp-row-qps"));
        assert!(!has(&h, "g5c-cp-row-latency"));

        // Close panel.
        let exiting_key = "g5c-column-panel";
        h.click_key("g5c-cp-close");
        h.pump_frames(3, 1.0 / 60.0);
        let dbg_st = state_of(&h, "g5c");
        assert!(
            h.elements().iter().all(|e| e.exiting || e.key.as_deref() != Some(exiting_key)),
            "column panel closed: open={} present={:?}",
            dbg_st.column_panel_open,
            h.elements().into_iter().filter(|e| e.key.as_deref() == Some(exiting_key)).map(|e| (e.exiting, e.rect)).collect::<Vec<_>>()
        );
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn context_menu_copy_with_headers_export_csv_and_escape_focus_return() {
        #[derive(Default)]
        struct St {
            exported: Rc<RefCell<String>>,
            copied: Rc<RefCell<String>>,
        }
        let exported = Rc::new(RefCell::new(String::new()));
        let copied = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            St { exported: Rc::clone(&exported), copied: Rc::clone(&copied) },
            |_, cx| {
                VirtualDataGrid::new("g5m", cols_wide(), GridRows::from(make_items(4)), |r| r.id.clone())
                    .cell_selection(true)
                    .width(520.0)
                    .height(260.0)
                    .on_copy::<St>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .on_export_csv::<St>(|st, csv, _| *st.exported.borrow_mut() = csv.to_owned())
                    .build(cx)
            },
            (620.0, 560.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g5m-c-r0-region");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);

        // Right click opens cascading ContextMenu with grid items.
        h.right_click_key("g5m-c-r0-region");
        h.pump_frames(3, 1.0 / 60.0);
        let has = |h: &RuneTestHarness<St>, k: &str| h.elements().iter().any(|e| e.key.as_deref() == Some(k));
        assert!(has(&h, "g5m-grid-ctx-menu/menu"));
        assert!(has(&h, "g5m-grid-ctx-menu/d0/ctx-copy-h"));
        assert!(has(&h, "g5m-grid-ctx-menu/d0/ctx-export"));

        // Escape closes menu and returns focus to grid frame.
        h.press_key(Key::Escape);
        h.pump_frames(30, 1.0 / 30.0);
        assert!(
            h.elements().iter().all(|e| e.exiting || e.key.as_deref() != Some("g5m-grid-ctx-menu/menu")),
            "Escape closes context menu"
        );
        let frame = h.elements().into_iter().find(|e| e.key.as_deref() == Some("g5m-frame")).unwrap();
        assert!(frame.focused, "Escape returns focus to grid");

        // Copy with headers via context menu item.
        h.right_click_key("g5m-c-r0-region");
        h.pump_frames(20, 1.0 / 60.0);
        h.click_key("g5m-grid-ctx-menu/d0/ctx-copy-h");
        h.pump_frames(3, 1.0 / 60.0);
        let dbg_state = state_of(&h, "g5m");
        assert_eq!(
            copied.borrow().as_str(),
            "Region\tTier\nEast\tpro",
            "cell_range={:?} active={:?} menu_open={:?}",
            dbg_state.cell_range,
            dbg_state.active_cell,
            dbg_state.open_context_menu
        );
        assert_eq!(h.host().clipboard_text().as_deref(), Some("Region\tTier\nEast\tpro"));

        // Export CSV via cascading submenu triggered by pointer hover/click.
        h.right_click_key("g5m-c-r0-region");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g5m-grid-ctx-menu/d0/ctx-export"))
            .expect("export submenu row")
            .rect;
        h.runtime_mut().pointer_move(sub_rect[0] + sub_rect[2] * 0.5, sub_rect[1] + sub_rect[3] * 0.5);
        for _ in 0..6 { h.step(1.0 / 60.0); }
        assert!(
            h.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.contains("ctx-export-h"))),
            "cascading export submenu opened: {:?}",
            h.elements().into_iter().filter_map(|e| e.key).filter(|k| k.contains("ctx-export")).collect::<Vec<_>>()
        );
        let item = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.contains("ctx-export-h")))
            .unwrap();
        let (x, y) = (item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
        h.click_at(x, y);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(exported.borrow().as_str(), "Region,Tier\nEast,pro");
    }
}

mod pivot_and_search_cache {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridAggFunc, GridColumn, GridColumnGroup, GridInfiniteResponse, GridPivotResult,
        GridPivotRow, GridPivotSpec, GridPivotValue, GridRows, VirtualDataGrid, build_pivot,
        find_refresh, find_set_search_value, find_total_matches, infinite_stats,
    };

    #[derive(Clone)]
    struct Sale {
        region: String,
        quarter: String,
        amount: Option<f64>,
        qty: f64,
    }

    fn sales() -> Vec<Sale> {
        vec![
            Sale { region: "East".into(), quarter: "Q1".into(), amount: Some(100.0), qty: 2.0 },
            Sale { region: "East".into(), quarter: "Q1".into(), amount: Some(50.0), qty: 3.0 },
            Sale { region: "East".into(), quarter: "Q2".into(), amount: Some(200.0), qty: 4.0 },
            Sale { region: "West".into(), quarter: "Q1".into(), amount: Some(80.0), qty: 5.0 },
            Sale { region: "West".into(), quarter: "Q2".into(), amount: None, qty: 1.0 },
        ]
    }

    fn spec() -> GridPivotSpec<Sale> {
        GridPivotSpec::new()
            .row_field("region", "Region", |s: &Sale| s.region.clone())
            .pivot_field("quarter", "Quarter", |s: &Sale| s.quarter.clone())
            .value(
                GridPivotValue::new("sum_amount", "Sum Amount", |s: &Sale| s.amount, GridAggFunc::Sum)
                    .decimals(0),
            )
            .value(
                GridPivotValue::new("avg_qty", "Avg Qty", |s: &Sale| Some(s.qty), GridAggFunc::Avg)
                    .decimals(1),
            )
            .totals(true)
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

    fn row_order<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Vec<String> {
        let prefix = format!("{grid}-row-");
        let mut rows: Vec<(f32, String)> = h
            .elements()
            .into_iter()
            .filter_map(|e| {
                let k = e.key?;
                if !e.exiting && k.starts_with(&prefix) {
                    Some((e.rect[1], k[prefix.len()..].to_owned()))
                } else {
                    None
                }
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, id)| id).collect()
    }

    #[test]
    fn pivot_builds_grouped_columns_aggregations_totals_and_renders_in_grid() {
        let result = build_pivot(&spec(), &sales());
        assert_eq!(result.pivot_keys, vec!["Q1".to_owned(), "Q2".to_owned()]);
        assert_eq!(result.rows.len(), 3, "East, West + Total");
        assert_eq!(result.rows[0].row_values, vec!["East".to_owned()]);
        assert_eq!(result.rows[0].values.get("pv_0_0"), Some(&150.0));
        assert_eq!(result.rows[0].values.get("pv_1_0"), Some(&2.5));
        assert_eq!(result.rows[0].values.get("pv_0_1"), Some(&200.0));
        assert_eq!(result.rows[0].values.get("pv_1_1"), Some(&4.0));
        assert_eq!(result.rows[1].row_values, vec!["West".to_owned()]);
        assert_eq!(result.rows[1].values.get("pv_0_0"), Some(&80.0));
        assert!(!result.rows[1].values.contains_key("pv_0_1"), "missing amount leaves blank cell");
        assert_eq!(result.rows[1].values.get("pv_1_1"), Some(&1.0));
        let total = result.rows.last().unwrap();
        assert!(total.is_total_row);
        assert_eq!(total.values.get("pv_0_0"), Some(&230.0));
        assert_eq!(total.values.get("pv_0_1"), Some(&200.0));
        assert!((total.values.get("pv_1_0").copied().unwrap() - 10.0 / 3.0).abs() < 1e-9);
        assert_eq!(result.columns.len(), 5, "Region + 2 pivot keys * 2 values");
        assert_eq!(result.column_groups.len(), 2, "one column group per pivot key");
        assert_eq!(result.column_groups[0].title.search_text().as_deref(), Some("Q1"));
        assert_eq!(result.value_columns.len(), 4);

        // Render the pivot result through VirtualDataGrid with generated column groups.
        struct PivotSt {
            columns: Vec<GridColumn<GridPivotRow>>,
            groups: Vec<GridColumnGroup>,
            rows: Rc<Vec<GridPivotRow>>,
        }
        let state = PivotSt {
            columns: result.columns.clone(),
            groups: result.column_groups.clone(),
            rows: Rc::new(result.rows),
        };
        let mut h = RuneTestHarness::with_config(
            state,
            |s, cx| {
                VirtualDataGrid::new(
                    "g21p",
                    s.columns.clone(),
                    GridRows::from(Rc::clone(&s.rows)),
                    |r: &GridPivotRow| r.id.clone(),
                )
                .column_groups(s.groups.clone())
                .floating_filters(true)
                .width(760.0)
                .height(340.0)
                .row_height(28.0)
                .build(cx)
            },
            (800.0, 400.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g21p-hdr-content-pv_0_0"));
        assert!(has(&h, "g21p-hdr-content-pv_1_1"));
        assert_eq!(cell_text(&h, "g21p-c-pivot-0-pv_0_0").as_deref(), Some("150"));
        assert_eq!(cell_text(&h, "g21p-c-pivot-0-pv_1_0").as_deref(), Some("2.5"));
        assert_eq!(cell_text(&h, "g21p-c-pivot-total-pv_0_0").as_deref(), Some("230"));
        assert_eq!(cell_text(&h, "g21p-c-pivot-1-region").as_deref(), Some("West"));
        // Sorting on a pivot value column uses the stored numeric values (Total 230 stays last).
        h.click_key("g21p-hdr-content-pv_0_0");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g21p"), ["pivot-1", "pivot-0", "pivot-total"]);
        h.assert_no_duplicate_keys();

        // Filtered pivot excludes West; empty data still produces a structurally valid result.
        let filtered = build_pivot(&spec().filter(|s: &Sale| s.region == "East"), &sales());
        assert_eq!(filtered.rows.len(), 2, "East + Total");
        assert!(filtered.rows.iter().all(|r| r.row_values[0] == "East" || r.is_total_row));
        let empty = build_pivot(&spec(), &[]);
        assert!(empty.rows.is_empty());
        assert_eq!(empty.columns.len(), 1, "row field column remains");
        assert!(empty.column_groups.is_empty());
    }

    #[test]
    fn pivot_without_pivot_field_aggregates_single_value_columns() {
        let spec = GridPivotSpec::new()
            .row_field("region", "Region", |s: &Sale| s.region.clone())
            .value(
                GridPivotValue::new("max_amount", "Max Amount", |s: &Sale| s.amount, GridAggFunc::Max)
                    .decimals(0),
            )
            .value(
                GridPivotValue::new("count_qty", "Count Qty", |s: &Sale| Some(s.qty), GridAggFunc::Count),
            )
            .totals(false);
        let result = build_pivot(&spec, &sales());
        assert_eq!(result.pivot_keys, vec![String::new()]);
        assert!(result.column_groups.is_empty(), "no pivot key groups without pivot field");
        assert_eq!(result.columns.len(), 3);
        assert_eq!(result.rows.len(), 2);
        assert_eq!(result.rows[0].values.get("pv_0_0"), Some(&200.0));
        assert_eq!(result.rows[0].values.get("pv_1_0"), Some(&3.0));
        assert_eq!(result.rows[1].values.get("pv_0_0"), Some(&80.0));
        assert_eq!(result.rows[1].values.get("pv_1_0"), Some(&2.0));
    }

    #[test]
    fn hyphenated_row_and_column_ids_use_collision_free_cell_keys() {
        #[derive(Clone)]
        struct PairRow {
            id: String,
            z: String,
            yz: String,
        }
        let rows = vec![
            PairRow { id: "x-y".into(), z: "A".into(), yz: "C".into() },
            PairRow { id: "x".into(), z: "B".into(), yz: "D".into() },
        ];
        let cols = vec![
            GridColumn::text("z", "Z", |r: &PairRow| r.z.clone()).width(80.0),
            GridColumn::text("y-z", "Y-Z", |r: &PairRow| r.yz.clone()).width(80.0),
        ];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g21c", cols.clone(), GridRows::from(rows.clone()), |r| r.id.clone())
                    .width(320.0)
                    .height(160.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (360.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        // (row "x-y", col "z") keeps the historical key; (row "x", col "y-z") uses the escaped pair.
        assert!(has(&h, "g21c-c-x-y-z"));
        assert!(has(&h, "g21c-c-x\u{1f}y-z"));
        assert_eq!(cell_text(&h, "g21c-c-x-y-z").as_deref(), Some("A"));
        assert_eq!(cell_text(&h, "g21c-c-x\u{1f}y-z").as_deref(), Some("D"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn quick_filter_search_cache_invalidates_on_rows_version_and_data_change() {
        #[derive(Clone)]
        struct R {
            id: String,
            name: String,
        }
        struct St {
            rows: Rc<Vec<R>>,
            query: String,
            version: u64,
        }
        let mut h = RuneTestHarness::with_config(
            St {
                rows: Rc::new(vec![
                    R { id: "a".into(), name: "Alpha".into() },
                    R { id: "b".into(), name: "Beta".into() },
                    R { id: "c".into(), name: "Gamma".into() },
                ]),
                query: String::new(),
                version: 0,
            },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &R| r.id.clone()).width(60.0),
                    GridColumn::text("name", "Name", |r: &R| r.name.clone()).width(120.0),
                ];
                VirtualDataGrid::new("g21s", cols, GridRows::from(Rc::clone(&s.rows)), |r| r.id.clone())
                    .rows_version(s.version)
                    .quick_filter(s.query.clone())
                    .width(320.0)
                    .height(180.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.update_state(|s, _| s.query = "alpha".into());
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g21s"), ["a"]);
        h.update_state(|s, _| s.query = "zeta".into());
        h.pump_frames(2, 1.0 / 60.0);
        assert!(row_order(&h, "g21s").is_empty(), "no row matches zeta before update");
        h.update_state(|s, _| {
            Rc::make_mut(&mut s.rows)[2].name = "Zeta".into();
            s.version += 1;
        });
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g21s"), ["c"], "cache invalidated by rows_version + data update");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn infinite_find_scans_only_loaded_blocks_without_fetching_all() {
        let calls = Rc::new(RefCell::new(Vec::<(usize, usize)>::new()));
        let calls_src = Rc::clone(&calls);
        #[derive(Clone)]
        struct IncRow {
            id: String,
            name: String,
            qps: f64,
        }
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let calls = Rc::clone(&calls_src);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &IncRow| r.id.clone()).width(90.0),
                    GridColumn::text("name", "Name", |r: &IncRow| r.name.clone()).width(130.0),
                    GridColumn::text("qps", "QPS", |r: &IncRow| format!("{:.0}", r.qps))
                        .width(80.0)
                        .numeric(true),
                ];
                VirtualDataGrid::new("g22", cols, GridRows::from(Vec::<IncRow>::new()), |r| r.id.clone())
                    .server_side_row_model(100, move |req| {
                        calls.borrow_mut().push((req.start_row, req.end_row));
                        let total = 10_000usize;
                        let start = req.start_row.min(total);
                        let end = req.end_row.min(total);
                        let rows: Vec<IncRow> = (start..end)
                            .map(|i| IncRow {
                                id: format!("r{i}"),
                                name: format!("Item-{i}-End"),
                                qps: i as f64,
                            })
                            .collect();
                        GridInfiniteResponse::new(rows).with_row_count(total)
                    })
                    .row_height(24.0)
                    .width(360.0)
                    .height(200.0)
                    .build(cx)
            },
            (400.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        let cx = antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let initial = infinite_stats(&cx, "g22");
        assert!(initial.fetch_count >= 1 && initial.loaded_blocks <= 2, "initial lazy state: {initial:?}");
        let fetch_before_find = initial.fetch_count;

        // Query only matches an unloaded row (row 500): Find must not fetch blocks for all rows.
        h.update_state(|_, tx| find_set_search_value(&cx, "g22", "Item-500-End", tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g22"), 0, "unloaded row not matched by loaded-only find");
        let after_find = infinite_stats(&cx, "g22");
        assert_eq!(after_find.fetch_count, fetch_before_find, "find must not trigger block fetches");
        assert_eq!(calls.borrow().len(), fetch_before_find as usize);

        // Query matching a loaded row succeeds without additional fetches.
        h.update_state(|_, tx| find_set_search_value(&cx, "g22", "Item-5-End", tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g22"), 1);
        assert_eq!(infinite_stats(&cx, "g22").fetch_count, fetch_before_find);

        // Scroll to row 500: only nearby blocks load; refreshed Find now sees row 500.
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g22-viewport", 0.0, 500.0 * 24.0));
        h.pump_frames(3, 1.0 / 60.0);
        let after_scroll = infinite_stats(&cx, "g22");
        assert!(after_scroll.fetch_count > fetch_before_find);
        assert!(after_scroll.loaded_blocks <= 4, "only nearby blocks fetched: {after_scroll:?}");
        h.update_state(|_, tx| find_set_search_value(&cx, "g22", "Item-500-End", tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g22"), 1, "loaded target row becomes findable");
        let after_loaded_find = infinite_stats(&cx, "g22");
        assert_eq!(after_loaded_find.fetch_count, after_scroll.fetch_count, "find uses loaded blocks only");
        h.update_state(|_, tx| find_refresh(&cx, "g22", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g22"), 1);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn pivot_grid_passes_eight_way_matrix() {
        run_matrix(
            (860.0, 440.0),
            || (),
            |_, cx| {
                let result: GridPivotResult = build_pivot(&spec(), &sales());
                VirtualDataGrid::new("g21m", result.columns, GridRows::from(result.rows), |r: &GridPivotRow| r.id.clone())
                    .column_groups(result.column_groups)
                    .width(720.0)
                    .height(300.0)
                    .row_height(28.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has(h, "g21m-hdr-content-pv_0_0"), "{}: pivot column header", case.id());
                assert_eq!(cell_text(h, "g21m-c-pivot-0-pv_0_0").as_deref(), Some("150"));
                assert_eq!(cell_text(h, "g21m-c-pivot-total-pv_0_1").as_deref(), Some("200"));
                h.assert_no_duplicate_keys();
            },
        );
    }
}

mod pivot_and_export_adversarial {
    // Adversarial Pivot column-ID and search-cache boundary/unicode tests.

    use std::cell::{Cell, RefCell};
    use std::collections::HashSet;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridAggFunc, GridChartKind, GridChartModel, GridColumn, GridGroupConfig, GridInfiniteEntry,
        GridInfiniteGroup, GridInfiniteGroupedResponse, GridPivotSpec, GridPivotValue, GridRows,
        GridStoreState, VirtualDataGrid, build_pivot, find_set_search_value, find_total_matches,
        infinite_refresh, render_grid_chart, serialize_selection_tsv, server_group_keys,
    };

    #[derive(Clone)]
    struct PivotRow {
        region: String,
        quarter: String,
        amount: f64,
    }

    #[test]
    fn pivot_column_ids_remain_unique_under_adversarial_specs() {
        let data = vec![
            PivotRow { region: "East".into(), quarter: "Q1".into(), amount: 10.0 },
            PivotRow { region: "East".into(), quarter: "Q1".into(), amount: 20.0 },
            PivotRow { region: "West".into(), quarter: "Q1".into(), amount: 5.0 },
        ];
        let spec = GridPivotSpec::new()
            .row_field("x_2", "R1", |r: &PivotRow| r.region.clone())
            .row_field("x", "R2", |r: &PivotRow| r.quarter.clone())
            .row_field("x", "R3", |r: &PivotRow| r.region.clone())
            .row_field("pv_0_0", "R4", |r: &PivotRow| r.quarter.clone())
            .pivot_field("quarter", "Quarter", |r: &PivotRow| r.quarter.clone())
            .value(GridPivotValue::new(
                "sum_amount",
                "Sum",
                |r: &PivotRow| Some(r.amount),
                GridAggFunc::Sum,
            ));
        let result = build_pivot(&spec, &data);
        let ids: HashSet<&str> = result.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), result.columns.len(), "all pivot column IDs must be unique");
        assert_eq!(result.columns.len(), 4 + 1, "4 row fields + 1 generated value column");
        assert_eq!(result.value_columns.len(), 1);
        let generated = &result.value_columns[0];
        assert_ne!(generated, "pv_0_0", "generated ID must not collide with row field ID");
        assert!(ids.contains(generated.as_str()));
        let east = result.rows.iter().find(|r| r.row_values[0] == "East").unwrap();
        assert_eq!(east.values.get(generated), Some(&30.0), "aggregate stored under unique ID");

        // Standard non-colliding duplicate row fields keep the historical `_index` suffix.
        let plain = GridPivotSpec::new()
            .row_field("x", "X1", |r: &PivotRow| r.region.clone())
            .row_field("x", "X2", |r: &PivotRow| r.quarter.clone())
            .value(GridPivotValue::new(
                "sum",
                "Sum",
                |r: &PivotRow| Some(r.amount),
                GridAggFunc::Sum,
            ));
        let plain_result = build_pivot(&plain, &data);
        let plain_ids: Vec<&str> = plain_result.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(plain_ids, vec!["x", "x_1", "pv_0_0"]);
        assert_eq!(plain_result.rows[0].values.get("pv_0_0"), Some(&30.0));
    }

    #[derive(Clone)]
    struct SearchRow {
        id: String,
        text: String,
    }

    fn visible_row_count<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> usize {
        let prefix = format!("{grid}-row-");
        h.elements()
            .iter()
            .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(&prefix)))
            .count()
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> antd_primitives::context::UiCtx {
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[derive(Default)]
    struct SearchSt {
        query: String,
    }

    #[test]
    fn search_cache_keeps_row_boundaries_and_folds_unicode_across_quick_filter_and_find() {
        let rows = Rc::new(vec![
            SearchRow { id: "r0".into(), text: "abc".into() },
            SearchRow { id: "r1".into(), text: "Def".into() },
            SearchRow { id: "r2".into(), text: "ÄÖ".into() },
        ]);
        let mut h = RuneTestHarness::with_config(
            SearchSt::default(),
            move |s, cx| {
                let cols = vec![
                    GridColumn::text("text", "Text", |r: &SearchRow| r.text.clone()).width(140.0),
                ];
                VirtualDataGrid::new(
                    "g26s",
                    cols,
                    GridRows::from(Rc::clone(&rows)),
                    |r| r.id.clone(),
                )
                .quick_filter(s.query.clone())
                .width(300.0)
                .height(180.0)
                .row_height(26.0)
                .build(cx)
            },
            (340.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26s"), 3);

        // Query spanning the end of row 0 and start of row 1 must not match any row.
        h.update_state(|s, _| s.query = "cde".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26s"), 0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26s-empty")));

        // Non-ASCII case-insensitive quick filter through the shared cache.
        h.update_state(|s, _| s.query = "äö".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26s"), 1);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26s-row-r2")));

        h.update_state(|s, _| s.query = "DEF".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26s"), 1);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26s-row-r1")));

        // Clear quick filter then exercise Find with the same shared cache boundaries/unicode.
        h.update_state(|s, _| s.query.clear());
        h.pump_frames(2, 1.0 / 60.0);
        let cx = cx_of(&h);
        h.update_state(|_, tx| find_set_search_value(&cx, "g26s", "cde", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g26s"), 0, "find must not cross row boundaries");
        h.update_state(|_, tx| find_set_search_value(&cx, "g26s", "äö", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g26s"), 1);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn parse_leading_f64_is_allocation_path_equivalent_for_edge_tokens() {
        use crate::data_grid::model::column::parse_leading_f64;
        assert_eq!(parse_leading_f64("142 ms"), Some(142.0));
        assert_eq!(parse_leading_f64("$1,280.5"), Some(1280.5));
        assert_eq!(parse_leading_f64("-3.2"), Some(-3.2));
        assert_eq!(parse_leading_f64("-.5"), Some(-0.5));
        assert_eq!(parse_leading_f64("  +42.5x"), Some(42.5));
        assert_eq!(parse_leading_f64("1.2.3"), Some(1.2));
        assert_eq!(parse_leading_f64("1.2e3"), Some(1200.0));
        assert_eq!(parse_leading_f64("12 34"), Some(12.0));
        assert_eq!(parse_leading_f64("abc"), None);
        assert_eq!(parse_leading_f64("NaN"), None);
        assert_eq!(parse_leading_f64(""), None);

        // Tokens longer than the inline buffer fall back without truncation.
        let long = format!("1{}", "0".repeat(60));
        let expected = long.parse::<f64>().ok();
        assert_eq!(parse_leading_f64(&long), expected);
        assert!(parse_leading_f64(&long).is_some());
    }

    #[test]
    fn extract_value_reuses_single_text_extraction_and_streaming_tsv_quotes_empty_cells() {
        struct Row {
            value: String,
        }
        let calls = Rc::new(Cell::new(0usize));
        let calls_src = Rc::clone(&calls);
        let col = GridColumn::text("n", "N", move |r: &Row| {
            calls_src.set(calls_src.get() + 1);
            r.value.clone()
        })
        .numeric(true);
        let row = Row { value: "42".into() };
        let (text, numeric) = col.extract_value(&row, 0);
        assert_eq!(text, "42");
        assert_eq!(numeric, Some(42.0));
        assert_eq!(calls.get(), 1, "visual/numeric path must reuse extracted text");
        assert_eq!(col.extract_numeric_with_text(&row, 0, &text), Some(42.0));
        assert_eq!(calls.get(), 1, "numeric extraction from cached text must not re-extract");

        let cols = vec![GridColumn::text("v", "V", |r: &Row| r.value.clone())];
        let rows = GridRows::from(vec![
            Row { value: String::new() },
            Row { value: "a\tb".into() },
            Row { value: "x\"y".into() },
        ]);
        let tsv = serialize_selection_tsv(&cols, &rows, &[0, 1, 2]);
        assert_eq!(tsv, "\"\"\n\"a\tb\"\n\"x\"\"y\"");
    }

    struct ExportCacheState {
        rows: Rc<Vec<SearchRow>>,
        version: u64,
        query: String,
    }

    #[test]
    fn export_text_cache_feeds_lazy_lower_cache_and_invalidates_on_rows_version() {
        let rows = Rc::new(vec![
            SearchRow { id: "r0".into(), text: "alpha".into() },
            SearchRow { id: "r1".into(), text: "beta".into() },
            SearchRow { id: "r2".into(), text: "gamma".into() },
        ]);
        let copied = Rc::new(RefCell::new(String::new()));
        let copied_cb = Rc::clone(&copied);
        let mut h = RuneTestHarness::with_config(
            ExportCacheState { rows, version: 0, query: String::new() },
            move |s, cx| {
                let copied_cb = Rc::clone(&copied_cb);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &SearchRow| r.id.clone()).width(60.0),
                    GridColumn::text("text", "Text", |r: &SearchRow| r.text.clone()).width(120.0),
                ];
                VirtualDataGrid::new(
                    "g26x",
                    cols,
                    GridRows::from(Rc::clone(&s.rows)),
                    |r| r.id.clone(),
                )
                .rows_version(s.version)
                .quick_filter(s.query.clone())
                .selected_row_ids(["r0", "r1", "r2"])
                .on_copy::<ExportCacheState>(move |_, tsv, _| {
                    *copied_cb.borrow_mut() = tsv.to_owned();
                })
                .width(300.0)
                .height(180.0)
                .row_height(26.0)
                .build(cx)
            },
            (340.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g26x-copy-btn");
        h.pump_frames(1, 1.0 / 60.0);
        assert!(copied.borrow().contains("alpha"), "export TSV: {}", copied.borrow());

        // Export populated original-case cell text; quick filter lazily derives lowercase rows.
        h.update_state(|s, _| s.query = "alpha".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26x"), 1);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26x-row-r0")));

        // New rows Rc + rows_version invalidates cached export text.
        h.update_state(|s, _| {
            s.rows = Rc::new(vec![
                SearchRow { id: "r0".into(), text: "omega".into() },
                SearchRow { id: "r1".into(), text: "beta".into() },
            ]);
            s.version = 1;
        });
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26x"), 0, "stale cached text must not match");
        h.update_state(|s, _| s.query = "omega".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26x"), 1);
        h.assert_no_duplicate_keys();
    }

    struct SmallExportState {
        rows: Rc<Vec<SearchRow>>,
        selected: Vec<usize>,
    }

    #[test]
    fn small_export_selection_skips_full_grid_cache_but_large_selection_populates_it() {
        let rows = Rc::new(
            (0..60)
                .map(|i| SearchRow { id: format!("r{i}"), text: format!("row-{i}") })
                .collect::<Vec<_>>(),
        );
        let mut h = RuneTestHarness::with_config(
            SmallExportState { rows, selected: vec![0] },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &SearchRow| r.id.clone()).width(60.0),
                    GridColumn::text("text", "Text", |r: &SearchRow| r.text.clone()).width(120.0),
                ];
                VirtualDataGrid::new(
                    "g26sml",
                    cols,
                    GridRows::from(Rc::clone(&s.rows)),
                    |r| r.id.clone(),
                )
                .selected_row_ids(s.selected.iter().map(|i| format!("r{i}")))
                .width(300.0)
                .height(180.0)
                .row_height(26.0)
                .build(cx)
            },
            (340.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g26sml-copy-btn");
        h.pump_frames(1, 1.0 / 60.0);
        assert!(h.host().clipboard_text().is_some_and(|t| t.contains("row-0")));
        let cx = cx_of(&h);
        let state = cx
            .store()
            .get::<GridStoreState>(cx.scope(), "g26sml")
            .expect("grid state");
        assert_eq!(
            state.search_cache.borrow().len(),
            0,
            "tiny selection must not trigger a full-grid cache build"
        );

        h.update_state(|s, _| s.selected = (0..60).collect());
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g26sml-copy-btn");
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(
            state.search_cache.borrow().len(),
            60,
            "full-grid selection populates the shared text cache"
        );
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn stacked_bar_chart_stacks_series_and_keeps_static_idle() {
        let model = GridChartModel::new("Stacked")
            .categories(["A", "B"])
            .series("S1", [10.0, 20.0])
            .series("S2", [30.0, 10.0])
            .width(420.0)
            .height(200.0);
        let mut h = RuneTestHarness::with_config(
            model,
            |s, cx| {
                rune::col()
                    .key("g26sb-root")
                    .child(render_grid_chart(cx, "g26sb", s, GridChartKind::StackedBar))
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let height_of = |h: &RuneTestHarness<GridChartModel>, key: &str| -> f32 {
            h.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(key))
                .map_or(0.0, |e| e.rect[3])
        };
        let stack_a = height_of(&h, "g26sb-stack-bar-0-0") + height_of(&h, "g26sb-stack-bar-1-0");
        let stack_b = height_of(&h, "g26sb-stack-bar-0-1") + height_of(&h, "g26sb-stack-bar-1-1");
        assert!(stack_a > stack_b && stack_b > 0.0, "stacked totals: {stack_a} vs {stack_b}");
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26sb-stack-0")));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn chart_edge_nan_inf_mismatched_series_and_single_category_stay_0fps_safe() {
        let bar = GridChartModel::new("Edge")
            .categories(["Only"])
            .series("NaN", [f64::NAN, f64::INFINITY])
            .series("Short", [-5.0])
            .width(360.0)
            .height(180.0);
        let mut h = RuneTestHarness::with_config(
            bar,
            |s, cx| {
                rune::col()
                    .key("g26c-root")
                    .child(render_grid_chart(cx, "g26c", s, GridChartKind::Bar))
            },
            (400.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26c")));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());

        let line = GridChartModel::new("Single")
            .categories(["A"])
            .series("Zero", [0.0])
            .width(320.0)
            .height(160.0);
        let mut hl = RuneTestHarness::with_config(
            line,
            |s, cx| {
                rune::col()
                    .key("g26lc-root")
                    .child(render_grid_chart(cx, "g26lc", s, GridChartKind::Line))
            },
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        hl.pump_frames(3, 1.0 / 60.0);
        assert!(hl.elements().iter().any(|e| e.key.as_deref() == Some("g26lc-dot-0-0")));
        assert!(hl.next_wake().is_none());
        hl.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct MultiRowPivot {
        region: String,
        quarter: String,
        amount: f64,
    }

    #[test]
    fn pivot_multiple_row_fields_build_nested_values_unique_columns_and_totals() {
        let data = vec![
            MultiRowPivot { region: "East".into(), quarter: "Q1".into(), amount: 10.0 },
            MultiRowPivot { region: "East".into(), quarter: "Q1".into(), amount: 5.0 },
            MultiRowPivot { region: "East".into(), quarter: "Q2".into(), amount: 20.0 },
            MultiRowPivot { region: "West".into(), quarter: "Q1".into(), amount: 7.0 },
        ];
        let spec = GridPivotSpec::new()
            .row_field("region", "Region", |r: &MultiRowPivot| r.region.clone())
            .row_field("quarter", "Quarter", |r: &MultiRowPivot| r.quarter.clone())
            .value(GridPivotValue::new(
                "sum",
                "Sum",
                |r: &MultiRowPivot| Some(r.amount),
                GridAggFunc::Sum,
            ))
            .totals(true);
        let result = build_pivot(&spec, &data);
        let ids: HashSet<&str> = result.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), result.columns.len());
        assert_eq!(result.columns.len(), 3);
        assert_eq!(result.rows.len(), 4, "3 nested rows + total");
        assert_eq!(
            result.rows[0].row_values,
            vec!["East".to_owned(), "Q1".to_owned()]
        );
        assert_eq!(result.rows[0].values.get("pv_0_0"), Some(&15.0));
        assert_eq!(
            result.rows[1].row_values,
            vec!["East".to_owned(), "Q2".to_owned()]
        );
        assert_eq!(result.rows[1].values.get("pv_0_0"), Some(&20.0));
        assert_eq!(
            result.rows[2].row_values,
            vec!["West".to_owned(), "Q1".to_owned()]
        );
        let total = result.rows.last().expect("total row");
        assert!(total.is_total_row);
        assert_eq!(total.row_values, vec!["Total".to_owned(), "Total".to_owned()]);
        assert_eq!(total.values.get("pv_0_0"), Some(&42.0));
    }

    #[derive(Clone)]
    struct GroupedSrvRow {
        id: String,
        name: String,
    }

    #[test]
    fn server_grouped_refresh_keeps_expanded_path_and_refetches_requested_keys() {
        let calls = Rc::new(RefCell::new(0usize));
        let log: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
        let calls_src = Rc::clone(&calls);
        let log_src = Rc::clone(&log);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let calls = Rc::clone(&calls_src);
                let log = Rc::clone(&log_src);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &GroupedSrvRow| r.id.clone()).width(80.0),
                    GridColumn::text("name", "Name", |r: &GroupedSrvRow| r.name.clone()).width(120.0),
                ];
                VirtualDataGrid::new(
                    "g26ss",
                    cols,
                    GridRows::from(Vec::<GroupedSrvRow>::new()),
                    |r| r.id.clone(),
                )
                .group_by(GridGroupConfig::new(["region"]))
                .server_side_grouped_row_model(4, move |req| {
                    *calls.borrow_mut() += 1;
                    log.borrow_mut().push(req.group_keys.clone());
                    let keys: Vec<&str> = req.group_keys.iter().map(String::as_str).collect();
                    match keys.as_slice() {
                        [] => GridInfiniteGroupedResponse::new(vec![GridInfiniteEntry::Group(
                            GridInfiniteGroup::new(vec!["East".into()], "East", 1),
                        )])
                        .with_row_count(1)
                        .last_block(true),
                        ["East"] => GridInfiniteGroupedResponse::new(vec![
                            GridInfiniteEntry::Group(GridInfiniteGroup::new(
                                vec!["East".into()],
                                "East",
                                1,
                            )),
                            GridInfiniteEntry::Row(GroupedSrvRow {
                                id: "a".into(),
                                name: "Alpha".into(),
                            }),
                        ])
                        .with_row_count(2)
                        .last_block(true),
                        _ => GridInfiniteGroupedResponse::new(Vec::new())
                            .with_row_count(0)
                            .last_block(true),
                    }
                })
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
        h.click_key("g26ss-grp-lbl-grp:East");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("g26ss-c-i1-id")));
        let before = *calls.borrow();
        let cx = cx_of(&h);
        assert_eq!(server_group_keys(&cx, "g26ss"), vec!["East".to_owned()]);
        h.update_state(|_, tx| infinite_refresh(&cx, "g26ss", tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert!(*calls.borrow() > before, "refresh refetches current group block");
        assert_eq!(server_group_keys(&cx, "g26ss"), vec!["East".to_owned()]);
        assert_eq!(log.borrow().last(), Some(&vec!["East".to_owned()]));
        assert!(h
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("g26ss-c-i1-id")));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn pdf_assembler_emits_valid_xref_offsets_for_multiple_pages() {
        let pages = vec!["BT ET\n".to_owned(), "BT ET\n".to_owned()];
        let pdf = crate::data_grid::export::pdf::assemble_pdf(&pages);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(text.contains("/Count 2"));
        let xref_pos = text.rfind("xref\n0 ").expect("xref table");
        let xref = &text[xref_pos..];
        let mut lines = xref.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header = lines.next().expect("xref count line");
        let total: usize = header
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .expect("xref count");
        assert_eq!(total, 9, "2 pages + 2 streams + 4 static objects + free entry");
        let free = lines.next().expect("free entry");
        assert!(free.starts_with("0000000000 65535 f"));
        for id in 1..total {
            let entry = lines.next().expect("object xref entry");
            let offset: usize = entry[..10].parse().expect("xref offset");
            let expected = format!("{id} 0 obj\n");
            assert!(
                pdf.get(offset..).is_some_and(|s| s.starts_with(expected.as_bytes())),
                "xref entry {id} offsets to wrong object"
            );
        }
        assert!(text.trim_end().ends_with("%%EOF"));
    }

    #[test]
    fn search_cache_built_by_quick_filter_keeps_original_text_for_export_and_find() {
        #[derive(Clone)]
        struct Row {
            id: String,
            text: String,
        }
        #[derive(Default)]
        struct St {
            query: String,
        }
        let copied = Rc::new(RefCell::new(String::new()));
        let copied_cb = Rc::clone(&copied);
        let rows = Rc::new(vec![
            Row { id: "r0".into(), text: "ÄÖ Tokyo".into() },
            Row { id: "r1".into(), text: "Alpha".into() },
        ]);
        let mut h = RuneTestHarness::with_config(
            St::default(),
            move |s, cx| {
                let copied_cb = Rc::clone(&copied_cb);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
                    GridColumn::text("text", "Text", |r: &Row| r.text.clone()).width(120.0),
                ];
                VirtualDataGrid::new("g26sc", cols, GridRows::from(Rc::clone(&rows)), |r| r.id.clone())
                    .quick_filter(s.query.clone())
                    .selected_row_ids(["r0", "r1"])
                    .on_copy::<St>(move |_, tsv, _| *copied_cb.borrow_mut() = tsv.to_owned())
                    .width(300.0)
                    .height(180.0)
                    .row_height(26.0)
                    .build(cx)
            },
            (340.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        // Quick Filter builds only the lowercase cache path.
        h.update_state(|s, _| s.query = "äö".into());
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(visible_row_count(&h, "g26sc"), 1);
        // Export builds original-case cells preserving Unicode case.
        h.click_key("g26sc-copy-btn");
        h.pump_frames(1, 1.0 / 60.0);
        assert!(copied.borrow().contains("ÄÖ Tokyo"), "export: {}", copied.borrow());
        assert!(!copied.borrow().contains("äö tokyo"));
        let cx = cx_of(&h);
        h.update_state(|_, tx| find_set_search_value(&cx, "g26sc", "ÄÖ", tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g26sc"), 1);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn grouped_row_cache_budget_rejects_oversized_grids_and_wide_aggregations() {
        use crate::data_grid::model::row_group::cacheable;
        assert!(cacheable(100_000, 3));
        assert!(cacheable(200_000, 10));
        assert!(!cacheable(200_001, 1), "row cap exceeded");
        assert!(!cacheable(100_000, 21), "cell cap exceeded");
        assert!(!cacheable(1_000_000, 1), "row cap exceeded");
    }

    #[test]
    fn stacked_bar_handles_negative_nan_and_mismatched_series_without_panics() {
        let model = GridChartModel::new("Stacked Edge")
            .categories(["A", "B"])
            .series("Mixed", [-5.0, f64::NAN])
            .series("Short", [10.0])
            .width(360.0)
            .height(180.0);
        let mut h = RuneTestHarness::with_config(
            model,
            |s, cx| {
                rune::col()
                    .key("g26sbe-root")
                    .child(render_grid_chart(cx, "g26sbe", s, GridChartKind::StackedBar))
            },
            (400.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26sbe-stack-0")));
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g26sbe-stack-1")));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }
}

mod dynamic_row_group_totals {
    // Batch 39 headless tests: Dynamic row-group panel, AlignedColumns group rows, GroupFooter
    // subtotals (`Top`/`Bottom`), auto-computed GrandTotal (`PinnedBottom`/`PinnedTop`/`Top`/`Bottom`),
    // `GridAggFunc::{First, Last}`, header menu & Columns panel grouping controls, 8-way matrix,
    // and 0-FPS idle.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::view::row_group_panel::{
        GridGrandTotalPosition, GridGroupDisplayType, GridRowGroupPanelShow, GridTotalRowPosition,
        row_group_columns, set_row_group_columns,
    };
    use crate::data_grid::model::row_model::{GridAggFunc, GridAggregation, GridGroupConfig};
    use crate::data_grid::{GridColumn, GridRows, GridStoreState, GridToolbarItem, VirtualDataGrid};

    #[derive(Clone)]
    struct Row {
        id: String,
        region: String,
        tier: String,
        amount: f64,
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), region: "East".into(), tier: "Pro".into(), amount: 10.0 },
            Row { id: "r1".into(), region: "East".into(), tier: "Free".into(), amount: 40.0 },
            Row { id: "r2".into(), region: "West".into(), tier: "Pro".into(), amount: 25.0 },
            Row { id: "r3".into(), region: "West".into(), tier: "Free".into(), amount: 55.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
            GridColumn::text("region", "Region", |r: &Row| r.region.clone())
                .width(100.0)
                .enable_row_group(true),
            GridColumn::text("tier", "Tier", |r: &Row| r.tier.clone())
                .width(90.0)
                .enable_row_group(true),
            GridColumn::text("amount", "Amount", |r: &Row| format!("{}", r.amount))
                .width(100.0)
                .numeric(true)
                .numeric_value(|r: &Row, _| Some(r.amount))
                .agg_func(GridAggFunc::Sum),
        ]
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
        quick_filter: String,
        group_events: Vec<Vec<String>>,
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn has_text<S: 'static>(h: &RuneTestHarness<S>, needle: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains(needle)))
    }

    #[test]
    fn first_and_last_agg_funcs_return_exact_values() {
        assert_eq!(GridAggFunc::First.compute(&[12.0, 34.0, 56.0]), Some(12.0));
        assert_eq!(GridAggFunc::Last.compute(&[12.0, 34.0, 56.0]), Some(56.0));
        assert_eq!(GridAggFunc::First.compute(&[]), None);
        assert_eq!(GridAggFunc::Last.compute(&[]), None);
    }

    #[test]
    fn dynamic_row_group_panel_aligned_columns_subtotals_and_live_grand_total() {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows(), quick_filter: String::new(), group_events: Vec::new() },
            |s, cx| {
                let grp = GridGroupConfig::new(["region"])
                    .display_type(GridGroupDisplayType::AlignedColumns)
                    .group_total_row(GridTotalRowPosition::Bottom)
                    .aggregations([GridAggregation::new("amount", GridAggFunc::Sum)]);
                let cx_clr = cx.clone();
                VirtualDataGrid::new("g39", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .group_by(grp)
                    .row_group_panel(GridRowGroupPanelShow::Always)
                    .grand_total_row(GridGrandTotalPosition::PinnedBottom)
                    .quick_filter(s.quick_filter.clone())
                    .toolbar([
                        GridToolbarItem::columns(),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("api-clear-grp")
                                .label("Clear")
                                .on_action(move |_, tx| {
                                    set_row_group_columns(&cx_clr, "g39", Vec::new(), tx);
                                }),
                        ),
                    ])
                    .on_row_group_change::<St>(|st, next, _| st.group_events.push(next.to_vec()))
                    .width(520.0)
                    .height(360.0)
                    .row_height(26.0)
                    .build(cx)
            },
            (760.0, 460.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g39-rg-panel"));
        assert!(has_key(&h, "g39-rg-chip-region"));
        assert!(has_key(&h, "g39-rg-add-tier"));
        assert!(has_text(&h, "130"), "grand total sum 10+40+25+55=130");
        assert!(has_text(&h, "50"), "East group sum=50");
        assert!(has_text(&h, "80"), "West group sum=80");

        // Verify group toggle key preserved in AlignedColumns mode.
        let grp_lbl_key = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("g39-grp-lbl-")))
            .and_then(|e| e.key)
            .expect("group toggle key in AlignedColumns mode");
        h.click_key(&grp_lbl_key);
        h.pump_frames(2, 1.0 / 60.0);

        // Filtering updates grand total live (only "Pro" rows: 10+25=35).
        h.state_mut().quick_filter = "Pro".into();
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_text(&h, "35"), "filtered grand total updates to 35");
        h.state_mut().quick_filter.clear();
        h.pump_frames(3, 1.0 / 60.0);

        // Add second group column "tier" via quick-add chip, then reorder left, then remove "region".
        h.click_key("g39-rg-add-tier");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(h.state().group_events.last(), Some(&vec!["region".to_owned(), "tier".to_owned()]));
        h.click_key("g39-rg-left-tier");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_group_columns(&cx_of(&h), "g39"), vec!["tier".to_owned(), "region".to_owned()]);
        h.click_key("g39-rg-remove-region");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_group_columns(&cx_of(&h), "g39"), vec!["tier".to_owned()]);

        // Open Columns tool panel and cycle aggregation Sum -> Avg -> Count -> Min -> Max -> First.
        h.click_key("g39-toolbar-columns");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g39-cp-rg-section"));
        for _ in 0..5 {
            h.click_key("g39-cp-agg-amount");
            h.pump_frames(1, 1.0 / 60.0);
        }
        let st = cx_of(&h).store().get::<GridStoreState>("", "g39").expect("state");
        assert_eq!(st.column_agg_funcs.get("amount").cloned(), Some(GridAggFunc::First));

        // Programmatic set_row_group_columns clears grouping.
        h.click_key("g39-toolbar-api-clear-grp");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(row_group_columns(&cx_of(&h), "g39").is_empty());
        assert!(has_key(&h, "g39-rg-empty"));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn grand_total_positions_top_bottom_and_pinned_top_render_cleanly() {
        for (tag, pos) in [
            ("top", GridGrandTotalPosition::Top),
            ("bot", GridGrandTotalPosition::Bottom),
            ("ptop", GridGrandTotalPosition::PinnedTop),
        ] {
            let key = format!("g39-{tag}");
            let key_c = key.clone();
            let mut h = RuneTestHarness::with_config(
                (),
                move |_, cx| {
                    let grp = GridGroupConfig::new(Vec::<String>::new())
                        .aggregations([GridAggregation::new("amount", GridAggFunc::Sum)]);
                    VirtualDataGrid::new(key_c.clone(), cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                        .group_by(grp)
                        .grand_total_row(pos)
                        .width(420.0)
                        .height(260.0)
                        .build(cx)
                },
                (500.0, 320.0),
                ThemeConfig::default(),
                AntLocale::en_us(),
            );
            h.pump_frames(3, 1.0 / 60.0);
            assert!(has_text(&h, "130"), "{tag}: grand total value rendered");
            h.assert_no_duplicate_keys();
            assert!(h.next_wake().is_none(), "{tag}: idle 0 FPS");
        }
    }

    #[test]
    fn group_totals_passes_eight_way_matrix() {
        run_matrix(
            (760.0, 460.0),
            || (),
            |_, cx| {
                let grp = GridGroupConfig::new(["region"])
                    .display_type(GridGroupDisplayType::AlignedColumns)
                    .group_total_row(GridTotalRowPosition::Bottom)
                    .aggregations([GridAggregation::new("amount", GridAggFunc::Sum)]);
                VirtualDataGrid::new("g39m", cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                    .group_by(grp)
                    .row_group_panel(GridRowGroupPanelShow::Always)
                    .grand_total_row(GridGrandTotalPosition::PinnedBottom)
                    .width(500.0)
                    .height(320.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has_key(h, "g39m-rg-panel"), "{}: group panel visible", case.id());
                assert!(has_text(h, "130"), "{}: grand total rendered", case.id());
                assert!(h.next_wake().is_none(), "{}: idle 0 FPS", case.id());
            },
        );
    }
}
