//! Find bar, filter tool panel, multi-filter, and advanced filter expression tests.

mod find_bar_and_search {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridCellEditorKind, GridColumn, GridColumnGroup, GridFindOptions, GridRows, VirtualDataGrid,
        find_active_match, find_clear_active, find_go_to, find_next, find_previous, find_refresh,
        find_set_options, find_set_search_value, find_state, find_total_matches,
    };

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn text_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
    }

    fn label_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.label.or(e.accessible_name))
    }

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element `{key}`"))
            .rect
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[derive(Clone)]
    struct FRow {
        id: String,
        name: String,
        dept: String,
        note: String,
    }

    fn f_rows() -> Vec<FRow> {
        vec![
            FRow { id: "r0".into(), name: "Alpha".into(), dept: "East".into(), note: "apple".into() },
            FRow { id: "r1".into(), name: "Beta".into(), dept: "West".into(), note: "Pineapple".into() },
            FRow { id: "r2".into(), name: "Gamma".into(), dept: "East".into(), note: "Banana".into() },
        ]
    }

    fn f_cols() -> Vec<GridColumn<FRow>> {
        vec![
            GridColumn::text("id", "ID", |r: &FRow| r.id.clone()).width(60.0),
            GridColumn::text("name", "Name", |r: &FRow| r.name.clone()).width(110.0),
            GridColumn::text("dept", "Dept", |r: &FRow| r.dept.clone()).width(90.0),
            GridColumn::text("note", "Note", |r: &FRow| r.note.clone()).width(120.0),
        ]
    }

    #[test]
    fn find_bar_search_navigation_case_toggle_wrap_and_highlights() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g8f", f_cols(), GridRows::from(f_rows()), |r| r.id.clone())
                    .show_find_bar(true)
                    .row_height(30.0)
                    .width(520.0)
                    .height(240.0)
                    .build(cx)
            },
            (600.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g8f-find-bar"), "show_find_bar(true) mounts the Find bar");
        assert!(has_key(&h, "g8f-find-input"));
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some(""));
        let chrome = rect_of(&h, "g8f-find-chrome/box");
        let case_btn = rect_of(&h, "g8f-find-case");
        let empty_gap = case_btn[0] - (chrome[0] + chrome[2]);
        assert!(
            (4.0..=10.0).contains(&empty_gap),
            "expected compact gap between search input and Aa when query is empty, got {empty_gap}"
        );

        h.click_key("g8f-find-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("a");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("0/12"));
        let chrome = rect_of(&h, "g8f-find-chrome/box");
        let count_rect = rect_of(&h, "g8f-find-count");
        let case_btn = rect_of(&h, "g8f-find-case");
        assert!(
            count_rect[0] >= chrome[0] + chrome[2] && count_rect[0] + count_rect[2] <= case_btn[0],
            "expected find count between chrome ({chrome:?}) and Aa ({case_btn:?}), got {count_rect:?}"
        );
        assert!(has_key(&h, "g8f-c-r0-name-find-0"), "Alpha first match highlighted");
        assert!(has_key(&h, "g8f-c-r0-name-find-1"), "multi-match per cell highlighted");
        assert!(has_key(&h, "g8f-c-r2-note-find-2"), "Banana third match highlighted");
        assert!(!has_key(&h, "g8f-c-r0-id-find-0"), "non-matching cell has no highlight");
        let cx = cx_of(&h);
        assert_eq!(find_total_matches(&cx, "g8f"), 12);
        assert_eq!(find_state(&cx, "g8f").active_match, None);

        h.click_key("g8f-find-next");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("1/12"));
        let cx = cx_of(&h);
        let active = find_active_match(&cx, "g8f").expect("active match after next");
        assert_eq!(active.display_row, 0);
        assert_eq!(active.column_id, "name");
        assert_eq!(active.num_in_match, 1);
        assert_eq!(active.num_overall, 1);

        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            assert!(find_go_to(&cx, "g8f", 8, tx), "go to overall match 8");
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("8/12"));
        let cx = cx_of(&h);
        let active = find_active_match(&cx, "g8f").expect("active match 8");
        assert_eq!(active.display_row, 2);
        assert_eq!(active.column_id, "name");
        assert_eq!(active.num_in_match, 2);
        assert_eq!(active.num_overall, 8);
        assert!(has_key(&h, "g8f-c-r2-name-find-1"));
        let mut invalid_goto = true;
        h.update_state(|_, tx| {
            invalid_goto = find_go_to(&cx, "g8f", 99, tx);
        });
        assert!(!invalid_goto, "out-of-range findGoTo is ignored");

        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            assert!(find_go_to(&cx, "g8f", 12, tx));
        });
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("12/12"));
        h.click_key("g8f-find-next");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("1/12"), "next wraps to first");
        h.click_key("g8f-find-prev");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("12/12"), "previous wraps to last");

        // Enter / Shift+Enter inside the find input navigate matches.
        h.click_key("g8f-find-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("1/12"));
        h.press_key_with_mods(Key::Enter, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("12/12"));

        // Match case: query "A" matches 12 case-insensitively, and only the uppercase A in Alpha
        // with case sensitivity on; changing options wipes active match.
        h.click_key("g8f-find-clear");
        h.pump_frames(1, 1.0 / 60.0);
        h.click_key("g8f-find-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("A");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("0/12"));
        h.click_key("g8f-find-case");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("0/1"));
        assert!(has_key(&h, "g8f-c-r0-name-find-0"));
        assert!(!has_key(&h, "g8f-c-r1-name-find-0"));
        h.click_key("g8f-find-case");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("0/12"));

        // Clear button resets query and removes all highlights.
        h.click_key("g8f-find-clear");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some(""));
        assert!(!has_key(&h, "g8f-c-r0-name-find-0"));

        // Escape closes the Find bar, clears the query, and returns focus to the grid frame.
        h.click_key("g8f-find-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("East");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8f-find-count").as_deref(), Some("0/2"));
        h.press_key(Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g8f-find-bar"), "Escape closes Find bar");
        assert!(
            h.elements().iter().any(|e| e.key.as_deref() == Some("g8f-frame") && e.focused),
            "Escape returns focus to grid"
        );

        // Ctrl+F reopens the Find bar and focuses its input.
        h.press_key_with_mods(Key::Text("f".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g8f-find-bar"), "Ctrl+F opens Find bar");
        assert!(
            h.elements().iter().any(|e| e.key.as_deref() == Some("g8f-find-input") && e.focused),
            "Ctrl+F focuses Find input"
        );
        h.click_key("g8f-find-close");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g8f-find-bar"));
        assert_eq!(label_of(&h, "g8f-find-next").as_deref(), None, "button gone after close");

        h.pump_frames(30, 1.0 / 30.0);
        assert!(h.next_wake().is_none(), "Find bar idle must settle to 0 FPS");
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct ERow {
        id: String,
        name: String,
    }

    #[derive(Default)]
    struct ESt {
        rows: Vec<ERow>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
    }

    fn make_edit_rows() -> Vec<ERow> {
        vec![
            ERow { id: "r0".into(), name: "Alpha".into() },
            ERow { id: "r1".into(), name: "Beta".into() },
            ERow { id: "r2".into(), name: "Gamma".into() },
        ]
    }

    #[test]
    fn find_cache_recomputes_after_inline_edit_and_relocates_active_match() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            ESt { rows: make_edit_rows(), changes: Rc::clone(&changes) },
            |s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &ERow| r.id.clone()).width(60.0),
                    GridColumn::text("name", "Name", |r: &ERow| r.name.clone())
                        .width(160.0)
                        .editor(GridCellEditorKind::Text),
                ];
                VirtualDataGrid::new("g8e", cols, GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .find_search_value("a")
                    .show_find_bar(true)
                    .row_height(30.0)
                    .width(300.0)
                    .height(200.0)
                    .on_cell_change::<ESt>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if col == "name"
                            && let Some(row) = st.rows.get_mut(orig)
                        {
                            row.name = val.to_owned();
                        }
                    })
                    .build(cx)
            },
            (360.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8e-find-count").as_deref(), Some("0/5"));
        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            assert!(find_go_to(&cx, "g8e", 1, tx));
        });
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8e-find-count").as_deref(), Some("1/5"));

        // Edit Alpha -> Beta: still one match in the cell, active match relocates (overall stays 1),
        // while total drops from 5 to 4 and the find display updates.
        h.click_key("g8e-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        for _ in 0..5 {
            h.press_key(Key::Backspace);
        }
        h.type_text("Beta");
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().as_slice(), &[(0, "name".into(), "Beta".into())]);
        assert_eq!(text_of(&h, "g8e-find-count").as_deref(), Some("1/4"));
        let cx = cx_of(&h);
        let st = find_state(&cx, "g8e");
        assert_eq!(st.total_matches, 4);
        assert_eq!(st.active_match, Some(1));
        let active = find_active_match(&cx, "g8e").expect("relocated active match");
        assert_eq!(active.display_row, 0);
        assert_eq!(active.column_id, "name");
        assert_eq!(active.num_in_match, 1);

        // Edit Beta -> Zulu (no matches): active match clears, total drops to 3, highlight removed.
        h.click_key("g8e-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        for _ in 0..4 {
            h.press_key(Key::Backspace);
        }
        h.type_text("Zulu");
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8e-find-count").as_deref(), Some("0/3"));
        let cx = cx_of(&h);
        let st = find_state(&cx, "g8e");
        assert_eq!(st.total_matches, 3);
        assert_eq!(st.active_match, None);
        assert!(find_active_match(&cx, "g8e").is_none());
        assert!(!has_key(&h, "g8e-c-r0-name-find-0"));
        assert!(has_key(&h, "g8e-c-r2-name-find-1"));
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct CRow {
        id: String,
        a: String,
        b: String,
        c: String,
    }

    fn c_rows() -> Vec<CRow> {
        vec![
            CRow { id: "r0".into(), a: "1".into(), b: "2".into(), c: "3".into() },
            CRow { id: "r1".into(), a: "4".into(), b: "5".into(), c: "6".into() },
        ]
    }

    fn c_cols() -> Vec<GridColumn<CRow>> {
        vec![
            GridColumn::text("id", "ID", |r: &CRow| r.id.clone()).width(60.0),
            GridColumn::text("a", "A", |r: &CRow| r.a.clone()).width(80.0),
            GridColumn::text("b", "B", |r: &CRow| r.b.clone()).width(80.0),
            GridColumn::text("c", "C", |r: &CRow| r.c.clone()).width(80.0),
        ]
    }

    fn c_groups() -> Vec<GridColumnGroup> {
        vec![
            GridColumnGroup::new("info", "Info").columns(["a", "b"]),
            GridColumnGroup::new("other", "Other").columns(["c"]),
        ]
    }

    #[derive(Default)]
    struct CSt {
        copied: Rc<RefCell<String>>,
        exported: Rc<RefCell<String>>,
    }

    #[test]
    fn clipboard_group_headers_and_csv_export_include_group_level_rows() {
        let copied = Rc::new(RefCell::new(String::new()));
        let exported = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            CSt { copied: Rc::clone(&copied), exported: Rc::clone(&exported) },
            |_, cx| {
                VirtualDataGrid::new("g8c", c_cols(), GridRows::from(c_rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .column_groups(c_groups())
                    .row_height(30.0)
                    .width(360.0)
                    .height(200.0)
                    .on_copy::<CSt>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .on_export_csv::<CSt>(|st, csv, _| *st.exported.borrow_mut() = csv.to_owned())
                    .build(cx)
            },
            (440.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g8c-c-r0-a");
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);

        // Context menu exposes "Copy with Group Headers" and "Find" actions.
        h.right_click_key("g8c-c-r0-a");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g8c-grid-ctx-menu/d0/ctx-copy-gh"));
        assert!(has_key(&h, "g8c-grid-ctx-menu/d0/ctx-find"));
        h.click_key("g8c-grid-ctx-menu/d0/ctx-copy-gh");
        h.pump_frames(3, 1.0 / 60.0);
        let expected = "Info\t\tOther\nA\tB\tC\n1\t2\t3";
        assert_eq!(copied.borrow().as_str(), expected);
        assert_eq!(h.host().clipboard_text().as_deref(), Some(expected));

        // CSV export with headers includes the same group-level rows before leaf headers.
        h.right_click_key("g8c-c-r0-a");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g8c-grid-ctx-menu/d0/ctx-export"))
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
        assert_eq!(exported.borrow().as_str(), "Info,,Other\nA,B,C\n1,2,3");
        h.assert_no_duplicate_keys();

        // copy_group_headers(true) makes Shift+Ctrl+C include group rows automatically.
        let copied2 = Rc::new(RefCell::new(String::new()));
        let mut h2 = RuneTestHarness::with_config(
            CSt { copied: Rc::clone(&copied2), exported: Rc::new(RefCell::new(String::new())) },
            |_, cx| {
                VirtualDataGrid::new("g8c2", c_cols(), GridRows::from(c_rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .column_groups(c_groups())
                    .copy_group_headers(true)
                    .row_height(30.0)
                    .width(360.0)
                    .height(200.0)
                    .on_copy::<CSt>(|st, tsv, _| *st.copied.borrow_mut() = tsv.to_owned())
                    .build(cx)
            },
            (440.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        h2.click_key("g8c2-c-r0-a");
        h2.press_key_with_mods(Key::Right, Mods::SHIFT);
        h2.press_key_with_mods(Key::Right, Mods::SHIFT);
        h2.pump_frames(2, 1.0 / 60.0);
        h2.press_key_with_mods(Key::Text("c".into()), Mods { ctrl: true, shift: true, ..Mods::NONE });
        h2.pump_frames(2, 1.0 / 60.0);
        assert_eq!(copied2.borrow().as_str(), expected);
    }

    #[test]
    fn find_public_api_controls_search_options_active_and_refresh() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g8a", f_cols(), GridRows::from(f_rows()), |r| r.id.clone())
                    .row_height(30.0)
                    .width(480.0)
                    .height(220.0)
                    .build(cx)
            },
            (560.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has_key(&h, "g8a-find-bar"), "Find bar hidden by default");
        let cx = cx_of(&h);
        h.update_state(|_, tx| find_set_search_value(&cx, "g8a", "EA", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g8a"), 3, "case-insensitive EA matches East twice and Pineapple once");
        assert_eq!(find_state(&cx, "g8a").search_value, "EA");
        assert_eq!(find_state(&cx, "g8a").active_match, None);

        h.update_state(|_, tx| find_set_options(&cx, "g8a", GridFindOptions::new().case_sensitive(true), tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g8a"), 0, "case-sensitive EA matches nothing");
        assert!(find_state(&cx, "g8a").case_sensitive);

        h.update_state(|_, tx| find_set_search_value(&cx, "g8a", "East", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_total_matches(&cx, "g8a"), 2);
        h.update_state(|_, tx| find_next(&cx, "g8a", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_active_match(&cx, "g8a").map(|m| m.num_overall), Some(1));
        h.update_state(|_, tx| find_next(&cx, "g8a", tx));
        h.pump_frames(2, 1.0 / 60.0);
        let active = find_active_match(&cx, "g8a").expect("match 2");
        assert_eq!(active.display_row, 2);
        assert_eq!(active.column_id, "dept");
        h.update_state(|_, tx| find_previous(&cx, "g8a", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_active_match(&cx, "g8a").map(|m| m.display_row), Some(0));

        h.update_state(|_, tx| find_refresh(&cx, "g8a", tx));
        h.pump_frames(2, 1.0 / 60.0);
        let st = find_state(&cx, "g8a");
        assert_eq!(st.total_matches, 2);
        assert_eq!(st.active_match, Some(1), "findRefresh keeps valid active match");

        h.update_state(|_, tx| find_clear_active(&cx, "g8a", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(find_state(&cx, "g8a").active_match, None);
        assert_eq!(find_total_matches(&cx, "g8a"), 2, "clearActive keeps search matches");

        // Ctrl+F opens the bar even when show_find_bar was not enabled.
        h.click_key("g8a-frame");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Text("f".into()), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g8a-find-bar"), "Ctrl+F opens hidden Find bar");
        assert_eq!(text_of(&h, "g8a-find-count").as_deref(), Some("0/2"));
        h.assert_no_duplicate_keys();
    }

    #[derive(Clone)]
    struct VRow {
        id: String,
        name: String,
    }

    #[test]
    fn find_navigation_scrolls_virtualized_rows_and_reveals_active_highlight() {
        let rows: Vec<VRow> = (0..60)
            .map(|i| VRow { id: format!("r{i}"), name: format!("Target {i}") })
            .collect();
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &VRow| r.id.clone()).width(60.0),
                    GridColumn::text("name", "Name", |r: &VRow| r.name.clone()).width(140.0),
                ];
                VirtualDataGrid::new("g8s", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .find_search_value("Target 5")
                    .show_find_bar(true)
                    .row_height(30.0)
                    .width(300.0)
                    .height(170.0)
                    .build(cx)
            },
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g8s-find-count").as_deref(), Some("0/11"));
        assert!(!has_key(&h, "g8s-c-r50-name-find-0"), "row 50 starts off-screen");

        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            assert!(find_go_to(&cx, "g8s", 1, tx));
        });
        h.pump_frames(4, 1.0 / 60.0);
        let active = find_active_match(&cx, "g8s").expect("match 1");
        assert_eq!(active.display_row, 5);
        assert!(has_key(&h, "g8s-c-r5-name-find-0"), "row 5 mounted after find scroll");

        // Next match jumps from row 5 to row 50 across the virtualized window.
        h.click_key("g8s-find-next");
        h.pump_frames(5, 1.0 / 60.0);
        let active = find_active_match(&cx, "g8s").expect("match 2");
        assert_eq!(active.display_row, 50);
        assert_eq!(active.num_overall, 2);
        assert!(has_key(&h, "g8s-c-r50-name-find-0"), "row 50 mounted by find reveal");
        assert!(has_key(&h, "g8s-c-r50-name"), "row 50 cell mounted");
        assert_eq!(text_of(&h, "g8s-find-count").as_deref(), Some("2/11"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn find_bar_passes_eight_way_theme_density_locale_matrix() {
        #[derive(Clone)]
        struct MRow {
            id: String,
            name: String,
        }
        let rows = vec![
            MRow { id: "r0".into(), name: "Alpha".into() },
            MRow { id: "r1".into(), name: "Beta".into() },
        ];
        run_matrix(
            (480.0, 300.0),
            || (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &MRow| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &MRow| r.name.clone()).width(120.0),
                ];
                VirtualDataGrid::new("g8m", cols, GridRows::from(rows.clone()), |r| r.id.clone())
                    .show_find_bar(true)
                    .find_search_value("a")
                    .height(160.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assertions::assert_no_sticky_mouse_focus(h.runtime());
                assert!(h.next_wake().is_none(), "{}: expected 0-FPS idle", case.id());
                let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
                assert!(keys.iter().any(|k| k == "g8m-find-bar"), "{}: find bar", case.id());
                assert!(keys.iter().any(|k| k == "g8m-find-input"));
                assert!(keys.iter().any(|k| k == "g8m-c-r0-name-find-0"));
                assert_eq!(text_of(h, "g8m-find-count").as_deref(), Some("0/3"));
                let expect_zh = matches!(case.locale, antd_primitives::testing::MatrixLocale::ZhCn);
                let dl = if expect_zh {
                    AntLocale::zh_cn().ext::<antd_desktop::locale::DesktopLocale>().data_grid.clone()
                } else {
                    AntLocale::en_us().ext::<antd_desktop::locale::DesktopLocale>().data_grid.clone()
                };
                assert_eq!(label_of(h, "g8m-find-prev").as_deref(), Some(dl.find_previous.as_str()));
                assert_eq!(label_of(h, "g8m-find-next").as_deref(), Some(dl.find_next.as_str()));
                assert_eq!(label_of(h, "g8m-find-close").as_deref(), Some(dl.find_close.as_str()));
            },
        );
    }
}

mod filter_tool_panel {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridFilterOption, GridRows, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct FR {
        id: String,
        region: String,
        latency: f64,
    }

    fn rows() -> Vec<FR> {
        vec![
            FR { id: "a".into(), region: "East".into(), latency: 80.0 },
            FR { id: "b".into(), region: "West".into(), latency: 180.0 },
            FR { id: "c".into(), region: "East".into(), latency: 150.0 },
            FR { id: "d".into(), region: "North".into(), latency: 40.0 },
            FR { id: "e".into(), region: "West".into(), latency: 220.0 },
            FR { id: "f".into(), region: "East".into(), latency: 110.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<FR>> {
        vec![
            GridColumn::text("id", "ID", |r: &FR| r.id.clone())
                .width(60.0)
                .filterable(false),
            GridColumn::text("region", "Region", |r: &FR| r.region.clone())
                .width(90.0)
                .filters([
                    GridFilterOption::new("East", "East"),
                    GridFilterOption::new("West", "West"),
                ])
                .on_filter(|r, v| r.region == v),
            GridColumn::text("latency", "Latency", |r: &FR| format!("{:.0}", r.latency))
                .width(90.0)
                .numeric(true)
                .filterable(true),
        ]
    }

    fn row_order<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Vec<String> {
        let prefix = antd_desktop::data_grid::grid_row_key_prefix(grid);
        let mut out: Vec<(f32, String)> = h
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
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, id)| id).collect()
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    #[test]
    fn filter_tool_panel_tab_supports_search_set_checks_text_filters_and_clear() {
        type FilterChangeLog = Rc<RefCell<Vec<(String, Vec<String>)>>>;
        let changes: FilterChangeLog = Rc::new(RefCell::new(Vec::new()));
        let changes_cb = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g9f", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .width(420.0)
                    .height(420.0)
                    .on_filter_change::<()>({
                        let changes = Rc::clone(&changes_cb);
                        move |_, col, vals, _| {
                            changes.borrow_mut().push((col.to_owned(), vals.to_vec()));
                        }
                    })
                    .build(cx)
            },
            (700.0, 500.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g9f"), ["a", "b", "c", "d", "e", "f"]);

        h.click_key("g9f-columns-btn");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g9f-column-panel"));
        assert!(has(&h, "g9f-panel-tab-columns"));
        assert!(has(&h, "g9f-panel-tab-filters"));
        assert!(has(&h, "g9f-cp-chk-region"), "Columns tab remains default");

        h.click_key("g9f-panel-tab-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g9f-column-panel"), "panel stays open across tabs");
        assert!(has(&h, "g9f-fp-card-region"));
        assert!(has(&h, "g9f-fp-card-latency"));
        assert!(!has(&h, "g9f-fp-card-id"), "unfilterable id column is omitted");
        assert!(!has(&h, "g9f-cp-chk-region"), "columns tab content replaced");

        // Set-filter checkbox in the panel toggles st.filters and fires on_filter_change.
        h.click_key("g9f-fp-chk-region-East");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g9f"), ["a", "c", "f"]);
        assert_eq!(changes.borrow().last(), Some(&("region".to_owned(), vec!["East".to_owned()])));
        assert!(has(&h, "g9f-fp-clear-region"));

        // Typed floating-filter input combines with the set filter (East AND latency > 120).
        h.click_key("g9f-fp-input-latency");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text(">120");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g9f"), ["c"]);
        assert!(has(&h, "g9f-fp-clear-latency"));

        // Per-column clear removes both set and typed filters for that column only.
        h.click_key("g9f-fp-clear-region");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g9f"), ["b", "c", "e"]);
        assert_eq!(changes.borrow().last(), Some(&("region".to_owned(), vec![])));

        // Clear All resets all column filters and notifies on_filter_change for the latency column.
        h.click_key("g9f-fp-clear-all-btn");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g9f"), ["a", "b", "c", "d", "e", "f"]);
        assert!(
            changes.borrow().iter().any(|(c, v)| c == "latency" && v.is_empty()),
            "clear all reports cleared floating filter column: {:?}",
            *changes.borrow()
        );

        // Panel search filters filterable cards; search box is shared across panel tabs.
        h.click_key("g9f-cp-search-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("lat");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g9f-fp-card-latency"));
        assert!(!has(&h, "g9f-fp-card-region"));
        h.click_key("g9f-cp-search-clear");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g9f-fp-card-region"));

        h.click_key("g9f-panel-tab-columns");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g9f-cp-chk-region"));
        assert!(!has(&h, "g9f-fp-card-region"));
        h.click_key("g9f-cp-close");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has(&h, "g9f-column-panel"));
        h.pump_frames(30, 1.0 / 30.0);
        assert!(h.next_wake().is_none(), "closing panel settles to 0 FPS");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn filter_tool_panel_passes_eight_way_theme_density_locale_matrix() {
        run_matrix(
            (980.0, 380.0),
            || (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &FR| r.id.clone()).width(60.0),
                    GridColumn::text("region", "Region", |r: &FR| r.region.clone())
                        .width(100.0)
                        .filters([GridFilterOption::new("East", "East"), GridFilterOption::new("West", "West")])
                        .on_filter(|r, v| r.region == v),
                ];
                VirtualDataGrid::new("g9m", cols, GridRows::from(rows()), |r| r.id.clone())
                    .width(640.0)
                    .height(260.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                h.click_key("g9m-columns-btn");
                h.pump_frames(2, 1.0 / 60.0);
                h.click_key("g9m-panel-tab-filters");
                h.pump_frames(2, 1.0 / 60.0);
                assertions::assert_no_duplicate_keys(h.runtime());
                assertions::assert_no_sticky_mouse_focus(h.runtime());
                assert!(h.next_wake().is_none(), "{}: expected 0-FPS idle", case.id());
                let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
                assert!(keys.iter().any(|k| k == "g9m-column-panel"), "{}: panel", case.id());
                assert!(keys.iter().any(|k| k == "g9m-fp-card-region"), "{}: filter card", case.id());
                assert!(keys.iter().any(|k| k == "g9m-fp-chk-region-East"));
                let expect_zh = matches!(case.locale, antd_primitives::testing::MatrixLocale::ZhCn);
                let dl = if expect_zh {
                    AntLocale::zh_cn().ext::<antd_desktop::locale::DesktopLocale>().data_grid.clone()
                } else {
                    AntLocale::en_us().ext::<antd_desktop::locale::DesktopLocale>().data_grid.clone()
                };
                let clear_label = h
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("g9m-fp-clear-all-btn"))
                    .and_then(|e| e.label.or(e.accessible_name))
                    .unwrap_or_default();
                assert_eq!(clear_label, dl.clear_filters);
            },
        );
    }
}

mod advanced_filter_expressions {
    use std::collections::HashMap;
    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridFilterCondition, GridFilterLogic, GridMultiFilter, GridRows, VirtualDataGrid,
        advanced_filter_matches, get_advanced_filter, set_advanced_filter, validate_advanced_filter,
    };

    #[derive(Clone)]
    struct Item {
        id: String,
        region: String,
        latency: f64,
        qps: f64,
    }

    fn rows() -> Vec<Item> {
        vec![
            Item { id: "a".into(), region: "East".into(), latency: 80.0, qps: 10.0 },
            Item { id: "b".into(), region: "West".into(), latency: 180.0, qps: 20.0 },
            Item { id: "c".into(), region: "East".into(), latency: 150.0, qps: 30.0 },
            Item { id: "d".into(), region: "North".into(), latency: 40.0, qps: 40.0 },
            Item { id: "e".into(), region: "West".into(), latency: 220.0, qps: 50.0 },
            Item { id: "f".into(), region: "East".into(), latency: 110.0, qps: 60.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(50.0),
            GridColumn::text("region", "Region", |r: &Item| r.region.clone()).width(80.0),
            GridColumn::text("latency", "Latency", |r: &Item| format!("{:.0}", r.latency))
                .width(80.0)
                .numeric(true)
                .filterable(true),
            GridColumn::text("qps", "QPS", |r: &Item| format!("{:.0}", r.qps))
                .width(70.0)
                .numeric(true)
                .filterable(true),
        ]
    }

    fn row_order<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Vec<String> {
        let prefix = antd_desktop::data_grid::grid_row_key_prefix(grid);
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

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[derive(Default)]
    struct St {
        mf: HashMap<String, GridMultiFilter>,
        af: String,
    }

    #[test]
    fn multi_filter_and_advanced_filter_expressions_filter_rows_and_support_api() {
        let mut initial_mf = HashMap::new();
        initial_mf.insert(
            "latency".to_owned(),
            GridMultiFilter::and([
                GridFilterCondition::NumGt("100".into()),
                GridFilterCondition::NumLt("200".into()),
            ]),
        );
        let mut h = RuneTestHarness::with_config(
            St { mf: initial_mf, af: String::new() },
            |s, cx| {
                VirtualDataGrid::new("g14a", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .multi_filters(s.mf.clone())
                    .advanced_filter(s.af.clone())
                    .row_height(30.0)
                    .width(340.0)
                    .height(260.0)
                    .build(cx)
            },
            (400.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["b", "c", "f"], "multi filter AND 100 < latency < 200");

        let mut or_mf = HashMap::new();
        or_mf.insert(
            "latency".to_owned(),
            GridMultiFilter {
                logic: GridFilterLogic::Or,
                conditions: vec![
                    GridFilterCondition::NumGt("200".into()),
                    GridFilterCondition::NumLt("100".into()),
                ],
            },
        );
        h.update_state(|s, _| s.mf = or_mf);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["a", "d", "e"], "multi filter OR latency > 200 OR < 100");

        h.update_state(|s, _| {
            s.mf.clear();
            s.af = "[latency] > 100 AND ([region] = \"East\" OR [region] = \"West\")".into();
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["b", "c", "e", "f"]);

        h.update_state(|s, _| {
            s.af = "[region] IN (\"North\", \"West\") AND NOT [latency] < 100".into();
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["b", "e"], "IN + NOT + numeric comparison");

        h.update_state(|s, _| {
            s.af = "[region] STARTS WITH \"E\" AND [qps] >= 30".into();
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["c", "f"]);

        h.update_state(|s, _| {
            s.af = "[region] ENDS WITH \"th\"".into();
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["d"]);

        // Public API updates advanced filter and can clear it.
        let cx = cx_of(&h);
        h.update_state(|_, tx| {
            set_advanced_filter(&cx, "g14a", "[region] CONTAINS \"ast\"", tx);
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["a", "c", "f"]);
        assert_eq!(get_advanced_filter(&cx, "g14a"), "[region] CONTAINS \"ast\"");
        h.update_state(|_, tx| set_advanced_filter(&cx, "g14a", "", tx));
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14a"), ["a", "b", "c", "d", "e", "f"]);

        // Pure expression checks: blank handling, boolean literal, validation and invalid fallback.
        assert!(advanced_filter_matches(
            "[a] IS BLANK AND [b] IS NOT BLANK AND TRUE",
            |col| match col {
                "a" => Some((String::new(), None)),
                "b" => Some(("x".into(), None)),
                _ => None,
            }
        ));
        assert!(!advanced_filter_matches(
            "[a] IS NOT BLANK OR FALSE",
            |_| Some((String::new(), None))
        ));
        assert!(validate_advanced_filter("[latency] >").is_err());
        assert!(!advanced_filter_matches("[latency] >", |_| None));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn filter_panel_advanced_filter_input_and_clear_all_cover_advanced_and_multi_filters() {
        let mut h = RuneTestHarness::with_config(
            St::default(),
            |s, cx| {
                VirtualDataGrid::new("g14b", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .advanced_filter(s.af.clone())
                    .row_height(30.0)
                    .width(360.0)
                    .height(240.0)
                    .build(cx)
            },
            (760.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g14b-columns-btn");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g14b-panel-tab-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g14b-af-input")));
        h.click_key("g14b-af-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("latency > 100");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14b"), ["b", "c", "e", "f"]);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g14b-af-clear")));
        h.click_key("g14b-af-clear");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g14b"), ["a", "b", "c", "d", "e", "f"]);

        // Panel Clear All also clears a builder-provided multi filter (controlled prop stays stable).
        #[derive(Default)]
        struct MSt {
            mf: HashMap<String, GridMultiFilter>,
        }
        let mut mf = HashMap::new();
        mf.insert(
            "region".to_owned(),
            GridMultiFilter::or([
                GridFilterCondition::Contains("East".into()),
                GridFilterCondition::Contains("North".into()),
            ]),
        );
        let mut h2 = RuneTestHarness::with_config(
            MSt { mf },
            |s, cx| {
                VirtualDataGrid::new("g14c", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .multi_filters(s.mf.clone())
                    .row_height(30.0)
                    .width(360.0)
                    .height(240.0)
                    .build(cx)
            },
            (760.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h2, "g14c"), ["a", "c", "d", "f"]);
        h2.click_key("g14c-columns-btn");
        h2.pump_frames(2, 1.0 / 60.0);
        h2.click_key("g14c-panel-tab-filters");
        h2.pump_frames(2, 1.0 / 60.0);
        h2.click_key("g14c-fp-clear-all-btn");
        h2.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h2, "g14c"), ["a", "b", "c", "d", "e", "f"]);
        h.assert_no_duplicate_keys();
        h2.assert_no_duplicate_keys();
    }
}

mod filter_panel_clear_all {
    // Adversarial Filter Tool Panel multi-filter clearing tests.

    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridFilterCondition, GridFilterLogic, GridFilterOption, GridMultiFilter,
        GridRows, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        region: String,
    }

    fn rows() -> Vec<Row> {
        vec![
            Row { id: "a".into(), region: "East".into() },
            Row { id: "b".into(), region: "West".into() },
            Row { id: "c".into(), region: "North-East".into() },
        ]
    }

    #[test]
    fn filter_panel_shows_and_clears_column_multi_filters() {
        type FilterChangeLog = Rc<RefCell<Vec<(String, Vec<String>)>>>;
        let changes: FilterChangeLog = Rc::new(RefCell::new(Vec::new()));
        let changes_cb = Rc::clone(&changes);
        let mut multi = std::collections::HashMap::new();
        multi.insert(
            "region".to_owned(),
            GridMultiFilter::new(GridFilterLogic::Or)
                .condition(GridFilterCondition::Contains("East".into())),
        );
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
                    GridColumn::text("region", "Region", |r: &Row| r.region.clone())
                        .width(120.0)
                        .filters([
                            GridFilterOption::new("East", "East"),
                            GridFilterOption::new("West", "West"),
                        ])
                        .on_filter(|r, v| r.region == v),
                ];
                VirtualDataGrid::new("g30", cols, GridRows::from(rows()), |r| r.id.clone())
                    .multi_filters(multi.clone())
                    .width(420.0)
                    .height(320.0)
                    .on_filter_change::<()>({
                        let changes = Rc::clone(&changes_cb);
                        move |_, col, vals, _| {
                            changes.borrow_mut().push((col.to_owned(), vals.to_vec()));
                        }
                    })
                    .build(cx)
            },
            (700.0, 500.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let row_ids = |h: &RuneTestHarness<()>| -> Vec<String> {
            let prefix = antd_desktop::data_grid::grid_row_key_prefix("g30");
            let mut out: Vec<(f32, String)> = h
                .elements()
                .into_iter()
                .filter_map(|e| {
                    let k = e.key?;
                    if let Some(rest) = k.strip_prefix(&prefix) {
                        Some((e.rect[1], rest.to_owned()))
                    } else {
                        None
                    }
                })
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out.into_iter().map(|(_, id)| id).collect()
        };
        assert_eq!(row_ids(&h), ["a", "c"], "contains East matches both rows");
        h.click_key("g30-columns-btn");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g30-panel-tab-filters");
        h.pump_frames(2, 1.0 / 60.0);
        let clear_key = "g30-fp-clear-region";
        assert!(
            h.elements().iter().any(|e| e.key.as_deref() == Some(clear_key)),
            "multi-filter-only column still exposes per-column clear"
        );
        h.click_key(clear_key);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_ids(&h), ["a", "b", "c"], "clearing removes multi filter too");
        assert!(
            changes.borrow().iter().any(|(c, v)| c == "region" && v.is_empty()),
            "cleared multi filter column reports empty set filter: {:?}",
            *changes.borrow()
        );
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some(clear_key)));
        h.assert_no_duplicate_keys();
    }
}
