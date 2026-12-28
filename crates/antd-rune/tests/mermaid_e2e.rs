//! Headless `RuneTestHarness` end-to-end integration tests for `antd-desktop`'s `Mermaid` and
//! `SyntaxMermaid` components.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::rc::Rc;

use antd_rune::desktop::{
    Mermaid, MermaidTheme, MermaidVariant, SyntaxMermaid,
};
use antd_rune::host::HeadlessHost;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use rune::{Key, col, el, row};

const FLOW_SRC: &str = "flowchart LR\n  A[Start] --> B[End]\n";
const SEQ_SRC: &str = "sequenceDiagram\n  Alice->>Bob: Hello\n  Bob-->>Alice: Hi\n";
const PIE_SRC: &str = "pie title Split\n  \"A\" : 3\n  \"B\" : 7\n";

#[test]
fn mermaid_8way_matrix_light_dark_dense_locales() {
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1024.0, 760.0),
            ..MatrixConfig::default()
        },
        |_| (),
        |_, cx| {
            col()
                .w_full()
                .padding(16.0)
                .child(
                    Mermaid::new("mm-mtx", FLOW_SRC)
                        .full_featured(true)
                        .show_code_toggle(true)
                        .exportable(true)
                        .build(cx),
                )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(is_zh_cn_tag(h.locale().lang_tag()), zh);
            let expected_title = if zh { "Mermaid 图表" } else { "Mermaid" };
            assert!(
                h.elements()
                    .into_iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some(expected_title)),
                "expected localized title `{expected_title}` in {}",
                variant.id()
            );
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(h.next_wake().is_none(), "static Mermaid must idle at 0 FPS");
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn mermaid_multiple_instances_have_zero_duplicate_keys() {
    let h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w_full()
                .gap(12.0)
                .padding(16.0)
                .child(Mermaid::new("mm-1", FLOW_SRC).theme(MermaidTheme::Default).build(cx))
                .child(Mermaid::new("mm-2", SEQ_SRC).theme(MermaidTheme::TokyoNight).build(cx))
                .child(Mermaid::new("mm-3", PIE_SRC).theme(MermaidTheme::ClassicLight).build(cx))
        },
        (1024.0, 900.0),
    );
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn mermaid_full_featured_copy_export_toggle_expand_and_custom_action() {
    #[derive(Default)]
    struct TestState {
        copied: Vec<String>,
        exported_svgs: Vec<String>,
        expanded_events: Vec<bool>,
        custom_clicks: usize,
    }

    let host = HeadlessHost::new();
    host.push_save_file(PathBuf::from("nonexistent_dir_for_test/diagram.svg"));
    let host_rc: Rc<dyn DesktopHost> = Rc::new(host.clone());

    let mut h = RuneTestHarness::new(
        TestState::default(),
        move |_, base_cx| {
            let cx = base_cx.with_host(Rc::clone(&host_rc));
            col().w_full().padding(16.0).child(
                Mermaid::new("mm-ff", SEQ_SRC)
                    .full_featured(true)
                    .file_name("flow.mmd")
                    .show_code_toggle(true)
                    .exportable(true)
                    .on_copy::<TestState>(|s, src, _| s.copied.push(src.to_owned()))
                    .on_export_svg::<TestState>(|s, svg, _| s.exported_svgs.push(svg.to_owned()))
                    .on_expand_change::<TestState>(|s, exp, _| s.expanded_events.push(exp))
                    .actions_render(|act, _scx| {
                        row()
                            .gap(4.0)
                            .child(act.original_node.clone())
                            .child(
                                el().key("custom-act")
                                    .role("button")
                                    .label("Custom")
                                    .size(26.0, 26.0)
                                    .focusable(true)
                                    .keyboard_focus_only()
                                    .on_press(|s: &mut TestState| s.custom_clicks += 1),
                            )
                    })
                    .build(&cx),
            )
        },
        (960.0, 720.0),
    );
    h.assert_no_duplicate_keys();

    // Copy writes trimmed source to HeadlessHost clipboard and invokes callback.
    h.click_key("mm-ff/copy");
    h.assert_no_sticky_mouse_focus();
    assert_eq!(host.clipboard_text().as_deref(), Some(SEQ_SRC.trim()));
    assert_eq!(h.state().copied, vec![SEQ_SRC.trim().to_owned()]);
    assert!(h.state().expanded_events.is_empty(), "clicking copy must not toggle expand");

    // Export SVG invokes callback with valid <svg and records save dialog options.
    h.click_key("mm-ff/export");
    h.assert_no_sticky_mouse_focus();
    assert_eq!(h.state().exported_svgs.len(), 1);
    assert!(h.state().exported_svgs[0].starts_with("<svg"));
    let reqs = host.dialog_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].file_name.as_deref(), Some("flow.svg"));

    // Custom action fires without toggling expand.
    h.click_key("custom-act");
    assert_eq!(h.state().custom_clicks, 1);
    assert!(h.state().expanded_events.is_empty());

    // Source/diagram toggle switches body to monospace source.
    assert!(h.runtime().presented("mm-ff/diagram-trigger").is_some());
    h.click_key("mm-ff/code-toggle");
    assert!(h.runtime().presented("mm-ff/source").is_some());
    assert!(h.runtime().presented("mm-ff/diagram-trigger").is_none());
    h.click_key("mm-ff/code-toggle");
    assert!(h.runtime().presented("mm-ff/diagram-trigger").is_some());

    // Collapse & expand toggles body cleanly.
    h.click_key("mm-ff/expand-toggle");
    assert!(h.runtime().presented("mm-ff/body").is_none());
    assert_eq!(h.state().expanded_events, vec![false]);
    h.click_key("mm-ff/expand-toggle");
    assert!(h.runtime().presented("mm-ff/body").is_some());
    assert_eq!(h.state().expanded_events, vec![false, true]);
    assert!(h.next_wake().is_none());
}

#[test]
fn mermaid_lightbox_zoom_pan_escape_and_focus_return() {
    #[derive(Default)]
    struct PreviewState {
        events: Vec<bool>,
    }

    let mut h = RuneTestHarness::new(
        PreviewState::default(),
        |_, cx| {
            col().w_full().padding(16.0).child(
                Mermaid::new("mm-lb", FLOW_SRC)
                    .on_preview_change::<PreviewState>(|s, open, _| s.events.push(open))
                    .build(cx),
            )
        },
        (1024.0, 760.0),
    );
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);

    // Open lightbox via keyboard so focus return is testable.
    h.press_key(Key::Tab);
    assert_eq!(h.runtime().presented_focus_key(), Some("mm-lb/diagram-trigger"));
    h.press_key(Key::Enter);
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lb/lightbox").is_some());
    assert_eq!(h.state().events, vec![true]);

    // Zoom in and verify toolbar updates readout from 100% -> 125%.
    h.click_key("mm-lb/lb-zin");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("125%")),
        "expected zoom readout 125% after zoom in"
    );

    // 1:1 drag pan + Escape cancels drag without closing the lightbox.
    let pre_drag = h
        .runtime()
        .presented("mm-lb/lightbox-stage")
        .expect("lightbox stage before drag")
        .0;
    let cx0 = pre_drag[0] + pre_drag[2] * 0.5;
    let cy0 = pre_drag[1] + pre_drag[3] * 0.5;
    {
        let rt = h.runtime_mut();
        rt.pointer_move(cx0, cy0);
        rt.pointer_down(cx0, cy0);
        rt.pointer_move(cx0 + 60.0, cy0 + 40.0);
        let _ = rt.frame(1.0 / 60.0);
        let mid_drag = rt
            .presented("mm-lb/lightbox-stage")
            .expect("lightbox stage mid drag")
            .0;
        assert!(
            (mid_drag[0] - (pre_drag[0] + 60.0)).abs() < 2.0,
            "drag pan must track pointer 1:1: mid={mid_drag:?} pre={pre_drag:?}"
        );
        let esc = rune::KeyEvent {
            key: Key::Escape,
            mods: rune::Mods::default(),
        };
        rt.key(esc.clone());
        let _ = rt.key_up(esc);
        let _ = rt.frame(1.0 / 60.0);
        rt.pointer_up(cx0 + 60.0, cy0 + 40.0);
        let _ = rt.frame(1.0 / 60.0);
    }
    assert!(
        h.runtime().presented("mm-lb/lightbox").is_some(),
        "Escape during drag must cancel drag, not close lightbox"
    );
    h.pump_until_idle(1.0 / 60.0, 60);
    let post_cancel = h
        .runtime()
        .presented("mm-lb/lightbox-stage")
        .expect("lightbox stage post cancel")
        .0;
    assert!(
        (post_cancel[0] - pre_drag[0]).abs() < 2.0
            && (post_cancel[1] - pre_drag[1]).abs() < 2.0,
        "Escape cancel must restore pre-drag pan: post={post_cancel:?} pre={pre_drag:?}"
    );

    // Reset returns to 100%.
    h.click_key("mm-lb/lb-reset");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("100%")),
        "expected zoom readout 100% after reset"
    );

    // Escape closes modal and returns focus to diagram trigger, idling at 0 FPS.
    h.press_key(Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lb/lightbox").is_none());
    assert_eq!(h.state().events, vec![true, false]);
    h.assert_focus_returned("mm-lb/diagram-trigger");
    assert!(h.next_wake().is_none());
}

#[test]
fn mermaid_streaming_holds_valid_frame_and_settles_to_idle() {
    #[derive(Clone)]
    struct StreamState {
        src: String,
        animated: bool,
        max_items: usize,
    }

    let mut h = RuneTestHarness::new(
        StreamState {
            src: "flo".into(),
            animated: true,
            max_items: 400,
        },
        |st, cx| {
            col().w_full().padding(16.0).child(
                SyntaxMermaid::new("mm-str", st.src.clone())
                    .variant(MermaidVariant::Outlined)
                    .max_items(st.max_items)
                    .animated(st.animated)
                    .build(cx),
            )
        },
        (800.0, 600.0),
    );
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    // Partial header without newline (`"flo"`): quiet holder, no error fallback and no status box.
    assert!(h.runtime().presented("mm-str/diagram-host").is_some());
    assert!(h.runtime().presented("mm-str/card").is_none());
    assert!(h.runtime().presented("mm-str/status").is_none());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    // Header line complete but no nodes yet: still quiet holder with no error fallback.
    h.update_state(|st, tx| {
        st.src = "flowchart TD\n  A[Sta".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/diagram-host").is_some());
    assert!(h.runtime().presented("mm-str/card").is_none());
    assert!(h.runtime().presented("mm-str/status").is_none());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    // First valid complete line renders card via `try_render_streaming_fence`.
    h.update_state(|st, tx| {
        st.src = "flowchart TD\n  A[Start] --> B[End]\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/card").is_some());
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    // Incomplete trailing chunk holds last good diagram without flashing fallback.
    h.update_state(|st, tx| {
        st.src = "flowchart TD\n  A[Start] --> B[End]\n  B --> C{Incomp".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/card").is_some());
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());
    assert!(h.runtime().presented("n:C").is_none());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    // Reduced motion while streaming still uses `try_render_streaming_fence` with instant changes
    // and settles immediately in 1 frame with 0-FPS idle.
    h.set_motion(false);
    h.update_state(|st, tx| {
        st.src = "flowchart TD\n  A[Start] --> B[End]\n  B --> C[Done]\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    assert!(h.runtime().presented("mm-str/card").is_some());
    assert!(h.runtime().presented("n:C").is_some());
    assert!(h.runtime().presented("mm-str/fallback").is_none());
    assert!(
        h.next_wake().is_none(),
        "reduced-motion streaming update must settle immediately to 0-FPS idle"
    );

    // Finalizing (`animated = false`) forgets fence and settles via `render_streamed` to 0-FPS idle.
    h.set_motion(true);
    h.update_state(|st, tx| {
        st.src = "flowchart TD\n  A[Start] --> B[End]\n  B --> C[Done]\n".into();
        st.animated = false;
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/card").is_some());
    assert!(h.runtime().presented("n:C").is_some());
    assert!(h.next_wake().is_none());

    // Recoverable `max_items` overflow mid-stream is held directly by `rune-mermaid`'s `FenceId` cache.
    h.update_state(|st, tx| {
        st.max_items = 3;
        st.animated = true;
        st.src = "flowchart TD\r\n  A --> B\r\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    h.update_state(|st, tx| {
        st.src = "flowchart TD\r\n  A --> B\r\n  B --> C\r\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/card").is_some());
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());
    assert!(h.runtime().presented("n:C").is_none());
    assert!(h.runtime().presented("mm-str/fallback").is_none());

    // Once unsupported header line completes, `may_draw(prefix)` is false and fallback renders.
    h.update_state(|st, tx| {
        st.max_items = 400;
        st.src = "kanban\n  todo[Task]\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    assert!(h.runtime().presented("mm-str/fallback").is_some());
    assert!(h.runtime().presented("mm-str/card").is_none());
}

#[test]
fn mermaid_fallback_and_store_gc_clean() {
    #[derive(Default)]
    struct GcState {
        mounted: bool,
    }

    let mut h = RuneTestHarness::new(
        GcState { mounted: false },
        |st, cx| {
            let mut root = col().w_full().padding(16.0);
            if st.mounted {
                root = root
                    .child(
                        Mermaid::new("mm-fb-k", "kanban\n  todo[Task]")
                            .previewable(false)
                            .build(cx),
                    )
                    .child(
                        Mermaid::new("mm-fb-bad", "flowchart LR\n  this is not valid syntax\n")
                            .previewable(false)
                            .build(cx),
                    );
            }
            root
        },
        (800.0, 600.0),
    );
    let baseline = h.store().active_entry_count();
    h.state_mut().mounted = true;
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.runtime().presented("mm-fb-k/fallback").is_some());
    assert!(h.runtime().presented("mm-fb-bad/fallback").is_some());

    h.state_mut().mounted = false;
    h.pump_grace_epochs(1.0 / 60.0);
    h.assert_store_gc_clean(baseline);
}

#[test]
fn mermaid_pause_collapse_code_toggle_lightbox_reset_and_theme_invalidation() {
    #[derive(Clone)]
    struct LifecycleState {
        src: String,
        animated: bool,
        expanded: bool,
        theme: MermaidTheme,
    }

    let mut h = RuneTestHarness::new(
        LifecycleState {
            src: "flowchart TD\n  A[Start] --> B[End]\n  B --> C{Half".into(),
            animated: true,
            expanded: true,
            theme: MermaidTheme::Default,
        },
        |st, cx| {
            col().w_full().padding(16.0).child(
                Mermaid::new("mm-lc", st.src.clone())
                    .full_featured(true)
                    .show_code_toggle(true)
                    .expanded(st.expanded)
                    .theme(st.theme)
                    .variant(MermaidVariant::Outlined)
                    .animated(st.animated)
                    .actions_render(|act, _| {
                        // Record SVG presence via key marker: none while streaming, present once settled.
                        let marker = if act.svg.is_some() {
                            "mm-lc/has-svg"
                        } else {
                            "mm-lc/no-svg"
                        };
                        row()
                            .gap(2.0)
                            .child(act.original_node.clone())
                            .child(el().key(marker).size(1.0, 1.0))
                    })
                    .build(cx),
            )
        },
        (900.0, 700.0),
    );
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 90);
    // 1. Paused mid-stream (`animated = true` on partial line): holds valid diagram at 0-FPS idle.
    assert!(h.runtime().presented("mm-lc/card").is_some());
    assert!(h.runtime().presented("mm-lc/diagram-scroll").is_some());
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());
    assert!(h.runtime().presented("n:C").is_none());
    assert!(h.runtime().presented("mm-lc/fallback").is_none());
    assert!(h.runtime().presented("mm-lc/no-svg").is_some());
    assert!(h.runtime().presented("mm-lc/preview-btn").is_none());
    assert!(h.next_wake().is_none(), "paused mid-stream must idle at 0 FPS");

    // 2. Collapse while stream completes: forgets fence cleanly; re-expanding shows settled diagram.
    h.update_state(|st, tx| {
        st.expanded = false;
        st.animated = false;
        st.src = FLOW_SRC.into();
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/body").is_none());
    assert!(h.runtime().presented("mm-lc/card").is_none());

    h.update_state(|st, tx| {
        st.expanded = true;
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/card").is_some());
    assert!(h.runtime().presented("mm-lc/has-svg").is_some());
    assert!(h.runtime().presented("mm-lc/preview-btn").is_some());
    assert!(h.next_wake().is_none());

    // Show code while streaming ends, then switch back to diagram cleanly.
    h.update_state(|st, tx| {
        st.animated = true;
        st.src = "flowchart TD\n  A[One] --> B[Two]\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    h.click_key("mm-lc/code-toggle");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/source").is_some());

    h.update_state(|st, tx| {
        st.animated = false;
        st.src = FLOW_SRC.into();
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/source").is_some());

    h.click_key("mm-lc/code-toggle");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/card").is_some());
    assert!(h.runtime().presented("mm-lc/fallback").is_none());
    assert!(h.next_wake().is_none());

    // 3. Lightbox open -> restart streaming -> finish streaming: lightbox must NOT auto-reopen.
    h.click_key("mm-lc/diagram-trigger");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/lightbox").is_some());

    h.update_state(|st, tx| {
        st.animated = true;
        st.src = "flowchart TD\n  A[Start] --> B[End]\n".into();
        tx.animated();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/lightbox").is_none());

    h.update_state(|st, tx| {
        st.animated = false;
        st.src = "flowchart TD\n  A[Start] --> B[End]\n".into();
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(
        h.runtime().presented("mm-lc/lightbox").is_none(),
        "stale lightbox must not reopen automatically after streaming finishes"
    );

    // 4. Theme switch after streaming settles invalidates `settled_sig` cleanly and idles at 0 FPS.
    h.update_state(|st, tx| {
        st.theme = MermaidTheme::TokyoNight;
        tx.settle();
    });
    h.step(1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.runtime().presented("mm-lc/card").is_some());
    assert!(h.runtime().presented("mm-lc/fallback").is_none());
    assert!(h.next_wake().is_none());
}

#[test]
fn mermaid_borderless_is_transparent_and_wide_flowchart_uses_diagram_scroll() {
    const WIDE_FLOW: &str = "flowchart LR\n  N1[Step One] --> N2[Step Two] --> N3[Step Three] --> N4[Step Four] --> N5[Step Five] --> N6[Step Six] --> N7[Step Seven] --> N8[Step Eight]\n";

    let mut h = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w_full()
                .padding(16.0)
                .gap(16.0)
                .child(
                    Mermaid::new("mm-bl", FLOW_SRC)
                        .variant(MermaidVariant::Borderless)
                        .previewable(false)
                        .build(cx),
                )
                .child(
                    el().w(420.0).child(
                        Mermaid::new("mm-wide", WIDE_FLOW)
                            .variant(MermaidVariant::Outlined)
                            .max_width(420.0)
                            .previewable(false)
                            .build(cx),
                    ),
                )
        },
        (900.0, 700.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    h.assert_no_duplicate_keys();

    // 5. Static `Borderless` keeps truly transparent card background with diagram nodes rendered.
    let bl_card = h
        .runtime()
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("mm-bl/card"))
        .expect("mm-bl/card element must exist");
    assert_eq!(
        bl_card.fill.a, 0.0,
        "static Borderless card fill must stay transparent, got {:?}",
        bl_card.fill
    );
    assert!(h.runtime().presented("mm-bl/diagram-scroll").is_some());
    assert!(h.runtime().presented("n:A").is_some());
    assert!(h.runtime().presented("n:B").is_some());

    // 6. Wide flowchart inside narrow container mounts `diagram-scroll` and idles at 0 FPS.
    assert!(h.runtime().presented("mm-wide/diagram-scroll").is_some());
    assert!(h.runtime().presented("mm-wide/card").is_some());
    assert!(h.runtime().presented("mm-wide/fallback").is_none());
    assert!(h.next_wake().is_none());
}
