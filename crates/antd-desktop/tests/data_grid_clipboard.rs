//! Clipboard TSV serialization, shortcut detection, and footer localization tests.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{Key, KeyEvent, Mods, PhysicalInput};

use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use antd_desktop::data_grid::interact::clipboard::{is_copy_shortcut, serialize_selection_tsv};
use antd_desktop::data_grid::{GridColumn, GridRows, VirtualDataGrid};
use antd_desktop::locale::DesktopLocale;

#[derive(Clone)]
struct Row {
    id: String,
    col_a: String,
    col_b: String,
}

fn make_rows() -> GridRows<Row> {
    GridRows::from(vec![
        Row { id: "r0".into(), col_a: "Alpha".into(), col_b: "10".into() },
        Row { id: "r1".into(), col_a: "Beta".into(), col_b: "20".into() },
        Row { id: "r2".into(), col_a: "Gamma\tDelta".into(), col_b: "30".into() },
        Row { id: "r3".into(), col_a: "Epsilon".into(), col_b: "40".into() },
    ])
}

fn make_cols() -> Vec<GridColumn<Row>> {
    vec![
        GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0),
        GridColumn::text("a", "Col A", |r: &Row| r.col_a.clone()).width(140.0),
        GridColumn::text("b", "Col B", |r: &Row| r.col_b.clone()).numeric(true).width(100.0),
    ]
}

#[test]
fn tsv_serialization_and_shortcut_detection() {
    assert!(is_copy_shortcut(&KeyEvent { key: Key::Command('c'), mods: Mods::CMD }));
    assert!(is_copy_shortcut(&KeyEvent { key: Key::Text("c".into()), mods: Mods::CTRL }));
    assert!(!is_copy_shortcut(&KeyEvent {
        key: Key::Text("c".into()),
        mods: Mods { ctrl: true, shift: true, ..Mods::NONE },
    }));
    assert!(!is_copy_shortcut(&KeyEvent { key: Key::Text("v".into()), mods: Mods::CTRL }));

    let tsv = serialize_selection_tsv(&make_cols(), &make_rows(), &[0, 2]);
    assert!(tsv.starts_with("r0\tAlpha\t10\n"));
    assert!(tsv.contains("\"Gamma\tDelta\""));
}

#[test]
fn mod_c_copies_selected_rows_and_cell_range_to_headless_host() {
    #[derive(Default)]
    struct State {
        copied: Rc<RefCell<String>>,
    }
    let copied = Rc::new(RefCell::new(String::new()));
    let mut h = RuneTestHarness::with_config(
        State { copied: Rc::clone(&copied) },
        |_, cx| {
            VirtualDataGrid::new("gcb", make_cols(), make_rows(), |r| r.id.clone())
                .on_copy::<State>(|s, tsv, _| *s.copied.borrow_mut() = tsv.to_owned())
                .build(cx)
        },
        (460.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);

    h.click_key("gcb-c-r0-a");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.click_key("gcb-c-r1-a");
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
    h.pump_frames(2, 0.016);

    h.press_key_with_mods(Key::Text("c".into()), Mods::CTRL);
    h.pump_frames(2, 0.016);
    assert_eq!(h.host().clipboard_text().as_deref(), Some("r0\tAlpha\t10\nr1\tBeta\t20"));
    assert_eq!(copied.borrow().as_str(), "r0\tAlpha\t10\nr1\tBeta\t20");

    let mut hc = RuneTestHarness::with_config(
        (),
        |_, cx| {
            VirtualDataGrid::new("gcell", make_cols(), make_rows(), |r| r.id.clone())
                .cell_selection(true)
                .build(cx)
        },
        (460.0, 320.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    hc.pump_frames(2, 0.016);
    hc.click_key("gcell-c-r1-a");
    hc.press_key_with_mods(Key::Right, Mods::SHIFT);
    hc.press_key_with_mods(Key::Command('c'), Mods::CMD);
    hc.pump_frames(2, 0.016);
    assert_eq!(hc.host().clipboard_text().as_deref(), Some("Beta\t20"));
}

#[test]
fn localized_empty_text_selection_summary_and_footer_buttons() {
    let mut h_zh = RuneTestHarness::with_config(
        (),
        |_, cx| {
            VirtualDataGrid::new("gzh", make_cols(), GridRows::<Row>::from(Vec::new()), |r| r.id.clone())
                .build(cx)
        },
        (440.0, 280.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h_zh.pump_frames(2, 0.016);
    let zh_loc = AntLocale::zh_cn();
    let zh_dl = &zh_loc.ext::<DesktopLocale>().data_grid;
    let texts_zh: Vec<String> = h_zh.runtime().elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts_zh.iter().any(|t| t == &zh_dl.empty_text), "missing zh empty text: {texts_zh:?}");

    let mut h_ovr = RuneTestHarness::with_config(
        (),
        |_, cx| {
            VirtualDataGrid::new("govr", make_cols(), GridRows::<Row>::from(Vec::new()), |r| r.id.clone())
                .empty_text("Nothing here")
                .build(cx)
        },
        (440.0, 280.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h_ovr.pump_frames(2, 0.016);
    assert!(h_ovr.runtime().elements().into_iter().filter_map(|e| e.text).any(|t| t == "Nothing here"));

    for (locale, expected_fn) in [
        (AntLocale::en_us(), AntLocale::en_us().ext::<DesktopLocale>().data_grid.format_selected_rows_count(3)),
        (AntLocale::zh_cn(), AntLocale::zh_cn().ext::<DesktopLocale>().data_grid.format_selected_rows_count(3)),
    ] {
        let mut hs = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("gloc", make_cols(), make_rows(), |r| r.id.clone())
                    .selected_row_ids(["r0", "r1", "r2"])
                    .build(cx)
            },
            (440.0, 300.0),
            ThemeConfig::default(),
            locale,
        );
        hs.pump_frames(2, 0.016);
        let sum = hs.runtime().elements().into_iter()
            .find(|e| e.key.as_deref() == Some("gloc-selection-summary"))
            .and_then(|e| e.text);
        assert_eq!(sum.as_deref(), Some(expected_fn.as_str()));
    }
}
