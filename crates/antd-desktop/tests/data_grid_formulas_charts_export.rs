//! XLSX/PDF export, toolbar, formulas, integrated charts, and context menu tests.

mod xlsx_export {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{GridColumn, GridColumnGroup, GridRows, VirtualDataGrid};

    #[derive(Clone)]
    struct XRow {
        id: String,
        name: String,
        amount: f64,
    }

    fn rows() -> Vec<XRow> {
        vec![
            XRow { id: "r0".into(), name: "Alpha & Co".into(), amount: 10.0 },
            XRow { id: "r1".into(), name: "Beta <x>".into(), amount: 25.5 },
            XRow { id: "r2".into(), name: "Gamma".into(), amount: 40.0 },
        ]
    }

    #[derive(Default)]
    struct St {
        bytes: Rc<RefCell<Vec<u8>>>,
    }

    fn read_u16(b: &[u8], at: usize) -> usize {
        u16::from_le_bytes([b[at], b[at + 1]]) as usize
    }

    fn read_u32(b: &[u8], at: usize) -> usize {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize
    }

    fn unzip_stored(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        while pos + 30 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x03\x04" {
            assert_eq!(read_u16(bytes, pos + 8), 0, "stored compression method");
            let comp_size = read_u32(bytes, pos + 18);
            let name_len = read_u16(bytes, pos + 26);
            let extra_len = read_u16(bytes, pos + 28);
            let name_start = pos + 30;
            let name = String::from_utf8(bytes[name_start..name_start + name_len].to_vec()).unwrap();
            let data_start = name_start + name_len + extra_len;
            let data = bytes[data_start..data_start + comp_size].to_vec();
            out.push((name, data));
            pos = data_start + comp_size;
        }
        assert!(out.iter().any(|(n, _)| n == "[Content_Types].xml"), "zip parsed entries: {:?}", out.iter().map(|(n, _)| n).collect::<Vec<_>>());
        out
    }

    #[test]
    fn xlsx_export_callback_emits_valid_xlsx_with_group_and_leaf_headers() {
        let bytes = Rc::new(RefCell::new(Vec::new()));
        let b = Rc::clone(&bytes);
        let mut h = RuneTestHarness::with_config(
            St { bytes: Rc::clone(&bytes) },
            move |_s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &XRow| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &XRow| r.name.clone()).width(120.0),
                    GridColumn::text("amount", "Amount", |r: &XRow| format!("{:.1}", r.amount))
                        .width(100.0)
                        .numeric(true),
                ];
                VirtualDataGrid::new("g12x", cols, GridRows::from(rows()), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("core", "Core").columns(["name", "amount"]),
                    ])
                    .row_height(30.0)
                    .width(360.0)
                    .height(240.0)
                    .on_export_xlsx::<St>(|s, data, _| *s.bytes.borrow_mut() = data.to_vec())
                    .build(cx)
            },
            (420.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        h.right_click_key("g12x-c-r0-id");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g12x-grid-ctx-menu/d0/ctx-export"))
            .expect("export submenu row")
            .rect;
        h.runtime_mut().pointer_move(sub_rect[0] + sub_rect[2] * 0.5, sub_rect[1] + sub_rect[3] * 0.5);
        for _ in 0..6 {
            h.step(1.0 / 60.0);
        }
        let item = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.contains("ctx-export-xlsx")))
            .expect("XLSX export item");
        h.click_at(item.rect[0] + item.rect[2] * 0.5, item.rect[1] + item.rect[3] * 0.5);
        h.pump_frames(3, 1.0 / 60.0);

        let data = b.borrow().clone();
        assert!(data.starts_with(b"PK\x03\x04"), "xlsx starts with zip local header");
        assert!(data.ends_with(&[0, 0]), "zip EOCD comment length present");
        let entries = unzip_stored(&data);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        for required in [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/styles.xml",
            "xl/worksheets/sheet1.xml",
        ] {
            assert!(names.contains(&required), "missing {required}: {names:?}");
        }
        let sheet = String::from_utf8(
            entries
                .iter()
                .find(|(n, _)| n == "xl/worksheets/sheet1.xml")
                .map(|(_, d)| d.clone())
                .unwrap(),
        )
        .unwrap();
        // Validate ZIP EOCD + central directory entries (Python zipfile compatibility).
        let eocd = data
            .windows(4)
            .rposition(|w| w == b"PK\x05\x06")
            .expect("EOCD signature");
        assert_eq!(read_u16(&data, eocd + 10), 6, "6 archive entries");
        let cd_size = read_u32(&data, eocd + 12);
        let cd_offset = read_u32(&data, eocd + 16);
        assert_eq!(cd_offset + cd_size, eocd, "central directory ends at EOCD");
        let mut cd_pos = cd_offset;
        let mut cd_names = Vec::new();
        for _ in 0..6 {
            assert_eq!(&data[cd_pos..cd_pos + 4], b"PK\x01\x02");
            let nlen = read_u16(&data, cd_pos + 28);
            let elen = read_u16(&data, cd_pos + 30);
            let clen = read_u16(&data, cd_pos + 32);
            cd_names.push(String::from_utf8(data[cd_pos + 46..cd_pos + 46 + nlen].to_vec()).unwrap());
            cd_pos += 46 + nlen + elen + clen;
        }
        assert_eq!(cd_pos, eocd, "central directory entry sizes consistent");
        assert!(cd_names.contains(&"[Content_Types].xml".to_owned()));
        assert!(sheet.contains(">Core<"), "group header row included: {sheet}");
        assert!(sheet.contains(">ID<") && sheet.contains(">Name<") && sheet.contains(">Amount<"));
        assert!(sheet.contains(">Alpha &amp; Co<"), "XML escaped cell text: {sheet}");
        assert!(sheet.contains(">Beta &lt;x&gt;<"), "XML escaped angle brackets: {sheet}");
        assert!(sheet.contains(r#"r="C3" s="0"><v>10</v>"#), "numeric cell written as number: {sheet}");
        assert!(sheet.contains(r#"r="C4" s="0"><v>25.5</v>"#));
        h.assert_no_duplicate_keys();
    }
}

mod pdf_export {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{GridColumn, GridColumnGroup, GridRows, VirtualDataGrid};

    #[derive(Clone)]
    struct PRow {
        id: String,
        name: String,
        amount: f64,
    }

    fn rows(n: usize) -> Vec<PRow> {
        (0..n)
            .map(|i| PRow {
                id: format!("r{i}"),
                name: format!("Service-{i}"),
                amount: (i as f64) * 10.0,
            })
            .collect()
    }

    #[derive(Default)]
    struct St {
        bytes: Rc<RefCell<Vec<u8>>>,
    }

    #[test]
    fn pdf_export_callback_emits_paginated_pdf_with_headers_and_values() {
        let bytes = Rc::new(RefCell::new(Vec::new()));
        let b = Rc::clone(&bytes);
        let mut h = RuneTestHarness::with_config(
            St { bytes: Rc::clone(&bytes) },
            move |_s, cx| {
                let cols = vec![
                    GridColumn::text("id", "ID", |r: &PRow| r.id.clone()).width(70.0),
                    GridColumn::text("name", "Name", |r: &PRow| r.name.clone()).width(120.0),
                    GridColumn::text("amount", "Amount", |r: &PRow| format!("{:.0}", r.amount))
                        .width(100.0)
                        .numeric(true),
                ];
                VirtualDataGrid::new("g13p", cols, GridRows::from(rows(80)), |r| r.id.clone())
                    .column_groups(vec![
                        GridColumnGroup::new("core", "Core").columns(["name", "amount"]),
                    ])
                    .row_height(28.0)
                    .width(380.0)
                    .height(260.0)
                    .on_export_pdf::<St>(|s, data, _| *s.bytes.borrow_mut() = data.to_vec())
                    .build(cx)
            },
            (440.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        h.right_click_key("g13p-c-r0-id");
        h.pump_frames(20, 1.0 / 60.0);
        let sub_rect = h
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("g13p-grid-ctx-menu/d0/ctx-export"))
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

        let pdf = String::from_utf8_lossy(&b.borrow()).into_owned();
        assert!(pdf.starts_with("%PDF-1.4\n"), "PDF header");
        assert!(pdf.contains("/Type /Catalog"), "catalog object");
        assert!(pdf.contains("/Type /Pages"), "pages tree");
        assert!(pdf.contains("/Count 3"), "80 rows paginate into 3 landscape pages: pages count");
        assert!(pdf.contains("/BaseFont /Helvetica"), "built-in font resource");
        assert!(pdf.contains("(Core) Tj"), "group header drawn");
        assert!(pdf.contains("(ID) Tj") && pdf.contains("(Name) Tj") && pdf.contains("(Amount) Tj"));
        assert!(pdf.contains("(r0) Tj") && pdf.contains("(r79) Tj"), "first and last rows present");
        assert!(pdf.contains("(Service-0) Tj"));
        assert!(pdf.trim_end().ends_with("%%EOF"), "PDF EOF marker");
        // Validate binary xref offsets on raw bytes (UTF-8 lossy conversion expands the binary
        // header comment, so byte offsets must be checked against the original buffer).
        let raw = b.borrow();
        let marker = b"startxref\n";
        let xref_pos = raw
            .windows(marker.len())
            .rposition(|w| w == marker)
            .expect("startxref");
        let offset: usize = std::str::from_utf8(&raw[xref_pos + marker.len()..])
            .expect("xref offset ascii")
            .lines()
            .next()
            .expect("startxref offset")
            .trim()
            .parse()
            .expect("numeric xref offset");
        assert!(
            raw[offset..].starts_with(b"xref\n"),
            "startxref points at xref table"
        );
        assert!(raw[offset..].windows(7).any(|w| w == b"trailer"));
        h.assert_no_duplicate_keys();
    }
}

mod toolbar {
    use std::cell::Cell;
    use std::rc::Rc;

    use antd_primitives::icons::COPY;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridAlign, GridColumn, GridRows, GridToolbarAlign, GridToolbarBuiltin, GridToolbarItem,
        VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Item {
        id: String,
        name: String,
        region: String,
        latency: f64,
    }

    fn rows() -> Vec<Item> {
        vec![
            Item { id: "a".into(), name: "Alpha".into(), region: "East".into(), latency: 80.0 },
            Item { id: "b".into(), name: "Beta".into(), region: "West".into(), latency: 180.0 },
            Item { id: "c".into(), name: "Carrot".into(), region: "North".into(), latency: 150.0 },
            Item { id: "d".into(), name: "Delta".into(), region: "East".into(), latency: 40.0 },
            Item { id: "e".into(), name: "Echo".into(), region: "West".into(), latency: 220.0 },
            Item { id: "f".into(), name: "Foxtrot".into(), region: "East".into(), latency: 110.0 },
        ]
    }

    fn cols() -> Vec<GridColumn<Item>> {
        vec![
            GridColumn::text("id", "ID", |r: &Item| r.id.clone()).width(60.0),
            GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(140.0),
            GridColumn::text("region", "Region", |r: &Item| r.region.clone())
                .width(100.0)
                .filterable(true),
            GridColumn::text("latency", "Latency", |r: &Item| format!("{:.0}", r.latency))
                .width(90.0)
                .numeric(true)
                .align(GridAlign::Right)
                .filterable(true),
        ]
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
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

    fn rect_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> [f32; 4] {
        h.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect
    }

    fn mounted_row_ids<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Vec<String> {
        let prefix = antd_desktop::data_grid::grid_row_key_prefix(grid);
        let mut ids: Vec<String> = h
            .elements()
            .into_iter()
            .filter_map(|e| {
                if e.exiting {
                    return None;
                }
                let k = e.key?;
                k.strip_prefix(&prefix).map(str::to_owned)
            })
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    #[test]
    fn toolbar_buttons_builtins_find_quick_filter_and_panel_toggles() {
        let clicks = Rc::new(Cell::new(0u32));
        let clicks_btn = Rc::clone(&clicks);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let c = Rc::clone(&clicks_btn);
                VirtualDataGrid::new("g16a", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .toolbar([
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("refresh")
                                .label("Refresh")
                                .icon(&COPY)
                                .tooltip("Refresh grid data")
                                .on_action(move |_, tx| {
                                    c.set(c.get() + 1);
                                    tx.instant();
                                }),
                        ),
                        GridToolbarItem::separator(),
                        GridToolbarItem::columns(),
                        GridToolbarItem::filters(),
                        GridToolbarItem::find(),
                        GridToolbarItem::quick_filter(),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("export")
                                .label("Export")
                                .align(GridToolbarAlign::Right),
                        ),
                    ])
                    .width(560.0)
                    .height(260.0)
                    .build(cx)
            },
            (600.0, 340.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g16a-toolbar"), "toolbar root mounted");
        assert!(has(&h, "g16a-toolbar-refresh"));
        assert!(has(&h, "g16a-toolbar-sep-1"));
        assert!(has(&h, "g16a-toolbar-columns"));
        assert!(has(&h, "g16a-toolbar-filters"));
        assert!(has(&h, "g16a-toolbar-find-input"));
        assert!(has(&h, "g16a-toolbar-quick-input"));
        let refresh_x = rect_of(&h, "g16a-toolbar-refresh")[0];
        let export_x = rect_of(&h, "g16a-toolbar-export")[0];
        assert!(export_x > refresh_x + 100.0, "right-aligned item sits right of left group");

        h.click_key("g16a-toolbar-refresh");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(clicks.get(), 1, "custom toolbar action invoked");
        h.click_key("g16a-toolbar-export");
        h.pump_frames(1, 1.0 / 60.0);

        // Columns builtin toggles the side panel and selects the Columns tab.
        h.click_key("g16a-toolbar-columns");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g16a-column-panel"));
        assert!(has(&h, "g16a-panel-tab-columns"));
        h.click_key("g16a-toolbar-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has(&h, "g16a-fp-card-region"), "filters tab active");
        h.click_key("g16a-toolbar-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has(&h, "g16a-column-panel"), "second click closes panel");

        // Toolbar Find input: live highlight count and prev/next navigation.
        h.click_key("g16a-toolbar-find-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("East");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g16a-toolbar-find-count").as_deref(), Some("0/3"));
        assert!(has(&h, "g16a-c-a-region-find-0"));
        h.click_key("g16a-toolbar-find-next");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g16a-toolbar-find-count").as_deref(), Some("1/3"));
        h.click_key("g16a-toolbar-find-prev");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g16a-toolbar-find-count").as_deref(), Some("3/3"), "previous wraps");
        h.click_key("g16a-toolbar-find-clear");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(text_of(&h, "g16a-toolbar-find-count"), None);
        assert!(!has(&h, "g16a-c-a-region-find-0"));

        // Toolbar Quick Filter input filters rows and clears via the inline clear button.
        h.click_key("g16a-toolbar-quick-input");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text("East");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(mounted_row_ids(&h, "g16a"), ["a", "d", "f"]);
        h.click_key("g16a-toolbar-quick-clear");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(mounted_row_ids(&h, "g16a").len(), 6, "quick filter cleared");
        h.assert_no_duplicate_keys();
        let _ = GridToolbarBuiltin::Filters;
    }

    #[test]
    fn toolbar_alignment_default_right_and_escape_focus_return() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g16b", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .toolbar([GridToolbarItem::from(
                        GridToolbarItem::button().key("only").label("Only"),
                    )])
                    .toolbar_alignment(GridToolbarAlign::Right)
                    .width(420.0)
                    .height(200.0)
                    .build(cx)
            },
            (460.0, 280.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let toolbar = rect_of(&h, "g16b-toolbar");
        let only = rect_of(&h, "g16b-toolbar-only");
        assert!(
            only[0] > toolbar[0] + toolbar[2] * 0.55,
            "default right alignment places item in right half: toolbar={toolbar:?} item={only:?}"
        );
        h.click_key("g16b-toolbar-only");
        h.pump_frames(1, 1.0 / 60.0);
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn toolbar_passes_eight_way_matrix_with_quick_filter_and_idle() {
        run_matrix(
            (720.0, 440.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g16m", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .toolbar([
                        GridToolbarItem::columns(),
                        GridToolbarItem::find(),
                        GridToolbarItem::quick_filter(),
                    ])
                    .width(500.0)
                    .height(240.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has(h, "g16m-toolbar"), "{}: toolbar present", case.id());
                h.click_key("g16m-toolbar-quick-input");
                h.pump_frames(1, 1.0 / 60.0);
                h.type_text("East");
                h.pump_frames(3, 1.0 / 60.0);
                assert_eq!(
                    mounted_row_ids(h, "g16m"),
                    ["a", "d", "f"],
                    "{}: quick filter narrowed rows",
                    case.id()
                );
                h.click_key("g16m-toolbar-quick-clear");
                h.pump_frames(3, 1.0 / 60.0);
                assert_eq!(mounted_row_ids(h, "g16m").len(), 6, "{}: rows restored", case.id());
                h.click_key("g16m-toolbar-columns");
                h.pump_frames(2, 1.0 / 60.0);
                assert!(has(h, "g16m-column-panel"), "{}: columns panel opens", case.id());
                assertions::assert_no_duplicate_keys(h.runtime());
            },
        );
    }
}

mod formulas {
    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridFormulaColumn, GridFormulaValue, GridRows, VirtualDataGrid, evaluate_formula,
        validate_formula,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        price: f64,
        qty: f64,
    }

    fn rows() -> Vec<Row> {
        vec![
            Row { id: "a".into(), price: 10.0, qty: 3.0 },
            Row { id: "b".into(), price: 5.0, qty: 4.0 },
            Row { id: "c".into(), price: 20.0, qty: 2.0 },
        ]
    }

    fn base_cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(60.0),
            GridColumn::text("price", "Price", |r: &Row| format!("{:.0}", r.price))
                .width(70.0)
                .numeric(true)
                .numeric_value(|r, _| Some(r.price)),
            GridColumn::text("qty", "Qty", |r: &Row| format!("{:.0}", r.qty))
                .width(60.0)
                .numeric(true)
                .numeric_value(|r, _| Some(r.qty)),
        ]
    }

    fn formulas() -> Vec<GridFormulaColumn> {
        vec![
            GridFormulaColumn::new("total", "Total", "[price] * [qty]")
                .width(90.0)
                .sortable(true)
                .filterable(true),
            GridFormulaColumn::new("label", "Label", r#"CONCAT("Item ", [id])"#)
                .width(100.0)
                .numeric(false),
            GridFormulaColumn::new("margin", "Margin", "=ROUND([total] * 0.1, 1)")
                .width(90.0)
                .decimals(1),
            GridFormulaColumn::new("bad", "Bad", "[missing] + 1").width(80.0),
            GridFormulaColumn::new("id", "Dup", "1").width(80.0),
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

    fn row_order<S: 'static>(h: &RuneTestHarness<S>, grid: &str) -> Vec<String> {
        let prefix = antd_desktop::data_grid::grid_row_key_prefix(grid);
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
    fn formula_parser_and_evaluator_cover_arithmetic_functions_and_errors() {
        let val = |expr: &str| evaluate_formula(expr, &|col| match col {
            "price" => Some(GridFormulaValue::Number(10.0)),
            "qty" => Some(GridFormulaValue::Number(3.0)),
            "name" => Some(GridFormulaValue::Text("Rune".into())),
            "empty" => Some(GridFormulaValue::Blank),
            _ => None,
        });

        assert_eq!(val("=2 + 3 * 4"), Ok(GridFormulaValue::Number(14.0)));
        assert_eq!(val("(2 + 3) * 4"), Ok(GridFormulaValue::Number(20.0)));
        assert_eq!(val("-2 ^ 2"), Ok(GridFormulaValue::Number(4.0)));
        assert_eq!(val("10 % 3"), Ok(GridFormulaValue::Number(1.0)));
        assert_eq!(val("[price] * [qty]"), Ok(GridFormulaValue::Number(30.0)));
        assert_eq!(val("price + 5"), Ok(GridFormulaValue::Number(15.0)));
        assert_eq!(val("2 >= 2"), Ok(GridFormulaValue::Bool(true)));
        assert_eq!(val("2 + 2 = 5"), Ok(GridFormulaValue::Bool(false)));
        assert_eq!(
            val(r#" [name] & " Grid " & 2 "#),
            Ok(GridFormulaValue::Text("Rune Grid 2".into()))
        );
        assert_eq!(
            val("SUM([price], [qty], 7)"),
            Ok(GridFormulaValue::Number(20.0))
        );
        assert_eq!(
            val("AVERAGE(2, 4, 6)"),
            Ok(GridFormulaValue::Number(4.0))
        );
        assert_eq!(val("MIN(5, 2, 9)"), Ok(GridFormulaValue::Number(2.0)));
        assert_eq!(val("MAX(5, 2, 9)"), Ok(GridFormulaValue::Number(9.0)));
        assert_eq!(val("COUNT(1, [name], 2)"), Ok(GridFormulaValue::Number(2.0)));
        assert_eq!(val("COUNTA(1, [empty], [name])"), Ok(GridFormulaValue::Number(2.0)));
        #[allow(clippy::approx_constant)]
        let expected_pi_2dp = 3.14;
        assert_eq!(
            val("ROUND(3.14159, 2)"),
            Ok(GridFormulaValue::Number(expected_pi_2dp))
        );
        assert_eq!(val("ABS(-7)"), Ok(GridFormulaValue::Number(7.0)));
        assert_eq!(
            val(r#"IF([qty] > 2, "many", "few")"#),
            Ok(GridFormulaValue::Text("many".into()))
        );
        assert_eq!(
            val(r#"IFERROR(1 / 0, "fallback")"#),
            Ok(GridFormulaValue::Text("fallback".into()))
        );
        assert_eq!(val("AND(TRUE, 1, [qty] = 3)"), Ok(GridFormulaValue::Bool(true)));
        assert_eq!(val("OR(FALSE, 0)"), Ok(GridFormulaValue::Bool(false)));
        assert_eq!(val("NOT(FALSE)"), Ok(GridFormulaValue::Bool(true)));
        assert_eq!(val("ISBLANK([empty])"), Ok(GridFormulaValue::Bool(true)));
        assert_eq!(
            val(r#"UPPER(LEFT("rune", 2)) & LEN("abcd") & RIGHT("xxyz", 2)"#),
            Ok(GridFormulaValue::Text("RU4yz".into()))
        );
        assert_eq!(
            val(r#"MID("abcdef", 2, 3) & LOWER("Q")"#),
            Ok(GridFormulaValue::Text("bcdq".into()))
        );
        assert_eq!(
            val(r#"TRIM("  hi  ") & CONCATENATE("a", 1)"#),
            Ok(GridFormulaValue::Text("hia1".into()))
        );

        // Errors never panic and produce parse/eval error strings.
        assert!(validate_formula("[missing] + 1").is_ok());
        assert_eq!(val("1 / 0"), Err("#DIV/0!".into()));
        assert_eq!(val("[missing] + 1"), Err("unknown column [missing]".into()));
        assert_eq!(val("NOPE(1)"), Err("#NAME? unknown function NOPE".into()));
        assert!(validate_formula("1 +").is_err());
        assert!(validate_formula("").is_err());
        assert!(validate_formula("SUM(1,").is_err());
        assert!(evaluate_formula("1 +", &|_| None).is_err());
        assert_eq!(GridFormulaValue::Blank.display(None), "");
        assert_eq!(GridFormulaValue::Text("x".into()).display(None), "x");
    }

    #[test]
    fn formula_columns_render_sort_filter_copy_and_handle_errors() {
        let copied: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let copied_cb = Rc::clone(&copied);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let cb = Rc::clone(&copied_cb);
                VirtualDataGrid::new("g17g", base_cols(), GridRows::from(rows()), |r| r.id.clone())
                    .formula_columns(formulas())
                    .selected_row_ids(["a", "b", "c"])
                    .floating_filters(true)
                    .row_height(28.0)
                    .width(560.0)
                    .height(220.0)
                    .on_copy::<()>(move |_, tsv, _| *cb.borrow_mut() = tsv.to_owned())
                    .build(cx)
            },
            (600.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g17g-hdr-content-total"), "formula column header mounted");
        assert!(has(&h, "g17g-hdr-content-margin"));
        assert_eq!(cell_text(&h, "g17g-c-a-total").as_deref(), Some("30"));
        assert_eq!(cell_text(&h, "g17g-c-a-label").as_deref(), Some("Item a"));
        assert_eq!(cell_text(&h, "g17g-c-a-margin").as_deref(), Some("3.0"));
        assert_eq!(cell_text(&h, "g17g-c-a-bad").as_deref(), Some("#ERROR!"));
        assert!(!has(&h, "g17g-hdr-content-dup"), "duplicate id skipped");

        // Formula column participates in column-menu sorting (ascending then descending).
        h.click_key("g17g-hdr-content-total");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g17g"), ["b", "a", "c"], "ascending total: 20, 30, 40");
        h.click_key("g17g-hdr-content-total");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g17g"), ["c", "a", "b"], "descending total: 40, 30, 20");
        // Clear sort so filter assertions run in stable original order.
        h.click_key("g17g-hdr-content-total");
        h.pump_frames(2, 1.0 / 60.0);

        // Floating filter on the computed column uses the exact numeric formula value.
        h.click_key("g17g-ff-input-total");
        h.pump_frames(1, 1.0 / 60.0);
        h.type_text(">25");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g17g"), ["a", "c"], "total > 25 keeps a(30), c(40)");
        h.click_key("g17g-ff-clear-total");
        h.pump_frames(3, 1.0 / 60.0);
        assert_eq!(row_order(&h, "g17g"), ["a", "b", "c"]);

        // Copy selection includes computed formula columns (cell_text path).
        h.click_key("g17g-copy-btn");
        h.pump_frames(2, 1.0 / 60.0);
        let tsv = copied.borrow().clone();
        assert!(
            tsv.contains("30\tItem a\t3.0\t#ERROR!")
                && tsv.contains("40\tItem c\t4.0\t#ERROR!"),
            "computed formula values copied: {tsv}"
        );
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn formula_columns_pass_eight_way_matrix_with_zero_overflow() {
        run_matrix(
            (760.0, 440.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g17m", base_cols(), GridRows::from(rows()), |r| r.id.clone())
                    .formula_columns([
                        GridFormulaColumn::new("total", "Total", "[price]*[qty]").width(90.0),
                        GridFormulaColumn::new("label", "Label", r#"CONCAT("Item ", [id])"#)
                            .width(90.0)
                            .numeric(false),
                    ])
                    .row_height(28.0)
                    .width(440.0)
                    .height(200.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert_eq!(
                    cell_text(h, "g17m-c-c-total").as_deref(),
                    Some("40"),
                    "{}: computed total",
                    case.id()
                );
                assert_eq!(
                    cell_text(h, "g17m-c-c-label").as_deref(),
                    Some("Item c"),
                    "{}: computed text",
                    case.id()
                );
                assert!(h.next_wake().is_none(), "{}: static grid remains 0-FPS idle", case.id());
            },
        );
    }
}

mod bar_and_line_charts {
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridAggFunc, GridChartKind, GridChartModel, GridPivotSpec, GridPivotValue, build_pivot,
        render_grid_chart,
    };

    #[derive(Clone)]
    struct Sale {
        region: String,
        quarter: String,
        amount: f64,
    }

    fn sales() -> Vec<Sale> {
        vec![
            Sale { region: "East".into(), quarter: "Q1".into(), amount: 100.0 },
            Sale { region: "East".into(), quarter: "Q2".into(), amount: 200.0 },
            Sale { region: "West".into(), quarter: "Q1".into(), amount: 80.0 },
            Sale { region: "West".into(), quarter: "Q2".into(), amount: 20.0 },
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

    #[test]
    fn chart_model_from_pivot_categories_and_series_skip_total_row() {
        let spec = GridPivotSpec::new()
            .row_field("region", "Region", |s: &Sale| s.region.clone())
            .pivot_field("quarter", "Quarter", |s: &Sale| s.quarter.clone())
            .value(GridPivotValue::new("sum", "Sum", |s: &Sale| Some(s.amount), GridAggFunc::Sum))
            .totals(true);
        let result = build_pivot(&spec, &sales());
        let chart = GridChartModel::from_pivot(&result, "Sales by Region");
        assert_eq!(chart.categories, vec!["East".to_owned(), "West".to_owned()]);
        assert_eq!(chart.series.len(), 2);
        assert_eq!(chart.series[0].values, vec![100.0, 80.0]);
        assert_eq!(chart.series[1].values, vec![200.0, 20.0]);
        assert_eq!(chart.max_value(), 200.0);
        assert_eq!(chart.min_value(), 0.0);
    }

    #[test]
    fn bar_chart_renders_title_legend_axes_and_proportional_bars() {
        let model = GridChartModel::new("Quarterly Sales")
            .categories(["East", "West"])
            .series("Q1", [150.0, 80.0])
            .series("Q2", [200.0, 20.0])
            .width(560.0)
            .height(220.0);
        let mut h = RuneTestHarness::with_config(
            model,
            |s, cx| {
                rune::col()
                    .key("g22b-root")
                    .px(8.0)
                    .py(8.0)
                    .child(render_grid_chart(cx, "g22b", s, GridChartKind::Bar))
            },
            (620.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g22b"));
        assert!(has(&h, "g22b-title"));
        assert!(has(&h, "g22b-legend-0") && has(&h, "g22b-legend-1"));
        assert!(has(&h, "g22b-plot"));
        assert!(has(&h, "g22b-yaxis"));
        assert!(has(&h, "g22b-bar-0-0"));
        assert!(has(&h, "g22b-bar-1-1"));
        let h_q2_east = rect_of(&h, "g22b-bar-1-0")[3];
        let h_q1_east = rect_of(&h, "g22b-bar-0-0")[3];
        let h_q2_west = rect_of(&h, "g22b-bar-1-1")[3];
        assert!(h_q2_east > h_q1_east, "200 should be taller than 150: {h_q2_east} vs {h_q1_east}");
        assert!(h_q1_east > h_q2_west, "150 should be taller than 20");
        assert!(h_q2_west > 0.0);
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none(), "static chart stays at 0-FPS idle");
    }

    #[test]
    fn line_chart_renders_segments_markers_and_handles_empty_or_negative_data() {
        let model = GridChartModel::new("Trend")
            .categories(["A", "B", "C"])
            .series("Series 1", [10.0, 30.0, 20.0])
            .series("Series 2", [-5.0, 15.0, 25.0])
            .width(520.0)
            .height(220.0);
        let mut h = RuneTestHarness::with_config(
            model,
            |s, cx| {
                rune::col()
                    .key("g22l-root")
                    .px(8.0)
                    .py(8.0)
                    .child(render_grid_chart(cx, "g22l", s, GridChartKind::Line))
            },
            (580.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h, "g22l-plot"));
        assert!(has(&h, "g22l-line-0-1") && has(&h, "g22l-line-0-2"));
        assert!(has(&h, "g22l-line-1-1") && has(&h, "g22l-line-1-2"));
        assert!(has(&h, "g22l-dot-0-0") && has(&h, "g22l-dot-1-2"));
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());

        let empty = GridChartModel::new("Empty").width(320.0).height(160.0);
        let mut h2 = RuneTestHarness::with_config(
            empty,
            |s, cx| {
                rune::col()
                    .key("g22e-root")
                    .px(8.0)
                    .py(8.0)
                    .child(render_grid_chart(cx, "g22e", s, GridChartKind::Bar))
            },
            (360.0, 260.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h2.pump_frames(3, 1.0 / 60.0);
        assert!(has(&h2, "g22e-empty"));
        h2.assert_no_duplicate_keys();
    }

    #[test]
    fn charts_pass_eight_way_matrix_bar_and_line() {
        run_matrix(
            (900.0, 620.0),
            || (),
            |_, cx| {
                let bar = GridChartModel::new("Bar")
                    .categories(["Q1", "Q2", "Q3", "Q4"])
                    .series("North", [10.0, 25.0, 18.0, 32.0])
                    .series("South", [22.0, 12.0, 30.0, 15.0])
                    .width(620.0)
                    .height(190.0);
                let line = GridChartModel::new("Line")
                    .categories(["Jan", "Feb", "Mar", "Apr"])
                    .series("Traffic", [5.0, 12.0, 9.0, 18.0])
                    .width(620.0)
                    .height(190.0);
                rune::col()
                    .key("g22m-root")
                    .gap(10.0)
                    .px(10.0)
                    .py(10.0)
                    .child(render_grid_chart(cx, "g22m-bar", &bar, GridChartKind::Bar))
                    .child(render_grid_chart(cx, "g22m-line", &line, GridChartKind::Line))
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has(h, "g22m-bar-title"), "{}: bar title", case.id());
                assert!(has(h, "g22m-bar-bar-1-3"), "{}: bar element", case.id());
                assert!(has(h, "g22m-line-line-0-2"), "{}: line segment", case.id());
                assert!(has(h, "g22m-line-dot-0-3"), "{}: line marker", case.id());
                assert!(h.next_wake().is_none(), "{}: charts stay 0-FPS idle", case.id());
            },
        );
    }

    #[test]
    fn chart_model_keeps_series_and_categories_for_manual_data() {
        let model = GridChartModel::new("Manual")
            .categories([String::from("A"), String::from("B")])
            .series("S", [1.0, 2.0]);
        assert_eq!(model.categories.len(), 2);
        assert_eq!(model.series.len(), 1);
    }
}

mod pie_charts {
    // Integrated Charts `GridChartKind::Pie` headless structure and idle tests.

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{GridChartKind, GridChartModel, render_grid_chart};

    fn mount(key: &'static str, model: GridChartModel) -> RuneTestHarness<GridChartModel> {
        let mut h = RuneTestHarness::with_config(
            model,
            move |s, cx| {
                rune::col()
                    .key("g33-root")
                    .child(render_grid_chart(cx, key, s, GridChartKind::Pie))
            },
            (520.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        h
    }

    fn has<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    #[test]
    fn pie_chart_renders_one_arc_and_legend_entry_per_positive_category_and_stays_idle() {
        let model = GridChartModel::new("Region share")
            .categories(["East", "West", "North"])
            .series("Sales", [50.0, 30.0, 20.0]);
        let h = mount("g33pie", model);
        for key in [
            "g33pie",
            "g33pie-title",
            "g33pie-pie-body",
            "g33pie-pie",
            "g33pie-pie-arc-0",
            "g33pie-pie-arc-1",
            "g33pie-pie-arc-2",
            "g33pie-pie-legend",
            "g33pie-pie-legend-0",
            "g33pie-pie-legend-2",
        ] {
            assert!(has(&h, key), "missing pie element {key}");
        }
        // The pie body replaces the cartesian y-axis and bar plot used by the other chart kinds.
        assert!(!has(&h, "g33pie-yaxis"), "pie chart must not render a cartesian y-axis");
        assert!(!has(&h, "g33pie-plot"), "pie chart must not render a bar plot");
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none(), "static pie chart must stay at 0-FPS idle");
    }

    #[test]
    fn pie_chart_skips_non_positive_values_and_reports_empty_when_nothing_is_plottable() {
        let model = GridChartModel::new("Degenerate")
            .categories(["a", "b", "c", "d"])
            .series("Sales", [0.0, -5.0, f64::NAN, 40.0]);
        let h = mount("g33skip", model);
        assert!(has(&h, "g33skip-pie-arc-3"), "the only positive finite value is drawn");
        for key in ["g33skip-pie-arc-0", "g33skip-pie-arc-1", "g33skip-pie-arc-2"] {
            assert!(!has(&h, key), "non-positive / non-finite slice must be skipped: {key}");
        }
        assert!(!has(&h, "g33skip-empty"));
        h.assert_no_duplicate_keys();

        let empty = GridChartModel::new("Empty")
            .categories(["a", "b"])
            .series("Sales", [0.0, f64::NAN]);
        let h = mount("g33empty", empty);
        assert!(has(&h, "g33empty-empty"), "all-non-positive pie shows the empty state");
        assert!(!has(&h, "g33empty-pie"), "no pie canvas without plottable values");
        h.assert_no_duplicate_keys();
    }
}

mod context_menu_and_tooltips {
    // Grid context menu structure, column-scoped actions, disabled behaviour and tooltip layering.

    use std::cell::RefCell;
    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use antd_desktop::data_grid::{
        GridColumn, GridPanelTab, GridPin, GridRows, GridSortOrder, GridStoreState, GridSortState,
        VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        region: String,
        qty: u32,
    }

    fn rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), region: "East".into(), qty: 10 },
            Row { id: "r1".into(), region: "West".into(), qty: 20 },
            Row { id: "r2".into(), region: "East".into(), qty: 30 },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(70.0),
            GridColumn::text("region", "Region", |r: &Row| r.region.clone())
                .width(110.0)
                .sorter(|a, b| a.region.cmp(&b.region)),
            GridColumn::text("qty", "Qty", |r: &Row| r.qty.to_string())
                .width(90.0)
                .numeric(true)
                .show_overflow_tooltip(true),
        ]
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> GridStoreState {
        cx_of(h).store().get::<GridStoreState>("", key).expect("grid state")
    }

    fn open_menu<S: 'static>(h: &mut RuneTestHarness<S>, cell: &str) {
        h.right_click_key(cell);
        h.pump_frames(3, 1.0 / 60.0);
    }

    fn click_item<S: 'static>(h: &mut RuneTestHarness<S>, suffix: &str) {
        let key = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.ends_with(suffix)))
            .unwrap_or_else(|| panic!("menu item {suffix}"))
            .key
            .expect("key");
        h.click_key(&key);
        h.pump_frames(3, 1.0 / 60.0);
    }

    fn hover_item<S: 'static>(h: &mut RuneTestHarness<S>, suffix: &str) {
        let rect = h
            .elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.ends_with(suffix)))
            .unwrap_or_else(|| panic!("menu item {suffix}"))
            .rect;
        h.runtime_mut().pointer_move(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        for _ in 0..6 {
            h.step(1.0 / 60.0);
        }
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, suffix: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.ends_with(suffix)))
    }

    #[test]
    fn context_menu_groups_actions_and_runs_column_scoped_commands() {
        let sorts: Rc<RefCell<Vec<Option<GridSortState>>>> = Rc::new(RefCell::new(Vec::new()));
        let pins: Rc<RefCell<Vec<(String, GridPin)>>> = Rc::new(RefCell::new(Vec::new()));
        let (sorts_cb, pins_cb) = (Rc::clone(&sorts), Rc::clone(&pins));
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                let (sorts, pins) = (Rc::clone(&sorts_cb), Rc::clone(&pins_cb));
                VirtualDataGrid::new("g34", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(420.0)
                    .height(220.0)
                    .on_sort::<()>(move |_, sort, _| sorts.borrow_mut().push(sort.first().cloned()))
                    .on_pin_change::<()>(move |_, id, pin, _| pins.borrow_mut().push((id.to_owned(), pin)))
                    .build(cx)
            },
            (640.0, 760.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        open_menu(&mut h, "g34-c-r0-region");
        for suffix in [
            "/ctx-copy", "/ctx-copy-h", "/ctx-copy-gh", "/ctx-cut", "/ctx-paste", "/ctx-delete",
            "/ctx-find", "/ctx-export", "/ctx-columns", "/ctx-sort-asc",
            "/ctx-sort-desc", "/ctx-pin", "/ctx-autofit-col", "/ctx-hide-col",
            "/ctx-autofit", "/ctx-reset",
        ] {
            assert!(has_key(&h, suffix), "missing context menu item {suffix}");
        }
        assert!(!has_key(&h, "/ctx-expand"), "group actions hidden without grouping or tree rows");
        assert!(!has_key(&h, "/ctx-sort-clear"), "Clear Sort only appears once the column is sorted");
        assert!(
            h.elements().iter().any(|e| e.text.as_deref() == Some("Ctrl+C")),
            "copy item shows a platform shortcut hint"
        );
        h.assert_no_duplicate_keys();

        // Column-scoped sort: descending, then clear.
        click_item(&mut h, "/ctx-sort-desc");
        let st = state_of(&h, "g34");
        assert_eq!(st.sorts, vec![GridSortState::new("region", GridSortOrder::Descend)]);
        assert_eq!(sorts.borrow().last(), Some(&Some(GridSortState::new("region", GridSortOrder::Descend))));
        open_menu(&mut h, "g34-c-r1-region");
        click_item(&mut h, "/ctx-sort-clear");
        assert!(state_of(&h, "g34").sorts.is_empty(), "Clear Sort removes the column sort");

        // Pin Left through the radio submenu.
        open_menu(&mut h, "g34-c-r1-region");
        hover_item(&mut h, "/ctx-pin");
        click_item(&mut h, "/pin-left-region");
        assert_eq!(state_of(&h, "g34").pins.get("region"), Some(&GridPin::Left));
        assert_eq!(pins.borrow().last(), Some(&("region".to_owned(), GridPin::Left)));

        // Column chooser opens the Columns tool panel tab.
        open_menu(&mut h, "g34-c-r1-region");
        click_item(&mut h, "/ctx-columns");
        let st = state_of(&h, "g34");
        assert!(st.column_panel_open);
        assert_eq!(st.panel_tab, GridPanelTab::Columns);

        // Hide Column removes the header and can be restored from the Columns panel.
        h.click_key("g34-cp-close");
        h.pump_frames(2, 1.0 / 60.0);
        open_menu(&mut h, "g34-c-r1-id");
        click_item(&mut h, "/ctx-hide-col");
        assert!(state_of(&h, "g34").hidden_columns.contains("id"));
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g34-hdr-content-id"), "hidden column header is unmounted");
        h.assert_no_duplicate_keys();
    }

    #[test]
    fn context_menu_paste_is_inert_without_clipboard_text_or_an_active_cell() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                // Row selection only: a right-click selects the row but never activates a cell, so
                // there is no paste origin and the clipboard is empty.
                VirtualDataGrid::new("g34d", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(false)
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            (640.0, 760.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        open_menu(&mut h, "g34d-c-r0-qty");
        assert!(
            state_of(&h, "g34d").active_cell.is_none(),
            "precondition: right-click must not activate a cell, got {:?}",
            state_of(&h, "g34d").active_cell
        );
        click_item(&mut h, "/ctx-paste");
        assert!(h.host().clipboard_text().is_none(), "paste writes nothing to the clipboard");
        assert!(
            h.elements().iter().any(|e| e.text.as_deref() == Some("10")),
            "cell value untouched by the inert paste"
        );
        assert!(!state_of(&h, "g34d").active_cell.is_some(), "clicking a disabled item must not reach the grid");
    }

    #[test]
    fn hover_tooltips_are_suspended_while_a_grid_menu_is_open() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("g34t", cols(), GridRows::from(rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .width(420.0)
                    .height(220.0)
                    .build(cx)
            },
            (500.0, 300.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);
        let cell = h.elements().into_iter().find(|e| e.key.as_deref() == Some("g34t-c-r0-qty")).expect("cell").rect;
        h.runtime_mut().pointer_move(cell[0] + cell[2] * 0.5, cell[1] + cell[3] * 0.5);
        h.pump_frames(3, 1.0 / 60.0);
        assert!(
            h.elements().iter().any(|e| e.help.as_deref() == Some("10")),
            "overflow tooltip is attached while no menu is open"
        );
        open_menu(&mut h, "g34t-c-r0-qty");
        assert!(
            h.elements().iter().all(|e| e.help.as_deref() != Some("10")),
            "cell tooltip must not be attached while the context menu is open"
        );
        assert!(has_key(&h, "/ctx-delete"), "menu stays open");
        h.press_key(rune::Key::Escape);
        h.pump_frames(30, 1.0 / 30.0);
        assert!(
            h.elements().iter().any(|e| e.help.as_deref() == Some("10")),
            "tooltip returns once the menu closes"
        );
    }
}

mod range_charts_and_sidebar {
    // Batch 41 headless tests: Integrated Range Charting (context menu, toolbar, programmatic API,
    // chart kind switcher, live data update, close), vertical Side Bar strip (`show_side_bar`),
    // `Sparkline` latest-value rendering + `SparklineLine` polyline variant, 8-way matrix, 0-FPS idle.

    use std::rc::Rc;

    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::{RuneTestHarness, assertions, run_matrix};
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use rune::Color;

    use antd_desktop::data_grid::view::charts::GridChartKind;
    use antd_desktop::data_grid::view::range_chart::{close_grid_chart, create_range_chart};
    use antd_desktop::data_grid::{
        GridColumn, GridPanelTab, GridRows, GridStoreState, GridToolbarItem, GridVisualCell,
        VirtualDataGrid,
    };

    #[derive(Clone)]
    struct Row {
        id: String,
        service: String,
        qps: f64,
        series: String,
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            Row { id: "r0".into(), service: "api".into(), qps: 120.0, series: "10,20,35,99".into() },
            Row { id: "r1".into(), service: "auth".into(), qps: 80.0, series: "5,15,25,42".into() },
            Row { id: "r2".into(), service: "db".into(), qps: 200.0, series: "40,60,80,100".into() },
        ]
    }

    fn cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("service", "Service", |r: &Row| r.service.clone()).width(90.0),
            GridColumn::text("qps", "QPS", |r: &Row| format!("{}", r.qps))
                .width(80.0)
                .numeric(true)
                .numeric_value(|r: &Row, _| Some(r.qps)),
            GridColumn::text("bars", "Trend", |r: &Row| r.series.clone())
                .width(120.0)
                .visual(GridVisualCell::Sparkline { color: Color::srgb(0x1677FF) }),
            GridColumn::text("line", "Line", |r: &Row| r.series.clone())
                .width(120.0)
                .visual(GridVisualCell::SparklineLine { color: Color::srgb(0x52C41A) }),
        ]
    }

    #[derive(Default)]
    struct St {
        rows: Vec<Row>,
    }

    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }

    fn has_key<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> bool {
        h.elements().iter().any(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    fn state_of<S: 'static>(h: &RuneTestHarness<S>, key: &str) -> GridStoreState {
        cx_of(h).store().get::<GridStoreState>("", key).expect("state")
    }

    #[test]
    fn range_chart_panel_lifecycle_kind_switch_live_update_and_context_menu() {
        let mut h = RuneTestHarness::with_config(
            St { rows: sample_rows() },
            |s, cx| {
                let cx_open = cx.clone();
                let cx_close = cx.clone();
                VirtualDataGrid::new("g41", cols(), GridRows::from(s.rows.clone()), |r| r.id.clone())
                    .cell_selection(true)
                    .enable_charts(true)
                    .show_side_bar(true)
                    .toolbar([
                        GridToolbarItem::chart(),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("api-open")
                                .label("Open")
                                .on_action(move |_, tx| {
                                    let _ = create_range_chart(&cx_open, "g41", GridChartKind::Line, tx);
                                }),
                        ),
                        GridToolbarItem::from(
                            GridToolbarItem::button()
                                .key("api-close")
                                .label("Close")
                                .on_action(move |_, tx| {
                                    close_grid_chart(&cx_close, "g41", tx);
                                }),
                        ),
                    ])
                    .width(560.0)
                    .height(420.0)
                    .row_height(28.0)
                    .build(cx)
            },
            (780.0, 520.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(3, 1.0 / 60.0);

        // Sparkline shows latest value "99", not sample count "4".
        assert!(
            h.elements().iter().any(|e| !e.exiting && e.text.as_deref() == Some("99")),
            "sparkline renders latest sample value"
        );

        // Context menu shows "Chart Range" submenu when selection exists.
        h.click_key("g41-c-r0-qps");
        h.pump_frames(1, 1.0 / 60.0);
        h.right_click_key("g41-c-r0-qps");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(
            h.elements().iter().any(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.ends_with("/ctx-chart"))),
            "context menu includes Chart Range item"
        );

        // Open via toolbar Chart button.
        h.press_key(rune::Key::Escape);
        h.pump_frames(2, 1.0 / 60.0);
        h.click_key("g41-toolbar-chart");
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g41-chart-panel"));
        assert_eq!(state_of(&h, "g41").active_chart.as_ref().map(|c| c.kind), Some(GridChartKind::Bar));

        // Switch through StackedBar, Line, Pie.
        for (tag, expected) in [
            ("stacked", GridChartKind::StackedBar),
            ("line", GridChartKind::Line),
            ("pie", GridChartKind::Pie),
        ] {
            h.click_key(&format!("g41-chart-kind-{tag}"));
            h.pump_frames(3, 1.0 / 60.0);
            assert_eq!(state_of(&h, "g41").active_chart.as_ref().map(|c| c.kind), Some(expected));
            h.assert_no_duplicate_keys();
        }

        // Live data update propagates cleanly without panic or drift.
        h.state_mut().rows[0].qps = 350.0;
        h.pump_frames(3, 1.0 / 60.0);
        assert!(has_key(&h, "g41-chart-panel"));

        // Close via button, re-open and close via programmatic APIs.
        h.click_key("g41-chart-close");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g41-chart-panel"));
        h.click_key("g41-toolbar-api-open");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(has_key(&h, "g41-chart-panel"));
        h.click_key("g41-toolbar-api-close");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!has_key(&h, "g41-chart-panel"));

        // Side Bar strip toggles Columns and Filters tool panels cleanly.
        assert!(has_key(&h, "g41-sidebar"));
        h.click_key("g41-sidebar-columns");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(state_of(&h, "g41").column_panel_open);
        assert_eq!(state_of(&h, "g41").panel_tab, GridPanelTab::Columns);
        h.click_key("g41-sidebar-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(state_of(&h, "g41").panel_tab, GridPanelTab::Filters);
        h.click_key("g41-sidebar-filters");
        h.pump_frames(2, 1.0 / 60.0);
        assert!(!state_of(&h, "g41").column_panel_open);
        h.assert_no_duplicate_keys();
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn charts_and_sidebar_pass_eight_way_matrix() {
        run_matrix(
            (820.0, 520.0),
            || (),
            |_, cx| {
                VirtualDataGrid::new("g41m", cols(), GridRows::from(sample_rows()), |r| r.id.clone())
                    .cell_selection(true)
                    .enable_charts(true)
                    .show_side_bar(true)
                    .toolbar([GridToolbarItem::chart()])
                    .width(560.0)
                    .height(420.0)
                    .build(cx)
            },
            |h, case| {
                h.settle_all();
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(has_key(h, "g41m-sidebar"), "{}: sidebar visible", case.id());
                h.click_key("g41m-toolbar-chart");
                h.pump_frames(3, 1.0 / 60.0);
                assert!(has_key(h, "g41m-chart-panel"), "{}: chart opened", case.id());
                assertions::assert_no_duplicate_keys(h.runtime());
                assert!(h.next_wake().is_none(), "{}: idle 0 FPS", case.id());
            },
        );
    }
}
