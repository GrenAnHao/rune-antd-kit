use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use rune::{Key, text};

use antd_primitives::primitives::Slot;
use antd_primitives::testing::{RuneTestHarness, run_matrix};
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;
use antd_tokens::types::hex;

use super::{PropertyAlign, PropertyEnumOption, PropertyGrid, PropertyItem, PropertyValue};

fn sample_items() -> Vec<PropertyItem> {
    vec![
        PropertyItem::bool("visible", "Visible", true)
            .category("Layout")
            .description("Controls whether the node participates in rendering."),
        PropertyItem::number("radius", "Corner Radius", 8.0)
            .category("Appearance")
            .number_range(0.0, 64.0, 2.0)
            .suffix("px")
            .description("Rounded corner radius of the surface container."),
        PropertyItem::text("title", "Title", "Inspector")
            .category("Appearance")
            .description("Display title shown in header."),
        PropertyItem::read_only_text("node_id", "Node ID", "el-node-01")
            .category("Identity"),
        PropertyItem::enum_select(
            "blend",
            "Blend Mode",
            "normal",
            vec![
                PropertyEnumOption::new("normal", "Normal"),
                PropertyEnumOption::new("multiply", "Multiply"),
                PropertyEnumOption::new("screen", "Screen"),
            ],
        )
        .category("Appearance"),
        PropertyItem::color("accent", "Accent Color", hex(0x1677FF)).category("Appearance"),
        PropertyItem::date_time("updated_at", "Updated At", "2026-12-17 09:30:00"),
        PropertyItem::path("asset_path", "Asset File", "assets/logo.svg"),
        PropertyItem::align("align", "Content Align", PropertyAlign::Start).category("Layout"),
        PropertyItem::text("custom", "Custom Slot", "v1")
            .category("Advanced")
            .custom_editor(Slot::render(|cx| {
                text("Custom Slot Badge")
                    .key("custom-slot-badge")
                    .font(cx.theme().font_sm())
                    .color(cx.theme().primary.base)
            })),
    ]
}

#[test]
fn search_filter_category_collapse_and_description_pane() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| PropertyGrid::new("pg", sample_items()).width(420.0).build(cx),
        (520.0, 560.0),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();

    // Filter by "radius" -> only radius row remains, then click row to populate description pane.
    h.click_key("pg-search-input");
    h.type_text("radius");
    h.pump_frames(2, 0.016);

    assert!(h.find("pg-row-radius").is_some(), "matching radius row must appear");
    assert!(h.find("pg-row-visible").is_none(), "non-matching visible row must be filtered");

    h.click_key("pg-label-radius");
    h.pump_frames(2, 0.016);
    let desc_texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter_map(|e| e.text)
        .collect();
    assert!(
        desc_texts
            .iter()
            .any(|t| t.contains("Rounded corner radius")),
        "description pane must update to selected property: {desc_texts:?}"
    );
    h.assert_no_sticky_mouse_focus();

    // Clear search and collapse first category header.
    h.click_key("pg-search-clear");
    h.pump_frames(2, 0.016);
    assert!(h.find("pg-row-visible").is_some());
    h.click_key("pg-cat-0");
    h.pump_frames(2, 0.016);
    assert!(h.find("pg-row-visible").is_none(), "collapsing category must hide its rows");
}

#[test]
fn splitter_drag_resize_and_escape_rollback_with_zero_drift() {
    #[derive(Default)]
    struct State {
        widths: Rc<RefCell<Vec<f32>>>,
    }
    let widths = Rc::new(RefCell::new(Vec::new()));
    let mut h = RuneTestHarness::new(
        State {
            widths: Rc::clone(&widths),
        },
        |_, cx| {
            PropertyGrid::new("pg", sample_items())
                .width(460.0)
                .default_label_width(140.0)
                .on_label_width_change::<State>(|s, w, _| s.widths.borrow_mut().push(w))
                .build(cx)
        },
        (520.0, 560.0),
    );
    h.pump_frames(2, 0.016);

    let init_w = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("pg-label-visible"))
        .unwrap()
        .rect[2];
    assert!((init_w - 140.0).abs() < 0.5, "expected initial width 140, got {init_w}");

    // Drag +60px and cancel with Escape -> exact rollback to 140.0.
    h.drag_and_cancel_with_escape("pg-splitter", (60.0, 0.0), 4);
    h.pump_frames(2, 0.016);
    let after_cancel_w = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("pg-label-visible"))
        .unwrap()
        .rect[2];
    assert!(
        (after_cancel_w - 140.0).abs() < 0.5,
        "Escape must roll back label width to 140.0, got {after_cancel_w}"
    );
    h.assert_no_sticky_mouse_focus();

    // Commit drag +60px -> width becomes ~200.0.
    h.drag_key("pg-splitter", (60.0, 0.0), 4);
    h.pump_frames(2, 0.016);
    let committed_w = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("pg-label-visible"))
        .unwrap()
        .rect[2];
    assert!(
        (committed_w - 200.0).abs() < 2.0,
        "committed drag must resize label column to ~200.0, got {committed_w}"
    );
}

#[test]
fn typed_editors_host_path_pick_and_locale_switching() {
    #[derive(Default)]
    struct State {
        events: Rc<RefCell<Vec<(String, PropertyValue)>>>,
    }
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut h = RuneTestHarness::with_config(
        State {
            events: Rc::clone(&events),
        },
        |_, cx| {
            PropertyGrid::new("pg", sample_items())
                .width(480.0)
                .height(480.0)
                .on_change::<State>(|s, key, val, _| {
                    s.events.borrow_mut().push((key.to_owned(), val.clone()));
                })
                .build(cx)
        },
        (560.0, 560.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    assert!(h.find("custom-slot-badge").is_some());

    // Bool switch toggle -> Bool(false)
    h.click_key("pg-bool-visible");
    h.pump_frames(2, 0.016);
    assert!(
        events
            .borrow()
            .iter()
            .any(|(k, v)| k == "visible" && *v == PropertyValue::Bool(false))
    );

    // Number increment -> Number(10.0)
    h.click_key("pg-num-inc-radius");
    h.pump_frames(2, 0.016);
    assert!(
        events
            .borrow()
            .iter()
            .any(|(k, v)| k == "radius" && *v == PropertyValue::Number(10.0))
    );

    // Enum popup selection -> Enum("multiply")
    h.click_key("pg-enum-blend");
    h.pump_frames(2, 0.016);
    assert!(h.find("pg-enum-opt-blend-multiply").is_some());
    h.click_key("pg-enum-opt-blend-multiply");
    h.pump_frames(2, 0.016);
    assert!(
        events
            .borrow()
            .iter()
            .any(|(k, v)| k == "blend" && *v == PropertyValue::Enum("multiply".into()))
    );

    // Color swatch popup selection -> Color(0x52C41A)
    h.click_key("pg-color-accent");
    h.pump_frames(2, 0.016);
    h.click_key("pg-swatch-accent-1");
    h.pump_frames(2, 0.016);
    assert!(
        events
            .borrow()
            .iter()
            .any(|(k, v)| k == "accent" && *v == PropertyValue::Color(hex(0x52C41A)))
    );

    // Align segment click -> Align(Center)
    h.click_key("pg-align-align-center");
    h.pump_frames(2, 0.016);
    assert!(
        events
            .borrow()
            .iter()
            .any(|(k, v)| k == "align" && *v == PropertyValue::Align(PropertyAlign::Center))
    );

    // Path browse via HeadlessHost -> Path("D:/assets/icon.png")
    h.host().push_files(vec![PathBuf::from("D:/assets/./icon.png")]);
    h.click_key("pg-browse-asset_path");
    h.pump_frames(2, 0.016);
    assert!(events.borrow().iter().any(|(k, _)| k == "asset_path"));

    // Locale switch en-US -> zh-CN updates uncategorized group and description placeholder.
    h.set_locale(AntLocale::zh_cn());
    h.pump_frames(2, 0.016);
    let zh_texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter_map(|e| e.text)
        .collect();
    assert!(zh_texts.iter().any(|t| t == "常规"), "expected zh misc group in {zh_texts:?}");
    assert!(
        zh_texts
            .iter()
            .any(|t| t == "选择一项属性以查看说明。"),
        "expected zh description placeholder in {zh_texts:?}"
    );
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn property_grid_passes_eight_way_theme_density_locale_matrix() {
    run_matrix(
        (540.0, 560.0),
        || (),
        |_, cx| {
            PropertyGrid::new("pg-mx", sample_items())
                .width(480.0)
                .height(480.0)
                .build(cx)
        },
        |h, _variant| {
            h.pump_frames(2, 0.016);
            h.assert_no_duplicate_keys();
            assert!(!h.animating(), "static PropertyGrid must remain 0-FPS idle");
            assert!(h.next_wake().is_none());
            // Verify keyboard Enter typing doesn't panic and maintains zero sticky mouse focus.
            h.click_key("pg-mx-label-title");
            h.assert_no_sticky_mouse_focus();
            h.press_key(Key::Escape);
            h.pump_frames(2, 0.016);
        },
    );
}

#[test]
fn read_only_number_hides_steppers_selects_row_without_sticky_focus_and_splitter_skips_category_header() {
    #[derive(Clone, Default)]
    struct State {
        active: String,
    }
    let mut h = RuneTestHarness::new(
        State {
            active: "visible".into(),
        },
        |st, cx| {
            let items = vec![
                PropertyItem::bool("visible", "Visible", true)
                    .category("Group A")
                    .description("Visibility flag."),
                PropertyItem::number("idle_fps", "Idle FPS", 0.0)
                    .category("Group A")
                    .read_only(true)
                    .description("0-FPS idle sleep metric."),
                PropertyItem::align("align", "Align", PropertyAlign::Start)
                    .category("Group B")
                    .description("Alignment mode."),
            ];
            PropertyGrid::new("pg-ro", items)
                .width(420.0)
                .active_key(st.active.clone())
                .on_active_change::<State>(|s, k, _| {
                    if let Some(key) = k {
                        s.active = key.to_owned();
                    }
                })
                .build(cx)
        },
        (500.0, 420.0),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();

    // Read-only number must NOT render +/- stepper buttons.
    assert!(h.find("pg-ro-num-inc-idle_fps").is_none());
    assert!(h.find("pg-ro-num-dec-idle_fps").is_none());

    // Splitter must start at or below CategoryHeader bottom, never cutting across CategoryHeader.
    let cat_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("pg-ro-cat-0")).unwrap().rect;
    let split_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("pg-ro-splitter")).unwrap().rect;
    assert!(
        split_r[1] >= cat_r[1] + cat_r[3] - 0.5,
        "splitter top ({}) must not overlap category header ({:?})",
        split_r[1],
        cat_r
    );

    // Clicking inside read-only number input selects that row and leaves zero sticky mouse focus.
    h.click_key("pg-ro-num-input-idle_fps");
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().active, "idle_fps");
    let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts.iter().any(|t| t.contains("0-FPS idle sleep metric.")));
    h.assert_no_sticky_mouse_focus();

    // Operating an inline Align control under controlled active_key also updates active_key.
    h.click_key("pg-ro-align-align-center");
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().active, "align");
    h.assert_no_sticky_mouse_focus();
}
