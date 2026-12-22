use std::cell::RefCell;

use rune::Key;

use antd_primitives::core_icons::{COPY, EDIT, FILE_TEXT, FOLDER_OPEN, UPLOAD};
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use super::*;

#[derive(Default)]
struct RbState {
    tabs: RefCell<Vec<String>>,
    commands: RefCell<Vec<String>>,
    collapses: RefCell<Vec<bool>>,
}

fn sample_ribbon() -> Ribbon {
    Ribbon::new(
        "rb",
        [
            RibbonTab::new(
                "home",
                "Home",
                [RibbonGroup::new(
                    "clipboard",
                    "Clipboard",
                    [
                        RibbonCommand::large("paste", "Paste").icon(&COPY).keytip("V"),
                        RibbonCommand::compact("cut", "Cut").icon(&EDIT).keytip("X"),
                        RibbonCommand::compact("copy", "Copy").icon(&COPY),
                    ],
                )],
            )
            .keytip("H"),
            RibbonTab::new(
                "insert",
                "Insert",
                [RibbonGroup::new(
                    "media",
                    "Media",
                    [
                        RibbonCommand::large("import", "Import File").icon(&FOLDER_OPEN).keytip("I"),
                        RibbonCommand::split(
                            "export",
                            "Export",
                            [RibbonMenuItem::new("export-png", "Export PNG").shortcut("Ctrl+E")],
                        ),
                    ],
                )],
            )
            .keytip("N"),
        ],
    )
    .quick_access([RibbonCommand::compact("save", "Save").icon(&UPLOAD), RibbonCommand::compact("doc", "New").icon(&FILE_TEXT)])
    .on_tab_change::<RbState>(|s, t, _| s.tabs.borrow_mut().push(t))
    .on_collapse_change::<RbState>(|s, c, _| s.collapses.borrow_mut().push(c))
    .on_command::<RbState>(|s, cmd, _| s.commands.borrow_mut().push(cmd))
}

#[test]
fn ribbon_tab_switch_keyboard_nav_and_zero_fps_idle() {
    let mut h = RuneTestHarness::with_config(
        RbState::default(),
        |_, cx| sample_ribbon().build(cx),
        (760.0, 240.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    h.assert_no_duplicate_keys();
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/cmd-paste")));

    h.click_key("rb/tab-insert");
    let _ = h.pump_until_idle(0.016, 60);
    assert_eq!(h.state().tabs.borrow().last().map(String::as_str), Some("insert"));
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/cmd-import")));
    assert!(!h.animating());
    assert!(h.next_wake().is_none());

    // Focus active tab for keyboard navigation, then Left returns to `home` tab.
    h.runtime_mut().update(|_, tx| tx.focus("rb/tab-insert", true));
    h.pump_frames(1, 0.016);
    h.press_key(Key::Left);
    let _ = h.pump_until_idle(0.016, 60);
    assert_eq!(h.state().tabs.borrow().last().map(String::as_str), Some("home"));
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn ribbon_double_click_collapse_opens_popup_and_escape_returns_focus() {
    let mut h = RuneTestHarness::with_config(
        RbState::default(),
        |_, cx| rune::col().items_start().child(sample_ribbon().build(cx)),
        (760.0, 260.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    let expanded_h = h.elements().into_iter().find(|e| e.key.as_deref() == Some("rb")).unwrap().rect[3];

    // Double-click active tab collapses inline body, shrinks ribbon height, and hides idle tab underline.
    h.click_key("rb/tab-home");
    h.click_key("rb/tab-home");
    let _ = h.pump_until_idle(0.016, 60);
    let collapsed_h = h.elements().into_iter().find(|e| e.key.as_deref() == Some("rb")).unwrap().rect[3];
    assert!(collapsed_h < expanded_h - 20.0, "expected collapsed ribbon height < {expanded_h}, got {collapsed_h}");
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/body")));
    assert!(
        h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/ink-home") && e.key.as_deref() != Some("rb/ink-insert")),
        "collapsed ribbon with closed popup must not show dangling active tab ink bar"
    );

    // Clicking tab opens command panel + active tab ink bar; clicking same tab again toggles it closed.
    h.click_key("rb/tab-insert");
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/popup-body")));
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/ink-insert")));

    h.click_key("rb/tab-insert");
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/popup-body")));
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/ink-insert")));

    // Re-open and close with Escape.
    h.click_key("rb/tab-insert");
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/popup-body")));

    h.press_key(Key::Escape);
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/popup-body")));
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn ribbon_keytips_navigation_and_locale_tooltip() {
    let mut h = RuneTestHarness::with_config(
        RbState::default(),
        |_, cx| sample_ribbon().build(cx),
        (760.0, 240.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.pump_frames(2, 0.016);

    let collapse_el = h.elements().into_iter().find(|e| e.key.as_deref() == Some("rb/collapse-btn")).unwrap();
    assert_eq!(collapse_el.label.as_deref(), Some("收起功能区"));

    h.set_locale(AntLocale::en_us());
    h.pump_frames(2, 0.016);
    let collapse_en = h.elements().into_iter().find(|e| e.key.as_deref() == Some("rb/collapse-btn")).unwrap();
    assert_eq!(collapse_en.label.as_deref(), Some("Collapse Ribbon"));

    // Activate KeyTips with F10 -> badges visible -> 'N' switches to Insert tab -> 'I' runs Import.
    h.press_key(Key::Function(10));
    h.pump_frames(2, 0.016);
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rb/keytip-tab-home")));

    h.press_key(Key::Text("n".into()));
    h.pump_frames(2, 0.016);
    assert_eq!(h.state().tabs.borrow().last().map(String::as_str), Some("insert"));

    h.press_key(Key::Text("i".into()));
    let _ = h.pump_until_idle(0.016, 60);
    assert_eq!(h.state().commands.borrow().as_slice(), ["import"]);
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("rb/keytip-tab-home")));
}
