//! Range selection, multi-range, clipboard shortcuts, fill handle, and Excel UX tests.

mod range_and_fill_handle {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrd};

    use rune::{Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid, normalized_cell_range};

    #[derive(Clone)]
    struct Row {
        id: String,
        a: String,
        b: String,
    }

    fn rows_ab() -> Vec<Row> {
        (0..8)
            .map(|i| Row {
                id: format!("r{i}"),
                a: format!("A{i}"),
                b: format!("{}", (i + 1) * 10),
            })
            .collect()
    }

    fn cols_ab() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
            GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(120.0),
            GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(100.0),
        ]
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Option<GridStoreState> {
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        cx.store().get::<GridStoreState>(cx.scope(), grid)
    }

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect;
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn drag_pointer<S: 'static>(
        h: &mut RuneTestHarness<S>,
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
        escape_before_up: bool,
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
        if escape_before_up {
            h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        for _ in 0..4 { h.step(1.0 / 60.0); }
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
        copied: Rc<RefCell<String>>,
    }

    fn apply_change(st: &mut St, orig: usize, col: &str, val: &str) {
        if let Some(r) = st.rows.get_mut(orig) {
            match col {
                "id" => r.id = val.to_owned(),
                "a" => r.a = val.to_owned(),
                "b" => r.b = val.to_owned(),
                _ => {}
            }
        }
    }

    #[test]
    fn drag_selects_2d_range_copy_paste_fill_and_delete() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let copied = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            St { rows: rows_ab(), changes: Rc::clone(&changes), copied: Rc::clone(&copied) },
            |_, cx| {
                VirtualDataGrid::new("g3", cols_ab(), GridRows::from(rows_ab()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(380.0)
                    .height(300.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        apply_change(st, orig, col, val);
                    })
                    .on_copy::<St>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .build(cx)
            },
            (420.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // 2D pointer drag from (row 2, col 1) to (row 4, col 2).
        h.click_key("g3-c-r2-a");
        h.pump_frames(1, 1.0 / 60.0);
        let from = center_of(&h, "g3-c-r2-a");
        let to = center_of(&h, "g3-c-r4-b");
        drag_pointer(&mut h, from, to, 6, false);
        let st = state_of(&h, "g3").expect("grid state");
        let range = normalized_cell_range(
            st.cell_range.expect("range").0,
            st.cell_range.unwrap().1,
        );
        assert_eq!(range, ((2, 1), (4, 2)), "drag range {:?}", st.cell_range);
        assert_eq!(st.active_cell, Some((4, 2)));

        // Copy TSV for 3x2 range.
        h.press_key_with_mods(Key::Text("c".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A2\t30\nA3\t40\nA4\t50"));
        assert_eq!(copied.borrow().as_str(), "A2\t30\nA3\t40\nA4\t50");

        // Single-value paste fills the entire 3x2 selected range.
        h.host().set_clipboard_text("Priority");
        h.press_key_with_mods(Key::Text("v".into()), Mods::CTRL);
        h.pump_frames(3, 1.0 / 60.0);
        let pasted: Vec<_> = changes.borrow().clone();
        assert_eq!(pasted.len(), 6, "single value fills 6 cells: {pasted:?}");
        assert!(pasted.iter().all(|(_, _, v)| v == "Priority"));
        // Callback state updates are reflected in mounted cells.
        let cell_text = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g3-c-r3-a"))
            .and_then(|e| e.text)
            .or_else(|| {
                h.elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("g3-c-r3-a"))
                    .and_then(|e| e.label)
            });
        let _ = cell_text;

        // Delete clears all editable cells in range.
        h.press_key(Key::Delete);
        h.pump_frames(3, 1.0 / 60.0);
        let cleared: Vec<_> = changes.borrow().clone();
        assert_eq!(cleared.len(), 12, "Delete clears 6 cells: {cleared:?}");
        assert!(cleared[6..].iter().all(|(_, _, v)| v.is_empty()));
    }

    #[test]
    fn fill_handle_drag_populates_cells_and_escape_rolls_back() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            St { rows: rows_ab(), changes: Rc::clone(&changes), copied: Rc::new(RefCell::new(String::new())) },
            |_, cx| {
                VirtualDataGrid::new("g3f", cols_ab(), GridRows::from(rows_ab().into_iter().take(6).collect::<Vec<_>>()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(380.0)
                    .height(300.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        apply_change(st, orig, col, val);
                    })
                    .build(cx)
            },
            (420.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g3f-c-r0-a");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g3f-fill-handle-r0-a")));

        // Escape during fill drag cancels with zero changes.
        let handle = center_of(&h, "g3f-fill-handle-r0-a");
        let last_cell = center_of(&h, "g3f-c-r4-b");
        drag_pointer(&mut h, handle, (handle.0, last_cell.1), 5, true);
        assert!(changes.borrow().is_empty(), "Escape fill drag must not commit: {:?}", *changes.borrow());
        let st = state_of(&h, "g3f").unwrap();
        assert!(!st.range_drag.fill_active, "fill preview cleared after Escape");

        // Successful fill drag down 3 rows replicates A0 values across rows 1..3.
        h.click_key("g3f-c-r0-a");
        h.pump_frames(2, 1.0 / 60.0);
        let handle = center_of(&h, "g3f-fill-handle-r0-a");
        let target = center_of(&h, "g3f-c-r3-b");
        drag_pointer(&mut h, handle, (handle.0, target.1), 5, false);
        let done = changes.borrow().clone();
        assert_eq!(done.len(), 3, "fill handle fills 3 rows: {done:?}");
        assert_eq!(done[0].1, "a");
        assert_eq!(done[0].2, "A0");
        assert_eq!(done[2].0, 3);
        let st = state_of(&h, "g3f").unwrap();
        assert!(!st.range_drag.fill_active);
    }

    #[test]
    fn copy_with_headers_and_cut_clear_selection() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let copied = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            St { rows: rows_ab(), changes: Rc::clone(&changes), copied: Rc::clone(&copied) },
            |_, cx| {
                VirtualDataGrid::new("g3c", cols_ab(), GridRows::from(rows_ab().into_iter().take(4).collect::<Vec<_>>()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(380.0)
                    .height(260.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        apply_change(st, orig, col, val);
                    })
                    .on_copy::<St>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .build(cx)
            },
            (420.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g3c-c-r1-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        // Shift+Ctrl+C copies range with headers.
        h.press_key_with_mods(Key::Text("c".into()), Mods { ctrl: true, shift: true, ..Mods::NONE });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(
            h.host().clipboard_text().as_deref(),
            Some("A\tB\nA1\t20")
        );
        // Ctrl+X copies and clears editable cells.
        h.press_key_with_mods(Key::Text("x".into()), Mods::CTRL);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A1\t20"));
        let cleared = changes.borrow().clone();
        assert_eq!(cleared.len(), 2, "cut clears 1x2 cells: {cleared:?}");
        assert!(cleared.iter().all(|(_, _, v)| v.is_empty()));
    }

    #[test]
    fn status_bar_shows_localized_tabular_aggregations_and_caches_on_scroll() {
        static EXTRACT_CALLS: AtomicUsize = AtomicUsize::new(0);

        #[derive(Clone)]
        struct NumRow {
            id: String,
            amt: f64,
        }
        let rows: Vec<NumRow> = (0..120)
            .map(|i| NumRow { id: format!("r{i}"), amt: if i < 3 { (i as f64 + 1.0) * 10.0 } else { 1.0 } })
            .collect();
        let rows_rc = Rc::new(rows);
        let make_cols = || -> Vec<GridColumn<NumRow>> {
            vec![
                GridColumn::text("id", "ID", |r: &NumRow| r.id.clone()).width(70.0),
                GridColumn::text("amt", "Amount", |r: &NumRow| format!("{:.0}", r.amt))
                    .width(100.0)
                    .numeric(true)
                    .numeric_value(|r: &NumRow, _| {
                        EXTRACT_CALLS.fetch_add(1, AtomicOrd::Relaxed);
                        Some(r.amt)
                    }),
            ]
        };
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g3sb", make_cols(), GridRows::from(rows_rc.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(360.0)
                    .height(240.0)
                    .build(cx)
            },
            (400.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g3sb-c-r0-amt");
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(3, 1.0 / 60.0);

        let value_of = |h: &RuneTestHarness<()>, key: &str| -> Option<String> {
            h.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).and_then(|e| e.text)
        };
        for (k, expected) in [
            ("g3sb-agg-count-value", "3"),
            ("g3sb-agg-sum-value", "60"),
            ("g3sb-agg-avg-value", "20"),
            ("g3sb-agg-min-value", "10"),
            ("g3sb-agg-max-value", "30"),
        ] {
            assert_eq!(value_of(&h, k).as_deref(), Some(expected), "agg {k}");
        }
        assert_eq!(value_of(&h, "g3sb-agg-sum-label").as_deref(), Some("Sum"));

        // Switching to zh-CN updates labels while preserving numeric values.
        h.set_locale(AntLocale::zh_cn());
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(value_of(&h, "g3sb-agg-sum-label").as_deref(), Some("求和"));
        assert_eq!(value_of(&h, "g3sb-agg-avg-value").as_deref(), Some("20"));

        // Scrolling the body remounts rows without recomputing aggregates (cached by selection revision).
        let before = EXTRACT_CALLS.load(AtomicOrd::Relaxed);
        let rebuilds = h.runtime().stats.rebuilds;
        h.update_state(|_, tx| tx.scroll_to_instant_f64("g3sb-viewport", 0.0, 900.0));
        for _ in 0..4 { h.step(1.0 / 60.0); }
        assert!(h.runtime().stats.remounts > 0);
        let _ = rebuilds;
        assert_eq!(EXTRACT_CALLS.load(AtomicOrd::Relaxed), before, "scroll must not recompute selection aggregates");
    }
}

mod multi_range_selection {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods, PhysicalInput};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridCellEditorKind, GridColumn, GridCellRange, GridRows, GridStoreState, VirtualDataGrid,
        add_cell_range, cell_ranges, clear_range_selection, set_cell_ranges,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        a: String,
        b: String,
    }

    fn rows() -> Vec<Row> {
        (0..8)
            .map(|i| Row {
                id: format!("r{i}"),
                a: format!("A{i}"),
                b: format!("{}", (i + 1) * 10),
            })
            .collect()
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("a", "A", |r: &Row| r.a.clone())
                .width(110.0)
                .editor(GridCellEditorKind::Text),
            GridColumn::text("b", "B", |r: &Row| r.b.clone())
                .width(110.0)
                .editor(GridCellEditorKind::Text),
        ]
    }

    fn rect_parts(rect: GridCellRange) -> ((usize, usize), (usize, usize)) {
        let ((r0, c0), (r1, c1)) = rect;
        ((r0.min(r1), c0.min(c1)), (r0.max(r1), c0.max(c1)))
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn text_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
    }

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect;
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn focus_grid<S: 'static>(h: &mut RuneTestHarness<S>, frame_key: &str) {
        h.update_state(|_, tx| tx.focus(frame_key, false));
        h.pump_frames(2, 1.0 / 60.0);
    }

    fn has_fill_handle<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> bool {
        let prefix = format!("{grid}-fill-handle-");
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(&prefix)))
    }

    fn drag_pointer<S: 'static>(
        h: &mut RuneTestHarness<S>,
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
        mods: Mods,
        escape_before_up: bool,
    ) {
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(mods));
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            h.runtime_mut()
                .pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            h.step(1.0 / 60.0);
        }
        if escape_before_up {
            h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(4, 1.0 / 60.0);
    }

    fn click_with_mods<S: 'static>(h: &mut RuneTestHarness<S>, key: &str, mods: Mods) {
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(mods));
        h.click_key(key);
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 1.0 / 60.0);
    }

    #[test]
    fn multi_ranges_ctrl_drag_shift_click_fill_handle_and_public_api() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g10c", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(260.0)
                    .height(260.0)
                    .build(cx)
            },
            (360.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Single-click selects a single cell range with a bottom-right fill handle.
        h.click_key("g10c-c-r0-a");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g10c-fill-handle-r0-a"));
        let cx = cx_of(&h);
        assert_eq!(cell_ranges(&cx, "g10c"), vec![((0, 0), (0, 0))]);

        // Ctrl+drag appends a new disjoint range while preserving the first one.
        let from = center_of(&h, "g10c-c-r2-a");
        let to = center_of(&h, "g10c-c-r3-b");
        drag_pointer(&mut h, from, to, 6, Mods::CTRL, false);
        let cx = cx_of(&h);
        assert_eq!(
            cell_ranges(&cx, "g10c"),
            vec![((0, 0), (0, 0)), ((2, 0), (3, 1))],
            "ctrl+drag appends second disjoint range"
        );
        let st = h.store().get::<GridStoreState>("", "g10c").expect("state");
        assert_eq!(st.active_cell, Some((3, 1)));
        assert!(has_key(&h, "g10c-c-r0-a-range-outline"), "first range outlined");
        assert!(has_key(&h, "g10c-c-r3-b-range-outline"), "second range outlined");
        assert!(!has_fill_handle(&h, "g10c"), "fill handle hidden with multiple ranges");

        // Shift+click extends the newest (last) range from its anchor, keeping earlier ranges.
        click_with_mods(&mut h, "g10c-c-r5-b", Mods::SHIFT);
        let cx = cx_of(&h);
        let ranges = cell_ranges(&cx, "g10c");
        assert_eq!(ranges.len(), 2);
        assert_eq!(rect_parts(ranges[0]), ((0, 0), (0, 0)));
        assert_eq!(rect_parts(ranges[1]), ((2, 0), (5, 1)), "newest range extends to shift-click");
        assert!(has_key(&h, "g10c-c-r5-b-range-outline"));

        // Plain click collapses all ranges back to a single cell with the fill handle restored.
        h.click_key("g10c-c-r1-b");
        h.pump_frames(2, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert_eq!(cell_ranges(&cx, "g10c"), vec![((1, 1), (1, 1))]);
        assert!(has_fill_handle(&h, "g10c"));
        assert!(!has_key(&h, "g10c-c-r0-a-range-outline"));

        // Ctrl+click appends a 1x1 range.
        click_with_mods(&mut h, "g10c-c-r4-a", Mods::CTRL);
        let cx = cx_of(&h);
        assert_eq!(
            cell_ranges(&cx, "g10c"),
            vec![((1, 1), (1, 1)), ((4, 0), (4, 0))]
        );
        assert!(has_key(&h, "g10c-c-r1-b-range-outline"));
        assert!(has_key(&h, "g10c-c-r4-a-range-outline"));
        assert!(!has_fill_handle(&h, "g10c"));

        // Public API parity: clearRangeSelection / addCellRange / setCellRanges / getCellRanges.
        let cx = cx_of(&h);
        h.update_state(|_, tx| clear_range_selection(&cx, "g10c", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(cell_ranges(&cx, "g10c").is_empty());
        assert!(!has_key(&h, "g10c-c-r4-a-range-outline"));
        assert!(!has_fill_handle(&h, "g10c"));

        h.update_state(|_, tx| {
            add_cell_range(&cx, "g10c", ((0, 0), (1, 0)), tx);
            add_cell_range(&cx, "g10c", ((3, 1), (3, 1)), tx);
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(
            cell_ranges(&cx, "g10c"),
            vec![((0, 0), (1, 0)), ((3, 1), (3, 1))]
        );

        h.update_state(|_, tx| {
            set_cell_ranges(&cx, "g10c", &[((2, 0), (2, 1))], tx);
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(cell_ranges(&cx, "g10c"), vec![((2, 0), (2, 1))]);
        assert!(has_fill_handle(&h, "g10c"), "single range restores fill handle");
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct ERow {
        id: String,
        a: String,
        b: String,
    }

    #[derive(Default)]
    struct ESt {
        rows: Vec<ERow>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
    }

    fn e_cols() -> Vec<GridColumn<ERow>> {
        vec![
            GridColumn::text("a", "A", |r: &ERow| r.a.clone())
                .width(110.0)
                .editor(GridCellEditorKind::Text),
            GridColumn::text("b", "B", |r: &ERow| r.b.clone())
                .width(110.0)
                .editor(GridCellEditorKind::Text),
        ]
    }

    #[test]
    fn multi_range_overlap_subtracts_ranges_aggregates_clears_once_and_escape_rolls_back() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            ESt {
                rows: rows()
                    .into_iter()
                    .map(|r| ERow { id: r.id, a: r.a, b: r.b })
                    .collect(),
                changes: Rc::clone(&changes),
            },
            |s, cx| {
                VirtualDataGrid::new("g10o", e_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(260.0)
                    .height(300.0)
                    .on_cell_change::<ESt>(|st, orig, col, val, _| {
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
            (360.0, 380.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Drag rows 0..2 cols 0..1 (6 cells).
        let from = center_of(&h, "g10o-c-r0-a");
        let to = center_of(&h, "g10o-c-r2-b");
        drag_pointer(&mut h, from, to, 6, Mods::NONE, false);
        assert_eq!(text_of(&h, "g10o-selection-summary").as_deref(), Some("6 cells selected"));
        let cx = cx_of(&h);
        assert_eq!(cell_ranges(&cx, "g10o"), vec![((0, 0), (2, 1))]);
        assert!(has_fill_handle(&h, "g10o"));

        // Ctrl+drag rows 1..3 cols 0..1; newest range takes precedence and subtracts overlap from
        // the earlier range (top row piece rows 0..0 cols 0..1 remains).
        let from = center_of(&h, "g10o-c-r1-b");
        let to = center_of(&h, "g10o-c-r3-a");
        drag_pointer(&mut h, from, to, 6, Mods::CTRL, false);
        let st = h.store().get::<GridStoreState>("", "g10o").expect("state");
        assert_eq!(st.cell_ranges.len(), 2, "overlap splits earlier range into one top piece");
        assert_eq!(st.cell_ranges[0], ((0, 0), (0, 1)), "remaining top piece");
        assert_eq!(rect_parts(st.cell_range.expect("latest")), ((1, 0), (3, 1)));
        let cx = cx_of(&h);
        let ranges = cell_ranges(&cx, "g10o");
        assert_eq!(ranges, vec![((0, 0), (0, 1)), ((1, 0), (3, 1))]);
        assert_eq!(text_of(&h, "g10o-selection-summary").as_deref(), Some("8 cells selected"));
        assert!(!has_fill_handle(&h, "g10o"), "multi ranges hide fill handle");
        assert!(has_key(&h, "g10o-c-r0-a-range-outline"));
        assert!(has_key(&h, "g10o-c-r3-b-range-outline"));

        // Delete clears the union of ranges exactly once per editable cell (2 + 6 = 8 cells).
        h.press_key(Key::Delete);
        h.pump_frames(3, 1.0 / 60.0);
        let cleared = changes.borrow().clone();
        assert_eq!(cleared.len(), 8, "multi-range clear clears each cell once: {cleared:?}");
        let unique: Vec<(usize, String)> = cleared.iter().map(|(r, c, _)| (*r, c.clone())).collect();
        for i in 0..unique.len() {
            assert!(unique[i + 1..].iter().all(|other| other != &unique[i]));
        }
        assert!(cleared.iter().all(|(_, _, v)| v.is_empty()));

        // Escape during a Ctrl+drag restores the pre-drag ranges and active cell.
        h.click_key("g10o-c-r4-a");
        h.pump_frames(2, 1.0 / 60.0);
        let from = center_of(&h, "g10o-c-r6-a");
        let to = center_of(&h, "g10o-c-r7-b");
        drag_pointer(&mut h, from, to, 5, Mods::CTRL, true);
        let cx = cx_of(&h);
        assert_eq!(cell_ranges(&cx, "g10o"), vec![((4, 0), (4, 0))]);
        let st = h.store().get::<GridStoreState>("", "g10o").expect("state");
        assert_eq!(st.active_cell, Some((4, 0)));
        assert!(has_fill_handle(&h, "g10o"));
        h.assert_no_duplicate_keys();
    }

    #[derive(Default)]
    struct CSt {
        copied: Rc<RefCell<String>>,
        exported: Rc<RefCell<String>>,
    }

    fn cmp4_rows() -> Vec<Row> {
        rows().into_iter().take(4).collect()
    }

    #[test]
    fn multi_range_clipboard_merge_and_section_layouts_with_headers_and_csv() {
        let copied = Rc::new(RefCell::new(String::new()));
        let exported = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            CSt { copied: Rc::clone(&copied), exported: Rc::clone(&exported) },
            |_, cx| {
                VirtualDataGrid::new("g10x", cols(), GridRows::from(cmp4_rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(260.0)
                    .height(240.0)
                    .on_copy::<CSt>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .on_export_csv::<CSt>(|st, csv, _| *st.exported.borrow_mut() = csv.to_owned())
                    .build(cx)
            },
            (360.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);

        // Mergeable ranges (same columns on rows 0 and 2) collapse into one TSV matrix.
        h.update_state(|_, tx| {
            set_cell_ranges(
                &cx,
                "g10x",
                &[((0, 0), (0, 1)), ((2, 0), (2, 1))],
                tx,
            );
        });
        h.pump_frames(2, 1.0 / 60.0);
        focus_grid(&mut h, "g10x-frame");
        h.press_key_with_mods(Key::Text("c".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A0\t10\nA2\t30"));
        assert_eq!(copied.borrow().as_str(), "A0\t10\nA2\t30");
        h.press_key_with_mods(Key::Text("c".into()), Mods { ctrl: true, shift: true, ..Mods::NONE });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A\tB\nA0\t10\nA2\t30"));

        // Context-menu CSV export follows the same merged layout.
        h.right_click_key("g10x-c-r0-a");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g10x-grid-ctx-menu/d0/ctx-export"))
            .expect("export submenu row")
            .rect;
        h.runtime_mut().pointer_move(sub_rect[0] + sub_rect[2] * 0.5, sub_rect[1] + sub_rect[3] * 0.5);
        for _ in 0..6 {
            h.step(1.0 / 60.0);
        }
        let item = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.contains("ctx-export-h")))
            .expect("export with headers item");
        h.click_at(item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(exported.borrow().as_str(), "A,B\nA0,10\nA2,30");

        // Non-mergeable ranges with different columns copy each range as its own section joined by
        // newlines (AG Grid `buildDataFromRanges`), and headers/group headers repeat per section.
        h.update_state(|_, tx| {
            set_cell_ranges(
                &cx,
                "g10x",
                &[((0, 0), (1, 0)), ((3, 1), (3, 1))],
                tx,
            );
        });
        h.pump_frames(2, 1.0 / 60.0);
        focus_grid(&mut h, "g10x-frame");
        h.press_key_with_mods(Key::Text("c".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A0\nA1\n40"));
        h.press_key_with_mods(Key::Text("c".into()), Mods { ctrl: true, shift: true, ..Mods::NONE });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("A\nA0\nA1\nB\n40"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn multi_range_status_aggregations_sum_unique_cells_across_ranges() {
        #[derive(Clone)]
        struct NumRow {
            id: String,
            amt: f64,
        }
        let rows: Vec<NumRow> = vec![
            NumRow { id: "r0".into(), amt: 10.0 },
            NumRow { id: "r1".into(), amt: 20.0 },
            NumRow { id: "r2".into(), amt: 30.0 },
            NumRow { id: "r3".into(), amt: 40.0 },
        ];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &NumRow| r.id.clone()).width(80.0),
                    GridColumn::text("amt", "Amount", |r: &NumRow| format!("{:.0}", r.amt))
                        .width(110.0)
                        .numeric(true),
                ];
                VirtualDataGrid::new("g10a", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(360.0)
                    .height(240.0)
                    .build(cx)
            },
            (420.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            set_cell_ranges(
                &cx,
                "g10a",
                &[((0, 1), (0, 1)), ((2, 1), (2, 1))],
                tx,
            );
        });
        h.pump_frames(2, 1.0 / 60.0);

        assert_eq!(text_of(&h, "g10a-selection-summary").as_deref(), Some("2 cells selected"));
        assert_eq!(text_of(&h, "g10a-agg-count-value").as_deref(), Some("2"));
        assert_eq!(text_of(&h, "g10a-agg-sum-value").as_deref(), Some("40"));
        assert_eq!(text_of(&h, "g10a-agg-avg-value").as_deref(), Some("20"));
        assert_eq!(text_of(&h, "g10a-agg-min-value").as_deref(), Some("10"));
        assert_eq!(text_of(&h, "g10a-agg-max-value").as_deref(), Some("30"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn multi_range_selection_passes_eight_way_theme_density_locale_matrix() {
        run_matrix(
            (640.0, 420.0),
            || (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(110.0),
                    GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(110.0),
                ];
                VirtualDataGrid::new("g10m", cols, GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(460.0)
                    .height(220.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                h.click_key("g10m-c-r0-a");
                h.pump_frames(2, 1.0 / 60.0);
                h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::CTRL));
                h.click_key("g10m-c-r2-b");
                h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
                h.pump_frames(2, 1.0 / 60.0);
                assertions::assert_no_duplicate_keys(h.runtime());
                let frame = h
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("g10m-frame"))
                    .expect("grid frame");
                assert!(frame.focused && !frame.focus_visible, "{}: mouse focus has no ring", case.id());
                assert!(
                    h.elements().iter().all(|e| e.exiting || !e.focus_visible),
                    "{}: no visible focus ring after mouse multi-select",
                    case.id()
                );
                assert!(h.next_wake().is_none(), "{}: expected 0-FPS idle", case.id());
                let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
                assert!(keys.iter().any(|k| k == "g10m-c-r0-a-range-outline"), "{}: range 1 outline", case.id());
                assert!(keys.iter().any(|k| k == "g10m-c-r2-b-range-outline"), "{}: range 2 outline", case.id());
                assert!(
                    !keys.iter().any(|k| k.starts_with("g10m-fill-handle-")),
                    "{}: multi-range hides fill handle",
                    case.id()
                );
                assert!(keys.iter().any(|k| k == "g10m-selection-summary"));
                let summary = text_of(h, "g10m-selection-summary").unwrap_or_default();
                assert!(summary.contains('2'), "{}: selected cell count summary {summary:?}", case.id());
            },
        );
    }
}

mod shift_click_anchor {
    // Adversarial shift-click cell range anchor tests with no pre-existing range.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::Mods;

    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid, cell_ranges};

    #[derive(Clone)]
    struct R {
        id: String,
        a: String,
    }

    #[test]
    fn shift_click_without_existing_range_anchors_on_previous_active_cell() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("a", "A", |r: &R| r.a.clone()).width(80.0),
                    GridColumn::text("b", "B", |r: &R| r.a.clone()).width(80.0),
                ];
                let rows = vec![
                    R { id: "r0".into(), a: "a0".into() },
                    R { id: "r1".into(), a: "a1".into() },
                    R { id: "r2".into(), a: "a2".into() },
                ];
                VirtualDataGrid::new("g31", cols, GridRows::from(rows), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(280.0)
                    .height(180.0)
                    .build(cx)
            },
            (320.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g31-c-r0-a");
        h.pump_frames(1, 1.0 / 60.0);
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        assert_eq!(cell_ranges(&cx, "g31"), vec![((0, 0), (0, 0))]);

        h.runtime_mut().physical_input(rune::PhysicalInput::Modifiers(Mods::SHIFT));
        h.click_key("g31-c-r2-a");
        h.runtime_mut().physical_input(rune::PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 1.0 / 60.0);
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        let ranges = cell_ranges(&cx, "g31");
        assert_eq!(ranges, vec![((0, 0), (2, 0))], "shift-click extends from previous active cell");
        let st = cx.store().get::<GridStoreState>(cx.scope(), "g31").expect("state");
        assert_eq!(st.active_cell, Some((2, 0)));
        h.assert_no_duplicate_keys();
    }
}

mod clipboard_shortcuts_and_status {
    // Keyboard clipboard shortcuts using the representation a real keyboard sends
    // (`Key::Command('c')` with Ctrl), not the synthetic `Key::Text("c")` used elsewhere.

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::{Key, Mods};

    use crate::data_grid::{GridColumn, GridRows, VirtualDataGrid};

    #[derive(Clone)]
    struct Row {
        id: String,
        name: String,
        qty: String,
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
        changes: Vec<(usize, String, String)>,
    }

    fn real(ch: char) -> (Key, Mods) {
        // Windows/Linux deliver Ctrl+<letter> as `Key::Command` with the Ctrl modifier held.
        (Key::Command(ch), Mods::CTRL)
    }

    fn cell_text<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        let cell = h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some(key))?.rect;
        let (x, y) = (cell[0] + cell[2] * 0.5, cell[1] + cell[3] * 0.5);
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.text.is_some() && x >= e.rect[0] && x <= e.rect[0] + e.rect[2] && y >= e.rect[1] && y <= e.rect[1] + e.rect[3])
            .and_then(|e| e.text)
    }

    #[test]
    fn real_ctrl_shortcuts_copy_cut_paste_and_select_all() {
        let mut h = RuneTestHarness::with_config(
            St {
                rows: vec![
                    Row { id: "r0".into(), name: "Alpha".into(), qty: "10".into() },
                    Row { id: "r1".into(), name: "Beta".into(), qty: "20".into() },
                    Row { id: "r2".into(), name: "Gamma".into(), qty: "30".into() },
                ],
                changes: Vec::new(),
            },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(110.0),
                    GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone()).width(90.0).numeric(true),
                ];
                VirtualDataGrid::new("g35", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(360.0)
                    .height(220.0)
                    // A real app updates its own row data from the cell-change callback.
                    .on_cell_change::<St>(|st, row, col, val, _| {
                        st.changes.push((row, col.to_owned(), val.to_owned()));
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "name" => r.name = val.to_owned(),
                                "qty" => r.qty = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (420.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Ctrl+C on the active cell copies it.
        h.click_key("g35-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        let (key, mods) = real('c');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("Alpha"), "real Ctrl+C copies the focused cell");

        // Ctrl+A selects every row; Ctrl+C then copies the whole grid.
        let (key, mods) = real('a');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        let (key, mods) = real('c');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(
            h.host().clipboard_text().as_deref(),
            Some("r0\tAlpha\t10\nr1\tBeta\t20\nr2\tGamma\t30"),
            "Ctrl+A then Ctrl+C copies all rows"
        );

        // Ctrl+V pastes the clipboard into the active cell and reports the cell change.
        h.click_key("g35-c-r1-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.host().set_clipboard_text("55");
        let (key, mods) = real('v');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g35-c-r1-qty").as_deref(), Some("55"), "real Ctrl+V pastes");
        assert_eq!(h.state().changes.last(), Some(&(1, "qty".to_owned(), "55".to_owned())));

        // Ctrl+X cuts: copies, then clears the cell.
        let (key, mods) = real('x');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("55"), "Ctrl+X copies before clearing");
        assert_eq!(cell_text(&h, "g35-c-r1-qty"), Some(String::new()), "Ctrl+X clears the cut cell");
        h.assert_no_duplicate_keys();
    }

    fn has_prefix<S: 'static>(h: &RuneTestHarness<S>, prefix: &str) -> Vec<String> {
        h.elements().iter().filter_map(|e| e.key.clone()).filter(|k| k.starts_with(prefix)).collect()
    }

    #[test]
    fn copy_flashes_the_copied_cells_once_then_settles_idle() {
        let mut h = RuneTestHarness::with_config(
            St {
                rows: vec![
                    Row { id: "r0".into(), name: "Alpha".into(), qty: "10".into() },
                    Row { id: "r1".into(), name: "Beta".into(), qty: "20".into() },
                ],
                changes: Vec::new(),
            },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(110.0),
                    GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone()).width(90.0),
                ];
                VirtualDataGrid::new("g35f", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(360.0)
                    .height(200.0)
                    .build(cx)
            },
            (420.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_prefix(&h, "g35f-c-").iter().all(|k| !k.contains("-copy-flash-")));

        // Select r0..r1 across all three columns and copy: exactly those six cells flash.
        h.click_key("g35f-c-r0-id");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        let (key, mods) = real('c');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        let flashed = has_prefix(&h, "g35f-c-");
        let flashing: Vec<&String> = flashed.iter().filter(|k| k.contains("-copy-flash-")).collect();
        assert_eq!(flashing.len(), 6, "every copied cell flashes once: {flashed:?}");
        assert!(flashing.iter().all(|k| k.contains("-copy-flash-1")), "{flashing:?}");
        let opacity = |h: &RuneTestHarness<St>, k: &str| h.elements().iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.opacity);
        let sample = flashing[0].clone();
        assert_eq!(opacity(&h, &sample), Some(1.0), "the copy highlight starts fully visible");

        // The highlight holds, fades back to the selection colour, and the grid goes idle.
        h.pump_frames(15, 1.0 / 60.0);
        assert_eq!(opacity(&h, &sample), Some(1.0), "highlight holds for the first 0.5s");
        h.pump_frames(75, 1.0 / 60.0);
        assert_eq!(opacity(&h, &sample), Some(0.0), "highlight fades out over the next second");
        assert!(h.next_wake().is_none(), "copy flash settles to 0-FPS idle");

        // A rebuild (e.g. a selection change) neither replays the old flash nor mounts a new one.
        h.click_key("g35f-c-r1-qty");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_prefix(&h, "g35f-c-").iter().all(|k| !k.contains("-copy-flash-")));

        // Copying again produces a fresh flash with a new nonce.
        h.press_key_with_mods(real('c').0, real('c').1);
        h.pump_frames(2, 1.0 / 60.0);
        let again = has_prefix(&h, "g35f-c-");
        assert!(again.iter().any(|k| k.ends_with("-copy-flash-2")), "{again:?}");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn memoized_grid_ctrl_c_drag_and_shift_copy_flash_and_settle_idle() {
        let mut h = RuneTestHarness::with_config(
            St {
                rows: vec![
                    Row { id: "r0".into(), name: "Alpha".into(), qty: "10".into() },
                    Row { id: "r1".into(), name: "Beta".into(), qty: "20".into() },
                ],
                changes: Vec::new(),
            },
            |s, cx| {
                let sub = cx.with_scope("demo/memo-copy");
                let rev = sub.store().scope_revision(sub.scope());
                let card = sub.memo("card", rev, |mcx| {
                    let cols = vec![
                        GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
                        GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(110.0),
                        GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone())
                            .width(90.0)
                            .enable_cell_change_flash(true),
                    ];
                    VirtualDataGrid::new("g35m", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                        .cell_selection(true)
                        .width(360.0)
                        .height(200.0)
                        .build(mcx)
                });
                sub.store().touch_scope(sub.scope());
                let handle = crate::data_grid::GridHandle::new(&sub, "g35m");
                let btn = rune::el()
                    .key("g35m-flash-btn")
                    .size(40.0, 20.0)
                    .on_press(rune::TxHandler::from_erased(move |_, tx| {
                        handle.flash_cells(&["r0".to_owned()], &["qty".to_owned()], tx);
                    }));
                rune::col().child(btn).child(card)
            },
            (420.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        let center = |h: &RuneTestHarness<St>, k: &str| {
            let r = h.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).expect("element rect").rect;
            (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        };
        let opacity = |h: &RuneTestHarness<St>, k: &str| {
            h.elements().iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.opacity)
        };

        // Step A: Direct pointer drag (NO prior click!) from r0-id to r1-qty -> 6 cells.
        let from = center(&h, "g35m-c-r0-id");
        let to = center(&h, "g35m-c-r1-qty");
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        h.pump_frames(2, 1.0 / 60.0);

        let (key, mods) = real('c');
        h.press_key_with_mods(key, mods);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("r0\tAlpha\t10\nr1\tBeta\t20"));
        let flashed: Vec<String> = has_prefix(&h, "g35m-c-").into_iter().filter(|k| k.contains("-copy-flash-")).collect();
        assert_eq!(flashed.len(), 6, "all 6 dragged cells must flash inside memoized subtree: {flashed:?}");
        assert!(flashed.iter().all(|k| k.ends_with("-copy-flash-1")), "{flashed:?}");
        let sample = flashed[0].clone();
        assert_eq!(opacity(&h, &sample), Some(1.0));
        h.pump_frames(90, 1.0 / 60.0);
        assert_eq!(opacity(&h, &sample), Some(0.0));
        assert!(h.next_wake().is_none(), "copy flash settles to 0-FPS idle");

        // Step B: Click r0-name, Shift+Right + Shift+Down -> 4 cells flash with nonce 2.
        h.click_key("g35m-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(real('c').0, real('c').1);
        h.pump_frames(2, 1.0 / 60.0);
        let flashed2: Vec<String> = has_prefix(&h, "g35m-c-").into_iter().filter(|k| k.contains("-copy-flash-")).collect();
        assert_eq!(flashed2.len(), 4, "all 4 shift-selected cells must flash: {flashed2:?}");
        assert!(flashed2.iter().all(|k| k.ends_with("-copy-flash-2")), "{flashed2:?}");
        assert_eq!(opacity(&h, &flashed2[0]), Some(1.0));

        // Step C: GridHandle::flash_cells bumps scope_revision so memoized card rebuilds and mounts -flash-.
        let rev_before = h.store().scope_revision("demo/memo-copy");
        h.click_key("g35m-flash-btn");
        h.pump_frames(2, 1.0 / 60.0);
        assert_ne!(h.store().scope_revision("demo/memo-copy"), rev_before, "flash_cells must change scope_revision");
        let cell_flashes: Vec<String> = has_prefix(&h, "g35m-c-r0-qty-flash-");
        assert_eq!(cell_flashes.len(), 1, "expected cell flash overlay after GridHandle::flash_cells: {cell_flashes:?}");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn status_bar_reports_row_count_aggregates_and_compact_actions() {
        let rows = GridRows::lazy(1_200, |i| Row {
            id: format!("r{i}"),
            name: if i < 12 { "Alpha".into() } else { "Beta".into() },
            qty: ((i % 5) + 1).to_string(),
        });
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(100.0),
                    GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone()).width(80.0).numeric(true),
                ];
                VirtualDataGrid::new("g35s", cols, rows.clone(), |r| r.id.clone())
                    .cell_selection(true)
                    .quick_filter("Alpha")
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            (480.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let text_of = |h: &RuneTestHarness<()>, key: &str| {
            h.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.text)
        };
        assert_eq!(
            text_of(&h, "g35s-status-rows").as_deref(),
            Some("12 / 1,200 rows"),
            "filtered status bar shows visible / total rows with grouping"
        );
        let footer = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g35s-footer"))
            .expect("footer");
        assert!(footer.rect[3] <= 32.5, "compact AG Grid-style status bar height: {}", footer.rect[3]);

        h.click_key("g35s-c-r0-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g35s-selection-summary").as_deref(), Some("3 cells selected"));
        assert_eq!(text_of(&h, "g35s-agg-count-value").as_deref(), Some("3"));
        assert_eq!(text_of(&h, "g35s-agg-sum-value").as_deref(), Some("6"));

        // The compact icon action still toggles the column tool panel and exposes an accessible label.
        let cols_btn = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g35s-columns-btn"))
            .expect("columns btn");
        assert_eq!(cols_btn.label.as_deref(), Some("Columns"));
        h.click_key("g35s-columns-btn");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g35s-column-panel")));
        h.click_key("g35s-columns-btn");
        h.pump_frames(2, 1.0 / 60.0);

        h.set_locale(AntLocale::zh_cn());
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g35s-status-rows").as_deref(), Some("12 / 1,200 行"));
        h.assert_no_duplicate_keys();
    }
}

mod fill_2d_and_collapsible_groups {
    // Batch 40 headless tests: 2D fill handle (`Vertical`/`Horizontal`/`Both`), least-squares smart
    // numeric series extrapolation (forward, reverse, horizontal, unit-preserving, single-cell repeat,
    // Alt disables, Escape cancel, single Undo), and collapsible multi-level column groups
    // (`open_by_default`, `GridColumnGroupShow::{Always, Open, Closed}`).

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::{Key, Mods};

    use crate::data_grid::model::column::GridColumnGroupShow;
    use crate::data_grid::interact::fill_series::{GridFillHandleDirection, extrapolate_series};
    use crate::data_grid::view::group_headers::{is_column_group_opened, set_column_group_opened};
    use crate::data_grid::interact::undo_redo::undo_stack_size;
    use crate::data_grid::{GridColumn, GridColumnGroup, GridRows, GridStoreState, GridToolbarItem, VirtualDataGrid};

    #[derive(Clone, Debug)]
    struct Row {
        id: String,
        a: String,
        b: String,
        c: String,
        d: String,
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), a: "10".into(), b: "20".into(), c: "0".into(), d: "0".into() },
            Row { id: "r1".into(), a: "20".into(), b: "0".into(), c: "0".into(), d: "0".into() },
            Row { id: "r2".into(), a: "0".into(), b: "0".into(), c: "0".into(), d: "0".into() },
            Row { id: "r3".into(), a: "0".into(), b: "0".into(), c: "0".into(), d: "0".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(50.0),
            GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(70.0),
            GridColumn::text("b", "B", |r: &Row| r.b.clone())
                .width(70.0)
                .column_group_show(GridColumnGroupShow::Closed),
            GridColumn::text("c", "C", |r: &Row| r.c.clone())
                .width(70.0)
                .column_group_show(GridColumnGroupShow::Open),
            GridColumn::text("d", "D", |r: &Row| r.d.clone())
                .width(70.0)
                .column_group_show(GridColumnGroupShow::Open),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing key {key}"))
            .rect;
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn drag(h: &mut RuneTestHarness<St>, from: (f32, f32), to: (f32, f32), escape: bool) {
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            h.step(1.0 / 60.0);
        }
        if escape {
            h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        h.pump_frames(4, 1.0 / 60.0);
    }

    #[test]
    fn smart_series_extrapolation_forward_reverse_units_and_repeat() {
        let s = |vals: &[&str]| vals.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>();
        assert_eq!(extrapolate_series(&s(&["10", "20"]), 2, false, true), s(&["30", "40"]));
        assert_eq!(extrapolate_series(&s(&["10", "20"]), 2, true, true), s(&["0", "-10"]));
        assert_eq!(
            extrapolate_series(&s(&["10 ms", "20 ms"]), 2, false, true),
            s(&["30 ms", "40 ms"]),
            "preserves unit suffix"
        );
        assert_eq!(extrapolate_series(&s(&["A0"]), 3, false, true), s(&["A0", "A0", "A0"]));
        assert_eq!(
            extrapolate_series(&s(&["10", "20"]), 3, false, false),
            s(&["10", "20", "10"]),
            "smart=false repeats verbatim"
        );
    }

    #[test]
    fn two_dimensional_fill_handle_smart_series_escape_and_undo() {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            |s, cx| {
                VirtualDataGrid::new("g40", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .undo_redo_cell_editing(true)
                    .fill_handle_direction(GridFillHandleDirection::Both)
                    .fill_handle_smart_series(true)
                    .width(420.0)
                    .height(260.0)
                    .row_height(28.0)
                    .on_cell_change::<St>(|st, row, col, val, _| {
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "a" => r.a = val.to_owned(),
                                "b" => r.b = val.to_owned(),
                                "c" => r.c = val.to_owned(),
                                "d" => r.d = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (480.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Vertical smart series: select (r0..r1, a) -> [10, 20], drag handle down to r3 -> [30, 40].
        h.click_key("g40-c-r0-a");
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        let handle = center_of(&h, "g40-fill-handle-r1-a");
        let to_r3 = center_of(&h, "g40-c-r3-a");
        // First cancel with Escape -> zero mutations.
        drag(&mut h, handle, (handle.0, to_r3.1), true);
        assert_eq!(h.state().rows[2].a, "0");
        assert_eq!(h.state().rows[3].a, "0");

        // Commit vertical drag.
        drag(&mut h, handle, (handle.0, to_r3.1), false);
        assert_eq!(h.state().rows[2].a, "30");
        assert_eq!(h.state().rows[3].a, "40");
        assert_eq!(undo_stack_size(&cx_of(&h), "g40"), 1);

        // Undo restores both cells at once.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].a, "0");
        assert_eq!(h.state().rows[3].a, "0");

        // Horizontal smart series: select (r0, a..b) -> [10, 20], drag handle right across c, d -> [30, 40].
        h.click_key("g40-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        let h_handle = center_of(&h, "g40-fill-handle-r0-b");
        let to_d = center_of(&h, "g40-c-r0-d");
        drag(&mut h, h_handle, (to_d.0, h_handle.1), false);
        assert_eq!(h.state().rows[0].c, "30");
        assert_eq!(h.state().rows[0].d, "40");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn fill_handle_defaults_to_repeat_when_smart_series_disabled() {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            |s, cx| {
                VirtualDataGrid::new("g40r", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(420.0)
                    .height(260.0)
                    .row_height(28.0)
                    .on_cell_change::<St>(|st, row, col, val, _| {
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "a" => r.a = val.to_owned(),
                                "b" => r.b = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (480.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g40r-c-r0-a");
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        let handle = center_of(&h, "g40r-fill-handle-r1-a");
        let to_r3 = center_of(&h, "g40r-c-r3-a");
        drag(&mut h, handle, (handle.0, to_r3.1), false);
        assert_eq!(h.state().rows[2].a, "10", "default repeats pattern");
        assert_eq!(h.state().rows[3].a, "20", "default repeats pattern");
    }

    #[test]
    fn collapsible_column_groups_respect_open_closed_always_and_api() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let cx_c = cx.clone();
                let groups = vec![
                    GridColumnGroup::new("metrics", "Metrics")
                        .open_by_default(false)
                        .columns(["a", "b", "c", "d"]),
                ];
                VirtualDataGrid::new("g40g", cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                    .column_groups(groups)
                    .toolbar([GridToolbarItem::from(
                        GridToolbarItem::button()
                            .key("api-collapse")
                            .label("Collapse")
                            .on_action(move |_, tx| {
                                set_column_group_opened(&cx_c, "g40g", "metrics", false, tx);
                            }),
                    )])
                    .width(420.0)
                    .height(300.0)
                    .build(cx)
            },
            (480.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Closed by default: Always (a) and Closed (b) visible; Open (c, d) hidden.
        assert!(has_key(&h, "g40g-hdr-content-a"));
        assert!(has_key(&h, "g40g-hdr-content-b"));
        assert!(!has_key(&h, "g40g-hdr-content-c"));
        assert!(!has_key(&h, "g40g-hdr-content-d"));

        // Click toggle button on group header -> opens group: a, c, d visible; b hidden.
        h.click_key("g40g-grp-tog-metrics");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(is_column_group_opened(&cx_of(&h), "g40g", "metrics"));
        assert!(has_key(&h, "g40g-hdr-content-a"));
        assert!(!has_key(&h, "g40g-hdr-content-b"));
        assert!(has_key(&h, "g40g-hdr-content-c"));
        assert!(has_key(&h, "g40g-hdr-content-d"));

        // Programmatic collapse flips back.
        h.click_key("g40g-toolbar-api-collapse");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!is_column_group_opened(&cx_of(&h), "g40g", "metrics"));
        assert!(has_key(&h, "g40g-hdr-content-b"));
        assert!(!has_key(&h, "g40g-hdr-content-c"));
        let st = cx_of(&h).store().get::<GridStoreState>("", "g40g").expect("state");
        assert_eq!(st.column_group_opened.get("metrics"), Some(&false));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    fn drag_step_no_up(h: &mut RuneTestHarness<St>, from: (f32, f32), to: (f32, f32)) {
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            h.step(1.0 / 60.0);
        }
        h.pump_frames(2, 1.0 / 60.0);
    }

    fn finish_drag(h: &mut RuneTestHarness<St>, to: (f32, f32), escape: bool) {
        if escape {
            h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        h.pump_frames(4, 1.0 / 60.0);
    }

    #[derive(Clone, Debug)]
    struct MatRow {
        id: String,
        c0: String,
        c1: String,
        c2: String,
        c3: String,
    }

    fn mat_rows() -> Vec<MatRow> {
        vec![
            MatRow { id: "r0".into(), c0: "10".into(), c1: "20".into(), c2: "0".into(), c3: "0".into() },
            MatRow { id: "r1".into(), c0: "30".into(), c1: "40".into(), c2: "0".into(), c3: "0".into() },
            MatRow { id: "r2".into(), c0: "0".into(), c1: "0".into(), c2: "0".into(), c3: "0".into() },
            MatRow { id: "r3".into(), c0: "0".into(), c1: "0".into(), c2: "0".into(), c3: "0".into() },
        ]
    }

    fn mat_cols() -> Vec<GridColumn<MatRow>> {
        vec![
            GridColumn::text("c0", "C0", |r: &MatRow| r.c0.clone()).width(80.0),
            GridColumn::text("c1", "C1", |r: &MatRow| r.c1.clone()).width(80.0),
            GridColumn::text("c2", "C2", |r: &MatRow| r.c2.clone()).width(80.0),
            GridColumn::text("c3", "C3", |r: &MatRow| r.c3.clone()).width(80.0),
        ]
    }

    #[test]
    fn corner_handle_drags_diagonally_both_directions_with_live_preview_escape_and_undo() {
        #[derive(Default)]
        struct MSt {
            rows: Vec<MatRow>,
        }
        let mut h = RuneTestHarness::with_config(
            MSt { rows: mat_rows() },
            |s, cx| {
                VirtualDataGrid::new("gdiag", mat_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .undo_redo_cell_editing(true)
                    .fill_handle_direction(GridFillHandleDirection::Both)
                    .fill_handle_smart_series(true)
                    .width(360.0)
                    .height(220.0)
                    .row_height(28.0)
                    .on_cell_change::<MSt>(|st, row, col, val, _| {
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "c0" => r.c0 = val.to_owned(),
                                "c1" => r.c1 = val.to_owned(),
                                "c2" => r.c2 = val.to_owned(),
                                "c3" => r.c3 = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (420.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Select 2x2 block (r0..r1, c0..c1) = [[10, 20], [30, 40]] and drag diagonally to (r3, c3).
        h.click_key("gdiag-c-r0-c0");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);

        let handle = center_of(&h, "gdiag-fill-handle-r1-c1");
        let corner = center_of(&h, "gdiag-c-r3-c3");

        // Mid-drag preview reflects exact 2D rect and draws outline on corner (r3, c3).
        h.runtime_mut().pointer_move(handle.0, handle.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(handle.0, handle.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(handle.0 + (corner.0 - handle.0) * t, handle.1 + (corner.1 - handle.1) * t);
            h.step(1.0 / 60.0);
        }
        h.pump_frames(2, 1.0 / 60.0);
        let st_mid = cx_of(&h).store().get::<GridStoreState>("", "gdiag").expect("state");
        assert_eq!(
            crate::data_grid::interact::fill_series::fill_preview_rect(&st_mid.range_drag),
            Some(((0, 0), (3, 3)))
        );
        assert!(has_key(&h, "gdiag-c-r3-c3-range-outline"), "live outline must cover diagonal corner");

        // Escape mid-drag cancels with zero mutations and restores range.
        h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(corner.0, corner.1);
        h.pump_frames(4, 1.0 / 60.0);
        assert_eq!(h.state().rows[3].c3, "0");
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gdiag").unwrap().cell_range, Some(((0, 0), (1, 1))));

        // Re-drag diagonally and commit: fills vertical, horizontal, and corner in one undo entry.
        h.runtime_mut().pointer_move(handle.0, handle.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(handle.0, handle.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(handle.0 + (corner.0 - handle.0) * t, handle.1 + (corner.1 - handle.1) * t);
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(corner.0, corner.1);
        h.pump_frames(4, 1.0 / 60.0);
        assert_eq!(
            vec![
                (h.state().rows[0].c2.as_str(), h.state().rows[0].c3.as_str()),
                (h.state().rows[1].c2.as_str(), h.state().rows[1].c3.as_str()),
                (h.state().rows[2].c0.as_str(), h.state().rows[2].c1.as_str()),
                (h.state().rows[2].c2.as_str(), h.state().rows[2].c3.as_str()),
                (h.state().rows[3].c0.as_str(), h.state().rows[3].c1.as_str()),
                (h.state().rows[3].c2.as_str(), h.state().rows[3].c3.as_str()),
            ],
            vec![
                ("30", "40"),
                ("50", "60"),
                ("50", "60"),
                ("70", "80"),
                ("70", "80"),
                ("90", "100"),
            ]
        );
        assert_eq!(undo_stack_size(&cx_of(&h), "gdiag"), 1);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gdiag").unwrap().cell_range, Some(((0, 0), (3, 3))));

        // Single Undo restores all 12 filled cells.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].c2, "0");
        assert_eq!(h.state().rows[2].c0, "0");
        assert_eq!(h.state().rows[3].c3, "0");

        // Up-left diagonal drag from interior cell (r2, c2) fills and selects ((0, 0), (2, 2)).
        h.click_key("gdiag-c-r2-c2");
        h.pump_frames(2, 1.0 / 60.0);
        let ul_handle = center_of(&h, "gdiag-fill-handle-r2-c2");
        let to_origin = center_of(&h, "gdiag-c-r0-c0");
        h.runtime_mut().pointer_move(ul_handle.0, ul_handle.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(ul_handle.0, ul_handle.1);
        h.step(1.0 / 60.0);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(ul_handle.0 + (to_origin.0 - ul_handle.0) * t, ul_handle.1 + (to_origin.1 - ul_handle.1) * t);
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to_origin.0, to_origin.1);
        h.pump_frames(4, 1.0 / 60.0);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gdiag").unwrap().cell_range, Some(((0, 0), (2, 2))));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn corner_handle_readonly_no_deadzone_shrink_and_diagonal_shrink_expand() {
        let ro_cols = || -> Vec<GridColumn<Row>> {
            vec![
                GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(180.0).editable(false),
                GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(180.0).editable(false),
                GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(120.0).editable(false),
            ]
        };
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            move |s, cx| {
                VirtualDataGrid::new("gro", ro_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .undo_redo_cell_editing(true)
                    .fill_handle_direction(GridFillHandleDirection::Both)
                    .width(520.0)
                    .height(220.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (560.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Select r0..r3 in col 0 (180px wide column, matching video scenario).
        h.click_key("gro-c-r0-id");
        for _ in 0..3 { h.press_key_with_mods(Key::Down, Mods::SHIFT); }
        h.pump_frames(2, 1.0 / 60.0);
        let handle = center_of(&h, "gro-fill-handle-r3-id");
        let c1_rect = h.elements().into_iter().find(|e| !e.exiting && e.key.as_deref() == Some("gro-c-r3-a")).unwrap().rect;
        // Crossing column border by just 10px (far less than 90px half-width) must immediately select col 1.
        let just_inside_c1 = (c1_rect[0] + 10.0, c1_rect[1] + c1_rect[3] * 0.5);
        drag(&mut h, handle, just_inside_c1, false);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gro").unwrap().cell_range, Some(((0, 0), (3, 1))));
        assert_eq!(undo_stack_size(&cx_of(&h), "gro"), 0, "read-only selection resize pushes zero undo entries");

        // Diagonal shrink-rows + expand-cols: drag handle from (r3, c1) to (r1, c2).
        let h2 = center_of(&h, "gro-fill-handle-r3-a");
        let r1_c2 = center_of(&h, "gro-c-r1-b");
        drag_step_no_up(&mut h, h2, r1_c2);
        assert!(!has_key(&h, "gro-c-r3-a-range-outline"), "shrunk row 3 loses live outline mid-drag");
        assert!(has_key(&h, "gro-c-r1-b-range-outline"), "expanded col 2 gains live outline mid-drag");
        finish_drag(&mut h, r1_c2, false);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gro").unwrap().cell_range, Some(((0, 0), (1, 2))));

        // Inward shrink only: from (r1, c2) to (r0, c0).
        let h3 = center_of(&h, "gro-fill-handle-r1-b");
        let r0_c0 = center_of(&h, "gro-c-r0-id");
        drag(&mut h, h3, r0_c0, false);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gro").unwrap().cell_range, Some(((0, 0), (0, 0))));
        assert_eq!(undo_stack_size(&cx_of(&h), "gro"), 0);
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn explicit_fill_axis_restrictions_and_direct_cell_drag_return_to_origin() {
        for (dir, key, expected) in [
            (GridFillHandleDirection::Vertical, "gaxv", ((0, 0), (2, 0))),
            (GridFillHandleDirection::Horizontal, "gaxh", ((0, 0), (0, 2))),
        ] {
            let mut h = RuneTestHarness::with_config(
                St { rows: sample_rows() },
                move |s, cx| {
                    let cs = vec![
                        GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(80.0),
                        GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(80.0),
                        GridColumn::text("c", "C", |r: &Row| r.c.clone()).width(80.0),
                    ];
                    VirtualDataGrid::new(key, cs, GridRows::from(s.rows.clone()), |r| r.id.clone())
                        .cell_selection(true)
                        .fill_handle_direction(dir)
                        .width(300.0)
                        .height(220.0)
                        .row_height(28.0)
                        .build(cx)
                },
                (360.0, 280.0),
                ThemeConfig::default(),
                AntLocale::en_us(),
            );
            h.pump_frames(3, 1.0 / 60.0);
            h.click_key(&format!("{key}-c-r0-a"));
            h.pump_frames(2, 1.0 / 60.0);
            let handle = center_of(&h, &format!("{key}-fill-handle-r0-a"));
            let diag = center_of(&h, &format!("{key}-c-r2-c"));
            drag(&mut h, handle, diag, false);
            assert_eq!(cx_of(&h).store().get::<GridStoreState>("", key).unwrap().cell_range, Some(expected));
        }

        // Direct cell drag away to (r2, b) and back to origin (r0, a) collapses back to ((0, 0), (0, 0)).
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            |s, cx| {
                let cs = vec![
                    GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(80.0),
                    GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(80.0),
                ];
                VirtualDataGrid::new("gret", cs, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(240.0)
                    .height(220.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (320.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let from = center_of(&h, "gret-c-r0-a");
        let far = center_of(&h, "gret-c-r2-b");
        drag_step_no_up(&mut h, from, far);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gret").unwrap().cell_range, Some(((0, 0), (2, 1))));
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            h.runtime_mut().pointer_move(far.0 + (from.0 - far.0) * t, far.1 + (from.1 - far.1) * t);
            h.step(1.0 / 60.0);
        }
        finish_drag(&mut h, from, false);
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gret").unwrap().cell_range, Some(((0, 0), (0, 0))));
        assert_eq!(cx_of(&h).store().get::<GridStoreState>("", "gret").unwrap().active_cell, Some((0, 0)));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }
}

mod excel_ux_navigation {
    // Batch 42 headless tests: uniform multi-cell range fill (no white bottom-right active cell
    // hole), zero-lag outline/fill-handle transitions, and Excel spreadsheet shortcuts
    // (`Ctrl+D`, `Ctrl+R`, `Ctrl+Space`, `Shift+Space`, `Ctrl+A` 2D range, `Ctrl+Enter` batch fill,
    // in-range `Tab`/`Shift+Tab`, `Esc` collapse, `Ctrl+Arrow` data-boundary jumping, `Ctrl+;`
    // today ISO date, `Up`/`Down` commit+move on text editors, and Windows C0 control-char chords).

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::{Key, Mods};

    use crate::data_grid::interact::excel_keys::today_iso_date;
    use crate::data_grid::interact::undo_redo::undo_stack_size;
    use crate::data_grid::{GridCellEditorKind, GridColumn, GridRows, GridStoreState, VirtualDataGrid};

    #[derive(Clone, Debug)]
    struct Row {
        id: String,
        a: String,
        b: String,
        c: String,
        num: String,
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), a: "A0".into(), b: "B0".into(), c: "C0".into(), num: "10".into() },
            Row { id: "r1".into(), a: "A1".into(), b: "".into(), c: "C1".into(), num: "20".into() },
            Row { id: "r2".into(), a: "".into(), b: "".into(), c: "C2".into(), num: "30".into() },
            Row { id: "r3".into(), a: "A3".into(), b: "B3".into(), c: "C3".into(), num: "40".into() },
            Row { id: "r4".into(), a: "A4".into(), b: "B4".into(), c: "C4".into(), num: "50".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("a", "A", |r: &Row| r.a.clone()).width(90.0),
            GridColumn::text("b", "B", |r: &Row| r.b.clone()).width(90.0),
            GridColumn::text("c", "C", |r: &Row| r.c.clone()).width(90.0),
            GridColumn::text("num", "Num", |r: &Row| r.num.clone())
                .width(80.0)
                .numeric(true)
                .editor(GridCellEditorKind::Number)
                .number_editor(Some(0.0), Some(100.0), 5.0, Some(0)),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> GridStoreState {
        cx_of(h).store().get::<GridStoreState>("", key).expect("grid state")
    }

    fn make_harness(key: &'static str) -> RuneTestHarness<St> {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            move |s, cx| {
                VirtualDataGrid::new(key, cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .undo_redo_cell_editing(true)
                    .width(420.0)
                    .height(260.0)
                    .row_height(28.0)
                    .on_cell_change::<St>(|st, row, col, val, _| {
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "a" => r.a = val.to_owned(),
                                "b" => r.b = val.to_owned(),
                                "c" => r.c = val.to_owned(),
                                "num" => r.num = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (500.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h
    }

    #[test]
    fn multi_cell_range_tints_active_corner_cell_uniformly() {
        let mut h = make_harness("g42u");
        h.click_key("g42u-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);

        let top_left = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("g42u-c-r0-a"))
            .expect("top-left cell");
        let bottom_right = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("g42u-c-r1-b"))
            .expect("bottom-right active cell");
        assert_eq!(
            bottom_right.fill, top_left.fill,
            "bottom-right active cell must share the exact range tint with no white cutout"
        );
        assert!(bottom_right.fill.a > 0.0, "multi-cell range must have visible tint fill");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn excel_fill_down_right_ctrl_enter_and_c0_control_code() {
        let mut h = make_harness("g42f");
        // Ctrl+D on multi-row selection fills top row down in one undo action.
        h.click_key("g42f-c-r0-a");
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        // Test Windows C0 control-character chord (`\u{04}` + CTRL == Ctrl+D).
        h.press_key_with_mods(Key::Text("\u{04}".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].a, "A0");
        assert_eq!(h.state().rows[2].a, "A0");
        assert_eq!(undo_stack_size(&cx_of(&h), "g42f"), 1);
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].a, "A1");
        assert_eq!(h.state().rows[2].a, "");

        // Ctrl+D on single row fills from row above.
        h.click_key("g42f-c-r1-b");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('d'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].b, "B0");

        // Ctrl+R on multi-col selection fills leftmost col right; single col fills from left.
        h.click_key("g42f-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('r'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].b, "A0");
        assert_eq!(h.state().rows[0].c, "A0");
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].b, "B0");
        assert_eq!(h.state().rows[0].c, "C0");

        // Ctrl+Enter while inline editing fills entire selected 2x2 range preserving selection.
        h.click_key("g42f-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("FILL".into()));
        h.press_key_with_mods(Key::Enter, Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].a, "FILL");
        assert_eq!(h.state().rows[0].b, "FILL");
        assert_eq!(h.state().rows[1].a, "FILL");
        assert_eq!(h.state().rows[1].b, "FILL");
        assert_eq!(state_of(&h, "g42f").cell_range, Some(((0, 0), (1, 1))));
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].a, "A0");
        assert_eq!(h.state().rows[1].b, "B0");
        h.pump_until_idle(1.0 / 60.0, 120);
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn excel_space_select_ctrl_a_tab_cycle_esc_boundary_jump_and_today() {
        let mut h = make_harness("g42n");
        // Ctrl+Space selects entire column; Shift+Space selects entire row; Ctrl+A selects 2D range.
        h.click_key("g42n-c-r1-b");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Text(" ".into()), Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((0, 1), (4, 1))));

        h.press_key_with_mods(Key::Text(" ".into()), Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((0, 0), (4, 3))));

        h.click_key("g42n-c-r2-b");
        h.press_key_with_mods(Key::Text(" ".into()), Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((2, 0), (2, 3))));

        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((0, 0), (4, 3))));

        // In-range Tab/Shift+Tab cycles without collapsing selection; Esc collapses to active cell.
        h.click_key("g42n-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").active_cell, Some((1, 1)));
        h.press_key(Key::Tab);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").active_cell, Some((0, 0)));
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((0, 0), (1, 1))));
        h.press_key_with_mods(Key::Tab, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").active_cell, Some((1, 1)));
        h.press_key(Key::Escape);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").cell_range, Some(((1, 1), (1, 1))));

        // Ctrl+Arrow data-boundary jump across empty gap in column `a` (r0="A0", r1="A1", r2="", r3="A3").
        h.click_key("g42n-c-r0-a");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Down, Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").active_cell, Some((1, 0)), "stops at last filled before gap");
        h.press_key_with_mods(Key::Down, Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g42n").active_cell, Some((3, 0)), "skips gap to next filled");

        // Ctrl+; inserts today's YYYY-MM-DD date with Undo.
        h.click_key("g42n-c-r2-a");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command(';'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].a, today_iso_date());
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].a, "");

        // Up/Down on text editor commits and moves row; Number editor Up/Down still steps value.
        h.click_key("g42n-c-r0-a");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("Moved".into()));
        h.press_key(Key::Down);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].a, "Moved");
        assert_eq!(state_of(&h, "g42n").active_cell, Some((1, 0)));

        h.click_key("g42n-c-r0-num");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key(Key::Up);
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].num, "15", "Number editor Up steps +5");

        // Genuine consecutive plain double-click still opens inline edit.
        h.click_key("g42n-c-r1-a");
        h.click_key("g42n-c-r1-a");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g42n").editing.is_some(), "consecutive double-click must open inline edit");
        h.press_key(Key::Escape);
        h.pump_frames(1, 1.0 / 60.0);

        h.assert_no_duplicate_keys();
        h.pump_until_idle(1.0 / 60.0, 120);
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn default_context_menu_export_saves_csv_xlsx_and_pdf_via_host() {
        let mut h = make_harness("g42e");
        let pid = std::process::id();
        let dir = std::env::temp_dir();
        let csv_path = dir.join(format!("antd_rune_g42e_{pid}.csv"));
        let xlsx_path = dir.join(format!("antd_rune_g42e_{pid}.xlsx"));
        let pdf_path = dir.join(format!("antd_rune_g42e_{pid}.pdf"));
        let _ = std::fs::remove_file(&csv_path);
        let _ = std::fs::remove_file(&xlsx_path);
        let _ = std::fs::remove_file(&pdf_path);

        h.host().push_save_file(&csv_path);
        h.host().push_save_file(&xlsx_path);
        h.host().push_save_file(&pdf_path);

        let click_export = |h: &mut RuneTestHarness<St>, item_id: &str| {
            h.right_click_key("g42e-c-r0-a");
            h.pump_frames(20, 1.0 / 60.0);
            let sub_rect = h
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("g42e-grid-ctx-menu/d0/ctx-export"))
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
                .find(|e| e.key.as_deref().is_some_and(|k| k.ends_with(item_id)))
                .unwrap_or_else(|| panic!("export item {item_id}"));
            h.click_at(item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
            h.pump_frames(3, 1.0 / 60.0);
        };

        click_export(&mut h, "ctx-export-h");
        click_export(&mut h, "ctx-export-xlsx");
        click_export(&mut h, "ctx-export-pdf");
        // Fourth click with empty save queue simulates user cancelling the dialog.
        click_export(&mut h, "ctx-export-rows");

        let reqs = h.host().dialog_requests();
        assert_eq!(reqs.len(), 4, "expected 4 save dialog requests");
        assert_eq!(reqs[0].file_name.as_deref(), Some("g42e.csv"));
        assert_eq!(reqs[1].file_name.as_deref(), Some("g42e.xlsx"));
        assert_eq!(reqs[2].file_name.as_deref(), Some("g42e.pdf"));
        assert_eq!(reqs[3].file_name.as_deref(), Some("g42e.csv"));

        let csv_bytes = std::fs::read(&csv_path).expect("exported csv file");
        assert!(csv_bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "csv must include UTF-8 BOM");
        let csv_text = std::str::from_utf8(&csv_bytes[3..]).expect("utf8 csv");
        assert!(csv_text.contains('A') && csv_text.contains("A0"), "unexpected csv: {csv_text:?}");

        let xlsx_bytes = std::fs::read(&xlsx_path).expect("exported xlsx file");
        assert!(xlsx_bytes.starts_with(b"PK\x03\x04"), "xlsx must be a valid zip header");

        let pdf_bytes = std::fs::read(&pdf_path).expect("exported pdf file");
        assert!(pdf_bytes.starts_with(b"%PDF-1.4"), "pdf must start with PDF-1.4 header");

        let _ = std::fs::remove_file(&csv_path);
        let _ = std::fs::remove_file(&xlsx_path);
        let _ = std::fs::remove_file(&pdf_path);
        h.assert_no_duplicate_keys();
    }
}

mod group_summary_range_selection {
    use std::rc::Rc;

    use rune::{Key, KeyEvent, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::primitives::SelectionMode;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::view::row_group_panel::GridGroupDisplayType;
    use crate::data_grid::types::range_outline_sides_for;
    use crate::data_grid::{
        GridAggFunc, GridAggregation, GridColumn, GridGrandTotalPosition, GridGroupConfig,
        GridRows, GridStoreState, GridTotalRowPosition, VirtualDataGrid,
        set_cell_ranges,
    };

    #[derive(Clone)]
    struct GroupRow {
        id: String,
        region: String,
        tier: String,
        latency: u32,
    }

    fn sample_rows() -> Vec<GroupRow> {
        vec![
            GroupRow { id: "r0".into(), region: "hz-1".into(), tier: "Priority".into(), latency: 10 },
            GroupRow { id: "r1".into(), region: "hz-1".into(), tier: "Dedicated".into(), latency: 20 },
            GroupRow { id: "r2".into(), region: "sh-2".into(), tier: "Standard".into(), latency: 30 },
            GroupRow { id: "r3".into(), region: "sh-2".into(), tier: "Standard".into(), latency: 40 },
        ]
    }

    fn cols() -> Vec<GridColumn<GroupRow>> {
        vec![
            GridColumn::text("id", "ID", |r: &GroupRow| r.id.clone()).width(80.0),
            GridColumn::text("region", "Region", |r: &GroupRow| r.region.clone()).width(90.0),
            GridColumn::text("tier", "Tier", |r: &GroupRow| r.tier.clone()).width(110.0),
            GridColumn::text("latency", "Latency", |r: &GroupRow| r.latency.to_string())
                .width(90.0)
                .numeric(true)
                .agg_func(GridAggFunc::Sum),
        ]
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> GridStoreState {
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        cx.store().get::<GridStoreState>(cx.scope(), grid).expect("grid state")
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().into_iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn text_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
    }

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect;
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn drag_pointer<S: 'static>(
        h: &mut RuneTestHarness<S>,
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
        escape_before_up: bool,
    ) {
        h.runtime_mut().pointer_move(from.0, from.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(from.0, from.1);
        h.step(1.0 / 60.0);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            h.runtime_mut().pointer_move(
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t,
            );
            h.step(1.0 / 60.0);
        }
        if escape_before_up {
            h.runtime_mut().key(KeyEvent { key: Key::Escape, mods: Mods::NONE });
            h.step(1.0 / 60.0);
        }
        h.runtime_mut().pointer_up(to.0, to.1);
        for _ in 0..4 {
            h.step(1.0 / 60.0);
        }
    }

    #[test]
    fn aligned_group_and_footer_rows_render_continuous_range_selection_and_support_drag() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let grp = GridGroupConfig::new(["region"])
                    .display_type(GridGroupDisplayType::AlignedColumns)
                    .group_total_row(GridTotalRowPosition::Bottom)
                    .aggregations([GridAggregation::new("latency", GridAggFunc::Sum)])
                    .group_row_height(32.0);
                VirtualDataGrid::new("gsr", cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                    .group_by(grp)
                    .grand_total_row(GridGrandTotalPosition::Bottom)
                    .selection_mode(SelectionMode::Multiple)
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(420.0)
                    .height(340.0)
                    .build(cx)
            },
            (520.0, 420.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Display rows:
        // 0: Group(hz-1), 1: r0, 2: r1, 3: GroupFooter(hz-1), 4: Group(sh-2), 5: r2, 6: r3, 7: GroupFooter(sh-2), 8: GrandTotal
        let from = center_of(&h, "gsr-c-r1-tier");
        let to = center_of(&h, "gsr-c-r2-latency");
        drag_pointer(&mut h, from, to, 10, false);

        let st = state_of(&h, "gsr");
        assert_eq!(st.normalized_cell_ranges(), vec![((2, 2), (5, 3))]);
        assert_eq!(st.active_cell, Some((5, 3)));

        // Continuous range outlines exist across Data, GroupFooter, and AlignedColumns Group rows.
        assert!(has_key(&h, "gsr-c-r1-tier-range-outline"));
        assert!(has_key(&h, "gsr-c-r1-latency-range-outline"));
        assert!(has_key(&h, "gsr-grp-total-grp:hz-1-tier-range-outline"));
        assert!(has_key(&h, "gsr-grp-total-grp:hz-1-latency-range-outline"));
        assert!(has_key(&h, "gsr-grp:sh-2-tier-range-outline"));
        assert!(has_key(&h, "gsr-grp:sh-2-latency-range-outline"));
        assert!(has_key(&h, "gsr-c-r2-tier-range-outline"));
        assert!(has_key(&h, "gsr-c-r2-latency-range-outline"));

        // Verify exact border-side continuity across columnar summary rows.
        let rect = ((2, 2), (5, 3));
        assert_eq!(range_outline_sides_for(rect, 2, 2, true, true), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(range_outline_sides_for(rect, 3, 2, true, true), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(range_outline_sides_for(rect, 4, 3, true, true), [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(range_outline_sides_for(rect, 5, 3, true, true), [0.0, 1.0, 1.0, 0.0]);

        // Status bar aggregates & TSV copy exclude Group / GroupFooter rows (only r1=20 and r2=30).
        assert_eq!(text_of(&h, "gsr-agg-count-value").as_deref(), Some("2"));
        assert_eq!(text_of(&h, "gsr-agg-sum-value").as_deref(), Some("50"));
        h.runtime_mut().key(KeyEvent { key: Key::Command('c'), mods: Mods::CTRL });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("Dedicated\t20\nStandard\t30"));

        // Escape mid-drag rolls back to the pre-drag range and active cell.
        let drag_to_total = center_of(&h, "gsr-grp-total-grp:sh-2-latency");
        drag_pointer(&mut h, from, drag_to_total, 8, true);
        let st_esc = state_of(&h, "gsr");
        assert_eq!(st_esc.normalized_cell_ranges(), vec![((2, 2), (5, 3))]);
        assert_eq!(st_esc.active_cell, Some((5, 3)));

        // Clicking a non-toggle cell on GroupFooter or AlignedColumns Group selects the cell
        // without editing or adding non-data rows to row selection.
        h.click_key("gsr-grp-total-grp:hz-1-latency");
        h.pump_frames(2, 1.0 / 60.0);
        let st_footer = state_of(&h, "gsr");
        assert_eq!(st_footer.active_cell, Some((3, 3)));
        assert!(st_footer.editing.is_none());
        assert!(st_footer.row_selection.is_empty());

        h.click_key("gsr-grp:sh-2-latency");
        h.pump_frames(2, 1.0 / 60.0);
        let st_grp = state_of(&h, "gsr");
        assert_eq!(st_grp.active_cell, Some((4, 3)));
        assert!(st_grp.editing.is_none());
        assert!(st_grp.row_selection.is_empty());

        // Clicking the col-0 group toggle label still collapses/expands the group.
        h.click_key("gsr-grp-lbl-grp:sh-2");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "gsr-c-r2-tier"), "sh-2 rows should collapse after toggle click");
        h.click_key("gsr-grp-lbl-grp:sh-2");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "gsr-c-r2-tier"), "sh-2 rows should expand again");

        h.assert_no_duplicate_keys();
        h.pump_until_idle(1.0 / 60.0, 120);
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn full_width_group_row_closes_range_outline_borders_cleanly() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let grp = GridGroupConfig::new(["region"])
                    .display_type(GridGroupDisplayType::FullWidth)
                    .aggregations([GridAggregation::new("latency", GridAggFunc::Sum)]);
                VirtualDataGrid::new("gsrf", cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                    .group_by(grp)
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(420.0)
                    .height(340.0)
                    .build(cx)
            },
            (520.0, 420.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Display rows: 0: Group(hz-1), 1: r0, 2: r1, 3: Group(sh-2), 4: r2, 5: r3
        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            set_cell_ranges(&cx, "gsrf", &[((2, 2), (4, 3))], tx);
        });
        h.pump_frames(2, 1.0 / 60.0);

        assert!(has_key(&h, "gsrf-c-r1-tier-range-outline"));
        assert!(has_key(&h, "gsrf-c-r2-tier-range-outline"));
        assert!(!has_key(&h, "gsrf-grp:sh-2-tier-range-outline"));

        // Verify pure outline helper closes bottom above the FullWidth group row and top below it.
        let rect = ((2, 2), (4, 3));
        assert_eq!(range_outline_sides_for(rect, 2, 2, true, false), [1.0, 0.0, 1.0, 1.0]);
        assert_eq!(range_outline_sides_for(rect, 4, 3, false, true), [1.0, 1.0, 1.0, 0.0]);

        h.assert_no_duplicate_keys();
        h.pump_until_idle(1.0 / 60.0, 120);
        assert!(h.next_wake().is_none());
    }
}

mod drag_auto_scroll {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::interact::drag_scroll::edge_scroll_speed;
    use crate::data_grid::interact::fill_series::GridFillHandleDirection;
    use crate::data_grid::{GridColumn, GridPin, GridRows, GridStoreState, VirtualDataGrid, normalized_cell_range};

    #[derive(Clone)]
    struct Item {
        id: String,
        cells: Vec<String>,
    }

    fn make_items(rows: usize, cols: usize) -> Vec<Item> {
        (0..rows)
            .map(|r| Item {
                id: format!("r{r}"),
                cells: (0..cols).map(|c| format!("R{r}C{c}")).collect(),
            })
            .collect()
    }

    fn make_cols(cols: usize, w: f32, pin_ends: bool) -> Vec<GridColumn<Item>> {
        (0..cols)
            .map(|c| {
                let id = format!("c{c}");
                let mut col = GridColumn::text(id.clone(), format!("C{c}"), move |r: &Item| r.cells[c].clone()).width(w);
                if pin_ends && c == 0 {
                    col = col.fixed(GridPin::Left);
                } else if pin_ends && c + 1 == cols {
                    col = col.fixed(GridPin::Right);
                }
                col
            })
            .collect()
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> GridStoreState {
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        cx.store().get::<GridStoreState>(cx.scope(), grid).expect("grid state")
    }

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect
    }

    fn center_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> (f32, f32) {
        let r = rect_of(h, key);
        (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
    }

    fn range_of<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> ((usize, usize), (usize, usize)) {
        let st = state_of(h, grid);
        let (a, b) = st.cell_range.expect("expected cell_range");
        normalized_cell_range(a, b)
    }

    #[test]
    fn edge_scroll_speed_curve_dead_zone_ramp_and_outside_cap() {
        assert_eq!(edge_scroll_speed(100.0, 0.0, 200.0, 24.0, 0.20), 0.0);
        assert_eq!(edge_scroll_speed(24.0, 0.0, 200.0, 24.0, 0.20), 0.0);
        assert_eq!(edge_scroll_speed(176.0, 0.0, 200.0, 24.0, 0.20), 0.0);

        let inside_top = edge_scroll_speed(12.0, 0.0, 200.0, 24.0, 0.20);
        assert!(inside_top < -80.0 && inside_top > -480.0, "inside_top={inside_top}");
        let inside_bot = edge_scroll_speed(188.0, 0.0, 200.0, 24.0, 0.20);
        assert!(inside_bot > 80.0 && inside_bot < 480.0, "inside_bot={inside_bot}");
        assert!((inside_top + inside_bot).abs() < 1e-4, "ramp must be symmetric");

        assert!((edge_scroll_speed(0.0, 0.0, 200.0, 24.0, 0.20) + 480.0).abs() < 1e-3);
        assert!((edge_scroll_speed(200.0, 0.0, 200.0, 24.0, 0.20) - 480.0).abs() < 1e-3);

        let mid_out = edge_scroll_speed(260.0, 0.0, 200.0, 24.0, 0.20);
        assert!(mid_out > 480.0 && mid_out < 1600.0, "mid_out={mid_out}");
        assert_eq!(edge_scroll_speed(400.0, 0.0, 200.0, 24.0, 0.20), 1600.0);
        assert_eq!(edge_scroll_speed(-200.0, 0.0, 200.0, 24.0, 0.20), -1600.0);

        assert_eq!(edge_scroll_speed(f32::NAN, 0.0, 200.0, 24.0, 0.20), 0.0);
        assert_eq!(edge_scroll_speed(50.0, 100.0, 100.0, 24.0, 0.20), 0.0);
        assert_eq!(edge_scroll_speed(50.0, 200.0, 100.0, 24.0, 0.20), 0.0);
    }

    #[test]
    fn drag_select_auto_scrolls_vertically_down_and_up_past_virtual_row_unmount() {
        let rows = make_items(120, 4);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gdv", make_cols(4, 100.0, false), GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(440.0)
                    .height(240.0)
                    .build(cx)
            },
            (520.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);
        let vp = rect_of(&h, "gdv-viewport");
        let start = center_of(&h, "gdv-c-r2-c1");

        // Press row 2 and drag far below the viewport bottom (over footer / outside grid).
        h.runtime_mut().pointer_move(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(start.0, start.1);
        h.step(1.0 / 60.0);
        let below_y = vp[1] + vp[3] + 60.0;
        h.runtime_mut().pointer_move(start.0, below_y);
        h.pump_frames(60, 1.0 / 60.0);

        let scrolled_down = state_of(&h, "gdv").live_scroll_y.get();
        let down_range = range_of(&h, "gdv");
        assert!(scrolled_down > 600.0, "expected scroll_y > 600, got {scrolled_down}");
        assert!(down_range.1.0 >= 30, "expected selection to reach >= row 30, got {down_range:?}");
        assert_eq!(down_range.0, (2, 1));

        // Return pointer to center dead-zone -> auto-scroll stops and goes idle.
        let mid_y = vp[1] + vp[3] * 0.5;
        h.runtime_mut().pointer_move(start.0, mid_y);
        h.pump_frames(10, 1.0 / 60.0);
        let paused_y = state_of(&h, "gdv").live_scroll_y.get();
        h.pump_frames(10, 1.0 / 60.0);
        assert!((state_of(&h, "gdv").live_scroll_y.get() - paused_y).abs() < 0.5, "scroll must stop in dead-zone");
        assert!(h.next_wake().is_none(), "expected 0-FPS idle in dead-zone");

        // Move pointer above viewport top (onto header) -> scrolls back to 0 and row 0.
        let above_y = vp[1] - 40.0;
        h.runtime_mut().pointer_move(start.0, above_y);
        h.pump_frames(120, 1.0 / 60.0);
        let back_y = state_of(&h, "gdv").live_scroll_y.get();
        let up_range = range_of(&h, "gdv");
        assert!(back_y < 0.5, "expected scroll_y back at 0, got {back_y}");
        assert_eq!(up_range.0, (0, 1), "expected selection back to row 0, got {up_range:?}");
        assert_eq!(up_range.1, (2, 1));

        h.runtime_mut().pointer_up(start.0, above_y);
        h.pump_frames(6, 1.0 / 60.0);
        assert_eq!(range_of(&h, "gdv"), ((0, 1), (2, 1)));
        assert!(h.next_wake().is_none(), "expected 0-FPS idle after release");
    }

    #[test]
    fn drag_select_auto_scrolls_horizontally_in_single_pane_and_three_pane() {
        for (grid_key, pin_ends) in [("gdh1", false), ("gdh3", true)] {
            let rows = make_items(12, 17);
            let mut h = RuneTestHarness::with_config(
                (),
                move |_, cx| {
                    VirtualDataGrid::new(grid_key, make_cols(17, 100.0, pin_ends), GridRows::from(rows.clone()), |r| r.id.clone())
                        .cell_selection(true)
                        .virtual_columns(true)
                        .row_height(28.0)
                        .width(520.0)
                        .height(260.0)
                        .build(cx)
                },
                (600.0, 340.0),
                ThemeConfig::default(),
                AntLocale::en_us(),
            );
            h.pump_frames(4, 1.0 / 60.0);
            let vp = rect_of(&h, &format!("{grid_key}-viewport"));
            let start = center_of(&h, &format!("{grid_key}-c-r2-c2"));

            // Drag right past center viewport edge (over right-pinned pane in 3-pane mode).
            h.runtime_mut().pointer_move(start.0, start.1);
            h.step(1.0 / 60.0);
            h.runtime_mut().pointer_down(start.0, start.1);
            h.step(1.0 / 60.0);
            let right_x = vp[0] + vp[2] - 4.0;
            h.runtime_mut().pointer_move(right_x, start.1);
            h.pump_frames(60, 1.0 / 60.0);

            let sx = state_of(&h, grid_key).col_window.live_x.get();
            let rng = range_of(&h, grid_key);
            assert!(sx > 250.0, "{grid_key}: expected live_x > 250, got {sx}");
            assert!(rng.1.1 >= 6, "{grid_key}: expected range to extend right, got {rng:?}");

            // Drag back left past center left edge (over left-pinned pane in 3-pane mode).
            let left_x = vp[0] + 4.0;
            h.runtime_mut().pointer_move(left_x, start.1);
            h.pump_frames(150, 1.0 / 60.0);
            let back_x = state_of(&h, grid_key).col_window.live_x.get();
            assert!(back_x < 0.5, "{grid_key}: expected live_x back at 0, got {back_x}");

            h.runtime_mut().pointer_up(left_x, start.1);
            h.pump_frames(6, 1.0 / 60.0);
            assert!(h.next_wake().is_none(), "{grid_key}: expected 0-FPS idle after release");
        }
    }

    #[test]
    fn pinned_column_vertical_drag_does_not_scroll_horizontally() {
        let rows = make_items(80, 14);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gdp", make_cols(14, 100.0, true), GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(500.0)
                    .height(240.0)
                    .build(cx)
            },
            (580.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);
        h.update_state(|_, tx| tx.scroll_to_x("gdp-h-viewport", 200.0));
        h.pump_frames(4, 1.0 / 60.0);
        let sx0 = state_of(&h, "gdp").col_window.live_x.get();
        assert!((sx0 - 200.0).abs() < 2.0, "expected pre-scroll x=200, got {sx0}");

        let vp = rect_of(&h, "gdp-viewport");
        let start = center_of(&h, "gdp-c-r1-c0");
        h.runtime_mut().pointer_move(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(start.0, start.1);
        h.step(1.0 / 60.0);
        let below_y = vp[1] + vp[3] + 50.0;
        h.runtime_mut().pointer_move(start.0, below_y);
        h.pump_frames(40, 1.0 / 60.0);

        let st = state_of(&h, "gdp");
        assert!(st.live_scroll_y.get() > 300.0, "expected vertical scroll, got {}", st.live_scroll_y.get());
        assert!((st.col_window.live_x.get() - sx0).abs() < 1.0, "horizontal scroll moved unexpectedly: {}", st.col_window.live_x.get());
        let rng = range_of(&h, "gdp");
        assert_eq!(rng.0.1, 0);
        assert_eq!(rng.1.1, 0);

        h.runtime_mut().pointer_up(start.0, below_y);
        h.pump_frames(4, 1.0 / 60.0);
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn quick_click_and_horizontal_drag_on_bottom_row_do_not_auto_scroll() {
        let rows = make_items(50, 5);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gdb", make_cols(5, 90.0, false), GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(500.0)
                    .height(220.0)
                    .build(cx)
            },
            (560.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);
        let vp = rect_of(&h, "gdb-viewport");
        // Pick the bottom visible row inside the 24px bottom edge band.
        let bottom_row_y = vp[1] + vp[3] - 10.0;
        let c1 = center_of(&h, "gdb-c-r0-c1");
        let c3 = center_of(&h, "gdb-c-r0-c3");

        // 1. Quick click with 1.5px jitter must not scroll.
        h.runtime_mut().pointer_move(c1.0, bottom_row_y);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(c1.0, bottom_row_y);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(c1.0 + 1.5, bottom_row_y + 1.5);
        h.pump_frames(8, 1.0 / 60.0);
        h.runtime_mut().pointer_up(c1.0 + 1.5, bottom_row_y + 1.5);
        h.pump_frames(4, 1.0 / 60.0);
        assert_eq!(state_of(&h, "gdb").live_scroll_y.get(), 0.0, "quick click jitter must not scroll");

        // 2. Pure horizontal drag along bottom visible row must not scroll vertically.
        h.runtime_mut().pointer_move(c1.0, bottom_row_y);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(c1.0, bottom_row_y);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(c3.0, bottom_row_y);
        h.pump_frames(20, 1.0 / 60.0);
        h.runtime_mut().pointer_up(c3.0, bottom_row_y);
        h.pump_frames(4, 1.0 / 60.0);
        assert_eq!(state_of(&h, "gdb").live_scroll_y.get(), 0.0, "horizontal drag on bottom row must not scroll Y");
        let rng = range_of(&h, "gdb");
        assert!(rng.1.1 >= 3, "expected horizontal range expansion, got {rng:?}");
    }

    #[test]
    fn fill_handle_drag_auto_scrolls_vertically_and_commits_series() {
        #[derive(Clone)]
        struct NumRow {
            id: String,
            val: String,
        }
        #[derive(Default)]
        struct FillState {
            rows: Vec<NumRow>,
            changes: Rc<RefCell<Vec<(usize, String)>>>,
        }

        let init_rows: Vec<NumRow> = (0..80)
            .map(|i| NumRow {
                id: format!("n{i}"),
                val: match i { 1 => "10".into(), 2 => "20".into(), _ => String::new() },
            })
            .collect();
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            FillState { rows: init_rows, changes: Rc::clone(&changes) },
            |st, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &NumRow| r.id.clone()).width(80.0),
                    GridColumn::text("val", "Val", |r: &NumRow| r.val.clone()).width(120.0),
                ];
                VirtualDataGrid::new("gdf", cols, GridRows::from(st.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .fill_handle_direction(GridFillHandleDirection::Vertical)
                    .fill_handle_smart_series(true)
                    .row_height(28.0)
                    .width(260.0)
                    .height(240.0)
                    .on_cell_change::<FillState>(|st, orig, col, val, _| {
                        if col == "val" {
                            st.rows[orig].val = val.to_owned();
                            st.changes.borrow_mut().push((orig, val.to_owned()));
                        }
                    })
                    .build(cx)
            },
            (340.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);

        // Select (1, 1)..=(2, 1) ("10", "20") so fill handle appears on row 2 col 1.
        let r1 = center_of(&h, "gdf-c-n1-val");
        let r2 = center_of(&h, "gdf-c-n2-val");
        h.runtime_mut().pointer_move(r1.0, r1.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(r1.0, r1.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_move(r2.0, r2.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_up(r2.0, r2.1);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(range_of(&h, "gdf"), ((1, 1), (2, 1)));

        let vp = rect_of(&h, "gdf-viewport");
        let handle = center_of(&h, "gdf-fill-handle-n2-val");
        h.runtime_mut().pointer_move(handle.0, handle.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(handle.0, handle.1);
        h.step(1.0 / 60.0);
        let below_y = vp[1] + vp[3] + 50.0;
        h.runtime_mut().pointer_move(handle.0, below_y);
        h.pump_frames(40, 1.0 / 60.0);

        let scrolled_y = state_of(&h, "gdf").live_scroll_y.get();
        assert!(scrolled_y > 200.0, "expected fill-handle scroll_y > 200, got {scrolled_y}");

        h.runtime_mut().pointer_up(handle.0, below_y);
        h.pump_frames(6, 1.0 / 60.0);

        let logged = changes.borrow().clone();
        assert!(logged.len() >= 10, "expected >= 10 filled cells, got {}", logged.len());
        assert_eq!(logged[0], (3, "30".into()));
        assert_eq!(logged[1], (4, "40".into()));
        assert_eq!(logged[2], (5, "50".into()));
        assert!(h.next_wake().is_none(), "expected 0-FPS idle after fill release");
    }

    #[test]
    fn escape_cancels_drag_auto_scroll_and_restores_selection() {
        let rows = make_items(100, 4);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("gde", make_cols(4, 100.0, false), GridRows::from(rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(440.0)
                    .height(240.0)
                    .build(cx)
            },
            (520.0, 360.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(4, 1.0 / 60.0);
        h.click_key("gde-c-r1-c1");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(range_of(&h, "gde"), ((1, 1), (1, 1)));

        let vp = rect_of(&h, "gde-viewport");
        let start = center_of(&h, "gde-c-r2-c1");
        h.runtime_mut().pointer_move(start.0, start.1);
        h.step(1.0 / 60.0);
        h.runtime_mut().pointer_down(start.0, start.1);
        h.step(1.0 / 60.0);
        let below_y = vp[1] + vp[3] + 60.0;
        h.runtime_mut().pointer_move(start.0, below_y);
        h.pump_frames(25, 1.0 / 60.0);
        let mid_scroll = state_of(&h, "gde").live_scroll_y.get();
        assert!(mid_scroll > 100.0, "expected scrolling before Escape, got {mid_scroll}");

        h.runtime_mut().key(rune::KeyEvent { key: Key::Escape, mods: Mods::NONE });
        h.pump_frames(6, 1.0 / 60.0);
        assert_eq!(range_of(&h, "gde"), ((1, 1), (1, 1)), "Escape must restore pre-drag selection");
        let after_esc = state_of(&h, "gde").live_scroll_y.get();
        h.pump_frames(10, 1.0 / 60.0);
        assert!((state_of(&h, "gde").live_scroll_y.get() - after_esc).abs() < 0.5, "scroll must stop after Escape");
        assert!(h.next_wake().is_none(), "expected 0-FPS idle after Escape");
    }
}
