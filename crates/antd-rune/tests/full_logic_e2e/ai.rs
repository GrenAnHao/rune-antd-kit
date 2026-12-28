//! Interactive E2E state-machine tests for ChatAI & AI Workbench widgets.

use antd_rune::ai::{
    ChatComposer, CodeBlock, DraggablePanel, DraggablePanelPlacement, EditableText,
    EditableTextTrigger, SearchBar, Snippet, ThinkingPanel, ThoughtChain, ThoughtStep,
    ThoughtStepStatus,
};
use antd_rune::desktop::BlockVariant;
use antd_rune::testing::RuneTestHarness;
use rune::{Key, KeyEvent, Mods, TextEdit, col, el, row, text};

#[test]
fn chat_composer_shift_enter_send_stream_stop_zero_fps() {
    #[derive(Default)]
    struct S {
        edit: TextEdit,
        sent: Vec<String>,
        streaming: bool,
        stops: usize,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col().w(520.0).padding(16.0).child(
                ChatComposer::controlled("cmp", &st.edit)
                    .streaming(st.streaming)
                    .on_edit::<S>(|s| &mut s.edit)
                    .on_send::<S>(|s, msg, _| {
                        s.sent.push(msg.to_owned());
                        s.edit = TextEdit::default();
                        s.streaming = true;
                    })
                    .on_stop::<S>(|s, _| {
                        s.stops += 1;
                        s.streaming = false;
                    })
                    .build(cx),
            )
        },
        (560.0, 240.0),
    );

    h.click_key("cmp/input");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("Hello");
    h.runtime_mut().key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    });
    h.type_text("World");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.state().sent.is_empty(), "Shift+Enter must not submit");
    assert_eq!(h.state().edit.text, "Hello\nWorld");

    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sent, vec!["Hello\nWorld"]);
    assert!(h.state().edit.text.is_empty(), "Enter must clear draft");
    assert!(h.state().streaming, "on_send transitioned into streaming state");
    assert!(h.find("cmp/stop").is_some(), "streaming must show stop button");

    h.click_key("cmp/stop");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(h.state().stops, 1);
    assert!(!h.state().streaming);
    assert!(h.find("cmp/send").is_some(), "stop must restore send button");
    assert!(
        !h.runtime().animating() && h.next_wake().is_none(),
        "stopped composer must settle to strict 0-FPS idle"
    );
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
}

#[test]
fn editable_text_dblclick_escape_rollback_and_enter_commit() {
    #[derive(Default)]
    struct S {
        value: String,
        commits: Vec<String>,
    }
    let mut h = RuneTestHarness::new(
        S {
            value: "Original Spec".into(),
            commits: Vec::new(),
        },
        |st, cx| {
            col().w(320.0).padding(16.0).child(
                EditableText::controlled("et", st.value.clone())
                    .trigger(EditableTextTrigger::DoubleClick)
                    .on_commit::<S>(|s, next, _| {
                        s.value = next.to_owned();
                        s.commits.push(next.to_owned());
                    })
                    .build(cx),
            )
        },
        (360.0, 140.0),
    );

    // Single click must NOT enter edit mode when trigger is DoubleClick.
    h.click_key("et/text");
    h.pump_rendered_frames(2, 0.5);
    assert!(h.find("et/input").is_none());

    // Double-click enters edit mode -> type -> Escape rolls back.
    h.click_key("et/text");
    h.pump_rendered_frames(1, 0.05);
    h.click_key("et/text");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_some());
    h.type_text(" Discard");
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_none());
    assert!(h.state().commits.is_empty());
    assert_eq!(h.state().value, "Original Spec");

    // Double-click again -> select all -> type -> Enter commits.
    h.pump_rendered_frames(1, 0.5);
    h.click_key("et/text");
    h.pump_rendered_frames(1, 0.05);
    h.click_key("et/text");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_some());
    h.runtime_mut().key(KeyEvent {
        key: Key::Text("a".into()),
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    });
    h.type_text("Finalized Spec");
    h.press_key(Key::Enter);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("et/input").is_none());
    assert_eq!(h.state().value, "Finalized Spec");
    assert_eq!(h.state().commits, vec!["Finalized Spec"]);
    h.assert_no_duplicate_keys();
}

#[test]
fn draggable_panel_drag_clamp_and_collapse_expand() {
    #[derive(Default)]
    struct S {
        last_w: f32,
        last_h: f32,
    }
    let mut h = RuneTestHarness::new(
        S {
            last_w: 220.0,
            last_h: 120.0,
        },
        |_, cx| {
            col()
                .w(640.0)
                .h(480.0)
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .child(el().grow(1.0).h_full())
                        .child(
                            DraggablePanel::new("dp-r", text("Right"))
                                .placement(DraggablePanelPlacement::Right)
                                .default_size(220.0)
                                .min_size(160.0)
                                .max_size(320.0)
                                .on_size_change::<S>(|s, v, _| s.last_w = v)
                                .build(cx),
                        ),
                )
                .child(
                    DraggablePanel::new("dp-b", text("Bottom"))
                        .placement(DraggablePanelPlacement::Bottom)
                        .default_size(120.0)
                        .min_size(80.0)
                        .max_size(200.0)
                        .on_size_change::<S>(|s, v, _| s.last_h = v)
                        .build(cx),
                )
        },
        (640.0, 480.0),
    );

    // Drag right panel left past max_size (320)
    let hr = h.presented("dp-r/handle").unwrap().0;
    let (hx, hy) = (hr[0] + hr[2] * 0.5, hr[1] + hr[3] * 0.5);
    h.runtime_mut().pointer_down(hx, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx - 240.0, hy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(hx - 240.0, hy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp-r").unwrap().0[2] - 320.0).abs() < 1.5);
    assert!((h.state().last_w - 320.0).abs() < 1.0);

    // Drag right panel right past min_size (160)
    let hr2 = h.presented("dp-r/handle").unwrap().0;
    let (hx2, hy2) = (hr2[0] + hr2[2] * 0.5, hr2[1] + hr2[3] * 0.5);
    h.runtime_mut().pointer_down(hx2, hy2);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx2 + 300.0, hy2);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(hx2 + 300.0, hy2);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp-r").unwrap().0[2] - 160.0).abs() < 1.5);
    assert!((h.state().last_w - 160.0).abs() < 1.0);

    // Drag bottom panel up past max_size (200) and down past min_size (80)
    let hb = h.presented("dp-b/handle").unwrap().0;
    let (bx, by) = (hb[0] + hb[2] * 0.5, hb[1] + hb[3] * 0.5);
    h.runtime_mut().pointer_down(bx, by);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx, by - 200.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx, by - 200.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp-b").unwrap().0[3] - 200.0).abs() < 1.5);
    assert!((h.state().last_h - 200.0).abs() < 1.0);

    let hb2 = h.presented("dp-b/handle").unwrap().0;
    let (bx2, by2) = (hb2[0] + hb2[2] * 0.5, hb2[1] + hb2[3] * 0.5);
    h.runtime_mut().pointer_down(bx2, by2);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx2, by2 + 250.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx2, by2 + 250.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp-b").unwrap().0[3] - 80.0).abs() < 1.5);
    assert!((h.state().last_h - 80.0).abs() < 1.0);

    // Collapse & expand right panel
    h.click_key("dp-r/toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.presented("dp-r").unwrap().0[2] <= 26.0);
    h.click_key("dp-r/toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.presented("dp-r").unwrap().0[2] - 160.0).abs() < 1.5);
    h.assert_no_duplicate_keys();
}

#[test]
fn code_block_and_snippet_copy_hover_reset_line_numbers_wrap() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w(420.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    CodeBlock::new(
                        "cb",
                        "fn main() {\n    println!(\"hello_world_long_identifier_for_wrap\");\n}",
                    )
                    .language("rust")
                    .title("main.rs")
                    .line_numbers(true)
                    .wrap_lines(false)
                    .variant(BlockVariant::Outlined)
                    .build(cx),
                )
                .child(
                    Snippet::new("sn", "cargo test --workspace")
                        .prefix("$")
                        .variant(BlockVariant::Filled)
                        .build(cx),
                )
        },
        (480.0, 320.0),
    );
    let host = h.host();

    // CodeBlock copy + zero background timer + pointer leave reset
    h.click_key("cb/copy");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert!(
        host.clipboard_text()
            .as_deref()
            .is_some_and(|t| t.contains("println!"))
    );
    assert!(h.next_wake().is_none(), "CodeBlock copy must use zero background timers");
    h.move_to(470.0, 310.0);
    h.pump_until_idle(1.0 / 60.0, 20);
    let cb_lbl = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("cb/copy"))
        .and_then(|e| e.label);
    assert_eq!(cb_lbl.as_deref(), Some("Copy code"));

    // Toggle line numbers off and back on
    let has_line_3 = |hs: &RuneTestHarness<()>| {
        hs.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.trim() == "3"))
    };
    assert!(has_line_3(&h), "line numbers initially visible");
    h.click_key("cb/line-numbers");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!has_line_3(&h), "line numbers toggled off");
    h.click_key("cb/line-numbers");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(has_line_3(&h), "line numbers toggled back on");

    // Toggle soft wrap twice cleanly
    let wrap_tip = |hs: &RuneTestHarness<()>| {
        hs.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some("cb/wrap"))
            .and_then(|e| e.label)
    };
    let before_wrap = wrap_tip(&h);
    h.click_key("cb/wrap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_ne!(wrap_tip(&h), before_wrap, "wrap toggle must flip state/label");

    // Snippet copy + hover reset + zero timer
    h.click_key("sn/copy");
    h.pump_until_idle(1.0 / 60.0, 20);
    assert_eq!(host.clipboard_text().as_deref(), Some("cargo test --workspace"));
    assert!(h.next_wake().is_none(), "Snippet copy must use zero background timers");
    h.move_to(470.0, 310.0);
    h.pump_until_idle(1.0 / 60.0, 20);
    let sn_lbl = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("sn/copy"))
        .and_then(|e| e.label);
    assert_eq!(sn_lbl.as_deref(), Some("Copy"));
    h.assert_no_duplicate_keys();
}

#[test]
fn search_bar_realtime_filter_and_clear_restore() {
    #[derive(Default)]
    struct S {
        edit: TextEdit,
        query: String,
    }
    const ITEMS: [&str; 4] = ["button-spec", "cascader-docs", "table-perf", "tooltip-arrow"];
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            let q = st.query.to_ascii_lowercase();
            let matches: Vec<&str> = ITEMS
                .iter()
                .copied()
                .filter(|item| q.is_empty() || item.contains(&q))
                .collect();
            col()
                .w(360.0)
                .padding(16.0)
                .gap(8.0)
                .child(
                    SearchBar::new("sb")
                        .allow_clear(true)
                        .on_change::<S>(|s, val, _| s.query = val.to_owned())
                        .on_clear::<S>(|s, _| {
                            s.edit = TextEdit::default();
                            s.query.clear();
                        })
                        .build(cx),
                )
                .children(matches.into_iter().map(|m| text(m).key(format!("res-{m}"))))
        },
        (420.0, 240.0),
    );

    assert!(h.find("res-button-spec").is_some());
    assert!(h.find("res-table-perf").is_some());

    h.click_key("sb/input");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.type_text("tab");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("res-table-perf").is_some());
    assert!(h.find("res-button-spec").is_none());
    assert!(h.find("res-cascader-docs").is_none());

    h.click_key("sb/clear");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().query.is_empty());
    assert!(h.find("res-button-spec").is_some());
    assert!(h.find("res-cascader-docs").is_some());
    assert!(h.find("res-table-perf").is_some());
    assert!(h.find("res-tooltip-arrow").is_some());
}

#[test]
fn thought_chain_and_thinking_panel_step_and_panel_toggle() {
    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w(480.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    ThoughtChain::new(
                        "tc",
                        vec![ThoughtStep::new("plan", "Scan workspace")
                            .status(ThoughtStepStatus::Success)
                            .duration_ms(45)
                            .input("{\"glob\":\"*.rs\"}")
                            .output("{\"count\":12}")],
                    )
                    .build(cx),
                )
                .child(
                    ThinkingPanel::new("tp")
                        .total_duration_ms(180)
                        .default_expand(true)
                        .steps(vec![ThoughtStep::new("verify", "Check parity")
                            .status(ThoughtStepStatus::Success)
                            .duration_ms(135)
                            .output("OK")])
                        .build(cx),
                )
        },
        (520.0, 420.0),
    );

    // Step I/O details start collapsed -> click to expand -> click to collapse
    assert!(h.find("tc/step-plan/body").is_none());
    h.click_key("tc/step-plan/hdr");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("tc/step-plan/body").is_some());
    assert!(h.find("tc/step-plan/input").is_some());
    assert!(h.find("tc/step-plan/output").is_some());
    h.click_key("tc/step-plan/hdr");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("tc/step-plan/body").is_none());

    // ThinkingPanel starts expanded -> click header collapses -> click header expands
    assert!(h.find("tp/body").is_some());
    h.click_key("tp/header");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("tp/body").is_none());
    h.click_key("tp/header");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.find("tp/body").is_some());
    assert!(h.next_wake().is_none());
}
