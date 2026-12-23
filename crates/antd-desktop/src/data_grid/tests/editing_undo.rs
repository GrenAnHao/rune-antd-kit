//! Inline cell editing, notes, batch edits, rich select, undo/redo, and full-row edit tests.

mod inline_edit_and_visual_cells {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Color, Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridCellEditorKind, GridColumn, GridRows, GridStoreState, GridVisualCell, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Item {
        id: String,
        name: String,
        qty: f64,
    }

    fn initial_rows() -> Vec<Item> {
        vec![
            Item { id: "r0".into(), name: "Alpha".into(), qty: 10.0 },
            Item { id: "r1".into(), name: "Beta".into(), qty: 20.0 },
            Item { id: "r2".into(), name: "Gamma".into(), qty: 30.0 },
        ]
    }

    fn edit_cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(60.0),
            GridColumn::text("qty", "Qty", |r: &Item| format!("{:.0}", r.qty))
                .width(90.0)
                .numeric(true)
                .editor(GridCellEditorKind::Number)
                .validator(|txt| {
                    let s = txt.trim();
                    match s.parse::<f64>() {
                        Ok(v) if v > 0.0 => None,
                        _ => Some("Must be greater than 0".into()),
                    }
                }),
            GridColumn::text("name", "Name", |r: &Item| r.name.clone())
                .width(130.0)
                .editor(GridCellEditorKind::Text),
        ]
    }

    fn grid_state<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> GridStoreState {
        let host: Rc<dyn DesktopHost> = h.host();
        let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
        cx.store().get::<GridStoreState>(cx.scope(), grid).expect("grid state")
    }

    #[derive(Default)]
    struct EditSt {
        rows: Vec<Item>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
    }

    fn make_edit_harness(grid: &'static str) -> (RuneTestHarness<EditSt>, Rc<RefCell<Vec<(usize, String, String)>>>) {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let ch = Rc::clone(&changes);
        let h = RuneTestHarness::with_config(
            EditSt { rows: initial_rows(), changes: Rc::clone(&changes) },
            move |s, cx| {
                VirtualDataGrid::new(grid, edit_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(360.0)
                    .height(260.0)
                    .on_cell_change::<EditSt>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(row) = st.rows.get_mut(orig) {
                            match col {
                                "qty" => row.qty = val.trim().parse::<f64>().unwrap_or(row.qty),
                                "name" => row.name = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (400.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        (h, ch)
    }

    #[test]
    fn inline_edit_validates_blocks_commit_and_supports_four_way_navigation() {
        let (mut h, changes) = make_edit_harness("g4");
        h.pump_frames(3, 1.0 / 60.0);

        // Direct character typing wakes an inline editor seeded with the typed character.
        h.click_key("g4-c-r0-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Text("-".into()));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r0-qty")), "editor mounted");
        h.press_key(Key::Text("5".into()));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(
            h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-error-r0-qty")),
            "invalid numeric draft shows validation error"
        );

        // Enter is blocked while invalid: no commit, editor stays active.
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(changes.borrow().is_empty(), "invalid draft must not commit");
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r0-qty")));
        assert_eq!(grid_state(&h, "g4").active_cell, Some((0, 1)));

        // Fix draft to 42 and press Tab -> commits and moves right to next editable column.
        h.press_key(Key::Backspace);
        h.press_key(Key::Backspace);
        h.press_key(Key::Text("4".into()));
        h.press_key(Key::Text("2".into()));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-error-r0-qty")));
        h.press_key(Key::Tab);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().as_slice(), &[(0, "qty".into(), "42".into())]);
        assert_eq!(grid_state(&h, "g4").active_cell, Some((0, 2)), "Tab commits and moves right");
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r0-qty")));

        // Enter starts edit on active cell; Escape cancels and restores original text with no callback.
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r0-name")));
        h.press_key(Key::Text("X".into()));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Escape);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().len(), 1, "Escape must not commit");
        assert!(!h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r0-name")));
        assert!(h.elements().iter().any(|e| e.text.as_deref() == Some("Alpha")), "original name restored");

        // F2 wakes editor; Shift+Enter commits and moves up.
        h.click_key("g4-c-r1-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4-edit-r1-qty")));
        h.press_key(Key::Backspace);
        h.press_key(Key::Backspace);
        h.press_key(Key::Text("5".into()));
        h.press_key(Key::Text("5".into()));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Enter, Mods::SHIFT);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(1, "qty".into(), "55".into())));
        assert_eq!(grid_state(&h, "g4").active_cell, Some((0, 1)), "Shift+Enter moves up");

        // Shift+Tab commits and moves left.
        h.click_key("g4-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Tab, Mods::SHIFT);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(grid_state(&h, "g4").active_cell, Some((0, 1)), "Shift+Tab moves left");

        h.assert_no_duplicate_keys();
    }

    #[test]
    fn change_flash_highlights_cell_then_settles_to_zero_fps_idle() {
        let (mut h, _changes) = make_edit_harness("g4fl");
        h.pump_frames(3, 1.0 / 60.0);

        h.click_key("g4fl-c-r0-qty");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Text("9".into()));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);

        let flash_key = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("g4fl-c-r0-qty-flash-")))
            .expect("flash overlay mounted on changed cell")
            .key
            .unwrap();
        let before_op = h.elements().iter().find(|e| e.key.as_deref() == Some(flash_key.as_str())).unwrap().opacity;
        assert!(before_op > 0.5, "flash overlay starts visible, opacity={before_op}");

        // Advance past flash sequence; overlay fades out and runtime settles to 0-FPS idle.
        h.pump_frames(40, 1.0 / 30.0);
        let after = h.elements().into_iter().find(|e| e.key.as_deref() == Some(flash_key.as_str()));
        if let Some(after) = after {
            assert!(after.opacity < 0.05, "flash overlay fades out, opacity={}", after.opacity);
        }
        assert!(h.next_wake().is_none(), "grid returns to 0-FPS idle, wake={:?}", h.next_wake());
    }

    #[test]
    fn visual_cells_render_data_bar_heat_progress_sparkline_and_idle_at_zero_fps() {
        #[derive(Clone)]
        struct VRow {
            id: String,
            val: f64,
        }
        let rows = vec![
            VRow { id: "a".into(), val: 200.0 },
            VRow { id: "b".into(), val: 50.0 },
            VRow { id: "c".into(), val: 120.0 },
        ];
        let cols = vec![
            GridColumn::text("id", "ID", |r: &VRow| r.id.clone()).width(50.0),
            GridColumn::text("bar", "Bar", |r: &VRow| format!("{:.0}", r.val))
                .width(110.0)
                .numeric(true)
                .visual(GridVisualCell::DataBar { max: 200.0, color: Color::srgb(0x1677FF) }),
            GridColumn::text("heat", "Heat", |r: &VRow| format!("{:.0}", r.val))
                .width(80.0)
                .numeric(true)
                .visual(GridVisualCell::HeatColor {
                    min: 0.0,
                    max: 200.0,
                    low: Color::srgb(0xD6E4FF),
                    high: Color::srgb(0xFF7876),
                }),
            GridColumn::text("prog", "Prog", |r: &VRow| format!("{:.0}", r.val))
                .width(110.0)
                .numeric(true)
                .visual(GridVisualCell::Progress { max: 200.0, color: Color::srgb(0x52C41A) }),
            GridColumn::text("spark", "Spark", |_: &VRow| "10,30,20,50".into())
                .width(100.0)
                .visual(GridVisualCell::Sparkline { color: Color::srgb(0x722ED1) }),
            GridColumn::text("long", "Long", |_: &VRow| "A very long truncated cell value that needs ellipsis".into())
                .width(120.0)
                .show_overflow_tooltip(true),
        ];
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                VirtualDataGrid::new("g4v", cols.clone(), GridRows::from(rows.clone()), |r| r.id.clone())
                    .row_height(30.0)
                    .width(620.0)
                    .height(260.0)
                    .build(cx)
            },
            (660.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(keys.iter().any(|k| k == "g4v-c-a-bar-dbar"), "keys={keys:?}");
        let rect_of = |key: &str| {
            h.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing element {key}"))
                .rect
        };
        let cell_rect = rect_of("g4v-c-a-bar");
        let bar_rect = rect_of("g4v-c-a-bar-dbar");
        let mid_bar_rect = rect_of("g4v-c-c-bar-dbar");
        let cell_cy = cell_rect[1] + cell_rect[3] * 0.5;
        let bar_cy = bar_rect[1] + bar_rect[3] * 0.5;
        assert!(
            (bar_cy - cell_cy).abs() < 0.5,
            "data bar must be vertically centered: bar={bar_rect:?} cell={cell_rect:?}"
        );
        assert!(
            bar_rect[1] >= cell_rect[1] + 2.5
                && bar_rect[1] + bar_rect[3] <= cell_rect[1] + cell_rect[3] - 2.5,
            "data bar must stay inset from top/bottom cell borders: bar={bar_rect:?} cell={cell_rect:?}"
        );
        assert!(bar_rect[3] >= 14.0, "Excel-style data bar must have body height: bar={bar_rect:?}");
        assert!(
            bar_rect[0] >= cell_rect[0]
                && bar_rect[0] + bar_rect[2] <= cell_rect[0] + cell_rect[2] + 0.5,
            "data bar must stay within horizontal cell bounds: bar={bar_rect:?} cell={cell_rect:?}"
        );
        assert!(
            mid_bar_rect[2] > 0.0 && mid_bar_rect[2] < bar_rect[2],
            "data bar width must scale proportionally: mid={mid_bar_rect:?} full={bar_rect:?}"
        );
        assert!(keys.iter().any(|k| k == "g4v-c-a-heat"));
        assert!(keys.iter().any(|k| k == "g4v-c-a-prog-prog-track"), "keys={keys:?}");
        assert!(keys.iter().any(|k| k == "g4v-c-a-prog-prog-fill"));
        assert!(keys.iter().any(|k| k == "g4v-c-a-spark-sparkline"));
        let heat_full = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g4v-c-a-heat"))
            .unwrap()
            .effective_fill;
        let heat_low = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g4v-c-b-heat"))
            .unwrap()
            .effective_fill;
        assert!(heat_full.is_some() && heat_full != heat_low, "heat colors vary by normalized value");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none(), "visual cells stay static at 0 FPS");
    }

    #[test]
    fn custom_slot_editor_mounts_and_commits() {
        #[derive(Clone)]
        struct CRow { id: String, note: String }
        #[derive(Default)]
        struct CSt {
            rows: Vec<CRow>,
            changes: Rc<RefCell<Vec<(usize, String, String)>>>,
        }
        let changes = Rc::new(RefCell::new(Vec::new()));
        let ch = Rc::clone(&changes);
        let cols = vec![
            GridColumn::text("id", "ID", |r: &CRow| r.id.clone()).width(60.0),
            GridColumn::text("note", "Note", |r: &CRow| r.note.clone())
                .width(180.0)
                .custom_editor(|draft, cx| {
                    rune::row()
                        .key("g4c-custom-slot")
                        .w_full()
                        .h_full()
                        .px(6.0)
                        .center_y()
                        .child(rune::text(format!("✎ {draft}")).font(cx.theme().font_sm()).color(cx.theme().primary.base))
                }),
        ];
        let mut h = RuneTestHarness::with_config(
            CSt { rows: vec![CRow { id: "r0".into(), note: "seed".into() }], changes: Rc::clone(&changes) },
            move |s, cx| {
                let _ = Rc::clone(&ch);
                VirtualDataGrid::new("g4c", cols.clone(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(320.0)
                    .height(160.0)
                    .on_cell_change::<CSt>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(r) = st.rows.get_mut(orig) { r.note = val.to_owned(); }
                    })
                    .build(cx)
            },
            (360.0, 220.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g4c-c-r0-note");
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4c-custom-slot")), "custom slot editor mounted");
        h.type_text("hi");
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(0, "note".into(), "seedhi".into())));
    }

    #[test]
    fn select_and_switch_editors_mount() {
        #[derive(Clone)]
        struct SRow {
            id: String,
            kind: String,
            active: String,
        }
        let cols = vec![
            GridColumn::text("id", "ID", |r: &SRow| r.id.clone()).width(60.0),
            GridColumn::new("kind", "Kind")
                .width(100.0)
                .cell_text(|r: &SRow, _| r.kind.clone())
                .editor(GridCellEditorKind::Select)
                .editor_options([
                    crate::data_grid::GridEditorOption::new("a", "Alpha"),
                    crate::data_grid::GridEditorOption::new("b", "Beta"),
                ]),
            GridColumn::new("active", "Active")
                .width(90.0)
                .cell_text(|r: &SRow, _| r.active.clone())
                .editor(GridCellEditorKind::Switch),
        ];
        let changes = Rc::new(RefCell::new(Vec::new()));
        #[derive(Default)]
        struct St {
            rows: Vec<SRow>,
            changes: Rc<RefCell<Vec<(usize, String, String)>>>,
        }
        let ch = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St {
                rows: vec![SRow { id: "r0".into(), kind: "a".into(), active: "false".into() }],
                changes: Rc::clone(&changes),
            },
            move |s, cx| {
                let _ = Rc::clone(&ch);
                VirtualDataGrid::new("g4s", cols.clone(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(320.0)
                    .height(180.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(r) = st.rows.get_mut(orig) {
                            if col == "kind" { r.kind = val.to_owned(); }
                            if col == "active" { r.active = val.to_owned(); }
                        }
                    })
                    .build(cx)
            },
            (360.0, 240.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g4s-c-r0-kind");
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(keys.iter().any(|k| k.starts_with("g4s-edit-chrome-r0-kind")), "keys={keys:?}");
        h.click_key("g4s-edit-chrome-r0-kind/box");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(0, "kind".into(), "b".into())));

        h.click_key("g4s-c-r0-active");
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("g4s-edit-r0-active")), "switch editor mounted");
        // Clicking the switch commits the toggled boolean value.
        if let Some(sw) = h.elements().into_iter().find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("g4s-edit-r0-active"))) {
            let (x, y) = (sw.rect[0] + sw.rect[2] * 0.5, sw.rect[1] + sw.rect[3] * 0.5);
            h.click_at(x, y);
            h.pump_frames(2, 1.0 / 60.0);
        }
        assert!(changes.borrow().iter().any(|(_, col, val)| col == "active" && val == "true"), "switch commits true: {:?}", *changes.borrow());
    }
}

mod cell_notes {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, Mods};

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridColumn, GridNote, GridRows, VirtualDataGrid, get_note, refresh_notes, set_note,
    };

    #[derive(Clone)]
    struct NRow {
        id: String,
        name: String,
    }

    fn rows() -> Vec<NRow> {
        vec![
            NRow { id: "r0".into(), name: "Alpha".into() },
            NRow { id: "r1".into(), name: "Beta".into() },
            NRow { id: "r2".into(), name: "Gamma".into() },
            NRow { id: "r3".into(), name: "Delta".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<NRow>> {
        vec![
            GridColumn::text("id", "ID", |r: &NRow| r.id.clone()).width(70.0),
            GridColumn::text("name", "Name", |r: &NRow| r.name.clone()).width(160.0),
        ]
    }

    #[derive(Default)]
    struct St;

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    #[test]
    fn cell_notes_editor_save_context_remove_shift_f2_and_read_only() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let ch = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St,
            move |_, cx| {
                VirtualDataGrid::new("g11n", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .notes_enabled(true)
                    .note_author("Tester")
                    .row_height(30.0)
                    .width(300.0)
                    .height(240.0)
                    .on_note_change::<St>({
                        let ch = Rc::clone(&ch);
                        move |_, row_id, col_id, note, _| {
                            ch.borrow_mut().push((
                                row_id.to_owned(),
                                col_id.to_owned(),
                                note.map(|n| n.text.clone()),
                            ));
                        }
                    })
                    .build(cx)
            },
            (360.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);

        // API setNote stores a note and the cell renders a top-right indicator.
        h.update_state(|_, tx| {
            set_note(&cx, "g11n", "r0", "name", Some(GridNote::new("Review")), tx);
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(get_note(&cx, "g11n", "r0", "name").map(|n| n.text), Some("Review".into()));
        assert!(has_key(&h, "g11n-c-r0-name-note-indicator"));
        assert!(!has_key(&h, "g11n-c-r0-id-note-indicator"));
        assert!(changes.borrow().is_empty(), "API setNote does not fire UI callback");

        // Clicking the indicator opens the anchored editor; Save commits draft + author + callback.
        h.click_key("g11n-c-r0-name-note-indicator");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-note-popup"), "note popup mounts");
        assert!(has_key(&h, "g11n-note-input"));
        h.type_text(" again");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g11n-note-save");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!has_key(&h, "g11n-note-popup"), "save closes popup");
        let saved = get_note(&cx, "g11n", "r0", "name").expect("saved note");
        assert_eq!(saved.text, "Review again");
        assert_eq!(saved.author.as_deref(), Some("Tester"));
        assert_eq!(
            changes.borrow().last(),
            Some(&("r0".into(), "name".into(), Some("Review again".into())))
        );
        h.update_state(|_, tx| refresh_notes(&cx, "g11n", tx));
        h.pump_frames(1, 1.0 / 60.0);

        // Context menu offers Edit/Remove Note; Remove clears note + indicator and fires callback.
        h.right_click_key("g11n-c-r0-name");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-grid-ctx-menu/d0/ctx-note-edit"));
        assert!(has_key(&h, "g11n-grid-ctx-menu/d0/ctx-note-remove"));
        h.click_key("g11n-grid-ctx-menu/d0/ctx-note-remove");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(get_note(&cx, "g11n", "r0", "name").is_none());
        assert!(!has_key(&h, "g11n-c-r0-name-note-indicator"));
        assert_eq!(
            changes.borrow().last(),
            Some(&("r0".into(), "name".into(), None))
        );

        // Shift+F2 opens the note editor for the active cell; Save adds a note, Escape cancels edits.
        h.click_key("g11n-c-r2-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Function(2), Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-note-popup"), "Shift+F2 opens note editor");
        h.type_text("Hello");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g11n-note-save");
        h.pump_frames(3, 1.0 / 60.0);
        let added = get_note(&cx, "g11n", "r2", "name").expect("Shift+F2 note");
        assert_eq!(added.text, "Hello");
        assert_eq!(added.author.as_deref(), Some("Tester"));
        assert!(has_key(&h, "g11n-c-r2-name-note-indicator"));

        h.press_key_with_mods(Key::Function(2), Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-note-popup"));
        h.type_text("!");
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key(Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g11n-note-popup"), "Escape closes editor");
        assert_eq!(get_note(&cx, "g11n", "r2", "name").map(|n| n.text), Some("Hello".into()));

        // Read-only notes open without Save/Remove actions and cannot be removed.
        h.update_state(|_, tx| {
            set_note(
                &cx,
                "g11n",
                "r1",
                "name",
                Some(GridNote::new("Locked").read_only(true)),
                tx,
            );
        });
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-c-r1-name-note-indicator"));
        h.click_key("g11n-c-r1-name-note-indicator");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g11n-note-popup"));
        assert!(!has_key(&h, "g11n-note-remove"), "read-only note has no remove action");
        let save_disabled = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g11n-note-save"))
            .is_some_and(|e| e.disabled);
        assert!(save_disabled, "read-only note disables save");
        h.click_key("g11n-note-popup-close");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(get_note(&cx, "g11n", "r1", "name").map(|n| n.text), Some("Locked".into()));

        h.pump_frames(30, 1.0 / 30.0);
        assert!(h.next_wake().is_none(), "notes idle at 0 FPS");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn cell_notes_pass_eight_way_theme_density_locale_matrix() {
        run_matrix(
            (640.0, 360.0),
            || (),
            |_, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &NRow| r.id.clone()).width(80.0),
                    GridColumn::text("name", "Name", |r: &NRow| r.name.clone()).width(140.0),
                ];
                VirtualDataGrid::new("g11m", cols, GridRows::from(rows()), |r| r.id.clone())
                    .notes_enabled(true)
                    .row_height(30.0)
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                let host: Rc<dyn DesktopHost> = h.host();
                let cx = UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host);
                h.update_state(|_, tx| {
                    set_note(&cx, "g11m", "r1", "name", Some(GridNote::new("Matrix note")), tx);
                });
                h.pump_frames(2, 1.0 / 60.0);
                assertions::assert_no_duplicate_keys(h.runtime());
                assertions::assert_no_sticky_mouse_focus(h.runtime());
                assert!(h.next_wake().is_none(), "{}: expected 0-FPS idle", case.id());
                let keys: Vec<String> = h.elements().into_iter().filter_map(|e| e.key).collect();
                assert!(keys.iter().any(|k| k == "g11m-c-r1-name-note-indicator"), "{}: indicator", case.id());
                let expect_zh = matches!(case.locale, antd_primitives::testing::MatrixLocale::ZhCn);
                let dl = if expect_zh {
                    AntLocale::zh_cn().ext::<crate::locale::DesktopLocale>().data_grid.clone()
                } else {
                    AntLocale::en_us().ext::<crate::locale::DesktopLocale>().data_grid.clone()
                };
                let label = h
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("g11m-c-r1-name-note-indicator"))
                    .and_then(|e| e.label.or(e.accessible_name))
                    .unwrap_or_default();
                assert_eq!(label, dl.note_title);
            },
        );
    }
}

mod batch_edit_staging {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::Key;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridCellEditorKind, GridColumn, GridRows, GridToolbarItem, VirtualDataGrid, batch_edits,
        cancel_batch_edit, commit_batch_edit, is_batch_editing, start_batch_edit,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        name: String,
        qty: f64,
    }

    fn rows() -> Vec<Row> {
        vec![
            Row { id: "a".into(), name: "Alpha".into(), qty: 10.0 },
            Row { id: "b".into(), name: "Beta".into(), qty: 20.0 },
            Row { id: "c".into(), name: "Carrot".into(), qty: 30.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
            GridColumn::text("name", "Name", |r: &Row| r.name.clone())
                .width(110.0)
                .editor(GridCellEditorKind::Text),
            GridColumn::text("qty", "Qty", |r: &Row| format!("{:.0}", r.qty))
                .width(80.0)
                .numeric(true)
                .editor(GridCellEditorKind::Text),
        ]
    }

    struct St {
        rows: Vec<Row>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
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

    fn text_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> Option<String> {
        h.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn edit_cell<S: 'static>(h: &mut RuneTestHarness<S>, grid: &str, row_id: &str, col: &str, backspaces: usize, text: &str) {
        h.click_key(&format!("{grid}-c-{row_id}-{col}"));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(h, &format!("{grid}-edit-{row_id}-{col}")));
        for _ in 0..backspaces {
            h.press_key(Key::Backspace);
        }
        h.type_text(text);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
    }

    #[test]
    fn batch_edit_stages_dirty_cells_commit_fires_callbacks_and_cancel_discards() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let changes_builder = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St { rows: rows(), changes: Rc::clone(&changes) },
            move |s, cx| {
                VirtualDataGrid::new("g19", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(28.0)
                    .width(420.0)
                    .height(200.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(row) = st.rows.get_mut(orig) {
                            if col == "qty" {
                                row.qty = val.trim().parse::<f64>().unwrap_or(row.qty);
                            } else if col == "name" {
                                row.name = val.to_owned();
                            }
                        }
                    })
                    .build(cx)
            },
            (460.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        let _ = changes_builder;
        h.pump_frames(3, 1.0 / 60.0);
        let cx = cx_of(&h);
        assert!(!is_batch_editing(&cx, "g19"));
        h.update_state(|_, tx| {
            start_batch_edit(&cx, "g19", tx);
        });
        h.pump_frames(3, 1.0 / 60.0);
        assert!(is_batch_editing(&cx, "g19"));
        assert!(has(&h, "g19-batch-save") && has(&h, "g19-batch-cancel"));
        assert_eq!(text_of(&h, "g19-batch-count").as_deref(), Some("0 pending edits"));

        edit_cell(&mut h, "g19", "a", "qty", 2, "77");
        assert!(changes.borrow().is_empty(), "batch edit must not fire on_cell_change immediately");
        assert_eq!(cell_text(&h, "g19-c-a-qty").as_deref(), Some("77"), "pending value displayed");
        assert!(has(&h, "g19-c-a-qty-batch-dirty"));
        assert!(
            h.elements()
                .iter()
                .any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("g19-c-a-qty-flash-"))),
            "staged batch edit triggers change flash"
        );
        assert_eq!(text_of(&h, "g19-batch-count").as_deref(), Some("1 pending edits"));
        let pending = batch_edits(&cx, "g19");
        assert_eq!(pending.len(), 1);
        assert_eq!((pending[0].orig_idx, pending[0].column_id.as_str(), pending[0].text.as_str()), (0, "qty", "77"));

        edit_cell(&mut h, "g19", "b", "qty", 2, "88");
        assert_eq!(cell_text(&h, "g19-c-b-qty").as_deref(), Some("88"));
        assert_eq!(text_of(&h, "g19-batch-count").as_deref(), Some("2 pending edits"));
        h.assert_no_duplicate_keys();

        // Editing back to original source value removes the pending entry.
        edit_cell(&mut h, "g19", "a", "qty", 2, "10");
        assert_eq!(cell_text(&h, "g19-c-a-qty").as_deref(), Some("10"));
        assert!(!has(&h, "g19-c-a-qty-batch-dirty"));
        assert_eq!(text_of(&h, "g19-batch-count").as_deref(), Some("1 pending edits"));

        // Footer Commit applies staged edits in deterministic order via on_cell_change.
        h.click_key("g19-batch-save");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!is_batch_editing(&cx, "g19"));
        assert_eq!(changes.borrow().as_slice(), &[(1, "qty".into(), "88".into())]);
        assert!(!has(&h, "g19-batch-save"), "batch bar removed after commit");
        assert!(!has(&h, "g19-c-b-qty-batch-dirty"));
        assert_eq!(cell_text(&h, "g19-c-b-qty").as_deref(), Some("88"), "committed value shown");

        // Start again, stage one edit, then cancel via footer button -> discard.
        h.update_state(|_, tx| {
            start_batch_edit(&cx, "g19", tx);
        });
        h.pump_frames(2, 1.0 / 60.0);
        edit_cell(&mut h, "g19", "a", "qty", 2, "55");
        assert_eq!(text_of(&h, "g19-batch-count").as_deref(), Some("1 pending edits"));
        assert!(has(&h, "g19-c-a-qty-batch-dirty"));
        h.click_key("g19-batch-cancel");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(!is_batch_editing(&cx, "g19"));
        assert_eq!(changes.borrow().len(), 1, "cancel must not fire callbacks");
        assert_eq!(cell_text(&h, "g19-c-a-qty").as_deref(), Some("10"), "cancelled draft discarded");
        assert!(!has(&h, "g19-c-a-qty-batch-dirty"));
        assert!(batch_edits(&cx, "g19").is_empty());
        h.assert_no_duplicate_keys();
        let _ = cancel_batch_edit;
    }

    #[test]
    fn batch_edit_public_api_commit_and_eight_way_matrix() {
        // Public API commit via a toolbar action that carries StateAccess.
        let changes = Rc::new(RefCell::new(Vec::new()));
        let changes_b = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St { rows: rows(), changes: Rc::clone(&changes) },
            move |s, cx| {
                let cx_commit = cx.clone();
                let cx_start = cx.clone();
                let cx_cancel = cx.clone();
                VirtualDataGrid::new("g19b", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .toolbar([
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("start")
                                .label("Start")
                                .on_action(move |_, tx| {
                                    start_batch_edit(&cx_start, "g19b", tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("commit")
                                .label("Commit")
                                .on_action(move |sa, tx| {
                                    commit_batch_edit(&cx_commit, "g19b", sa, tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("cancel")
                                .label("Cancel")
                                .on_action(move |_, tx| {
                                    cancel_batch_edit(&cx_cancel, "g19b", tx);
                                }),
                        ),
                    ])
                    .row_height(28.0)
                    .width(460.0)
                    .height(200.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if let Some(row) = st.rows.get_mut(orig) {
                            if col == "qty" {
                                row.qty = val.trim().parse::<f64>().unwrap_or(row.qty);
                            } else if col == "name" {
                                row.name = val.to_owned();
                            }
                        }
                    })
                    .build(cx)
            },
            (500.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g19b-toolbar-start");
        h.pump_frames(2, 1.0 / 60.0);
        edit_cell(&mut h, "g19b", "c", "name", 6, "Zebra");
        assert!(changes.borrow().is_empty());
        assert_eq!(cell_text(&h, "g19b-c-c-name").as_deref(), Some("Zebra"));
        h.click_key("g19b-toolbar-commit");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().as_slice(), &[(2, "name".into(), "Zebra".into())]);
        assert_eq!(cell_text(&h, "g19b-c-c-name").as_deref(), Some("Zebra"));

        // Public cancel API discards staged edits without touching the source rows.
        h.click_key("g19b-toolbar-start");
        h.pump_frames(2, 1.0 / 60.0);
        edit_cell(&mut h, "g19b", "a", "qty", 2, "33");
        assert_eq!(cell_text(&h, "g19b-c-a-qty").as_deref(), Some("33"));
        h.click_key("g19b-toolbar-cancel");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(cell_text(&h, "g19b-c-a-qty").as_deref(), Some("10"));
        assert_eq!(changes.borrow().len(), 1);
        h.assert_no_duplicate_keys();
        let _ = changes_b;

        // Eight-way matrix sanity: batch mode runs and commits without layout overflow.
        run_matrix(
            (760.0, 440.0),
            || (),
            |_, cx| {
                let cx_start = cx.clone();
                let cx_commit = cx.clone();
                VirtualDataGrid::new("g19m", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .toolbar([
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("start")
                                .label("Start")
                                .on_action(move |_, tx| {
                                    start_batch_edit(&cx_start, "g19m", tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("commit")
                                .label("Commit")
                                .on_action(move |sa, tx| {
                                    commit_batch_edit(&cx_commit, "g19m", sa, tx);
                                }),
                        ),
                    ])
                    .row_height(28.0)
                    .width(440.0)
                    .height(200.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                h.click_key("g19m-toolbar-start");
                h.pump_frames(2, 1.0 / 60.0);
                edit_cell(h, "g19m", "a", "qty", 2, "66");
                assert!(has(h, "g19m-c-a-qty-batch-dirty"), "{}: dirty marker", case.id());
                assert_eq!(cell_text(h, "g19m-c-a-qty").as_deref(), Some("66"));
                h.click_key("g19m-toolbar-commit");
                h.pump_frames(3, 1.0 / 60.0);
                assert!(!has(h, "g19m-c-a-qty-batch-dirty"), "{}: dirty cleared after commit", case.id());
                assertions::assert_no_duplicate_keys(h.runtime());
            },
        );
    }
}

mod rich_select_editor {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::Key;

    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::{
        GridCellEditorKind, GridColumn, GridEditorOption, GridRows, VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        status: String,
    }

    fn rows() -> Vec<Row> {
        vec![
            Row { id: "a".into(), status: "Healthy".into() },
            Row { id: "b".into(), status: "Healthy".into() },
            Row { id: "c".into(), status: "Healthy".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
            GridColumn::text("status", "Status", |r: &Row| r.status.clone()).width(140.0),
        ]
    }

    fn rich_cols() -> Vec<GridColumn<Row>> {
        let mut c = cols();
        c[1] = c[1].clone().rich_select([
            GridEditorOption::new("Healthy", "Healthy"),
            GridEditorOption::new("Degraded", "Degraded"),
            GridEditorOption::new("Error", "Error"),
        ]);
        c
    }

    struct St {
        rows: Vec<Row>,
        changes: Rc<RefCell<Vec<(usize, String, String)>>>,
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

    #[test]
    fn rich_select_popup_filters_by_typing_supports_keyboard_and_cancel() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let changes_b = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St { rows: rows(), changes: Rc::clone(&changes) },
            move |s, cx| {
                VirtualDataGrid::new("g20", rich_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(380.0)
                    .height(200.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if col == "status" && let Some(row) = st.rows.get_mut(orig) {
                            row.status = val.to_owned();
                        }
                    })
                    .build(cx)
            },
            (420.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        let _ = changes_b;
        h.pump_frames(3, 1.0 / 60.0);

        // Open editor: popup list shows all options; click an option commits its value.
        h.click_key("g20-c-a-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g20-edit-a-status"));
        assert!(has(&h, "g20-rich-popup"));
        assert!(has(&h, "g20-rich-opt-0") && has(&h, "g20-rich-opt-1") && has(&h, "g20-rich-opt-2"));
        h.click_key("g20-rich-opt-2");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().as_slice(), &[(0, "status".into(), "Error".into())]);
        assert_eq!(cell_text(&h, "g20-c-a-status").as_deref(), Some("Error"));
        assert!(!has(&h, "g20-rich-popup"));

        // Type-to-filter narrows options; Enter commits the highlighted match.
        h.click_key("g20-c-b-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("err");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has(&h, "g20-rich-opt-0") && !has(&h, "g20-rich-opt-1"));
        assert!(has(&h, "g20-rich-opt-2"));
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(1, "status".into(), "Error".into())));
        assert_eq!(cell_text(&h, "g20-c-b-status").as_deref(), Some("Error"));

        // Arrow Down moves highlight and Enter commits the highlighted option.
        h.click_key("g20-c-c-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Down);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(2, "status".into(), "Degraded".into())));
        assert_eq!(cell_text(&h, "g20-c-c-status").as_deref(), Some("Degraded"));

        // Arrow Up wraps from first to last option.
        h.click_key("g20-c-c-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Up);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().last(), Some(&(2, "status".into(), "Error".into())));
        assert_eq!(cell_text(&h, "g20-c-c-status").as_deref(), Some("Error"));

        // Query with no matches shows empty state; Enter cancels without firing a callback.
        let before = changes.borrow().len();
        h.click_key("g20-c-a-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("zzz");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g20-rich-empty"));
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(changes.borrow().len(), before);
        assert!(!has(&h, "g20-rich-popup"));
        assert_eq!(cell_text(&h, "g20-c-a-status").as_deref(), Some("Error"));

        // Escape cancels the open editor without committing.
        h.click_key("g20-c-b-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Down);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(changes.borrow().len(), before);
        assert!(!has(&h, "g20-rich-popup"));
        assert_eq!(cell_text(&h, "g20-c-b-status").as_deref(), Some("Error"));
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn rich_select_passes_eight_way_matrix() {
        run_matrix(
            (760.0, 440.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g20m", rich_cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .row_height(30.0)
                    .width(420.0)
                    .height(200.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                h.click_key("g20m-c-a-status");
                h.pump_frames(1, 1.0 / 60.0);
                h.press_key(Key::Function(2));
                h.pump_frames(2, 1.0 / 60.0);
                assert!(has(h, "g20m-rich-popup"), "{}: popup mounted", case.id());
                assert!(has(h, "g20m-rich-opt-1"), "{}: option mounted", case.id());
                h.click_key("g20m-rich-opt-1");
                h.pump_frames(3, 1.0 / 60.0);
                assert!(!has(h, "g20m-rich-popup"), "{}: popup closed", case.id());
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(h.next_wake().is_none(), "{}: idle after commit", case.id());
            },
        );
    }

    #[test]
    fn rich_select_commits_into_batch_edit_staging() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let changes_b = Rc::clone(&changes);
        let mut h = RuneTestHarness::with_config(
            St { rows: rows(), changes: Rc::clone(&changes) },
            move |s, cx| {
                let cx_commit = cx.clone();
                let cx_start = cx.clone();
                VirtualDataGrid::new("g20b", rich_cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .toolbar([
                        crate::data_grid::GridToolbarItem::from(
                            crate::data_grid::GridToolbarItem::button()
                                .key("start")
                                .label("Start")
                                .on_action(move |_, tx| {
                                    crate::data_grid::start_batch_edit(&cx_start, "g20b", tx);
                                }),
                        ),
                        crate::data_grid::GridToolbarItem::from(
                            crate::data_grid::GridToolbarItem::button()
                                .key("commit")
                                .label("Commit")
                                .on_action(move |sa, tx| {
                                    crate::data_grid::commit_batch_edit(&cx_commit, "g20b", sa, tx);
                                }),
                        ),
                    ])
                    .row_height(30.0)
                    .width(420.0)
                    .height(200.0)
                    .on_cell_change::<St>(|st, orig, col, val, _| {
                        st.changes.borrow_mut().push((orig, col.to_owned(), val.to_owned()));
                        if col == "status" && let Some(row) = st.rows.get_mut(orig) {
                            row.status = val.to_owned();
                        }
                    })
                    .build(cx)
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        let _ = changes_b;
        h.pump_frames(3, 1.0 / 60.0);
        h.click_key("g20b-toolbar-start");
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g20b-c-a-status");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g20b-rich-opt-1");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(changes.borrow().is_empty(), "batch staging must defer callback");
        assert_eq!(cell_text(&h, "g20b-c-a-status").as_deref(), Some("Degraded"));
        assert!(has(&h, "g20b-c-a-status-batch-dirty"));
        h.click_key("g20b-toolbar-commit");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(changes.borrow().as_slice(), &[(0, "status".into(), "Degraded".into())]);
        assert_eq!(cell_text(&h, "g20b-c-a-status").as_deref(), Some("Degraded"));
        h.assert_no_duplicate_keys();
        let _ = GridCellEditorKind::RichSelect;
    }
}

mod undo_redo_and_keyboard_nav {
    // Batch 36 headless tests: Undo/Redo cell editing (single, compound paste/cut/clear/fill/batch,
    // stack limit, Ctrl+Z/Ctrl+Y/Ctrl+Shift+Z, context menu & toolbar), default column sorting
    // (text & numeric without custom sorter), and enhanced keyboard navigation.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::{Key, Mods};

    use crate::data_grid::interact::batch::{commit_batch_edit, start_batch_edit};
    use crate::data_grid::interact::undo_redo::{
        clear_undo_redo_stacks, redo_cell_editing, redo_stack_size, undo_cell_editing, undo_stack_size,
    };
    use crate::data_grid::{GridColumn, GridRows, GridStoreState, GridToolbarItem, VirtualDataGrid};

    #[derive(Clone, Debug)]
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

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), name: "Charlie".into(), qty: "100".into() },
            Row { id: "r1".into(), name: "alpha".into(), qty: "20".into() },
            Row { id: "r2".into(), name: "Bravo".into(), qty: "3".into() },
            Row { id: "r3".into(), name: "Delta".into(), qty: "40".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
            GridColumn::text("name", "Name", |r: &Row| r.name.clone())
                .width(100.0)
                .sortable(true),
            GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone())
                .width(80.0)
                .numeric(true)
                .sortable(true),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> GridStoreState {
        cx_of(h).store().get::<GridStoreState>("", key).expect("grid state")
    }

    fn apply_change(st: &mut St, row: usize, col: &str, val: &str) {
        st.changes.push((row, col.to_owned(), val.to_owned()));
        if let Some(r) = st.rows.get_mut(row) {
            match col {
                "name" => r.name = val.to_owned(),
                "qty" => r.qty = val.to_owned(),
                _ => {}
            }
        }
    }

    fn make_harness(undo_on: bool, limit: usize) -> RuneTestHarness<St> {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows(), changes: Vec::new() },
            move |s, cx| {
                let cx_u = cx.clone();
                let cx_r = cx.clone();
                let cx_bs = cx.clone();
                let cx_bc = cx.clone();
                VirtualDataGrid::new("g36", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .undo_redo_cell_editing(undo_on)
                    .undo_redo_limit(limit)
                    .toolbar([
                        GridToolbarItem::undo(),
                        GridToolbarItem::redo(),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("api-undo")
                                .label("U")
                                .on_action(move |sa, tx| {
                                    let _ = undo_cell_editing(&cx_u, "g36", sa, tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("api-redo")
                                .label("R")
                                .on_action(move |sa, tx| {
                                    let _ = redo_cell_editing(&cx_r, "g36", sa, tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("batch-start")
                                .label("BS")
                                .on_action(move |_, tx| {
                                    start_batch_edit(&cx_bs, "g36", tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("batch-commit")
                                .label("BC")
                                .on_action(move |sa, tx| {
                                    commit_batch_edit(&cx_bc, "g36", sa, tx);
                                }),
                        ),
                    ])
                    .width(460.0)
                    .height(260.0)
                    .row_height(28.0)
                    .on_cell_change::<St>(|st, row, col, val, _| apply_change(st, row, col, val))
                    .build(cx)
            },
            (560.0, 380.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h
    }

    fn edit_cell(h: &mut RuneTestHarness<St>, cell_key: &str, text: &str) {
        h.click_key(cell_key);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Text(text.into()));
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
    }

    #[test]
    fn undo_redo_single_edit_shortcuts_and_stack_limit() {
        let mut h = make_harness(true, 2);
        let cx = cx_of(&h);
        assert_eq!(undo_stack_size(&cx, "g36"), 0);
        assert_eq!(redo_stack_size(&cx, "g36"), 0);

        edit_cell(&mut h, "g36-c-r0-name", "Edit1");
        edit_cell(&mut h, "g36-c-r1-name", "Edit2");
        edit_cell(&mut h, "g36-c-r2-name", "Edit3");
        assert_eq!(undo_stack_size(&cx_of(&h), "g36"), 2, "stack limit evicts oldest entry");
        assert_eq!(h.state().rows[0].name, "Edit1");
        assert_eq!(h.state().rows[2].name, "Edit3");

        // Ctrl+Z undoes Edit3 -> Bravo.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "Bravo");
        assert_eq!(undo_stack_size(&cx_of(&h), "g36"), 1);
        assert_eq!(redo_stack_size(&cx_of(&h), "g36"), 1);

        // Ctrl+Shift+Z redoes Edit3.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL | Mods::SHIFT);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "Edit3");

        // Ctrl+Z then Ctrl+Y.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "Bravo");
        h.press_key_with_mods(Key::Command('y'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "Edit3");

        // Undo then make a new edit: redo stack is cleared.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(redo_stack_size(&cx_of(&h), "g36"), 1);
        edit_cell(&mut h, "g36-c-r3-name", "Fresh");
        assert_eq!(redo_stack_size(&cx_of(&h), "g36"), 0, "new edit clears redo stack");

        // Evicted Edit1 remains intact after exhausting 2 undos.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[3].name, "Delta");
        assert_eq!(h.state().rows[1].name, "alpha");
        assert_eq!(h.state().rows[0].name, "Edit1", "evicted entry cannot be undone");

        // Programmatic redo / undo / clear via toolbar action handlers.
        h.click_key("g36-toolbar-api-redo");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].name, "Edit2");
        h.click_key("g36-toolbar-api-undo");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].name, "alpha");
        let cx = cx_of(&h);
        clear_undo_redo_stacks(&cx, "g36");
        assert_eq!(undo_stack_size(&cx, "g36"), 0);
        assert_eq!(redo_stack_size(&cx, "g36"), 0);
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn undo_redo_compound_paste_cut_clear_and_batch_commit() {
        let mut h = make_harness(true, 20);
        // Select 2x2 range (r0..r1, name..qty) and paste matrix.
        h.click_key("g36-c-r0-name");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key_with_mods(Key::Right, Mods::SHIFT);
        h.press_key_with_mods(Key::Down, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        h.host().set_clipboard_text("P0\t11\nP1\t22");
        h.press_key_with_mods(Key::Command('v'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].name, "P0");
        assert_eq!(h.state().rows[1].qty, "22");
        assert_eq!(undo_stack_size(&cx_of(&h), "g36"), 1, "paste recorded as one action");

        // Undo restores all 4 cells in one step.
        h.click_key("g36-toolbar-undo");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].name, "Charlie");
        assert_eq!(h.state().rows[1].qty, "20");
        assert_eq!(redo_stack_size(&cx_of(&h), "g36"), 1);

        // Redo re-applies paste via toolbar button.
        h.click_key("g36-toolbar-redo");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].name, "P0");
        assert_eq!(h.state().rows[1].qty, "22");

        // Cut clears selection as one undoable action.
        h.press_key_with_mods(Key::Command('x'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].name, "");
        assert_eq!(h.state().rows[1].qty, "");
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].name, "P0");
        assert_eq!(h.state().rows[1].qty, "22");

        // Batch edit commit produces exactly one undo action.
        h.click_key("g36-toolbar-batch-start");
        h.pump_frames(2, 1.0 / 60.0);
        edit_cell(&mut h, "g36-c-r2-name", "B2");
        edit_cell(&mut h, "g36-c-r3-name", "B3");
        let before_commit = undo_stack_size(&cx_of(&h), "g36");
        h.click_key("g36-toolbar-batch-commit");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "B2");
        assert_eq!(h.state().rows[3].name, "B3");
        assert_eq!(undo_stack_size(&cx_of(&h), "g36"), before_commit + 1, "batch commit is one undo");
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[2].name, "Bravo");
        assert_eq!(h.state().rows[3].name, "Delta");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn context_menu_hides_undo_redo_when_disabled_and_shows_when_enabled() {
        let mut h_off = make_harness(false, 20);
        h_off.right_click_key("g36-c-r0-name");
        h_off.pump_frames(3, 1.0 / 60.0);
        let has = |h: &RuneTestHarness<St>, suffix: &str| {
            h.elements().iter().any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.ends_with(suffix)))
        };
        assert!(!has(&h_off, "/ctx-undo"));
        assert!(!has(&h_off, "/ctx-redo"));

        let mut h_on = make_harness(true, 20);
        h_on.right_click_key("g36-c-r0-name");
        h_on.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h_on, "/ctx-undo"));
        assert!(has(&h_on, "/ctx-redo"));
    }

    #[test]
    fn default_sorter_sorts_text_and_numeric_columns_without_custom_sorter() {
        let mut h = make_harness(true, 20);
        // Click "Name" header to sort ascending (case-insensitive: alpha, Bravo, Charlie, Delta).
        h.click_key("g36-hdr-content-name");
        h.pump_frames(3, 1.0 / 60.0);
        let row_y = |h: &RuneTestHarness<St>, id: &str| {
            h.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("g36-c-{id}-name")))
                .expect("cell")
                .rect[1]
        };
        assert!(row_y(&h, "r1") < row_y(&h, "r2"));
        assert!(row_y(&h, "r2") < row_y(&h, "r0"));
        assert!(row_y(&h, "r0") < row_y(&h, "r3"));

        // Click "Qty" header to sort ascending numerically (3, 20, 40, 100 — not lexicographic).
        h.click_key("g36-hdr-content-qty");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(row_y(&h, "r2") < row_y(&h, "r1"));
        assert!(row_y(&h, "r1") < row_y(&h, "r3"));
        assert!(row_y(&h, "r3") < row_y(&h, "r0"));
    }

    #[test]
    fn enhanced_keyboard_navigation_ctrl_arrows_home_end_pagedown_and_tab() {
        let mut h = make_harness(true, 20);
        h.click_key("g36-c-r0-id");
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((0, 0)));

        // Ctrl+Right jumps to last column.
        h.press_key_with_mods(Key::Right, Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((0, 2)));

        // Tab wraps to (1, 0).
        h.press_key(Key::Tab);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((1, 0)));

        // Shift+Tab wraps back to (0, 2).
        h.press_key_with_mods(Key::Tab, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((0, 2)));

        // Ctrl+Down jumps to last row.
        h.press_key_with_mods(Key::Down, Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((3, 2)));

        // Ctrl+Home jumps to (0, 0).
        h.press_key_with_mods(Key::Home, Mods::CTRL);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((0, 0)));

        // Shift+Tab at (0,0) leaves active cell unchanged (does not wrap out of grid).
        h.press_key_with_mods(Key::Tab, Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell, Some((0, 0)));

        // Ctrl+Shift+End extends range to (3, 2).
        h.press_key_with_mods(Key::End, Mods::CTRL | Mods::SHIFT);
        h.pump_frames(1, 1.0 / 60.0);
        let st = state_of(&h, "g36");
        assert_eq!(st.active_cell, Some((3, 2)));
        assert_eq!(st.cell_range, Some(((0, 0), (3, 2))));

        // PageUp returns to top.
        h.press_key(Key::PageUp);
        h.pump_frames(1, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g36").active_cell.map(|(r, _)| r), Some(0));
        h.assert_no_duplicate_keys();
    }
}

mod full_row_and_large_text_edit {
    // Batch 38 headless tests: Full Row Editing (`GridEditType::FullRow`), click-outside auto-commit
    // + selection fallthrough, `Number` bounds & Up/Down steppers, strict `Date` (`YYYY-MM-DD`)
    // validator, and `LargeText` multiline popup editor.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::{Key, Mods};

    use crate::data_grid::model::column::GridDateEditorSpec;
    use crate::data_grid::interact::row_edit::{GridEditType, validate_date_str};
    use crate::data_grid::interact::undo_redo::undo_stack_size;
    use crate::data_grid::{GridCellEditorKind, GridColumn, GridRows, GridStoreState, VirtualDataGrid};

    #[derive(Clone, Debug)]
    struct Row {
        id: String,
        title: String,
        qty: String,
        due: String,
        note: String,
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), title: "Alpha".into(), qty: "10".into(), due: "2024-02-29".into(), note: "Line1".into() },
            Row { id: "r1".into(), title: "Beta".into(), qty: "20".into(), due: "2024-06-15".into(), note: "NoteB".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(50.0).editor(GridCellEditorKind::None),
            GridColumn::text("title", "Title", |r: &Row| r.title.clone()).width(90.0),
            GridColumn::text("qty", "Qty", |r: &Row| r.qty.clone())
                .width(70.0)
                .numeric(true)
                .editor(GridCellEditorKind::Number)
                .number_editor(Some(0.0), Some(100.0), 5.0, Some(0)),
            GridColumn::text("due", "Due", |r: &Row| r.due.clone())
                .width(100.0)
                .date_editor(Some("2020-01-01".into()), Some("2030-12-31".into())),
            GridColumn::text("note", "Note", |r: &Row| r.note.clone())
                .width(110.0)
                .large_text_editor(4, Some(12)),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> GridStoreState {
        cx_of(h).store().get::<GridStoreState>("", key).expect("grid state")
    }

    fn make_harness(edit_type: GridEditType) -> RuneTestHarness<St> {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            move |s, cx| {
                VirtualDataGrid::new("g38", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .edit_type(edit_type)
                    .undo_redo_cell_editing(true)
                    .width(460.0)
                    .height(240.0)
                    .row_height(28.0)
                    .on_cell_change::<St>(|st, row, col, val, _| {
                        if let Some(r) = st.rows.get_mut(row) {
                            match col {
                                "title" => r.title = val.to_owned(),
                                "qty" => r.qty = val.to_owned(),
                                "due" => r.due = val.to_owned(),
                                "note" => r.note = val.to_owned(),
                                _ => {}
                            }
                        }
                    })
                    .build(cx)
            },
            (540.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h
    }

    #[test]
    fn date_validator_rejects_non_digits_invalid_calendar_and_bounds() {
        let spec = GridDateEditorSpec {
            min: Some("2020-01-01".into()),
            max: Some("2025-12-31".into()),
        };
        assert!(validate_date_str("", &spec, "bad").is_none());
        assert!(validate_date_str("2024-02-29", &spec, "bad").is_none(), "leap year valid");
        assert!(validate_date_str("2023-02-29", &spec, "bad").is_some(), "non-leap Feb 29 invalid");
        assert!(validate_date_str("2024-13-01", &spec, "bad").is_some());
        assert!(validate_date_str("abcd-ef-gh", &spec, "bad").is_some(), "non-digit rejected");
        assert!(validate_date_str("2024-1-1", &spec, "bad").is_some());
        assert!(validate_date_str("2019-12-31", &spec, "bad").is_some(), "below min");
        assert!(validate_date_str("2026-01-01", &spec, "bad").is_some(), "above max");
    }

    #[test]
    fn full_row_edit_atomic_commit_validation_escape_and_single_undo() {
        let mut h = make_harness(GridEditType::FullRow);
        h.click_key("g38-c-r0-title");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_some());

        // Edit title, Tab to qty, enter invalid 999 -> Enter must block commit.
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("Updated".into()));
        h.press_key(Key::Tab);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g38").row_editing.as_ref().map(|r| r.focused_col.as_str()), Some("qty"));

        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("999".into()));
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_some(), "invalid qty blocks full-row commit");
        assert_eq!(h.state().rows[0].title, "Alpha", "no partial commit");

        // Fix qty to 20, step Up (+5 -> 25), click due column in same row without committing.
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("20".into()));
        h.press_key(Key::Up);
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g38-c-r0-due");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_some(), "clicking same row keeps row edit open");
        assert_eq!(state_of(&h, "g38").row_editing.as_ref().map(|r| r.focused_col.as_str()), Some("due"));

        // Enter commits both title and qty in ONE undo action.
        h.press_key(Key::Enter);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_none());
        assert_eq!(h.state().rows[0].title, "Updated");
        assert_eq!(h.state().rows[0].qty, "25");
        assert_eq!(undo_stack_size(&cx_of(&h), "g38"), 1, "full-row commit is one undo entry");

        // Undo restores both fields at once.
        h.press_key_with_mods(Key::Command('z'), Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].title, "Alpha");
        assert_eq!(h.state().rows[0].qty, "10");

        // Escape discards unsaved changes.
        h.click_key("g38-c-r1-title");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("Discard".into()));
        h.press_key(Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_none());
        assert_eq!(h.state().rows[1].title, "Beta");

        // Click-outside commits row edit AND selects the newly clicked cell.
        h.click_key("g38-c-r0-title");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("AutoCommit".into()));
        h.pump_frames(1, 1.0 / 60.0);
        h.click_key("g38-c-r1-title");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g38").row_editing.is_none());
        assert_eq!(h.state().rows[0].title, "AutoCommit");
        assert_eq!(state_of(&h, "g38").active_cell, Some((1, 1)), "outside click selects target cell");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn large_text_popup_respects_max_length_save_cancel_and_scrim_commit() {
        let mut h = make_harness(GridEditType::Cell);
        h.click_key("g38-c-r0-note");
        h.pump_frames(1, 1.0 / 60.0);
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("g38-largetext-popup")));

        // Typing immediately after F2 goes straight into the auto-focused popup input (max_length truncates to 12).
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("123456789012345".into()));
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g38-largetext-save");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].note, "123456789012", "max_length truncates draft");
        assert!(!h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("g38-largetext-popup")));

        // Scrim click auto-commits draft.
        h.click_key("g38-c-r0-note");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("ScrimSaved".into()));
        h.pump_frames(1, 1.0 / 60.0);
        h.click_key("g38-largetext-scrim");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[0].note, "ScrimSaved");
        assert!(!h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some("g38-largetext-popup")));

        // Escape cancels without committing.
        h.click_key("g38-c-r1-note");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g38-largetext-input-r1-note");
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("NoSave".into()));
        h.press_key(Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].note, "NoteB");

        // Ctrl+Enter commits.
        h.click_key("g38-c-r1-note");
        h.press_key(Key::Function(2));
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g38-largetext-input-r1-note");
        h.press_key_with_mods(Key::Command('a'), Mods::CTRL);
        h.press_key(Key::Text("SavedOK".into()));
        h.press_key_with_mods(Key::Enter, Mods::CTRL);
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().rows[1].note, "SavedOK");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }
}
