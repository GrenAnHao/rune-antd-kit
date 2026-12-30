//! Unit tests for internal (`pub(crate)` / `pub(in crate::data_grid)`) `data_grid` helpers.

//!

//! Integration suites covering public `VirtualDataGrid` behavior live under `tests/data_grid_*.rs`

//! so `cargo test --profile test-quick -p antd-desktop --lib` stays small, fast, and low-memory.



mod table_semantics {
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Instant;

use rune::Key;

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::testing::{RuneTestHarness, assertions};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use crate::data_grid::export::pdf_font::{GridPdfFont, sfnt_checksum, subset_ttf_for_pdf};
use crate::data_grid::model::row_group::distribute_agg_edit;
use crate::data_grid::model::row_heights::estimate_wrapped_row_height;
use crate::data_grid::model::tree_model::{
    GridTreeFilterMode, flatten_nested_tree, would_create_tree_cycle,
};
use crate::data_grid::{
    GridAggEditStrategy, GridAggFunc, GridCellDataType, GridCellValue, GridColumn, GridDefaultColDef, GridGroupDisplayType, GridNullsOrder, GridPanelTab, GridPivotField, GridPivotSpec, GridPivotValue, GridRows, GridSortOrder, VirtualDataGrid, build_pivot,
    infer_data_type, parse_iso_date,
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
}


mod benchmarks {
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
    GridColumn, GridColumnGroup, GridInfiniteResponse, GridPin, GridRows, GridVisualCell, VirtualDataGrid, find_set_search_value, find_total_matches,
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

type CellRectTuple = ((usize, usize), (usize, usize));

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

    let row_prefix = crate::data_grid::grid_row_key_prefix("gbench");
    let mounted = h
        .elements()
        .iter()
        .filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(&row_prefix)))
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
}


mod core_layout_geometry {
    
    
    use std::rc::Rc;

    

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use crate::data_grid::interact::ranges::{clamped_normalized_ranges, unique_cell_count};
    use crate::data_grid::{
        GridColumn, GridRows, VirtualDataGrid,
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
}


mod core_layout_ranges {
    // Adversarial range merge/union, Unicode filter equality, self-parent tree, flash lifecycle,
    // and multi-level pivot chart category tests.

    

    
    
    

    
    use crate::data_grid::interact::ranges::{export_sections, rects_mergeable, union_rows_cols};
    
    
    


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
}


mod core_layout_flat_projection {
    use std::rc::Rc;
    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid};

    #[derive(Clone)]
    struct DRow { id: String, label: String }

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

mod editing_undo {
    use crate::data_grid::GridDateEditorSpec;
    use crate::data_grid::interact::row_edit::validate_date_str;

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
}


mod grouping_pivot {
    use std::cell::Cell;
    use std::rc::Rc;
    use antd_primitives::context::UiCtx;
    use antd_primitives::host::DesktopHost;
    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid, serialize_selection_tsv};

    #[derive(Clone)]
    struct SearchRow { id: String, text: String }
    struct SmallExportState { rows: Rc<Vec<SearchRow>>, selected: Vec<usize> }
    fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
        let host: Rc<dyn DesktopHost> = h.host();
        UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
    }
    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    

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
    fn grouped_row_cache_budget_rejects_oversized_grids_and_wide_aggregations() {
        use crate::data_grid::model::row_group::cacheable;
        assert!(cacheable(100_000, 3));
        assert!(cacheable(200_000, 10));
        assert!(!cacheable(200_001, 1), "row cap exceeded");
        assert!(!cacheable(100_000, 21), "cell cap exceeded");
        assert!(!cacheable(1_000_000, 1), "row cap exceeded");
    }
}


mod perf_regressions {
use std::any::TypeId;
use std::rc::Rc;
use crate::data_grid::interact::column_dnd::splice_visible_order;
use crate::data_grid::model::infinite::{GridInfiniteFetch, GridInfiniteModel, InfiniteCache, MAX_LOADED_BLOCKS};
use crate::data_grid::state::CopyFlashTracker;
use crate::data_grid::GridInfiniteResponse;

#[allow(dead_code)]
#[derive(Clone)]
struct RegRow { id: String, group: String, name: String, val: String, active: bool, parent: Option<usize> }

fn row(id: &str, group: &str, name: &str, val: &str) -> RegRow {
    RegRow { id: id.into(), group: group.into(), name: name.into(), val: val.into(), active: false, parent: None }
}

#[test]
fn copy_flash_disarms_on_subsequent_build_and_bounds_memory() {
    let mut tracker = CopyFlashTracker::default();
    assert!(!tracker.is_active());
    tracker.fire();
    assert!(!tracker.is_active(), "armed before build should wait for build");
    tracker.begin_build();
    assert!(tracker.is_active(), "active during the single build after copy");
    for i in 0..4_500usize {
        let res = tracker.take((format!("r{i}"), "c0".into()));
        assert_eq!(res.is_some(), i < 4_096, "cap at 4096 cells (i={i})");
    }
    tracker.begin_build();
    assert!(!tracker.is_active(), "must disarm on subsequent build");
    assert_eq!(tracker.take(("r0".into(), "c0".into())), None);
    tracker.fire();
    tracker.begin_build();
    assert_eq!(tracker.take(("r0".into(), "c0".into())), Some(2));
}

#[test]
fn infinite_cache_lru_evicts_past_64_blocks() {
    let fetch: GridInfiniteFetch<RegRow> = GridInfiniteFetch::Flat(Rc::new(|req| {
        let rows = (req.start_row..req.end_row).map(|i| row(&format!("i{i}"), "g", "n", "1")).collect();
        GridInfiniteResponse::new(rows).with_row_count(500)
    }));
    let model = Rc::new(GridInfiniteModel::default());
    let mut cache = InfiniteCache::new(TypeId::of::<RegRow>(), 2, false, 0, Some(0), 0, Some(500));
    for block in 0..(MAX_LOADED_BLOCKS + 10) {
        let _ = InfiniteCache::typed_get::<RegRow>(&mut cache, block * 2, &model, &fetch);
    }
    let stats = cache.stats();
    assert!(stats.loaded_blocks <= MAX_LOADED_BLOCKS, "loaded_blocks={} exceeds {MAX_LOADED_BLOCKS}", stats.loaded_blocks);
    assert!(cache.is_row_loaded((MAX_LOADED_BLOCKS + 9) * 2));
    assert!(!cache.is_row_loaded(0), "oldest block should have been evicted");
}

#[test]
fn column_dnd_preserves_hidden_column_positions() {
    let all = vec!["a".into(), "h1".into(), "b".into(), "h2".into(), "c".into()];
    let merged = splice_visible_order(None, &all, &["c".into(), "a".into(), "b".into()]);
    assert_eq!(merged, vec!["c", "h1", "a", "h2", "b"]);
}
}


mod reference_api {
//! - `read_only_edit` + `on_cell_edit_request` interception across edit sources
//! - Granular lifecycle & interaction callbacks (`on_row_click`, `on_cell_click`, edit start/stop, etc.)
//! - `column_types`, `data_type_definitions` (`extends`), `ref_data`, `default_col_group_def`,
//!   `lock_visible`, `header_value_getter`, `cell_editor_selector`, `auto_size_strategy`,
//!   `auto_group_column_def`, `include_hidden_columns_in_quick_filter`, `get_find_text`
//! - Keyboard interception hooks (`suppress_keyboard_event`, `navigate_to_next_cell`, `tab_to_next_cell`)
//! - Row-number click-to-select
//! - Tree-mode `is_row_master` + `detail_height_fn` parity
//! - SSRM pivot params, failed-block retry, route refresh, `pinned_bottom_totals`, and in-place transactions
//! - Async transaction `flush_async_if_due` auto-flush window
//! - Cross-grid `GridRowDropZone` registry & dispatch
//! - `GridChartKind::Combo` rendering and XLSX `auto_filter` / `as_table` / `column_widths` OOXML
//! - 100k-row `GridHandle` O(1) lazy inspection sanity check

use std::cell::RefCell;
use std::rc::Rc;

use rune::{el, text};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use crate::data_grid::export::xlsx::{GridXlsxExportOptions, build_xlsx_with_options};
use crate::data_grid::state::GridStoreState;
use crate::data_grid::{
    GridCellValue, GridChartKind,
    GridChartModel, GridColumn, GridPin, GridRows, VirtualDataGrid,
    render_grid_chart,
};

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct Row {
    id: String,
    name: String,
    code: String,
    score: f64,
    group: String,
    parent: Option<String>,
    master: bool,
}

fn sample_rows() -> Vec<Row> {
    vec![
        Row { id: "r0".into(), name: "Alpha".into(), code: "US".into(), score: 10.0, group: "G1".into(), parent: None, master: true },
        Row { id: "r1".into(), name: "Beta".into(), code: "JP".into(), score: 20.0, group: "G1".into(), parent: Some("r0".into()), master: false },
        Row { id: "r2".into(), name: "Gamma".into(), code: "DE".into(), score: 30.0, group: "G2".into(), parent: None, master: true },
        Row { id: "r3".into(), name: "Delta".into(), code: "US".into(), score: 40.0, group: "G2".into(), parent: Some("r2".into()), master: false },
    ]
}

fn base_cols() -> Vec<GridColumn<Row>> {
    vec![
        GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0).fixed(GridPin::Left),
        GridColumn::text("name", "Name", |r: &Row| r.name.clone()).width(140.0).editable(true)
            .value_setter(|r: &mut Row, v: &GridCellValue| { r.name = v.as_text(); true }),
        GridColumn::text("code", "Country", |r: &Row| r.code.clone()).width(120.0).editable(true),
        GridColumn::number("score", "Score", |r: &Row| Some(r.score)).width(100.0).editable(true).fixed(GridPin::Right)
            .value_setter(|r: &mut Row, v: &GridCellValue| {
                if let Some(n) = v.as_number() { r.score = n; true } else { false }
            }),
    ]
}

fn cx_of<S: 'static>(h: &RuneTestHarness<S>) -> UiCtx {
    let host: Rc<dyn DesktopHost> = h.host();
    UiCtx::new(h.theme(), AntLocale::en_us(), h.store(), host)
}

#[derive(Default)]
struct St {
    _unused: u8,
}

#[test]
fn combo_chart_and_xlsx_autofilter_table_widths() {
    let mut h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| {
            let model = GridChartModel::new("Revenue vs Margin")
                .categories(["Q1", "Q2", "Q3"])
                .series("Revenue", [100.0, 140.0, 120.0])
                .series("Margin", [20.0, 35.0, 28.0])
                .width(500.0)
                .height(200.0);
            el().child(render_grid_chart(cx, "combo", &model, GridChartKind::Combo))
                .child(text("ok"))
        },
        (700.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 1.0 / 60.0);
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("combo-combo-bar-0-0")));
    assert!(h.elements().iter().any(|e| e.key.as_deref() == Some("combo-combo-dot-2")));

    // Verify XLSX OOXML contains <cols>, <autoFilter>, <tableParts>, and xl/tables/table1.xml.
    let mut grid_h = RuneTestHarness::with_config(
        St::default(),
        move |_s, cx| VirtualDataGrid::new("xl", base_cols(), sample_rows(), |r| r.id.clone()).build(cx),
        (800.0, 400.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    grid_h.pump_frames(2, 1.0 / 60.0);
    let cx = cx_of(&grid_h);
    let st = cx.store().get::<GridStoreState>(cx.scope(), "xl").unwrap();
    let shared = crate::data_grid::types::GridShared {
        cfg: crate::data_grid::types::GridConfig::default(),
        key: "xl".into(),
        scope: cx.scope().to_owned(),
        store: cx.store().clone(),
        host: cx.host().clone(),
        overlay_target: rune::OverlayTarget::owned("xl-ov"),
        rows: GridRows::from(sample_rows()),
        data_identity_hash: 1,
        display: crate::data_grid::model::row_model::ProjectedRows::identity(1, 4),
        projection_hash: 1,
        row_key: Rc::new(|r: &Row| r.id.clone()),
        columns: base_cols().into_iter().enumerate().map(|(i, d)| crate::data_grid::ResolvedColumn { width: d.width, pin: d.fixed, visual_col: i, def: d }).collect(),
        all_columns: base_cols(),
        left_count: 1,
        center_count: 2,
        right_count: 1,
        left_pinned_width: 80.0,
        right_pinned_width: 100.0,
        resolved_total_width: 440.0,
        col_dnd: None,
        row_height: 28.0,
        header_height: 32.0,
        font_size: 13.0,
        font_size_sm: 12.0,
        cell_pad_x: 8.0,
        allow_h: false,
        sys_w: 0.0,
        has_render_cols: false,
        row_render_snap: RefCell::new(None),
        center_lead_w: 0.0,
        center_trail_w: 0.0,
        center_visible_start: 0,
        center_visible_end: 2,
        col_window_anchor_x: 0.0,
        pinned_active_column: None,
        pinned_top_rows: Vec::new(),
        pinned_bottom_rows: Vec::new(),
        pinned_bottom_h: 0.0,
        group_row_height: 32.0,
        has_auto_height_cols: false,
        pinned_top_data_orig: Vec::new(),
        pinned_bottom_data_orig: Vec::new(),
        invalid_number_msg: "bad num".into(),
        invalid_date_msg: "bad date".into(),
        number_range_msg: "range".into(),
        cell_changes: st.cell_changes.clone(),
        copy_flash: st.copy_flash.clone(),
        batch_edits: st.batch_edits.clone(),
        search_cache: st.search_cache.clone(),
        search_cache_key: 0,
        is_infinite: false,
        infinite_cache: None,
        find: None,
        notes: st.notes.clone(),
        formula_eval: None,
        effective_group_columns: Vec::new(),
        effective_aggregations: Vec::new(),
        pagination_page_offset: 0,
        pagination_data_offset: 0,
        pagination_total_nodes: 4,
        pagination_current_page: 0,
        pagination_total_pages: 1,
        pagination_page_size: 100,
        parts: antd_primitives::primitives::PartModifiers::default(),
        row_dnd: None,
    };
    let opts = GridXlsxExportOptions {
        auto_filter: true,
        as_table: true,
        column_widths: Some(vec![100.0, 200.0, 140.0, 120.0]),
        ..GridXlsxExportOptions::default()
    };
    let bytes = build_xlsx_with_options(&shared, &st, &opts);
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("xl/tables/table1.xml"));
    assert!(raw.contains("<autoFilter ref=\"A1:D5\"/>"));
    assert!(raw.contains("<tableParts count=\"1\">"));
    assert!(raw.contains("customWidth=\"1\""));
}
}


mod selection_fill {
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

    
    use crate::data_grid::interact::fill_series::{GridFillHandleDirection, extrapolate_series};
    
    use crate::data_grid::interact::undo_redo::undo_stack_size;
    use crate::data_grid::{GridColumn, GridRows, GridStoreState, VirtualDataGrid};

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

    #[derive(Clone, Debug)]
    struct MatRow { id: String, c0: String, c1: String, c2: String, c3: String }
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
}


mod selection_sheet {
    // Batch 42 headless tests: uniform multi-cell range fill (no white bottom-right active cell
    // hole), zero-lag outline/fill-handle transitions, and spreadsheet shortcuts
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

    use crate::data_grid::interact::sheet_keys::today_iso_date;
    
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
    fn sheet_space_select_ctrl_a_tab_cycle_esc_boundary_jump_and_today() {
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
}


mod selection_group_summary {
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

    #[test]
    fn grid_row_key_prefix_is_compact_deterministic_and_distinct() {
        let keys = [
            "gbench",
            "ddg-main-grid",
            "ddg-finance-grid",
            "ddg-hr-org-grid",
            "ddg-inv-grid",
            "ddg-edit-grid",
            "ddg-group-grid",
            "ddg-page-grid",
            "ddg-tree-grid",
        ];
        let mut seen = std::collections::BTreeSet::new();
        for k in keys {
            let p = crate::data_grid::grid_row_key_prefix(k);
            assert_eq!(p.len(), 8, "prefix for `{k}` must be 8 ASCII bytes, got `{p}`");
            assert_eq!(p, crate::data_grid::grid_row_key_prefix(k), "prefix must be deterministic");
            assert!(p.starts_with('r') && p.ends_with('-'), "unexpected prefix shape `{p}`");
            assert!(seen.insert(p), "prefix collision detected for `{k}`");
        }
        // Rune RowKey inline capacity is 22 bytes; 100k row ID + 2-byte pane suffix must fit inline.
        let main_row = crate::data_grid::grid_row_element_key("ddg-main-grid", "svc-100000");
        assert!(main_row.len() + "-L".len() <= 22, "key `{main_row}-L` exceeds 22-byte inline cap");
        assert!(main_row.len() + "-R".len() <= 22, "key `{main_row}-R` exceeds 22-byte inline cap");
    }
}


mod selection_drag_scroll {
    use crate::data_grid::interact::drag_scroll::edge_scroll_speed;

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
}

