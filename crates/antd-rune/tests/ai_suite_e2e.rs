//! Headless `RuneTestHarness` E2E integration tests for the **ChatAI & AI Workbench Suite**
//! (`antd_rune::ai` / `antd_desktop::ai`).

#![forbid(unsafe_code)]

use antd_rune::ai::{
    ActionIcon, ActionIconSize, ActionIconVariant, ChatAttachmentChip, ChatBubble, ChatComposer,
    ChatFeedback, ChatList, ChatListEntry, ChatMessageAction, ChatRole, CodeBlock, DraggablePanel,
    DraggablePanelPlacement, EditableText, ModelBadge, PromptCard, PromptChip, PromptSuggestions,
    SearchBar, SideNav, SideNavItem, Snippet, ThinkingPanel, ThoughtStep, ThoughtStepStatus,
    TokenStatus, TokenTag, TokenTagStyle, WelcomeBanner, WelcomeQuickAction,
};
use antd_rune::desktop::BlockVariant;
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::markdown::MarkdownCitation;
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::contrast_ratio;
use antd_rune::{AntTheme, ComponentSize};
use rune::{Key, col, el, row, text};

#[test]
fn ai_suite_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1080.0, 820.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            let zh = is_zh_cn_tag(cx.locale().lang_tag());
            row()
                .w_full()
                .h_full()
                .child(
                    SideNav::new("e2e-nav")
                        .brand(text("AI"))
                        .items([SideNavItem::new("chat", "Chat", &icons::MESSAGE)])
                        .bottom_items([SideNavItem::new("cfg", "Cfg", &icons::SETTING)])
                        .build(cx),
                )
                .child(
                    col()
                        .grow(1.0)
                        .h_full()
                        .min_w(0.0)
                        .padding(12.0)
                        .gap(10.0)
                        .child(
                            row()
                                .w_full()
                                .gap(8.0)
                                .center_y()
                                .child(ModelBadge::new("e2e-mb", "nova-3.5-pro").build(cx))
                                .child(TokenTag::new("e2e-tt", 42_000, 128_000).style(TokenTagStyle::Bar).build(cx))
                                .child(ActionIcon::new("e2e-ai", &icons::STAR).variant(ActionIconVariant::Outlined).build(cx)),
                        )
                        .child(SearchBar::new("e2e-sb").shortcut_hint("Ctrl+K").build(cx))
                        .child(EditableText::new("e2e-et", "Session Alpha").build(cx))
                        .child(
                            ThinkingPanel::new("e2e-tp")
                                .steps(vec![
                                    ThoughtStep::new("s1", "Plan").status(ThoughtStepStatus::Success).duration_ms(120),
                                ])
                                .build(cx),
                        )
                        .child(
                            ChatList::new(
                                "e2e-cl",
                                vec![ChatListEntry::Message(
                                    ChatBubble::new("e2e-b1", ChatRole::Assistant)
                                        .model("atlas-4o")
                                        .content_markdown("Hello **world**!\n\n```rust\nfn ok() {}\n```")
                                        .citations([MarkdownCitation::new("Docs", "https://rune.local").domain("rune.local")]),
                                )],
                            )
                            .build(cx),
                        )
                        .child(Snippet::new("e2e-sn", "cargo add antd-rune --features ai").build(cx))
                        .child(
                            CodeBlock::new("e2e-cb", "let x = 1;")
                                .language("rust")
                                .title("demo.rs")
                                .variant(BlockVariant::Outlined)
                                .build(cx),
                        )
                        .child(
                            ChatComposer::new("e2e-cmp")
                                .placeholder(if zh { "输入问题" } else { "Ask anything" })
                                .attachments([ChatAttachmentChip::new("a1", "lib.rs")])
                                .build(cx),
                        ),
                )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "AI workbench must settle to strict 0-FPS idle in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn ai_wcag_aa_contrast_light_and_dark() {
    for theme in [AntTheme::light(), AntTheme::dark()] {
        let base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        assert!(contrast_ratio(theme.color_text, base) >= 4.5);
        for fg in [
            theme.primary.text,
            theme.link.base,
            theme.success.text,
            theme.warning.text,
            theme.error.text,
        ] {
            let safe = antd_rune::ai::ensure_aa_contrast(fg, base, theme.dark);
            assert!(contrast_ratio(safe, base) >= 4.5);
            if theme.dark {
                assert_eq!(safe, fg);
            }
        }
    }
    assert_eq!(TokenTag::new("ok", 10, 100).status().1, TokenStatus::Normal);
    assert_eq!(TokenTag::new("warn", 75, 100).status().1, TokenStatus::Warning);
    assert_eq!(TokenTag::new("err", 95, 100).status().1, TokenStatus::Danger);
}

#[test]
fn streaming_message_and_thinking_panel_settle_to_zero_fps_idle() {
    #[derive(Default)]
    struct S {
        streaming: bool,
        feedback: ChatFeedback,
        actions: Vec<ChatMessageAction>,
    }
    let mut h = RuneTestHarness::new(
        S {
            streaming: true,
            feedback: ChatFeedback::None,
            actions: Vec::new(),
        },
        |st, cx| {
            col()
                .w(680.0)
                .padding(16.0)
                .gap(10.0)
                .child(
                    ThinkingPanel::new("tp")
                        .thinking(st.streaming)
                        .steps(vec![
                            ThoughtStep::new("s1", "Search")
                                .status(if st.streaming {
                                    ThoughtStepStatus::Running
                                } else {
                                    ThoughtStepStatus::Success
                                })
                                .duration_ms(220)
                                .output("found 3 files"),
                        ])
                        .default_expand(true)
                        .build(cx),
                )
                .child(
                    ChatBubble::new("msg", ChatRole::Assistant)
                        .model("prism-r1")
                        .streaming(st.streaming)
                        .feedback(st.feedback)
                        .content_text("Synthesizing final answer...")
                        .on_action::<S>(|s, act, _| {
                            s.actions.push(act);
                            if act == ChatMessageAction::Like {
                                s.feedback = ChatFeedback::Liked;
                            }
                        })
                        .build(cx),
                )
        },
        (720.0, 480.0),
    );
    // Active streaming mounts pulsing indicator
    assert!(h.find("msg/streaming").is_some());

    // Stop streaming -> indicator unmounts and runtime settles cleanly to 0-FPS idle
    h.state_mut().streaming = false;
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.find("msg/streaming").is_none());
    assert!(h.next_wake().is_none(), "stopped stream must settle to 0-FPS idle");

    // Copy + Like interactions
    let host = h.host();
    h.click_key("msg/act-copy");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(host.clipboard_text().as_deref(), Some("Synthesizing final answer..."));
    h.click_key("msg/act-like");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().feedback, ChatFeedback::Liked);
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn welcome_suggestions_sidenav_and_narrow_viewport_zero_overflow() {
    #[derive(Default)]
    struct S {
        nav: String,
        selected: String,
    }
    let mut h = RuneTestHarness::new(
        S {
            nav: "chat".into(),
            selected: String::new(),
        },
        |st, cx| {
            row()
                .w(420.0)
                .h(520.0)
                .child(
                    SideNav::new("sn")
                        .selected(st.nav.clone())
                        .items([
                            SideNavItem::new("chat", "Chat", &icons::MESSAGE),
                            SideNavItem::new("kb", "Docs", &icons::BOOK).badge_count(2),
                        ])
                        .on_select::<S>(|s, id, _| s.nav = id.to_owned())
                        .build(cx),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .padding(12.0)
                        .gap(12.0)
                        .child(
                            WelcomeBanner::new("wb", "Hello AI")
                                .icon(&icons::BULB)
                                .subtitle("Compact responsive welcome banner test.")
                                .quick_actions([WelcomeQuickAction::new("go", "Start").primary(true)])
                                .on_action::<S>(|s, id, _| s.selected = id.to_owned())
                                .build(cx),
                        )
                        .child(
                            PromptSuggestions::new("ps")
                                .cards([PromptCard::new("c1", "Explain", "Walk through code")])
                                .chips([PromptChip::new("ch1", "Summarize").prompt("Summarize docs")])
                                .on_select::<S>(|s, _, p, _| s.selected = p.to_owned())
                                .build(cx),
                        )
                        .child(
                            CodeBlock::new("cb", "pub fn very_long_function_name_for_narrow_viewport() -> usize { 42 }")
                                .language("rust")
                                .wrap_lines(true)
                                .build(cx),
                        )
                        .child(
                            DraggablePanel::new("dp", text("Detail"))
                                .placement(DraggablePanelPlacement::Bottom)
                                .default_size(80.0)
                                .min_size(60.0)
                                .max_size(140.0)
                                .build(cx),
                        )
                        .child(
                            ModelBadge::new("mb", "orbit-72b")
                                .size(ComponentSize::Small)
                                .build(cx),
                        ),
                )
        },
        (420.0, 520.0),
    );
    h.click_key("sn/item-kb");
    h.click_key("ps/chip-ch1");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().nav, "kb");
    assert_eq!(h.state().selected, "Summarize docs");
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(
        h.overflow_warnings().is_empty(),
        "narrow 420px layout must have zero overflow warnings: {:?}",
        h.overflow_warnings()
    );
    let _ = (ActionIconSize::Small, Key::Enter);
    let _ = el();
}
