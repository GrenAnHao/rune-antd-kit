//! Core virtual layout, column groups, flex/pinning, and row-model audit tests.

mod virtual_body {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Cursor, El, Key, Mods, PhysicalInput, TxHandler, row, text};

    use antd_primitives::context::UiCtx;
    use antd_primitives::primitives::{PopupFrame, PopupWidthMode, SelectionMode};
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use antd_tokens::types::Placement;

    use crate::data_grid::GridRows;
    use crate::data_grid::{GridColumn, GridPin, VirtualDataGrid};

    #[derive(Clone)]
    struct RowData {
        id: String,
        name: String,
        amount: f64,
        tier: String,
    }

    fn make_cols() -> Vec<GridColumn<RowData>> {
        vec![
            GridColumn::text("id", "ID", |r: &RowData| r.id.clone()).fixed(GridPin::Left).width(90.0),
            GridColumn::text("name", "Name", |r: &RowData| r.name.clone()).width(180.0),
            GridColumn::text("tier", "Tier", |r: &RowData| r.tier.clone()).width(180.0),
            GridColumn::text("amt", "Amount", |r: &RowData| format!("{:.2}", r.amount)).numeric(true).width(140.0),
            GridColumn::text("act", "Action", |r: &RowData| format!("Act-{}", r.id)).fixed(GridPin::Right).width(90.0),
        ]
    }

    #[test]
    fn virtual_100k_rows_bounded_mount_and_pinned_sync() {
        let rows = GridRows::lazy(100_000, |i| RowData {
            id: format!("r{i}"),
            name: format!("Service {i}"),
            amount: (i as f64) * 1.25,
            tier: "pro".into(),
        });
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g100k", make_cols(), rows.clone(), |r| r.id.clone())
                    .height(320.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (500.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);

        let count_mounted = |h: &RuneTestHarness<()>| -> usize {
            h.runtime()
                .elements()
                .into_iter()
                .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("g100k-row-")))
                .count()
        };
        let initial_rows = count_mounted(&h);
        assert!(initial_rows > 0 && initial_rows < 100, "mounted={initial_rows}");

        h.update_state(|_, tx| tx.scroll_to_instant_f64("g100k-viewport", 0.0, 1_400_000.0));
        h.pump_frames(3, 0.016);
        let mid_rows = count_mounted(&h);
        assert!(mid_rows > 0 && mid_rows < 100, "mid mounted={mid_rows}");
        assert!(h.runtime().elements().iter().any(|e| e.key.as_deref() == Some("g100k-row-r50000")));

        h.update_state(|_, tx| tx.scroll_to_x("g100k-h-viewport", 180.0));
        h.pump_frames(3, 0.016);
        let elems = h.runtime().elements();
        let vp = elems.iter().find(|e| e.key.as_deref() == Some("g100k-viewport")).unwrap().rect;
        let hdr_left = elems.iter().find(|e| e.key.as_deref() == Some("g100k-hdr-left")).unwrap().rect;
        let row_left = elems.iter().find(|e| e.key.as_deref() == Some("g100k-r-r50000-left")).unwrap().rect;
        let row_center = elems.iter().find(|e| e.key.as_deref() == Some("g100k-r-r50000-center")).unwrap().rect;
        let row_right = elems.iter().find(|e| e.key.as_deref() == Some("g100k-r-r50000-right")).unwrap().rect;
        assert!((hdr_left[0] - vp[0]).abs() < 1.5 && (row_left[0] - vp[0]).abs() < 1.5);
        assert!((row_left[1] - row_center[1]).abs() < 0.5 && (row_right[1] - row_center[1]).abs() < 0.5);
        assert!((row_right[0] + row_right[2] - (vp[0] + vp[2])).abs() < 1.5);
    }

    #[test]
    fn selection_shift_range_ctrl_toggle_disabled_and_keyboard() {
        #[derive(Default)]
        struct State {
            sel: Rc<RefCell<Vec<usize>>>,
        }
        let sel = Rc::new(RefCell::new(Vec::new()));
        let rows = GridRows::from(
            (0..8)
                .map(|i| RowData {
                    id: format!("r{i}"),
                    name: format!("Row {i}"),
                    amount: i as f64,
                    tier: "free".into(),
                })
                .collect::<Vec<_>>(),
        );
        let mut h = RuneTestHarness::with_config(
            State { sel: Rc::clone(&sel) },
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &RowData| r.id.clone()).width(80.0),
                    GridColumn::text("name", "Name", |r: &RowData| r.name.clone()).width(180.0),
                ];
                VirtualDataGrid::new("gsel", cols, rows.clone(), |r| r.id.clone())
                    .selection_mode(SelectionMode::Multiple)
                    .is_row_disabled(|_, orig| orig == 2)
                    .on_selection_change::<State>(|s, v, _| *s.sel.borrow_mut() = v.selected_indices.clone())
                    .build(cx)
            },
            (460.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);

        h.click_key("gsel-c-r1-name");
        h.pump_frames(2, 0.016);
        assert_eq!(sel.borrow().as_slice(), &[1]);
        let frame = h
            .runtime()
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("gsel-frame"))
            .unwrap();
        assert!(frame.focused && !frame.focus_visible, "click must focus without sticky ring");

        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
        h.click_key("gsel-c-r4-name");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 0.016);
        assert_eq!(sel.borrow().as_slice(), &[1, 3, 4], "disabled row 2 must be skipped");

        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::CTRL));
        h.click_key("gsel-c-r6-name");
        h.click_key("gsel-c-r3-name");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 0.016);
        assert_eq!(sel.borrow().as_slice(), &[1, 4, 6]);

        h.press_key(Key::End);
        h.pump_frames(2, 0.016);
        assert_eq!(sel.borrow().as_slice(), &[7]);
    }

    fn build_cell_tier_picker<S: 'static>(
        cx: &UiCtx,
        key: String,
        cur: &str,
        on_pick: impl Fn(&mut S, &str) + 'static,
    ) -> El {
        let (store, scope, theme) = (cx.store().clone(), cx.scope().to_owned(), cx.theme());
        let open = store.get_or_insert_with(&scope, &key, || false);
        let trig_key = format!("{key}/trigger");
        if open {
            let mut popup = PopupFrame::new(format!("{key}/popup"), trig_key.clone())
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::MinTrigger);
            let on_pick = Rc::new(on_pick);
            for (val, txt) in [("free", "Free"), ("pro", "Pro")] {
                let (s, sc, k, cb) = (store.clone(), scope.clone(), key.clone(), Rc::clone(&on_pick));
                popup = popup.child(
                    row()
                        .key(format!("{key}/opt-{val}"))
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .hover_fill(theme.color_fill_tertiary)
                        .cursor(Cursor::Pointer)
                        .on_press(TxHandler::new(move |st: &mut S, _| {
                            cb(st, val);
                            s.set(&sc, &k, false);
                        }))
                        .child(text(txt).font(theme.font_base()).color(theme.color_text)),
                );
            }
            cx.push_popup(popup.build(cx));
        }
        let (s, sc, k) = (store, scope, key);
        row()
            .key(trig_key)
            .w(130.0)
            .h(26.0)
            .px(8.0)
            .items_center()
            .radius(theme.border_radius_sm)
            .border(1.0, theme.color_border)
            .border_layout()
            .cursor(Cursor::Pointer)
            .keyboard_focus_only()
            .on_press(TxHandler::any(move |_| {
                s.update(&sc, &k, || false, |o| *o = !*o);
            }))
            .child(text(if cur == "pro" { "Pro" } else { "Free" }).font(theme.font_base()).color(theme.color_text))
    }

    #[test]
    fn nested_uictx_select_popup_inside_virtual_cell() {
        #[derive(Default)]
        struct State {
            picked: Rc<RefCell<String>>,
        }
        let picked = Rc::new(RefCell::new(String::from("free")));
        let p_cb = Rc::clone(&picked);
        let mut h = RuneTestHarness::with_config(
            State { picked },
            move |s, cx| {
                let rows = GridRows::from(vec![
                    RowData { id: "r0".into(), name: "Zero".into(), amount: 1.0, tier: "free".into() },
                    RowData { id: "r1".into(), name: "One".into(), amount: 2.0, tier: s.picked.borrow().clone() },
                ]);
                let cols = vec![
                    GridColumn::text("name", "Name", |r: &RowData| r.name.clone()).width(120.0),
                    GridColumn::new("tier", "Tier").width(180.0).render(move |r: &RowData, i, cell_cx| {
                        build_cell_tier_picker(cell_cx, format!("cell-sel-{i}"), &r.tier, move |st: &mut State, v| {
                            if i == 1 {
                                *st.picked.borrow_mut() = v.to_owned();
                            }
                        })
                    }),
                ];
                VirtualDataGrid::new("gpop", cols, rows, |r| r.id.clone()).row_height(36.0).build(cx)
            },
            (460.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);
        h.click_key("cell-sel-1/trigger");
        h.pump_frames(3, 0.016);

        let opt_pos = h
            .runtime()
            .elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some("Pro"))
            .map(|e| (e.rect[0] + e.rect[2] * 0.5, e.rect[1] + e.rect[3] * 0.5))
            .expect("Popup option `Pro` should mount via grid overlay portal");
        h.click_at(opt_pos.0, opt_pos.1);
        h.pump_frames(3, 0.016);
        assert_eq!(p_cb.borrow().as_str(), "pro");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn recreated_lazy_100k_rows_stay_version_stable_and_remount_on_scroll() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrd};
        use crate::data_grid::{GridSortOrder, GridSortState};

        static SYNTH_CALLS: AtomicUsize = AtomicUsize::new(0);

        fn synth_counted(i: usize) -> RowData {
            SYNTH_CALLS.fetch_add(1, AtomicOrd::Relaxed);
            RowData {
                id: format!("r{i}"),
                name: format!("Svc-{i}"),
                amount: ((i * 37) % 1000) as f64,
                tier: "pro".into(),
            }
        }

        fn write_key(i: usize, out: &mut String) {
            use std::fmt::Write;
            let _ = write!(out, "r{i}");
        }

        #[derive(Default)]
        struct PerfState {
            unrelated_tick: usize,
            selected: Vec<usize>,
            sort: Option<GridSortState>,
            widths: std::collections::HashMap<String, f32>,
        }

        SYNTH_CALLS.store(0, AtomicOrd::Relaxed);
        let mut h = RuneTestHarness::with_config(
            PerfState {
                selected: vec![0, 2],
                ..PerfState::default()
            },
            |s, cx| {
                // Recreated fresh inside `view` every commit, matching real app call sites.
                let rows = GridRows::lazy(100_000, synth_counted).with_key_fn(write_key);
                let mut cols = make_cols();
                cols[3] = GridColumn::text("amt", "Amount", |r: &RowData| format!("{:.2}", r.amount))
                    .numeric(true)
                    .width(140.0)
                    .sorter(|a, b| a.amount.total_cmp(&b.amount));
                VirtualDataGrid::new("gperf", cols, rows, |r| r.id.clone())
                    .selected_row_ids(s.selected.iter().map(|i| format!("r{i}")))
                    .sort_state(s.sort.clone())
                    .column_widths(s.widths.clone())
                    .draggable_columns(true)
                    .height(280.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (540.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.settle_all();

        // Even including Frame 1 overscan key hydration, `with_key_fn` synthesizes only mounted O(viewport) rows.
        let boot_synths = SYNTH_CALLS.swap(0, AtomicOrd::Relaxed);
        assert!(
            boot_synths > 0 && boot_synths < 120,
            "initial 100k mount + hydration must synthesize only O(viewport) rows, got {boot_synths}"
        );

        // 1. Unrelated state commit + column width resize must skip 100k key scan and synthesize only visible rows.
        h.update_state(|s, _| {
            s.unrelated_tick += 1;
            s.widths.insert("name".into(), 220.0);
        });
        h.pump_frames(2, 0.016);
        let resize_synths = SYNTH_CALLS.swap(0, AtomicOrd::Relaxed);
        assert!(
            resize_synths > 0 && resize_synths < 80,
            "column resize on 100k grid must not re-scan 100k rows, got {resize_synths}"
        );

        // 2. Wheel scrolling inside the grid viewport takes CommitKind::Remount (0 view rebuilds).
        let rebuilds_before_scroll = h.runtime().stats.rebuilds;
        let remounts_before_scroll = h.runtime().stats.remounts;
        let vp = h
            .runtime()
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("gperf-viewport"))
            .unwrap()
            .rect;
        for _ in 0..8 {
            h.runtime_mut()
                .wheel(vp[0] + vp[2] * 0.5, vp[1] + vp[3] * 0.5, -240.0);
            h.step(0.016);
        }
        h.settle_all();
        assert_eq!(
            h.runtime().stats.rebuilds,
            rebuilds_before_scroll,
            "scrolling inside VirtualDataGrid must take CommitKind::Remount with 0 view rebuilds"
        );
        assert!(
            h.runtime().stats.remounts > remounts_before_scroll,
            "scrolling inside VirtualDataGrid must remount entering virtual rows"
        );

        // 3. Sorting 100k lazy rows materializes each row once (~100k, not 3.4M comparator re-synths),
        //    and subsequent commits while sorted hit cached `DisplayMap` in O(viewport).
        SYNTH_CALLS.store(0, AtomicOrd::Relaxed);
        h.update_state(|s, _| {
            s.sort = Some(GridSortState::new("amt", GridSortOrder::Ascend));
        });
        h.pump_frames(2, 0.016);
        let sort_synths = SYNTH_CALLS.swap(0, AtomicOrd::Relaxed);
        assert!(
            sort_synths >= 100_000 && sort_synths < 100_200,
            "100k lazy sort must materialize each row once (~100k), got {sort_synths}"
        );

        h.update_state(|s, _| {
            s.unrelated_tick += 1;
            s.widths.insert("name".into(), 240.0);
            s.selected = vec![1, 3, 5];
        });
        h.pump_frames(2, 0.016);
        let post_sort_synths = SYNTH_CALLS.swap(0, AtomicOrd::Relaxed);
        assert!(
            post_sort_synths > 0 && post_sort_synths < 80,
            "commits while 100k grid is sorted must hit cached DisplayMap (O(viewport)), got {post_sort_synths}"
        );
    }

    #[test]
    fn wide_viewport_stretches_rows_pins_right_flush_and_flex_settles_idle() {
        let rows = GridRows::from(
            (0..6)
                .map(|i| RowData {
                    id: format!("r{i}"),
                    name: format!("Node {i}"),
                    amount: (i as f64) * 10.0,
                    tier: "pro".into(),
                })
                .collect::<Vec<_>>(),
        );
        let rows_fixed = rows.clone();
        // `make_cols()` sums to 680px; inside a 1320px wide viewport, header + rows must span the
        // full viewport width and `GridPin::Right` must anchor flush against `vp.x + vp.w`.
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gwide", make_cols(), rows_fixed.clone(), |r| r.id.clone())
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .floating_filters(true)
                    .height(320.0)
                    .build(cx)
            },
            (1320.0, 420.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 0.016);
        assert!(!h.animating() && h.next_wake().is_none(), "fixed wide grid must settle to 0 FPS idle");

        let elems = h.runtime().elements();
        let vp = elems.iter().find(|e| e.key.as_deref() == Some("gwide-viewport")).unwrap().rect;
        let hdr = elems.iter().find(|e| e.key.as_deref() == Some("gwide-header")).unwrap().rect;
        let hdr_right = elems.iter().find(|e| e.key.as_deref() == Some("gwide-hdr-right")).unwrap().rect;
        let flt_right = elems.iter().find(|e| e.key.as_deref() == Some("gwide-float-right")).unwrap().rect;
        let row0 = elems.iter().find(|e| e.key.as_deref() == Some("gwide-row-r0")).unwrap().rect;
        let row0_right = elems.iter().find(|e| e.key.as_deref() == Some("gwide-r-r0-right")).unwrap().rect;

        assert!(
            (hdr[2] - vp[2]).abs() < 1.5 && (row0[2] - vp[2]).abs() < 1.5,
            "header ({:.1}) and row ({:.1}) must fill wide viewport ({:.1})",
            hdr[2],
            row0[2],
            vp[2]
        );
        let vp_right = vp[0] + vp[2];
        assert!(
            ((hdr_right[0] + hdr_right[2]) - vp_right).abs() < 1.5
                && ((flt_right[0] + flt_right[2]) - vp_right).abs() < 1.5
                && ((row0_right[0] + row0_right[2]) - vp_right).abs() < 1.5,
            "GridPin::Right header/filter/body cells must pin flush to right edge ({vp_right:.1})"
        );

        // Flex column grid with system columns must also converge cleanly in <= 3 frames to 0 FPS idle.
        let mut h_flex = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &RowData| r.id.clone()).fixed(GridPin::Left).width(90.0),
                    GridColumn::text("name", "Name", |r: &RowData| r.name.clone()).flex(1.5),
                    GridColumn::text("tier", "Tier", |r: &RowData| r.tier.clone()).flex(1.0),
                    GridColumn::text("act", "Action", |r: &RowData| r.id.clone()).fixed(GridPin::Right).width(90.0),
                ];
                VirtualDataGrid::new("gflex", cols, rows.clone(), |r| r.id.clone())
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .height(300.0)
                    .build(cx)
            },
            (1200.0, 380.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h_flex.pump_frames(3, 0.016);
        let rebuilds_settled = h_flex.runtime().stats.rebuilds;
        h_flex.pump_frames(3, 0.016);
        assert_eq!(h_flex.runtime().stats.rebuilds, rebuilds_settled, "flex grid must not loop rebuilds");
        assert!(!h_flex.animating() && h_flex.next_wake().is_none());
    }
}

mod ag_features {
    use std::rc::Rc;

    use rune::Key;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::primitives::ScrollBarVisibility;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        DataGridPart, GridColumn, GridColumnState, GridPin, GridRows, GridSortOrder, GridSortState,
        VirtualDataGrid, snapshot_column_state,
    };

    #[derive(Clone)]
    struct RowItem {
        id: String,
        name: String,
        qps: u32,
    }

    fn make_cols() -> Vec<GridColumn<RowItem>> {
        vec![
            GridColumn::text("id", "ID", |r: &RowItem| r.id.clone()).width(100.0),
            GridColumn::text("name", "Name", |r: &RowItem| r.name.clone()).width(140.0).flex(1.0).min_width(80.0).max_width(420.0),
            GridColumn::text("qps", "QPS", |r: &RowItem| r.qps.to_string()).numeric(true).width(100.0),
        ]
    }

    fn make_rows(n: usize) -> GridRows<RowItem> {
        GridRows::lazy(n, |i| RowItem {
            id: format!("r{i}"),
            name: format!("Service {i}"),
            qps: (i * 7 % 1000) as u32,
        })
    }

    #[test]
    fn flex_column_fills_remaining_viewport_width() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("gflex", make_cols(), make_rows(5), |r| r.id.clone())
                    .width(500.0)
                    .height(240.0)
                    .build(cx)
            },
            (600.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let name_w = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("gflex-hdr-cell-name"))
            .unwrap()
            .rect[2];
        // 500 - 100 (id) - 100 (qps) = 300 for the single flex column.
        assert!((name_w - 300.0).abs() < 2.0, "expected flex width ~300, got {name_w}");
    }

    #[test]
    fn column_state_json_round_trip_restores_width_hidden_pin_and_sort() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("gstate", make_cols(), make_rows(4), |r| r.id.clone())
                    .sorts([GridSortState::new("qps", GridSortOrder::Descend)])
                    .build(cx)
            },
            (560.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 1.0 / 60.0);
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let snap = snapshot_column_state(&cx, "gstate");
        assert_eq!(snap.sort, vec![GridSortState::new("qps", GridSortOrder::Descend)]);
        let json = snap.to_json().expect("serialize column state");
        let restored = GridColumnState::from_json(&json).expect("deserialize column state");
        assert_eq!(restored.sort, snap.sort);
        assert_eq!(restored.columns.len(), 3);

        // Build a new grid with the restored JSON state and verify sort + columns apply.
        let mut h2 = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let mut cols = make_cols();
                cols[0] = cols[0].clone().fixed(GridPin::Left);
                VirtualDataGrid::new("gstate2", cols, make_rows(4), |r| r.id.clone())
                    .column_state(restored.clone())
                    .build(cx)
            },
            (560.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(2, 1.0 / 60.0);
        let host2: Rc<dyn DesktopHost> = h2.host();
        let cx2 = UiCtx::new(h2.theme(), AntLocale::en_us(), h2.store(), host2);
        let snap2 = snapshot_column_state(&cx2, "gstate2");
        assert_eq!(snap2.sort, snap.sort);
        assert_eq!(snap2.columns.len(), 3);
    }

    #[test]
    fn wide_60_column_grid_virtualizes_center_columns_and_remounts_on_horizontal_scroll() {
        let mut cols: Vec<GridColumn<RowItem>> = Vec::new();
        cols.push(GridColumn::text("c0", "C0", |r: &RowItem| r.id.clone()).width(100.0).fixed(GridPin::Left));
        for i in 1..59 {
            let id = format!("c{i}");
            cols.push(
                GridColumn::text(id.clone(), format!("C{i}"), move |r: &RowItem| format!("{}:{i}", r.id))
                    .width(100.0),
            );
        }
        cols.push(GridColumn::text("c59", "C59", |r: &RowItem| r.qps.to_string()).width(100.0).fixed(GridPin::Right));

        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gwide", cols.clone(), make_rows(5), |r| r.id.clone())
                    .virtual_columns(true)
                    .width(600.0)
                    .height(240.0)
                    .build(cx)
            },
            (640.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let count_center_cells = |h: &RuneTestHarness<()>| -> usize {
            h.elements()
                .into_iter()
                .filter(|e| {
                    !e.exiting
                        && e.key.as_deref().is_some_and(|k| {
                            k.starts_with("gwide-c-r0-c")
                                && !k.ends_with("-c0")
                                && !k.ends_with("-c59")
                        })
                })
                .count()
        };
        let initial_mounted = count_center_cells(&h);
        assert!(
            initial_mounted > 0 && initial_mounted < 30,
            "60-col grid must virtualize center columns, mounted={initial_mounted}"
        );
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gwide-c-r0-c0")));
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gwide-c-r0-c59")));

        // Horizontally scroll far right so column window shifts to mid columns.
        h.update_state(|_, tx| {
            tx.scroll_to_instant_f64("gwide-h-viewport", 3000.0, 0.0);
        });
        for _ in 0..4 {
            h.step(1.0 / 60.0);
        }
        let after_scroll = count_center_cells(&h);
        assert!(after_scroll > 0 && after_scroll < 30, "after horizontal scroll mounted={after_scroll}");
        assert!(
            h.elements().iter().any(|e| e.key.as_deref() == Some("gwide-c-r0-c30")),
            "scrolling to x=3000 must mount mid columns around c30"
        );
    }

    #[test]
    fn loading_overlay_keeps_grid_mounted_and_part_modifiers_apply() {
        #[derive(Default)]
        struct St {
            loading: bool,
        }
        let mut h = RuneTestHarness::with_config(
            St::default(),
            |s, cx| {
                VirtualDataGrid::new("gload", make_cols(), make_rows(200), |r| r.id.clone())
                    .loading(s.loading)
                    .map_root(|el, t| el.fill(t.primary.bg))
                    .map_part(DataGridPart::Header, |el, t| el.opacity(0.98).fill(t.color_fill_alter))
                    .build(cx)
            },
            (520.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("gload-loading-overlay")));
        h.state_mut().loading = true;
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("gload-loading-overlay")));
        assert!(
            h.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("gload-row-r0"))),
            "loading overlay must keep underlying rows mounted"
        );
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn virtual_grid_dual_scrollbar_drag_has_zero_rebuilds_and_escape_rollback() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &RowItem| r.id.clone()).width(100.0).fixed(GridPin::Left),
                    GridColumn::text("name", "Name", |r: &RowItem| r.name.clone()).width(240.0),
                    GridColumn::text("qps", "QPS", |r: &RowItem| r.qps.to_string()).width(180.0),
                ];
                VirtualDataGrid::new("gsb", cols, make_rows(100_000), |r| r.id.clone())
                    .width(420.0)
                    .height(240.0)
                    .row_height(28.0)
                    .show_scroll_bar(ScrollBarVisibility::Always)
                    .build(cx)
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);

        let thumb = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("gsb/v-scrollbar-thumb"))
            .expect("vertical scrollbar thumb must exist");
        assert!(thumb.rect[3] >= 20.0 && thumb.rect[3] < 240.0, "thumb rect={:?}", thumb.rect);

        let rebuilds0 = h.runtime().stats.rebuilds;
        let remounts0 = h.runtime().stats.remounts;
        let (tx, ty) = (thumb.rect[0] + thumb.rect[2] * 0.5, thumb.rect[1] + thumb.rect[3] * 0.5);
        h.runtime_mut().pointer_move(tx, ty);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(tx, ty);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(tx, ty + 60.0);
        for _ in 0..3 {
            h.step(1.0 / 60.0);
        }
        assert_eq!(
            h.runtime().stats.rebuilds, rebuilds0,
            "scrollbar thumb scrub must not rebuild the app view"
        );
        assert!(
            h.runtime().stats.remounts > remounts0,
            "scrollbar thumb scrub must remount virtual rows via CommitKind::Remount"
        );
        let pos = h
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("gsb-row-r0"))
            .map(|e| e.rect[1]);
        assert!(pos.is_none() || pos.is_some_and(|y| y < 100.0), "scrolling thumb down must move row 0 off the top");

        // Escape must roll back to the original scroll position without preserving moved offset.
        h.press_key(Key::Escape);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(tx, ty + 60.0);
        for _ in 0..4 {
            h.step(1.0 / 60.0);
        }
        let after_esc = h
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("gsb-row-r0"))
            .map(|e| e.rect[1]);
        assert!(after_esc.is_some(), "Escape rollback must restore row 0 into view");
        assert_eq!(
            h.runtime().stats.rebuilds, rebuilds0,
            "scrollbar drag + Escape rollback must keep 0 view rebuilds"
        );
    }
}

mod column_groups_and_sort {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods, PhysicalInput};

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridColumn, GridColumnGroup, GridRows, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Item {
        id: String,
        region: String,
        latency: f64,
        qps: f64,
    }

    fn make_items() -> Vec<Item> {
        vec![
            Item { id: "a".into(), region: "East".into(), latency: 80.0, qps: 10.0 },
            Item { id: "b".into(), region: "West".into(), latency: 180.0, qps: 20.0 },
            Item { id: "c".into(), region: "East".into(), latency: 150.0, qps: 30.0 },
            Item { id: "d".into(), region: "North".into(), latency: 40.0, qps: 40.0 },
            Item { id: "e".into(), region: "West".into(), latency: 220.0, qps: 50.0 },
            Item { id: "f".into(), region: "East".into(), latency: 110.0, qps: 60.0 },
        ]
    }

    fn base_cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(70.0),
            GridColumn::text("region", "Region", |r: &Item| r.region.clone())
                .width(90.0)
                .sorter(|a, b| a.region.cmp(&b.region)),
            GridColumn::text("latency", "Latency", |r: &Item| format!("{:.0}", r.latency))
                .width(90.0)
                .numeric(true)
                .sorter(|a, b| a.latency.total_cmp(&b.latency)),
            GridColumn::text("qps", "QPS", |r: &Item| format!("{:.0}", r.qps))
                .width(80.0)
                .numeric(true)
                .sorter(|a, b| a.qps.total_cmp(&b.qps)),
        ]
    }

    fn row_order(h: &RuneTestHarness<impl Sized>, grid: &str) -> Vec<String> {
        let prefix = format!("{grid}-row-");
        let mut rows: Vec<(f32, String)> = h
            .elements()
            .into_iter()
            .filter_map(|e| {
                let k = e.key?;
                if k.starts_with(&prefix) {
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
    fn nested_column_groups_span_widths_and_render_rows() {
        let groups = vec![GridColumnGroup::new("perf", "Performance")
            .columns(["latency"])
            .child(GridColumnGroup::new("traffic", "Traffic").column("qps"))];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g2grp", base_cols(), GridRows::from(make_items()), |r| r.id.clone())
                    .column_groups(groups.clone())
                    .width(420.0)
                    .height(240.0)
                    .build(cx)
            },
            (460.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let els = h.elements();
        let perf = els.iter().find(|e| e.key.as_deref() == Some("g2grp-grp-perf")).unwrap();
        let traffic = els.iter().find(|e| e.key.as_deref() == Some("g2grp-grp-traffic")).unwrap();
        assert!((perf.rect[2] - 170.0).abs() < 1.5, "perf span width {}", perf.rect[2]);
        assert!((traffic.rect[2] - 80.0).abs() < 1.5, "traffic span width {}", traffic.rect[2]);
        assert!(perf.rect[1] < traffic.rect[1], "root group header row above child row");
        assert!(els.iter().any(|e| e.key.as_deref() == Some("g2grp-hdr-cell-qps")));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn system_columns_checkbox_tristate_shift_range_and_row_numbers() {
        #[derive(Default)]
        struct St {
            selected: Rc<RefCell<Vec<usize>>>,
        }
        let selected = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            St { selected: Rc::clone(&selected) },
            |_, cx| {
                VirtualDataGrid::new("g2sys", base_cols(), GridRows::from(make_items()), |r| r.id.clone())
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .is_row_disabled(|_: &Item, i| i == 2)
                    .on_selection_change::<St>(|s, sel, _| *s.selected.borrow_mut() = sel.selected_indices.clone())
                    .width(520.0)
                    .height(280.0)
                    .build(cx)
            },
            (560.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let els = h.elements();
        assert!(els.iter().any(|e| e.key.as_deref() == Some("g2sys-hdr-sys")));
        assert!(els.iter().any(|e| e.key.as_deref() == Some("g2sys-rn-a")));

        // Clicking row 0 leaves header checkbox Indeterminate.
        h.click_key("g2sys-c-a-region");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*selected.borrow(), vec![0]);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g2sys-select-all-cb-mixed")));

        // Clicking header select-all selects every non-disabled row (row 2 skipped).
        h.click_key("g2sys-select-all-cb");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*selected.borrow(), vec![0, 1, 3, 4, 5]);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g2sys-select-all-cb-check")));

        // Clicking again clears everything.
        h.click_key("g2sys-select-all-cb");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(selected.borrow().is_empty());
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("g2sys-select-all-cb-check")));

        // Shift-click checkbox range from row 0 to row 3 skips disabled row 2.
        h.click_key("g2sys-cb-0");
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
        h.click_key("g2sys-cb-3");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*selected.borrow(), vec![0, 1, 3]);
    }

    #[test]
    fn row_drag_handle_reorders_flat_rows_and_escape_cancels() {
        #[derive(Default)]
        struct St {
            rows: Vec<Item>,
            order: Rc<RefCell<Option<Vec<usize>>>>,
        }
        let order = Rc::new(RefCell::new(None));
        let mut h = RuneTestHarness::with_config(
            St { rows: make_items(), order: Rc::clone(&order) },
            |s, cx| {
                VirtualDataGrid::new("g2dnd", base_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .draggable_rows(true)
                    .row_height(30.0)
                    .width(480.0)
                    .height(260.0)
                    .on_row_reorder::<St>(|st, idx, _| *st.order.borrow_mut() = Some(idx.to_vec()))
                    .build(cx)
            },
            (520.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let els = h.elements();
        let handle = els.iter().find(|e| e.key.as_deref() == Some("g2dnd-drag-0")).unwrap().rect;
        let target = els.iter().find(|e| e.key.as_deref() == Some("g2dnd-row-c")).unwrap().rect;
        let start = (handle[0] + handle[2] * 0.5, handle[1] + handle[3] * 0.5);
        let end = (target[0] + target[2] * 0.5, target[1] + target[3] * 0.5);

        // Escape cancels the drag without invoking reorder callback.
        h.runtime_mut().pointer_move(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(start.0, start.1 + 30.0);
        h.step(1.0 / 60.0);
        h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(start.0, start.1 + 30.0);
        for _ in 0..4 { h.step(1.0 / 60.0); }
        assert!(order.borrow().is_none(), "Escape must cancel row drag without callback");

        // Complete drag to row "c" reorders rows and calls callback.
        h.runtime_mut().pointer_move(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(start.0, start.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(start.0, start.1 + (end.1 - start.1) * t);
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(end.0, end.1);
        for _ in 0..6 { h.step(1.0 / 60.0); }
        let got = order.borrow().clone().expect("row reorder callback fired");
        assert_eq!(got.len(), 6);
        assert_ne!(got, vec![0, 1, 2, 3, 4, 5], "row must move after drag");
        assert_eq!(got.iter().copied().collect::<std::collections::BTreeSet<_>>().len(), 6);
    }

    #[test]
    fn shift_click_headers_apply_priority_badges_and_composite_sort() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g2ms", base_cols(), GridRows::from(make_items()), |r| r.id.clone())
                    .width(480.0)
                    .height(280.0)
                    .build(cx)
            },
            (520.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g2ms-hdr-content-region");
        h.pump_frames(2, 1.0 / 60.0);
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
        h.click_key("g2ms-hdr-content-latency");
        h.click_key("g2ms-hdr-content-latency");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 1.0 / 60.0);

        let els = h.elements();
        let p1 = els.iter().find(|e| e.key.as_deref() == Some("g2ms-sort-prio-region")).and_then(|e| e.text.clone());
        let p2 = els.iter().find(|e| e.key.as_deref() == Some("g2ms-sort-prio-latency")).and_then(|e| e.text.clone());
        assert_eq!(p1.as_deref(), Some("1"));
        assert_eq!(p2.as_deref(), Some("2"));
        // East rows sorted latencies descending: c(150), f(110), a(80); then North d; then West e(220), b(180).
        let order = row_order(&h, "g2ms");
        let prefix = order.iter().take_while(|id| **id == "c" || **id == "f" || **id == "a").count();
        assert_eq!(prefix, 3, "first region group must be East: {order:?}");
        assert_eq!(&order[..3], &["c", "f", "a"], "order={order:?}");
        assert_eq!(&order[3..6], &["d", "e", "b"], "order={order:?}");
    }

    #[test]
    fn floating_filter_quick_filter_zero_match_and_clear_restores_rows() {
        #[derive(Default)]
        struct St {
            query: String,
        }
        let mut h = RuneTestHarness::with_config(
            St::default(),
            |s, cx| {
                VirtualDataGrid::new("g2flt", base_cols(), GridRows::from(make_items()), |r| r.id.clone())
                    .floating_filters(true)
                    .quick_filter(s.query.clone())
                    .width(520.0)
                    .height(300.0)
                    .build(cx)
            },
            (560.0, 380.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g2flt").len(), 6);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g2flt-ff-input-latency")));

        h.click_key("g2flt-ff-input-latency");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text(">120");
        h.pump_frames(3, 1.0 / 60.0);
        let filtered = row_order(&h, "g2flt");
        assert_eq!(filtered.len(), 3, "latency > 120 keeps b,c,e; got {filtered:?}");
        assert!(filtered.contains(&"b".to_string()) && filtered.contains(&"c".to_string()) && filtered.contains(&"e".to_string()));

        h.update_state(|s, _| s.query = "__none__".into());
        h.pump_frames(3, 1.0 / 60.0);
        let zh = AntLocale::en_us();
        let dl = zh.ext::<crate::locale::DesktopLocale>().data_grid.clone();
        let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts.iter().any(|t| t == &dl.no_matching_rows), "missing no-matching state: {texts:?}");
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g2flt-clear-filters-btn")));

        h.click_key("g2flt-clear-filters-btn");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g2flt").len(), 6, "clearing filters restores full dataset");
        let input_text = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g2flt-ff-input-latency"))
            .and_then(|e| e.text);
        assert!(input_text.as_deref().is_none_or(|t| t.is_empty()), "floating filter cleared: {input_text:?}");
    }

    #[test]
    fn set_filter_and_multi_condition_filters_work() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let mut cols = base_cols();
                cols[1] = cols[1].clone().filters([crate::data_grid::GridFilterOption::new("East", "East")]);
                VirtualDataGrid::new("g2set", cols, GridRows::from(make_items()), |r| r.id.clone())
                    .width(520.0)
                    .height(300.0)
                    .build(cx)
            },
            (560.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let filter_btn = h.elements().into_iter().find(|e| e.key.as_deref() == Some("g2set-col-menu-trig-region")).unwrap();
        let (fx, fy) = (filter_btn.rect[0] + 6.0, filter_btn.rect[1] + 6.0);
        h.click_at(fx, fy);
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g2set-col-menu-region/menu")));
        h.click_key("g2set-col-menu-region/d0/flt-East");
        h.pump_frames(3, 1.0 / 60.0);
        let order = row_order(&h, "g2set");
        assert_eq!(order.len(), 3, "set filter East keeps a,c,f: {order:?}");
        assert!(order.iter().all(|id| ["a", "c", "f"].contains(&id.as_str())));
    }
}

mod pinned_groups_and_budget {
    use std::time::Instant;

    use antd_primitives::testing::{assertions, run_matrix, RuneTestHarness};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridColumn, GridColumnGroup, GridGroupConfig, GridPin,
        GridPinnedRow, GridRows, GridVisualCell, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        group: String,
        qps: u32,
        latency: u32,
    }

    fn rows(n: usize) -> GridRows<Row> {
        let make = GridRows::lazy(n, |i| Row {
            id: format!("r{i}"),
            group: ["A", "B", "C"][i % 3].to_owned(),
            qps: ((i * 31) % 900) as u32,
            latency: ((i * 13) % 150) as u32,
        });
        make.with_key_fn(|i, out| {
            use std::fmt::Write;
            let _ = write!(out, "r{i}");
        })
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0).fixed(GridPin::Left),
            GridColumn::text("group", "Group", |r: &Row| r.group.clone()).width(90.0),
            GridColumn::text("qps", "QPS", |r: &Row| r.qps.to_string())
                .numeric(true)
                .width(110.0)
                .editor(crate::data_grid::GridCellEditorKind::Number)
                .visual(GridVisualCell::Progress { max: 900.0, color: rune::Color::srgb(0x52C41A) }),
            GridColumn::text("latency", "Latency", |r: &Row| r.latency.to_string())
                .numeric(true)
                .width(110.0)
                .visual(GridVisualCell::DataBar { max: 150.0, color: rune::Color::srgb(0x1677FF) }),
        ]
    }

    #[test]
    fn ag_grid_features_pass_eight_way_theme_density_locale_matrix() {
        run_matrix(
            (640.0, 420.0),
            || (),
            |_, cx| {
                let grid = VirtualDataGrid::new("agm", cols(), rows(24), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("core", "Core").columns(["id", "group"]),
                        GridColumnGroup::new("metrics", "Metrics").columns(["qps", "latency"]),
                    ])
                    .floating_filters(true)
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .cell_selection(true)
                    .pinned_bottom_rows([
                        GridPinnedRow::new().cell("id", "TOTAL").cell("qps", "1000"),
                    ])
                    .group_by(GridGroupConfig::new(["group"]));
                grid.height(260.0).build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assertions::assert_no_sticky_mouse_focus(h.runtime());
                assert!(h.next_wake().is_none(), "{}: expected 0-FPS idle", case.id());
                let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
                assert!(keys.iter().any(|k| k == "agm-grp-core"), "{}: grouped header", case.id());
                assert!(keys.iter().any(|k| k == "agm-grp-metrics"));
                assert!(keys.iter().any(|k| k == "agm-select-all-cb"));
                assert!(keys.iter().any(|k| k == "agm-prow-0"));
                assert!(keys.iter().any(|k| k == "agm-columns-btn"));
                // Locale-specific button label should be resolved from the active matrix locale.
                let label = h
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("agm-columns-btn"))
                    .and_then(|e| e.label.or(e.text))
                    .unwrap_or_default();
                let expect_zh = matches!(case.locale, antd_primitives::testing::MatrixLocale::ZhCn);
                let dl = if expect_zh {
                    AntLocale::zh_cn().ext::<crate::locale::DesktopLocale>().data_grid.clone()
                } else {
                    AntLocale::en_us().ext::<crate::locale::DesktopLocale>().data_grid.clone()
                };
                assert!(
                    label.is_empty() || label.contains(&dl.columns_panel_button) || dl.columns_panel_button.is_empty(),
                    "{}: localized columns label, got {label:?} expected {:?}",
                    case.id(),
                    dl.columns_panel_button
                );
            },
        );
    }

    #[test]
    fn pinned_crossing_column_groups_render_unique_keys() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0).fixed(GridPin::Left),
                    GridColumn::text("group", "Group", |r: &Row| r.group.clone()).width(90.0),
                    GridColumn::text("qps", "QPS", |r: &Row| r.qps.to_string()).width(110.0),
                    GridColumn::text("latency", "Latency", |r: &Row| r.latency.to_string())
                        .width(110.0)
                        .fixed(GridPin::Right),
                ];
                VirtualDataGrid::new("g6pin", cols, rows(8), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("core", "Core").columns(["id", "group"]),
                        GridColumnGroup::new("metrics", "Metrics").columns(["qps", "latency"]),
                    ])
                    .width(360.0)
                    .height(220.0)
                    .build(cx)
            },
            (420.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(keys.iter().any(|k| k == "g6pin-grp-core-left"), "keys={keys:?}");
        assert!(keys.iter().any(|k| k == "g6pin-grp-metrics-right"), "keys={keys:?}");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn hundred_thousand_row_ag_grid_stays_within_frame_budget_with_zero_rebuilds() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let c = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(90.0).fixed(GridPin::Left),
                    GridColumn::text("group", "Group", |r: &Row| r.group.clone())
                        .width(100.0)
                        .sorter(|a, b| a.group.cmp(&b.group)),
                    GridColumn::text("qps", "QPS", |r: &Row| r.qps.to_string())
                        .numeric(true)
                        .width(120.0)
                        .visual(GridVisualCell::DataBar { max: 900.0, color: rune::Color::srgb(0x1677FF) }),
                    GridColumn::text("latency", "Latency", |r: &Row| r.latency.to_string())
                        .numeric(true)
                        .width(120.0)
                        .visual(GridVisualCell::HeatColor {
                            min: 0.0,
                            max: 150.0,
                            low: rune::Color::srgb(0xD6E4FF),
                            high: rune::Color::srgb(0xFF7876),
                        }),
                ];
                VirtualDataGrid::new("agperf", c, rows(100_000), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("identity", "Identity").columns(["id", "group"]),
                        GridColumnGroup::new("telemetry", "Telemetry").columns(["qps", "latency"]),
                    ])
                    .floating_filters(true)
                    .show_checkbox_col(true)
                    .show_row_numbers(true)
                    .cell_selection(true)
                    .width(460.0)
                    .height(300.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (500.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);
        h.settle_all();
        let mounted = h
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("agperf-row-")))
            .count();
        assert!(mounted > 0 && mounted < 60, "100k grid mounted rows={mounted}");
        let vp = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("agperf-viewport"))
            .unwrap()
            .rect;
        let (cx, cy) = (vp[0] + vp[2] * 0.5, vp[1] + vp[3] * 0.5);
        // Warm up hover/wheel routing once (first frame may commit hover chrome), then sample steady state.
        h.runtime_mut().pointer_move(cx, cy);
        h.step(1.0 / 60.0);
        for _ in 0..8 {
            h.runtime_mut().wheel(cx, cy, -220.0);
            h.step(1.0 / 60.0);
        }
        h.settle_all();
        let rebuilds0 = h.runtime().stats.rebuilds;
        let remounts0 = h.runtime().stats.remounts;
        let budget_ms: f64 = std::env::var("RUNE_COMMIT_BUDGET_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(16.0);
        let frames = 40;
        let start = Instant::now();
        let mut rebuild_at = Vec::new();
        let mut last_r = rebuilds0;
        for i in 0..frames {
            h.runtime_mut().wheel(cx, cy, -260.0);
            h.step(1.0 / 60.0);
            if h.runtime().stats.rebuilds != last_r {
                rebuild_at.push((i, h.runtime().stats.rebuilds - last_r));
                last_r = h.runtime().stats.rebuilds;
            }
        }
        h.settle_all();
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let per_frame = elapsed_ms / frames as f64;
        assert!(
            per_frame < budget_ms,
            "100k AG grid scroll budget exceeded: {per_frame:.2} ms/frame > {budget_ms:.2} ms"
        );
        assert!(
            rebuild_at.len() <= 1 && rebuild_at.iter().all(|(i, _)| *i == 0),
            "100k AG grid scroll must not rebuild the tree after hover settle (events at {rebuild_at:?})"
        );
        assert!(
            h.runtime().stats.remounts > remounts0,
            "virtual rows should remount via CommitKind::Remount"
        );
        h.settle_all();
        for _ in 0..120 {
            if h.next_wake().is_none() {
                break;
            }
            let _ = h.step(1.0 / 60.0);
        }
        assert!(h.next_wake().is_none(), "100k grid must settle to 0-FPS idle");
        assertions::assert_no_duplicate_keys(h.runtime());
    }
}

mod flash_and_sticky_headers {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridColumn, GridColumnGroup, GridRows, GridStoreState, VirtualDataGrid,
    };

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect;
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect
    }

    fn drag_pointer<S: 'static>(
        h: &mut RuneTestHarness<S>,
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
    ) {
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            h.runtime_mut().pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        for _ in 0..3 {
            h.step(1.0 / 60.0);
        }
    }

    #[derive(Clone)]
    struct FRow {
        id: String,
        qty: f64,
        secret: f64,
    }

    struct FSt {
        rows: Vec<FRow>,
    }

    #[test]
    fn external_row_data_change_auto_flashes_and_respects_per_column_toggle() {
        let mut h = RuneTestHarness::with_config(
            FSt {
                rows: vec![
                    FRow { id: "r0".into(), qty: 10.0, secret: 1.0 },
                    FRow { id: "r1".into(), qty: 20.0, secret: 2.0 },
                ],
            },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &FRow| r.id.clone()).width(60.0),
                    GridColumn::text("qty", "Qty", |r: &FRow| format!("{:.0}", r.qty))
                        .width(90.0)
                        .numeric(true),
                    GridColumn::text("secret", "Secret", |r: &FRow| format!("{:.0}", r.secret))
                        .width(90.0)
                        .numeric(true)
                        .enable_cell_change_flash(false),
                ];
                VirtualDataGrid::new("g7f", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .row_height(30.0)
                    .width(300.0)
                    .height(160.0)
                    .build(cx)
            },
            (360.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(
            h.elements().iter().all(|e| !e.key.as_deref().is_some_and(|k| k.contains("-flash-"))),
            "initial seeding must not flash"
        );

        h.state_mut().rows[0].qty = 77.0;
        h.state_mut().rows[0].secret = 88.0;
        h.pump_frames(1, 1.0 / 60.0);
        let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(
            keys.iter().any(|k| k.starts_with("g7f-c-r0-qty-flash-")),
            "external data update must auto-flash changed cell: {keys:?}"
        );
        assert!(
            !keys.iter().any(|k| k.starts_with("g7f-c-r0-secret-flash-")),
            "enable_cell_change_flash(false) column must not flash: {keys:?}"
        );

        h.pump_frames(40, 1.0 / 30.0);
        assert!(h.next_wake().is_none(), "auto flash must settle to 0-FPS idle");
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct RRow {
        id: String,
        a: String,
        b: String,
    }

    #[derive(Default)]
    struct RSt {
        rows: Vec<RRow>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
    }

    #[test]
    fn range_selection_fill_handle_sits_on_range_bottom_right_with_outline() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let rows: Vec<RRow> = (0..8)
            .map(|i| RRow {
                id: format!("r{i}"),
                a: format!("A{i}"),
                b: format!("{}", (i + 1) * 10),
            })
            .collect();
        let mut h = RuneTestHarness::with_config(
            RSt { rows, changes: Rc::clone(&changes) },
            move |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &RRow| r.id.clone()).width(60.0),
                    GridColumn::text("a", "A", |r: &RRow| r.a.clone()).width(100.0),
                    GridColumn::text("b", "B", |r: &RRow| r.b.clone()).width(100.0),
                ];
                VirtualDataGrid::new("g7r", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(300.0)
                    .height(240.0)
                    .on_cell_change::<RSt>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(r) = st.rows.get_mut(orig) {
                            match col {
                                "a" => r.a = val.to_owned(),
                                "b" => r.b = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (360.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g7r-c-r0-a");
        h.pump_frames(1, 1.0 / 60.0);
        let from = center_of(&h, "g7r-c-r0-a");
        let to = center_of(&h, "g7r-c-r2-b");
        drag_pointer(&mut h, from, to, 6);
        let st = {
            let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
            let cx = antd_primitives::context::UiCtx::new(
                h.theme(),
                AntLocale::en_us(),
                h.store(),
                host,
            );
            cx.store().get::<GridStoreState>(cx.scope(), "g7r").expect("grid state")
        };
        assert_eq!(st.active_cell, Some((2, 2)));
        assert!(changes.borrow().is_empty(), "selection drag must not edit cells");
        let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(
            keys.iter().any(|k| k == "g7r-fill-handle-r2-b"),
            "fill handle must live on range bottom-right cell: {keys:?}"
        );
        assert!(
            !keys.iter().any(|k| k == "g7r-fill-handle-r0-a"),
            "old top-left handle must not remain: {keys:?}"
        );
        assert!(
            keys.iter().any(|k| k == "g7r-c-r0-a-range-outline")
                && keys.iter().any(|k| k == "g7r-c-r2-b-range-outline"),
            "range cells should render selection outline overlay: {keys:?}"
        );
        let cell = rect_of(&h, "g7r-c-r2-b");
        let handle = rect_of(&h, "g7r-fill-handle-r2-b");
        let (cx_h, cy_h) = (handle[0] + handle[2] * 0.5, handle[1] + handle[3] * 0.5);
        assert!(cx_h > cell[0] + cell[2] * 0.5 && cy_h > cell[1] + cell[3] * 0.5,
            "fill handle must pin bottom-right to cell: handle={handle:?} cell={cell:?}");

        // Double-clicking the fill handle auto-fills the source pattern down to the last row.
        h.click_key("g7r-fill-handle-r2-b");
        h.click_key("g7r-fill-handle-r2-b");
        h.pump_frames(2, 1.0 / 60.0);
        let filled = changes.borrow().clone();
        assert_eq!(filled.len(), 10, "3x2 source fills rows 3..7: {filled:?}");
        assert_eq!(filled[0], (3, "a".into(), "A0".into()));
        assert_eq!(filled[1], (3, "b".into(), "10".into()));
        assert_eq!(filled[9], (7, "b".into(), "20".into()));
        let st = {
            let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
            let cx = antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
            cx.store().get::<GridStoreState>(cx.scope(), "g7r").expect("grid state")
        };
        assert_eq!(st.cell_range, Some(((0, 1), (7, 2))));
        assert_eq!(st.active_cell, Some((7, 2)));
    }

    #[derive(Clone)]
    struct GRow {
        id: String,
        a: String,
        b: String,
        c: String,
        d: String,
    }

    #[test]
    fn center_group_header_label_sticks_while_horizontally_scrolling() {
        let rows: Vec<GRow> = (0..4)
            .map(|i| GRow {
                id: format!("r{i}"),
                a: format!("A{i}"),
                b: format!("B{i}"),
                c: format!("C{i}"),
                d: format!("D{i}"),
            })
            .collect();
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("a", "A", |r: &GRow| r.a.clone()).width(140.0),
                    GridColumn::text("b", "B", |r: &GRow| r.b.clone()).width(140.0),
                    GridColumn::text("c", "C", |r: &GRow| r.c.clone()).width(140.0),
                    GridColumn::text("d", "D", |r: &GRow| r.d.clone()).width(140.0),
                ];
                VirtualDataGrid::new("g7g", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("wide", "Wide Group").columns(["a", "b", "c", "d"]),
                    ])
                    .show_row_numbers(true)
                    .row_height(30.0)
                    .width(320.0)
                    .height(180.0)
                    .build(cx)
            },
            (380.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let vp = rect_of(&h, "g7g-viewport");
        let cell_before = rect_of(&h, "g7g-grp-wide");
        let label_before = rect_of(&h, "g7g-grp-label-wide-center");
        assert!(label_before[0] > vp[0] + 70.0, "initial centered label: {label_before:?}");

        h.update_state(|_, tx| tx.scroll_to_x("g7g-h-viewport", 300.0));
        h.pump_frames(3, 1.0 / 60.0);
        let cell_after = rect_of(&h, "g7g-grp-wide");
        let label_after = rect_of(&h, "g7g-grp-label-wide-center");
        assert!(cell_after[0] < cell_before[0] - 100.0, "group cell must scroll");
        // 46px row-number gutter + 8px horizontal padding.
        let expected_x = vp[0] + 46.0 + 8.0;
        assert!(
            (label_after[0] - expected_x).abs() < 3.0,
            "center group label should stick at left gutter: label_before={label_before:?} label_after={label_after:?} cell_before={cell_before:?} cell_after={cell_after:?} vp={vp:?} expected_x={expected_x}"
        );
        assert!(
            label_after[0] < label_before[0],
            "scrolling must move the sticky label left until pinned"
        );
    }

    #[test]
    fn perf_refactor_scroll_shadows_sparklines_idle_and_interactions() {
        #[derive(Clone)]
        struct PRow {
            id: String,
            name: String,
            bars: String,
            line: String,
            extra: String,
        }
        let rows: Vec<PRow> = (0..60)
            .map(|i| PRow {
                id: format!("r{i}"),
                name: format!("Item {i}"),
                bars: "4,9,6,12,8,15".into(),
                line: "10,12,8,14,18,16".into(),
                extra: format!("Extra {i}"),
            })
            .collect();
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &PRow| r.id.clone())
                        .width(70.0)
                        .fixed(crate::data_grid::GridPin::Left),
                    GridColumn::text("name", "Name", |r: &PRow| r.name.clone())
                        .width(120.0),
                    GridColumn::text("bars", "Bars", |r: &PRow| r.bars.clone())
                        .width(120.0)
                        .visual(crate::data_grid::GridVisualCell::Sparkline { color: rune::Color::srgb(0x1677FF) }),
                    GridColumn::text("line", "Line", |r: &PRow| r.line.clone())
                        .width(120.0)
                        .visual(crate::data_grid::GridVisualCell::SparklineLine { color: rune::Color::srgb(0x52C41A) }),
                    GridColumn::text("extra", "Extra", |r: &PRow| r.extra.clone()).width(180.0),
                    GridColumn::text("act", "Action", |r: &PRow| format!("A-{}", r.id))
                        .width(80.0)
                        .fixed(crate::data_grid::GridPin::Right),
                ];
                VirtualDataGrid::new("gperf", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .pinned_bottom_rows([crate::data_grid::GridPinnedRow::new().cell("id", "TOT")])
                    .row_height(28.0)
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            (460.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.enable_key_warnings();
        h.pump_frames(4, 1.0 / 60.0);
        h.assert_no_duplicate_keys();

        // 1) Externalized header / viewport / pinned-bottom alignment & initial shadow opacities.
        let hdr = rect_of(&h, "gperf-header-stack");
        let vp = rect_of(&h, "gperf-viewport");
        let prow = rect_of(&h, "gperf-prow-0");
        assert!((hdr[1] + hdr[3] - vp[1]).abs() < 1.5, "header flush above viewport: hdr={hdr:?} vp={vp:?}");
        assert!((prow[1] - (vp[1] + vp[3])).abs() < 1.5, "pinned bottom flush beneath viewport: prow={prow:?} vp={vp:?}");
        assert!(h.presented("gperf-pin-shadow-top").unwrap().1 < 0.05);
        assert!(h.presented("gperf-pin-shadow-left").unwrap().1 < 0.05);
        assert!(h.presented("gperf-pin-shadow-right").unwrap().1 > 0.95);

        // 2) Shape-based sparkline bar & line nodes mounted cleanly.
        assert!(h.find("gperf-c-r0-bars-sparkline").is_some(), "sparkline bars key missing");
        assert!(h.find("gperf-c-r0-line-sparkline-line").is_some(), "sparkline line key missing");

        // 3) Cell click -> zero sticky mouse focus; range drag + Escape cancel restores prior range.
        let read_state = |harness: &RuneTestHarness<()>| {
            let host: Rc<dyn antd_primitives::host::DesktopHost> = harness.host();
            let cx = antd_primitives::context::UiCtx::new(
                harness.theme(),
                AntLocale::en_us(),
                harness.store(),
                host,
            );
            cx.store().get::<GridStoreState>(cx.scope(), "gperf").expect("grid state")
        };
        h.click_key("gperf-c-r0-name");
        // Clicking a grid cell intentionally focuses the grid frame for keyboard navigation
        // (`Arrow`/`Ctrl+C`/`F2`), while `.keyboard_focus_only()` suppresses any mouse focus ring.
        assert_eq!(h.runtime().presented_focus_key().as_deref(), Some("gperf-frame"));
        let visible_rings: Vec<String> = h
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.focus_visible)
            .map(|e| format!("{:?}", e.key))
            .collect();
        assert!(visible_rings.is_empty(), "sticky mouse focus rings: {visible_rings:?}");
        assert_eq!(read_state(&h).cell_range, Some(((0, 1), (0, 1))));

        let from = center_of(&h, "gperf-c-r0-name");
        let to = center_of(&h, "gperf-c-r2-bars");
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(to.0, to.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().key(rune::Key::Escape.into());
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(to.0, to.1);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(read_state(&h).cell_range, Some(((0, 1), (0, 1))), "Escape must cancel drag selection");

        // 4) Delegated right-click context menu opens on cell.
        h.right_click_key("gperf-c-r1-name");
        h.pump_frames(2, 1.0 / 60.0);
        let ctx_menu = read_state(&h).open_context_menu.clone();
        assert!(
            matches!(ctx_menu, Some((1, 1, ref cid, _, _)) if cid == "name"),
            "delegated context menu should target (1, name), got {ctx_menu:?}"
        );
        h.runtime_mut().key(rune::Key::Escape.into());
        h.pump_frames(2, 1.0 / 60.0);

        // 5) Double-click enters inline edit mode on editable cell.
        let (ex, ey) = center_of(&h, "gperf-c-r0-name");
        h.runtime_mut().pointer_move(ex, ey); h.step(0.016);
        h.runtime_mut().pointer_down(ex, ey); h.step(0.016);
        h.runtime_mut().pointer_up(ex, ey); h.step(0.05);
        h.runtime_mut().pointer_down(ex, ey); h.step(0.016);
        h.runtime_mut().pointer_up(ex, ey); h.step(0.016);
        assert!(read_state(&h).editing.is_some(), "double-click must open inline cell editor");
        h.runtime_mut().key(rune::Key::Escape.into());
        h.pump_frames(2, 1.0 / 60.0);

        // 6) Wheel scroll vertically + horizontal scroll flips top/left/right shadows, then settles 0-FPS idle.
        let (vx, vy) = (vp[0] + vp[2] * 0.5, vp[1] + vp[3] * 0.5);
        for _ in 0..4 {
            h.runtime_mut().wheel(vx, vy, -120.0);
            h.step(1.0 / 60.0);
        }
        assert!(h.presented("gperf-pin-shadow-top").unwrap().1 > 0.95, "top shadow visible after vscroll");
        h.update_state(|_, tx| {
            tx.scroll_to_instant_f64("gperf-h-viewport", 500.0, 0.0);
            tx.scroll_to_instant_f64("gperf-viewport", 0.0, 120.0);
        });
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.presented("gperf-pin-shadow-left").unwrap().1 > 0.95, "left shadow visible after hscroll");
        assert!(h.presented("gperf-pin-shadow-right").unwrap().1 < 0.05, "right shadow hidden at max scroll_x");

        h.runtime_mut().pointer_leave();
        // Advance past OverlayScrollBar's 3.0s AUTO_HIDE_HOLD + 0.24s fade-out before checking idle wakes.
        h.pump_secs(3.5, 1.0 / 60.0);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert!(!h.animating(), "grid must settle to 0-FPS idle after scrolling");
        assert!(h.next_wake().is_none(), "no pending idle wakes after scrollbar fade settles");
    }
}

mod geometry_and_cache_audit {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use rune::Key;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::interact::ranges::{clamped_normalized_ranges, unique_cell_count};
    use crate::data_grid::{
        GridColumn, GridColumnGroup, GridColumnState, GridFilterCondition, GridInfiniteResponse,
        GridPinnedRow, GridRows, GridSortOrder, GridSortState, VirtualDataGrid, infinite_stats,
        snapshot_column_state,
    };

    #[derive(Clone)]
    struct Item {
        id: String,
        name: String,
        region: String,
        qty: f64,
    }

    fn rows() -> Vec<Item> {
        vec![
            Item { id: "a".into(), name: "Alpha".into(), region: "East".into(), qty: 10.0 },
            Item { id: "b".into(), name: "Beta".into(), region: "West".into(), qty: 20.0 },
            Item { id: "c".into(), name: "Carrot".into(), region: "East".into(), qty: 30.0 },
            Item { id: "d".into(), name: "Delta".into(), region: "North".into(), qty: 40.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(60.0),
            GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(120.0),
            GridColumn::text("region", "Region", |r: &Item| r.region.clone())
                .width(90.0)
                .filterable(true),
            GridColumn::text("qty", "Qty", |r: &Item| format!("{:.0}", r.qty))
                .width(80.0)
                .numeric(true)
                .numeric_value(|r, _| Some(r.qty))
                .sortable(true)
                .sorter(|a, b| a.qty.total_cmp(&b.qty)),
        ]
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect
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
    fn floating_filter_inclusive_ops_and_invalid_numeric_range() {
        let ge = GridFilterCondition::parse_floating(">=150", true);
        assert!(ge.matches("150", Some(150.0)));
        assert!(!ge.matches("149.9", Some(149.9)));
        let le = GridFilterCondition::parse_floating("<=80", true);
        assert!(le.matches("80", Some(80.0)));
        assert!(!le.matches("80.1", Some(80.1)));
        let range = GridFilterCondition::parse_floating("10..20", true);
        assert!(range.matches("10", Some(10.0)) && range.matches("20", Some(20.0)));
        assert!(!range.matches("9.9", Some(9.9)) && !range.matches("20.1", Some(20.1)));
        let open = GridFilterCondition::parse_floating("..20", true);
        assert!(open.matches("5", Some(5.0)) && open.matches("20", Some(20.0)));
        assert!(!open.matches("21", Some(21.0)));
        let bad = GridFilterCondition::parse_floating("abc..20", true);
        assert!(!bad.matches("5", Some(5.0)), "unparsable lower bound must not match everything");
        assert!(!GridFilterCondition::parse_floating("10..xyz", true).matches("15", Some(15.0)));
    }

    #[test]
    fn ranges_clamp_ignores_out_of_bounds_and_counts_huge_rects_fast() {
        let raw = vec![
            ((5, 5), (6, 6)),
            ((0, 0), (10, 10)),
            ((1, 1), (1, 1)),
        ];
        let clamped = clamped_normalized_ranges(&raw, 3, 3);
        assert_eq!(clamped, vec![((0, 0), (2, 2)), ((1, 1), (1, 1))]);
        assert_eq!(
            unique_cell_count(&[((0, 0), (1, 1)), ((1, 1), (2, 2))]),
            7,
            "overlapping 2x2 + 2x2 minus shared cell = 7"
        );
        assert_eq!(unique_cell_count(&[((0, 0), (usize::MAX, usize::MAX))]), usize::MAX);
        assert_eq!(unique_cell_count(&[]), 0);

        // Public API with huge/out-of-bounds ranges must render without hanging or panicking.
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g18r", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(380.0)
                    .height(200.0)
                    .build(cx)
            },
            (420.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let hx = antd_primitives::host::HeadlessHost::new();
        let cx = antd_primitives::context::UiCtx::new(
            h.theme(),
            AntLocale::en_us(),
            h.store(),
            Rc::new(hx),
        );
        h.update_state(|_, tx| {
            crate::data_grid::set_cell_ranges(&cx, "g18r", &[((0, 0), (usize::MAX, usize::MAX))], tx);
        });
        h.pump_frames(3, 1.0 / 60.0);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn hidden_columns_remain_in_column_state_snapshot_and_round_trip() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g18s", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .hidden_columns(["region"])
                    .row_height(28.0)
                    .width(420.0)
                    .height(180.0)
                    .build(cx)
            },
            (460.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g18s-hdr-content-region"), "hidden column not rendered");
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        let cx = antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let snap = snapshot_column_state(&cx, "g18s");
        assert_eq!(snap.columns.len(), 4, "hidden column kept in snapshot");
        let hidden_entry = snap.columns.iter().find(|c| c.id == "region").unwrap();
        assert!(hidden_entry.hidden);
        assert!(snap.columns.iter().filter(|c| c.id != "region").all(|c| !c.hidden));
        let restored = GridColumnState::from_json(&snap.to_json().unwrap()).unwrap();
        assert_eq!(restored.columns.len(), 4);
        assert!(restored.columns.iter().any(|c| c.id == "region" && c.hidden));
    }

    #[test]
    fn grouped_header_height_includes_leaf_row_for_pinned_summary_sticky_offset() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g18h", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .column_groups(vec![GridColumnGroup::new("g", "Group").columns(["region", "qty"])])
                    .floating_filters(true)
                    .pinned_top_rows([GridPinnedRow::new().cell("id", "TOP")])
                    .header_height(32.0)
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
        let stack_before = rect_of(&h, "g18h-header-stack");
        assert!(stack_before[3] >= 64.0, "group + leaf rows should stack >= 2*32: {stack_before:?}");
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g18h-viewport", 0.0, 120.0));
        h.pump_frames(3, 1.0 / 60.0);
        let stack = rect_of(&h, "g18h-header-stack");
        let prow = rect_of(&h, "g18h-prow-top-0");
        assert!(
            prow[1] >= stack[1] + stack[3] - 1.0,
            "pinned top summary must stick below the full grouped header stack: stack={stack:?} prow={prow:?}"
        );
    }

    #[test]
    fn editing_a_sorted_cell_invalidates_cached_projection_and_resorts() {
        let mut h = RuneTestHarness::with_config(
            rows(),
            |s, cx| {
                VirtualDataGrid::new("g18e", cols(), GridRows::from(s.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .sorts([GridSortState::new("qty", GridSortOrder::Descend)])
                    .row_height(28.0)
                    .width(420.0)
                    .height(220.0)
                    .on_cell_change::<Vec<Item>>(|st, orig, col, val, _| {
                        if col == "qty" && let Some(row) = st.get_mut(orig) {
                            row.qty = val.trim().parse::<f64>().unwrap_or(row.qty);
                        }
                    })
                    .build(cx)
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g18e"), ["d", "c", "b", "a"]);
        h.click_key("g18e-c-a-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g18e-edit-a-qty"));
        h.press_key(Key::Backspace);
        h.press_key(Key::Backspace);
        h.type_text("99");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(
            row_order(&h, "g18e"),
            ["a", "d", "c", "b"],
            "updated cell value must recompute sorted projection"
        );
    }

    #[test]
    fn controlled_column_widths_prop_change_does_not_reapply_same_map_after_reset() {
        let widths = HashMap::from([("name".to_owned(), 220.0_f32)]);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g18p", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .column_widths(widths.clone())
                    .row_height(28.0)
                    .width(420.0)
                    .height(180.0)
                    .build(cx)
            },
            (460.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let before = rect_of(&h, "g18p-hdr-cell-name")[2];
        assert!((before - 220.0).abs() < 2.0, "controlled width applied initially: {before}");
        assert!(has(&h, "g18p-reset-widths-btn"));
        h.click_key("g18p-reset-widths-btn");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g18p-reset-widths-btn"), "reset width action must persist");
        let after = rect_of(&h, "g18p-hdr-cell-name")[2];
        assert!(after < 160.0, "reset restores default header width, got {after}");
    }

    #[test]
    fn infinite_unknown_count_probes_blocks_and_datasource_id_invalidates_cache() {
        // Unknown row_count: block0/block1 full without last_block, block2 short infers total 25.
        let calls = Rc::new(RefCell::new(0usize));
        let calls_src = Rc::clone(&calls);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let calls = Rc::clone(&calls_src);
                VirtualDataGrid::new("g18i", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_model(10, move |req| {
                        *calls.borrow_mut() += 1;
                        let total = 25usize;
                        let start = req.start_row.min(total);
                        let end = req.end_row.min(total);
                        let rows: Vec<Item> = (start..end)
                            .map(|i| Item {
                                id: format!("r{i}"),
                                name: format!("Name-{i}"),
                                region: "East".into(),
                                qty: i as f64,
                            })
                            .collect();
                        GridInfiniteResponse::new(rows).last_block(end >= total)
                    })
                    .row_height(20.0)
                    .width(360.0)
                    .height(260.0)
                    .build(cx)
            },
            (400.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        let cx = antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let stats = infinite_stats(&cx, "g18i");
        assert_eq!(stats.total_rows, Some(25), "unknown row count discovered via trailing short block");
        assert_eq!(stats.loaded_blocks, 3, "all blocks up to the last block were probed");
        assert_eq!(stats.fetch_count, 3);
        assert_eq!(calls.borrow().clone(), 3);
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g18i-viewport", 0.0, 20.0 * 20.0));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g18i-c-i24-id").as_deref(), Some("r24"));

        // `.infinite_row_count(n)` works when called before `.infinite_row_model` and changing
        // datasource id / count invalidates cached rows.
        #[derive(Default)]
        struct IncSt {
            ds: u64,
            count: usize,
        }
        let mut h2 = RuneTestHarness::with_config(
            IncSt { ds: 0, count: 5 },
            |s, cx| {
                let ds = s.ds;
                VirtualDataGrid::new("g18j", cols(), GridRows::from(Vec::<Item>::new()), |r| r.id.clone())
                    .infinite_row_count(s.count)
                    .infinite_row_model(10, move |req| {
                        let rows: Vec<Item> = (req.start_row..req.end_row)
                            .map(|i| Item {
                                id: format!("v{ds}-r{i}"),
                                name: format!("Name-{i}"),
                                region: "West".into(),
                                qty: i as f64,
                            })
                            .collect();
                        GridInfiniteResponse::new(rows)
                    })
                    .infinite_datasource_id(s.ds)
                    .row_height(20.0)
                    .width(340.0)
                    .height(220.0)
                    .build(cx)
            },
            (380.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        assert_eq!(infinite_stats(&cx_of(&h2), "g18j").total_rows, Some(5));
        assert_eq!(cell_text(&h2, "g18j-c-i0-id").as_deref(), Some("v0-r0"));
        assert!(!has(&h2, "g18j-c-i5-id"), "explicit count limits rows");
        h2.update_state(|s, _| {
            s.ds = 1;
            s.count = 2;
        });
        h2.pump_frames(3, 1.0 / 60.0);
        let cx2 = cx_of(&h2);
        let stats2 = infinite_stats(&cx2, "g18j");
        assert_eq!(stats2.total_rows, Some(2), "changed initial count resets cache total");
        assert_eq!(stats2.fetch_count, 1);
        assert_eq!(cell_text(&h2, "g18j-c-i0-id").as_deref(), Some("v1-r0"), "new datasource id refetches");
        assert!(!has(&h2, "g18j-c-i2-id"));
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> antd_primitives::context::UiCtx {
        let host: Rc<dyn antd_primitives::host::DesktopHost> = h.host();
        antd_primitives::context::UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }
}

mod empty_and_boundary_audit {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridAggFunc, GridCellEditorKind, GridChartKind, GridChartModel, GridColumn,
        GridEditorOption, GridFormulaColumn, GridGroupConfig, GridInfiniteEntry, GridInfiniteGroup,
        GridInfiniteGroupedResponse, GridInfiniteResponse, GridPivotSpec, GridPivotValue, GridRows,
        GridToolbarItem, VirtualDataGrid, build_pivot, find_set_search_value, find_total_matches,
        render_grid_chart, set_server_group_keys, validate_formula,
    };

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
    fn zero_columns_rows_empty_chart_and_rowless_pivot_do_not_panic() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g24z", Vec::<GridColumn<u8>>::new(), GridRows::from(Vec::<u8>::new()), |_| "r".into())
                    .width(300.0)
                    .height(160.0)
                    .build(cx)
            },
            (340.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.assert_no_duplicate_keys();
        assert!(has(&h, "g24z-empty"));

        // Single-category line chart and all-negative bar chart are safe degenerate layouts.
        let line = GridChartModel::new("One")
            .categories(["Only"])
            .series("S", [5.0])
            .width(320.0)
            .height(170.0);
        let mut hc = RuneTestHarness::with_config(
            line,
            |s, cx| rune::col().key("g24c-root").px(8.0).py(8.0).child(render_grid_chart(cx, "g24c", s, GridChartKind::Line)),
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        hc.pump_frames(3, 1.0 / 60.0);
        assert!(has(&hc, "g24c-dot-0-0"));
        assert!(!has(&hc, "g24c-line-0-1"));
        hc.assert_no_duplicate_keys();

        let bar = GridChartModel::new("Neg").categories(["A"]).series("S", [-5.0]).width(320.0).height(170.0);
        let mut hb = RuneTestHarness::with_config(
            bar,
            |s, cx| rune::col().key("g24n-root").px(8.0).py(8.0).child(render_grid_chart(cx, "g24n", s, GridChartKind::Bar)),
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        hb.pump_frames(3, 1.0 / 60.0);
        hb.assert_no_duplicate_keys();

        // Pivot with values but no row fields still produces one aggregated row.
        let spec = GridPivotSpec::new().value(GridPivotValue::new(
            "sum",
            "Sum",
            |x: &f64| Some(*x),
            GridAggFunc::Sum,
        ));
        let result = build_pivot(&spec, &[1.0, 2.0, 3.0]);
        assert_eq!(result.rows.len(), 1);
        assert_eq!(result.rows[0].values.get("pv_0_0"), Some(&6.0));
        assert_eq!(result.columns.len(), 1);
    }

    #[test]
    fn rich_select_without_options_and_formula_errors_stay_safe() {
        #[derive(Clone)]
        struct R {
            id: String,
            pick: String,
        }
        let changes = Rc::new(RefCell::new(0usize));
        let changes_b = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            vec![R { id: "a".into(), pick: "x".into() }],
            move |s, cx| {
                let c = Rc::clone(&changes_b);
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &R| r.id.clone()).width(60.0),
                    GridColumn::text("pick", "Pick", |r: &R| r.pick.clone())
                        .width(100.0)
                        .editor(GridCellEditorKind::RichSelect)
                        .editor_options(Vec::<GridEditorOption>::new()),
                    GridColumn::text("n", "N", |_r: &R| "1".into()).width(60.0),
                ];
                VirtualDataGrid::new("g24r", cols, GridRows::from(s.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .formula_column(GridFormulaColumn::new("bad", "Bad", "[missing] + 1").width(80.0))
                    .formula_column(GridFormulaColumn::new("empty", "Empty", "   ").width(80.0))
                    .row_height(28.0)
                    .width(420.0)
                    .height(180.0)
                    .on_cell_change::<Vec<R>>(move |_, _, _, _, _| {
                        *c.borrow_mut() += 1;
                    })
                    .build(cx)
            },
            (460.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g24r-c-a-bad").as_deref(), Some("#ERROR!"));
        assert_eq!(cell_text(&h, "g24r-c-a-empty").as_deref(), Some("#ERROR!"));
        assert!(validate_formula("   ").is_err());

        // Opening an empty-options Rich Select shows the empty state; Enter cancels safely.
        h.click_key("g24r-c-a-pick");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(rune::Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g24r-rich-empty"));
        h.press_key(rune::Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has(&h, "g24r-rich-popup"));
        assert_eq!(*changes.borrow(), 0);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn infinite_grouped_empty_and_unknown_group_keys_fall_back_cleanly() {
        #[derive(Clone)]
        struct R {
            id: String,
            name: String,
        }
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &R| r.id.clone()).width(80.0),
                    GridColumn::text("name", "Name", |r: &R| r.name.clone()).width(120.0),
                ];
                VirtualDataGrid::new("g24g", cols, GridRows::from(Vec::<R>::new()), |r| r.id.clone())
                    .group_by(GridGroupConfig::new(["region"]))
                    .server_side_grouped_row_model(20, |req| {
                        let keys: Vec<&str> = req.group_keys.iter().map(String::as_str).collect();
                        match keys.as_slice() {
                            [] => GridInfiniteGroupedResponse::new(vec![GridInfiniteEntry::Group(
                                GridInfiniteGroup::new(vec!["East".into(), "Pro".into()], "Pro", 1),
                            )])
                            .with_row_count(1)
                            .last_block(true),
                            ["East", "Pro"] => GridInfiniteGroupedResponse::new(vec![
                                GridInfiniteEntry::Group(
                                    GridInfiniteGroup::new(vec!["East".into(), "Pro".into()], "Pro", 1),
                                ),
                                GridInfiniteEntry::Row(R { id: "a".into(), name: "Alpha".into() }),
                            ])
                            .with_row_count(2)
                            .last_block(true),
                            _ => GridInfiniteGroupedResponse::new(Vec::new()).with_row_count(0).last_block(true),
                        }
                    })
                    .row_height(26.0)
                    .width(360.0)
                    .height(200.0)
                    .build(cx)
            },
            (400.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g24g-grp-lbl-grp:East/Pro"), "nested group path label");
        // Deep path expand works and renders depth 1 child row.
        let cx = cx_of(&h);
        h.update_state(|_, tx| set_server_group_keys(&cx, "g24g", &["East".into(), "Pro".into()], tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g24g-c-i1-name").as_deref(), Some("Alpha"));

        // Unknown group path yields zero rows and renders the empty state without panics.
        h.update_state(|_, tx| set_server_group_keys(&cx, "g24g", &["Missing".into()], tx));
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g24g-empty"));
        assert!(!has(&h, "g24g-c-i1-name"));
        h.assert_no_duplicate_keys();

        // Plain infinite model with empty data and duplicate-group-key path does not panic.
        let mut h2 = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cols = vec![GridColumn::text("id", "ID", |r: &R| r.id.clone()).width(80.0)];
                VirtualDataGrid::new("g24i", cols, GridRows::from(Vec::<R>::new()), |r| r.id.clone())
                    .infinite_row_model(10, |_| GridInfiniteResponse::new(Vec::<R>::new()).with_row_count(0))
                    .width(300.0)
                    .height(160.0)
                    .build(cx)
            },
            (340.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h2, "g24i-empty"));
        h2.assert_no_duplicate_keys();
    }

    #[test]
    fn search_cache_does_not_match_across_cell_boundaries_and_handles_case() {
        #[derive(Clone)]
        struct R {
            id: String,
            a: String,
            b: String,
        }
        let rows = vec![R { id: "r0".into(), a: "a".into(), b: "b".into() }];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &R| r.id.clone()).width(60.0),
                    GridColumn::text("a", "A", |r: &R| r.a.clone()).width(80.0),
                    GridColumn::text("b", "B", |r: &R| r.b.clone()).width(80.0),
                ];
                VirtualDataGrid::new("g24s", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .toolbar([GridToolbarItem::quick_filter()])
                    .width(340.0)
                    .height(180.0)
                    .build(cx)
            },
            (380.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        // Query spanning two cells ("a" + "b") must not match through the internal cache separator.
        h.click_key("g24s-toolbar-quick-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("ab");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has(&h, "g24s-row-r0"), "cross-cell quick filter must not match");
        h.click_key("g24s-toolbar-quick-clear");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g24s-toolbar-quick-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("A");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g24s-row-r0"), "single-cell case-insensitive quick filter matches");
        h.click_key("g24s-toolbar-quick-clear");
        h.pump_frames(2, 1.0 / 60.0);
        let cx = cx_of(&h);
        h.update_state(|_, tx| find_set_search_value(&cx, "g24s", "ab", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g24s"), 0, "find must not cross cell boundaries");
        h.update_state(|_, tx| find_set_search_value(&cx, "g24s", "A", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g24s"), 1);
        h.assert_no_duplicate_keys();
    }
}

mod range_unicode_tree_audit {
    // Adversarial range merge/union, Unicode filter equality, self-parent tree, flash lifecycle,
    // and multi-level pivot chart category tests.

    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::view::charts::GridChartModel;
    use crate::data_grid::interact::ranges::{export_sections, rects_mergeable, union_rows_cols};
    use crate::data_grid::model::row_model::GridFilterCondition;
    use crate::data_grid::state::CellChangeTracker;
    use crate::data_grid::{
        GridAggFunc, GridColumn, GridPivotSpec, GridPivotValue, GridRows, VirtualDataGrid,
        build_pivot,
    };

    #[test]
    fn range_merge_union_handles_huge_and_disjoint_rectangles() {
        let huge_same_cols = [
            ((0usize, 0usize), (10_000_000_000usize, 1usize)),
            ((10_000_000_001usize, 0usize), (20_000_000_000usize, 1usize)),
        ];
        assert!(rects_mergeable(&huge_same_cols));
        let huge_mixed_cols = [
            ((0usize, 0usize), (10_000_000_000usize, 1usize)),
            ((10_000_000_001usize, 0usize), (20_000_000_000usize, 2usize)),
        ];
        assert!(!rects_mergeable(&huge_mixed_cols));

        let overlapping = [
            ((0usize, 0usize), (2usize, 1usize)),
            ((1usize, 1usize), (3usize, 2usize)),
        ];
        assert!(!rects_mergeable(&overlapping));

        let disjoint_rows = [
            ((0usize, 0usize), (0usize, 1usize)),
            ((2usize, 0usize), (2usize, 1usize)),
        ];
        assert!(rects_mergeable(&disjoint_rows));
        assert_eq!(union_rows_cols(&disjoint_rows), (vec![0, 2], vec![0, 1]));

        let merged = union_rows_cols(&[
            ((0usize, 0usize), (1usize, 3usize)),
            ((1usize, 1usize), (3usize, 4usize)),
        ]);
        assert_eq!(merged, (vec![0, 1, 2, 3], vec![0, 1, 2, 3, 4]));

        // Whole-grid out-of-bounds ranges clamp and collapse without expanding per cell.
        let sections = export_sections(
            &[((0usize, 0usize), (usize::MAX, usize::MAX))],
            3,
            2,
        );
        assert_eq!(sections, vec![(vec![0, 1, 2], vec![0, 1])]);
        // Entirely out-of-bounds range yields no export sections.
        let none = export_sections(&[((9usize, 9usize), (12usize, 12usize))], 3, 2);
        assert!(none.is_empty());
    }

    #[test]
    fn unicode_filter_equals_is_case_insensitive_like_contains_and_prefix() {
        let umlaut = GridFilterCondition::parse_floating("=über", false);
        assert!(umlaut.matches("ÜBER", None));
        assert!(umlaut.matches("über", None));
        assert!(!umlaut.matches("uber", None));

        let ascii = GridFilterCondition::parse_floating("=Alpha", false);
        assert!(ascii.matches("aLpHa", None));
        assert!(!ascii.matches("Beta", None));
    }

    #[test]
    fn cell_change_tracker_consumes_flash_and_clears_disabled_columns() {
        let mut tracker = CellChangeTracker::default();
        assert_eq!(tracker.observe("r", "c", "1", true), None, "seed baseline");
        let first = tracker.observe("r", "c", "2", true).expect("value change schedules flash");
        assert!(tracker.nonce("r", "c").is_none(), "flash is consumed once");
        assert_eq!(tracker.observe("r", "c", "2", true), None, "no replay on later render");
        assert_eq!(tracker.observe("r", "c", "1", true), Some(first + 1), "new change gets fresh nonce");

        let marked = tracker.mark_flash("r", "c");
        assert!(marked > 0);
        assert_eq!(
            tracker.observe("r", "c", "1", false),
            None,
            "disabled flash column never returns a nonce"
        );
        assert!(tracker.nonce("r", "c").is_none(), "disabled column clears stale marked flash");
        assert_eq!(tracker.observe("r", "c", "7", false), None);
        assert_eq!(tracker.observe("r", "c", "7", true), None, "baseline seeded while disabled");
        assert!(tracker.observe("r", "c", "8", true).is_some());
    }

    #[derive(Clone)]
    struct FlashRow {
        id: String,
        qty: f64,
        secret: f64,
    }

    struct FlashSt {
        rows: Vec<FlashRow>,
        tick: u32,
    }

    #[test]
    fn flash_overlay_is_not_replayed_after_unrelated_rebuild() {
        let mut h = RuneTestHarness::with_config(
            FlashSt {
                rows: vec![FlashRow { id: "r0".into(), qty: 10.0, secret: 1.0 }],
                tick: 0,
            },
            |s, cx| {
                let _ = s.tick;
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &FlashRow| r.id.clone()).width(60.0),
                    GridColumn::text("qty", "Qty", |r: &FlashRow| format!("{:.0}", r.qty))
                        .width(90.0)
                        .numeric(true),
                    GridColumn::text("secret", "Secret", |r: &FlashRow| format!("{:.0}", r.secret))
                        .width(90.0)
                        .numeric(true)
                        .enable_cell_change_flash(false),
                ];
                VirtualDataGrid::new(
                    "g28f",
                    cols,
                    GridRows::from(s.rows.clone()),
                    |r| r.id.clone(),
                )
                .row_height(30.0)
                .width(300.0)
                .height(160.0)
                .build(cx)
            },
            (360.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.state_mut().rows[0].qty = 77.0;
        h.state_mut().rows[0].secret = 88.0;
        h.pump_frames(1, 1.0 / 60.0);
        let has_flash = |h: &RuneTestHarness<FlashSt>, prefix: &str| {
            h.elements()
                .iter()
                .any(|e| e.key.as_deref().is_some_and(|k| k.starts_with(prefix)))
        };
        assert!(has_flash(&h, "g28f-c-r0-qty-flash-"), "changed cell flashes once");
        assert!(!has_flash(&h, "g28f-c-r0-secret-flash-"), "disabled column never flashes");

        h.state_mut().tick += 1;
        h.pump_frames(1, 1.0 / 60.0);
        assert!(
            !has_flash(&h, "g28f-c-r0-qty-flash-"),
            "consumed flash must not be resurrected by an unrelated rebuild"
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(h.next_wake().is_none());
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct TreeRow {
        id: String,
    }

    #[test]
    fn tree_self_parent_is_childless_root_without_phantom_toggle() {
        let rows = vec![TreeRow { id: "self".into() }];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![GridColumn::text("id", "ID", |r: &TreeRow| r.id.clone()).width(120.0)];
                VirtualDataGrid::new(
                    "g28t",
                    cols,
                    GridRows::from(Rc::new(rows.clone())),
                    |r| r.id.clone(),
                )
                .tree_parent(|r: &TreeRow, idx| {
                    let _ = r;
                    Some((idx, true))
                })
                .width(280.0)
                .height(160.0)
                .build(cx)
            },
            (320.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.settle_all();
        let has_row = h
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("g28t-row-self"));
        assert!(has_row, "self-parent row still renders as a root");
        let has_toggle = h
            .elements()
            .iter()
            .any(|e| e.key.as_deref().is_some_and(|k| k.contains("-tree-tog-")));
        assert!(!has_toggle, "malformed self-parent must not expose a phantom expand toggle");
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct Sale {
        region: String,
        quarter: String,
        amount: f64,
    }

    #[test]
    fn pivot_multi_row_field_chart_categories_join_labels_and_exclude_totals() {
        let data = vec![
            Sale { region: "East".into(), quarter: "Q1".into(), amount: 10.0 },
            Sale { region: "East".into(), quarter: "Q2".into(), amount: 20.0 },
            Sale { region: "West".into(), quarter: "Q1".into(), amount: 5.0 },
        ];
        let spec = GridPivotSpec::new()
            .row_field("region", "Region", |s: &Sale| s.region.clone())
            .row_field("quarter", "Quarter", |s: &Sale| s.quarter.clone())
            .value(GridPivotValue::new(
                "sum",
                "Sum",
                |s: &Sale| Some(s.amount),
                GridAggFunc::Sum,
            ))
            .totals(true);
        let result = build_pivot(&spec, &data);
        assert_eq!(result.rows.len(), 4, "three grouped rows plus grand total");
        let chart = GridChartModel::from_pivot(&result, "Sales");
        assert_eq!(chart.categories, vec!["East / Q1", "East / Q2", "West / Q1"]);
        assert_eq!(chart.series.len(), 1);
        assert_eq!(chart.series[0].values, vec![10.0, 20.0, 5.0]);
        assert_eq!(chart.max_value(), 20.0);
    }
}

mod flat_projection_fast_path {
    // Adversarial projection fast-path tests for dynamic missing rows.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid};

    #[derive(Clone)]
    struct DRow {
        id: String,
        label: String,
    }

    #[test]
    fn flat_projection_fast_path_skips_missing_dynamic_rows_under_quick_filter() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let rows = GridRows::<DRow>::dynamic(5, |i| match i {
                    0 => Some(DRow { id: "r0".into(), label: "keep-alpha".into() }),
                    2 => Some(DRow { id: "r2".into(), label: "drop".into() }),
                    3 => Some(DRow { id: "r3".into(), label: "keep-beta".into() }),
                    _ => None,
                });
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &DRow| r.id.clone()).width(80.0),
                    GridColumn::text("label", "Label", |r: &DRow| r.label.clone()).width(120.0),
                ];
                VirtualDataGrid::new("g29d", cols, rows, |r| r.id.clone())
                    .quick_filter("keep")
                    .width(300.0)
                    .height(200.0)
                    .build(cx)
            },
            (360.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.settle_all();
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let st = cx
            .store()
            .get::<GridStoreState>(cx.scope(), "g29d")
            .expect("grid state");
        let proj = st.cached_projection.expect("cached projection");
        let origs: Vec<usize> = proj.collect_data_orig();
        assert_eq!(origs, vec![0, 3]);
        assert_eq!(proj.len(), 2);
        assert_eq!(st.search_cache.borrow().len(), 5, "dynamic holes keep search cache enabled");
        assert_eq!(st.search_cache.borrow().lower_row(1), Some(""));
        assert!(st.search_cache.borrow().lower_row(0).is_some_and(|r| r.contains("keep-alpha")));
        h.assert_no_duplicate_keys();
    }
}
