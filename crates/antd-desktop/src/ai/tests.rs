//! Unit tests for the AI & Chat Workbench suite (`antd_desktop::ai`).

use antd_primitives::testing::RuneTestHarness;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::contrast_ratio;
use rune::{Key, KeyEvent, Mods, TextEdit, col, el, row, text};

use super::*;
use crate::markdown::BlockVariant;

#[test]
fn token_tag_thresholds_and_formatting() {
    assert_eq!(format_compact_tokens(0), "0");
    assert_eq!(format_compact_tokens(850), "850");
    assert_eq!(format_compact_tokens(1_000), "1K");
    assert_eq!(format_compact_tokens(12_400), "12.4K");
    assert_eq!(format_compact_tokens(128_000), "128K");
    assert_eq!(format_compact_tokens(1_200_000), "1.2M");

    assert_eq!(TokenTag::new("t1", 32_000, 128_000).status().1, TokenStatus::Normal);
    assert_eq!(TokenTag::new("t2", 95_000, 128_000).status().1, TokenStatus::Warning);
    assert_eq!(TokenTag::new("t3", 120_000, 128_000).status().1, TokenStatus::Danger);
    assert_eq!(
        TokenTag::new("t4", 60, 100).thresholds(0.5, 0.8).status().1,
        TokenStatus::Warning
    );
}

#[test]
fn duration_and_token_estimator_helpers() {
    assert_eq!(format_duration_ms(42), "42 ms");
    assert_eq!(format_duration_ms(1_450), "1.4 s");
    assert_eq!(format_duration_ms(3_200), "3.2 s");
    assert_eq!(estimate_tokens(""), 0);
    assert!(estimate_tokens("Hello world") >= 3);
    assert!(estimate_tokens("你好世界测试") >= 4);
}

#[test]
fn light_and_dark_text_tokens_meet_wcag_aa_contrast() {
    for theme in [AntTheme::light(), AntTheme::dark()] {
        let surf = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        assert!(
            contrast_ratio(theme.color_text, surf) >= 4.5,
            "color_text contrast < 4.5 on dark={}",
            theme.dark
        );
        for (name, fg) in [
            ("primary.text", theme.primary.text),
            ("link.base", theme.link.base),
            ("success.text", theme.success.text),
            ("warning.text", theme.warning.text),
            ("error.text", theme.error.text),
        ] {
            let safe = ensure_aa_contrast(fg, surf, theme.dark);
            assert!(
                contrast_ratio(safe, surf) >= 4.5,
                "{name} ensured AA contrast < 4.5 on dark={}",
                theme.dark
            );
            if theme.dark {
                assert_eq!(safe, fg, "dark {name} must already satisfy WCAG AA natively");
            }
        }
    }
}

#[test]
fn action_icon_click_tooltip_and_no_sticky_focus() {
    #[derive(Default)]
    struct S {
        clicks: usize,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |_, cx| {
            row().padding(16.0).gap(8.0).child(
                ActionIcon::new("ai-btn", &antd_primitives::core_icons::COPY)
                    .size(ActionIconSize::Middle)
                    .variant(ActionIconVariant::Outlined)
                    .tooltip("Copy item")
                    .on_press::<S>(|st, _| st.clicks += 1)
                    .build(cx),
            )
        },
        (320.0, 120.0),
    );
    let (hx, hy) = h.find("ai-btn").expect("ai-btn center");
    h.move_to(hx, hy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("ai-btn/tooltip").is_some(), "tooltip must appear on hover");

    h.click_key("ai-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().clicks, 1);
    h.assert_no_sticky_mouse_focus();
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none(), "ActionIcon must idle at 0 FPS");
}

#[test]
fn snippet_copy_and_pointer_leave_reset_zero_timer() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col().w_full().padding(16.0).child(
                Snippet::new("snip", "cargo add antd-rune")
                    .prefix("$")
                    .variant(BlockVariant::Filled)
                    .build(cx),
            )
        },
        (480.0, 120.0),
    );
    let host = h.host();
    h.click_key("snip/copy");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(host.clipboard_text().as_deref(), Some("cargo add antd-rune"));
    let copied_lbl = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("snip/copy"))
        .and_then(|e| e.label);
    assert_eq!(copied_lbl.as_deref(), Some("Copied"));

    h.move_to(460.0, 110.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    let reset_lbl = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("snip/copy"))
        .and_then(|e| e.label);
    assert_eq!(reset_lbl.as_deref(), Some("Copy"));
    assert!(h.next_wake().is_none());
}

#[test]
fn editable_text_enter_commits_and_escape_cancels() {
    #[derive(Default)]
    struct S {
        committed: Vec<String>,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |_, cx| {
            col().w(280.0).padding(16.0).child(
                EditableText::new("et", "Initial Title")
                    .on_commit::<S>(|st, val, _| st.committed.push(val.to_owned()))
                    .build(cx),
            )
        },
        (360.0, 120.0),
    );
    h.click_key("et/text");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_some());

    // Cancel with Escape keeps original text.
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_none());
    assert!(h.state().committed.is_empty());
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Initial Title"))
    );

    // Edit and commit with Enter.
    h.click_key("et/text");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.runtime_mut().key(KeyEvent {
        key: Key::Text("a".into()),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    });
    h.type_text("Renamed Session");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().committed, vec!["Renamed Session"]);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Renamed Session"))
    );
}

#[test]
fn draggable_panel_right_polarity_clamping_and_escape_rollback() {
    #[derive(Default)]
    struct S {
        sizes: Vec<f32>,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |_, cx| {
            row()
                .w(600.0)
                .h(300.0)
                .child(el().grow(1.0).h_full())
                .child(
                    DraggablePanel::new("dp", text("Inspector"))
                        .placement(DraggablePanelPlacement::Right)
                        .default_size(240.0)
                        .min_size(160.0)
                        .max_size(360.0)
                        .on_size_change::<S>(|st, next, _| st.sizes.push(next))
                        .build(cx),
                )
        },
        (600.0, 300.0),
    );
    let r0 = h.presented("dp").unwrap().0;
    assert!((r0[2] - 240.0).abs() < 1.0, "initial width={}", r0[2]);

    let hr = h.presented("dp/handle").unwrap().0;
    let hx = hr[0] + hr[2] * 0.5;
    let hy = hr[1] + hr[3] * 0.5;

    // Drag left by 60px -> right panel widens to 300px
    h.runtime_mut().pointer_down(hx, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx - 60.0, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    let r1 = h.presented("dp").unwrap().0;
    assert!((r1[2] - 300.0).abs() < 2.0, "expected ~300px, got {}", r1[2]);

    // Escape cancels drag and restores exact 240px snapshot
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let r_back = h.presented("dp").unwrap().0;
    assert!((r_back[2] - 240.0).abs() < 1.0, "expected rollback to 240px, got {}", r_back[2]);

    // Collapse & reopen via toggle button
    h.click_key("dp/toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.presented("dp").unwrap().0[2] <= 26.0);
    h.click_key("dp/toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp").unwrap().0[2] - 240.0).abs() < 1.0);
}

#[test]
fn chat_composer_enter_sends_and_shift_enter_inserts_newline() {
    #[derive(Default)]
    struct S {
        edit: TextEdit,
        sent: Vec<String>,
        stopped: usize,
        streaming: bool,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col().w(480.0).padding(16.0).child(
                ChatComposer::controlled("cmp", &st.edit)
                    .streaming(st.streaming)
                    .on_edit::<S>(|s| &mut s.edit)
                    .on_send::<S>(|s, msg, _| {
                        s.sent.push(msg.to_owned());
                        s.edit = TextEdit::default();
                    })
                    .on_stop::<S>(|s, _| {
                        s.stopped += 1;
                        s.streaming = false;
                    })
                    .build(cx),
            )
        },
        (520.0, 220.0),
    );
    h.click_key("cmp/input");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("Line 1");
    h.runtime_mut().key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    });
    h.type_text("Line 2");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.state().sent.is_empty(), "Shift+Enter must not send");
    assert!(
        h.state().edit.text.contains('\n'),
        "Shift+Enter must insert newline, got {:?}",
        h.state().edit.text
    );

    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sent, vec!["Line 1\nLine 2"]);

    // Streaming switches Send -> Stop button
    h.state_mut().streaming = true;
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("cmp/stop").is_some());
    h.click_key("cmp/stop");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().stopped, 1);
    assert!(!h.state().streaming);
    assert!(h.find("cmp/send").is_some());
}
