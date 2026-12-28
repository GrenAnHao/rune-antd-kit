//! Headless `RuneTestHarness` end-to-end integration tests for `antd-desktop`'s `Markdown`,
//! `SyntaxMarkdown`, universal `BlockChrome`, and `MarkdownComponents` extension registry.

#![forbid(unsafe_code)]

use antd_rune::desktop::{
    BlockChrome, BlockVariant, Markdown, MarkdownCase, MarkdownCitation, MarkdownComponents,
    MarkdownVariant, SyntaxMarkdown, block_icon_button,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use rune::{Key, TxHandler, col, row, text};

const INLINE_SVG_URI: &str = "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%22240%22%20height%3D%2280%22%3E%3Crect%20width%3D%22240%22%20height%3D%2280%22%20fill%3D%22%231677ff%22%2F%3E%3C%2Fsvg%3E";

fn first_checkbox_checked(tree: &rune::rune_json::Value) -> Option<bool> {
    if matches!(tree["role"].as_str(), Some("checkbox" | "check-box")) {
        if let Some(states) = tree["states"].as_array() {
            if states.iter().any(|s| s.as_str() == Some("checked")) {
                return Some(true);
            }
            if states.iter().any(|s| s.as_str() == Some("unchecked")) {
                return Some(false);
            }
        }
        return tree["checked"]
            .as_bool()
            .or_else(|| tree["state"]["checked"].as_bool());
    }
    tree["children"]
        .as_array()?
        .iter()
        .find_map(first_checkbox_checked)
}

#[test]
fn markdown_8way_matrix_light_dark_dense_locales() {
    let md_src = "# Heading\n\n> [!NOTE]\n> Callout text.\n\n| A | B |\n| - | - |\n| 1 | 2 |\n";
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1024.0, 760.0),
            ..MatrixConfig::default()
        },
        |_| (),
        move |_, cx| {
            col().w_full().padding(16.0).child(
                Markdown::new("md-mtx", md_src)
                    .variant(MarkdownVariant::Chat)
                    .full_featured_code_block(true)
                    .build(cx),
            )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(is_zh_cn_tag(h.locale().lang_tag()), zh);
            let expected_alert = if zh { "说明" } else { "Note" };
            assert!(
                h.elements()
                    .into_iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some(expected_alert)),
                "expected localized alert heading `{expected_alert}` in {}",
                variant.id()
            );
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(h.next_wake().is_none(), "static Markdown must idle at 0 FPS");
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn markdown_code_block_copy_wrap_collapse_and_no_sticky_focus() {
    #[derive(Default)]
    struct AppState {
        copied: Vec<(String, String)>,
    }

    let src = "```rust\nfn answer() -> usize { 42 }\n```\n";
    let mut h = RuneTestHarness::new(
        AppState::default(),
        move |_, cx| {
            col().w_full().padding(16.0).child(
                Markdown::new("md-code", src)
                    .full_featured_code_block(true)
                    .on_copy_code::<AppState>(|st, lang, code, _| {
                        st.copied.push((lang.to_owned(), code.to_owned()));
                    })
                    .build(cx),
            )
        },
        (960.0, 640.0),
    );
    let host = h.host();
    h.assert_no_duplicate_keys();

    // Header uses pretty language display name "Rust" (not raw lowercase "rust")
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Rust")),
        "expected pretty language title `Rust` in BlockChrome header"
    );

    // Copy code via unified BlockChrome key
    h.click_key("md-code/code-0-0/copy");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(h.state().copied.len(), 1);
    assert_eq!(h.state().copied[0].0, "rust");
    assert!(h.state().copied[0].1.contains("fn answer()"));
    assert_eq!(
        host.clipboard_text().as_deref(),
        Some("fn answer() -> usize { 42 }")
    );
    let copy_label_copied = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("md-code/code-0-0/copy"))
        .and_then(|e| e.label);
    assert_eq!(copy_label_copied.as_deref(), Some("Copied"));
    h.assert_no_sticky_mouse_focus();

    // Pointer leave clears copied checkmark back to "Copy code" with 0-FPS idle
    h.move_to(900.0, 600.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    let copy_label_reset = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("md-code/code-0-0/copy"))
        .and_then(|e| e.label);
    assert_eq!(copy_label_reset.as_deref(), Some("Copy code"));
    assert!(h.next_wake().is_none());

    // Toggle line wrap
    h.click_key("md-code/code-0-0/wrap");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.presented("md-code/code-0-0/wrap").is_some());

    // Collapse & expand code body via far-right expand-toggle button
    h.click_key("md-code/code-0-0/expand-toggle");
    h.pump_until_idle(1.0 / 60.0, 60);
    let has_code_after_collapse = h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("fn answer")));
    assert!(!has_code_after_collapse, "collapsed code block must hide body");

    h.click_key("md-code/code-0-0/expand-toggle");
    h.pump_until_idle(1.0 / 60.0, 60);
    let has_code_after_expand = h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("fn answer")));
    assert!(has_code_after_expand, "expanded code block must show body");
    assert!(h.next_wake().is_none());
}

#[test]
fn markdown_alerts_details_table_copy_and_nested_interactive_tasks() {
    let src = "\
> [!NOTE]
> Alpha

> [!TIP]
> Beta

> [!IMPORTANT]
> Gamma

> [!WARNING]
> Delta

> [!CAUTION]
> Epsilon

<details>
<summary>Toggle Panel</summary>

- [ ] Nested task inside details

</details>

- [ ] First task
- [x] Second task

| ColA | ColB |
| --- | --- |
| v1 | v2 |
";

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col().w_full().padding(16.0).child(
                Markdown::new("md-gfm", src)
                    .interactive_tasks::<()>()
                    .build(cx),
            )
        },
        (960.0, 960.0),
    );
    let host = h.host();
    h.assert_no_duplicate_keys();

    // All 5 GFM alerts visible
    for heading in ["Note", "Tip", "Important", "Warning", "Caution"] {
        assert!(
            h.elements()
                .into_iter()
                .any(|e| !e.exiting && e.text.as_deref() == Some(heading)),
            "missing alert heading `{heading}`"
        );
    }

    // Details initially closed -> click summary -> opens and shows nested interactive checkbox
    assert!(!h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("Nested task inside details"))));
    let summary_key = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.ends_with("-summary")))
        .and_then(|e| e.key)
        .expect("details summary key");
    h.click_key(&summary_key);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("Nested task inside details"))));

    // Toggle the FIRST visible checkbox (inside `<details>`!) to verify nested task editing works
    let first_cb = h
        .elements()
        .into_iter()
        .find(|e| e.role == "checkbox")
        .expect("nested task checkbox inside details");
    let before_tree = h.runtime().accessibility_json();
    let was_checked = first_checkbox_checked(&before_tree).unwrap_or_else(|| {
        panic!("missing checked flag on nested checkbox: {before_tree}")
    });
    let [cx0, cy0, cw, ch] = first_cb.rect;
    h.click_at(cx0 + cw * 0.5, cy0 + ch * 0.5);
    h.pump_until_idle(1.0 / 60.0, 60);
    let after_tree = h.runtime().accessibility_json();
    let is_checked = first_checkbox_checked(&after_tree).unwrap_or_else(|| {
        panic!("missing checked flag after nested toggle: {after_tree}")
    });
    assert_eq!(is_checked, !was_checked, "checkbox inside <details> must toggle");

    // Hover table copy pill and click Copy Table TSV
    let table_copy_key = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.contains("table-") && k.ends_with("/copy")))
        .and_then(|e| e.key)
        .expect("table copy key");
    h.click_key(&table_copy_key);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(host.clipboard_text().as_deref(), Some("ColA\tColB\nv1\tv2"));
}

#[test]
fn markdown_universal_block_chrome_and_custom_sub_renderers() {
    #[derive(Default)]
    struct ExtState {
        custom_action_clicks: usize,
        mounted: bool,
        src: String,
        streaming: bool,
    }

    let full_src = "\
<antThinking duration=\"0.8s\">
Thought with **bold** detail.
</antThinking>

<antArtifact identifier=\"art-1\" title=\"Custom Artifact\" open>
Inside artifact:

- [ ] Artifact task
</antArtifact>

> [!SUMMARY] Custom Digest
> Summary alert body.

> [!NOTE]
> Standard alert fallback.

```metric title=\"KPI Card\"
Latency: 1.2ms
```

```metric
```

```rust title=\"src/ext.rs\"
fn ext() {}
```
";
    let partial_src = "<antThinking duration=\"0.2s\">\nStill streaming thought";

    let build_components = || {
        MarkdownComponents::new()
            .tag_renderer("antThinking", |ctx, cx| {
                let dur = ctx.attrs.get("duration").cloned().unwrap_or_default();
                let title = if ctx.unclosed {
                    format!("Thinking... {dur}")
                } else {
                    format!("Thought {dur}")
                };
                BlockChrome::new(ctx.key.clone(), title)
                    .variant(BlockVariant::Filled)
                    .default_expand(ctx.unclosed)
                    .copy_text(ctx.inner.to_owned())
                    .body(col().w_full().padding(8.0).child(ctx.render_inner(cx)))
                    .build(cx)
            })
            .tag_renderer("antArtifact", |ctx, cx| {
                let title = ctx
                    .attrs
                    .get("title")
                    .cloned()
                    .unwrap_or_else(|| "Artifact".to_owned());
                BlockChrome::new(ctx.key.clone(), title)
                    .variant(BlockVariant::Outlined)
                    .default_expand(ctx.attrs.contains_key("open"))
                    .copy_text(ctx.inner.to_owned())
                    .body(col().w_full().padding(8.0).child(ctx.render_inner(cx)))
                    .build(cx)
            })
            .alert_renderer(|ctx, cx| {
                if ctx.kind_tag == "SUMMARY" {
                    Some(
                        col()
                            .key(ctx.key.clone())
                            .w_full()
                            .padding(10.0)
                            .child(text(ctx.title.unwrap_or("Digest").to_owned()))
                            .child(ctx.render_body(cx)),
                    )
                } else {
                    None
                }
            })
            .fence_renderer("metric", |ctx, cx| {
                if ctx.source.trim().is_empty() {
                    return None; // Fallback to built-in BlockChrome code block
                }
                Some(
                    BlockChrome::new(
                        ctx.key.clone(),
                        ctx.title.unwrap_or("Metric").to_owned(),
                    )
                    .variant(ctx.variant)
                    .full_featured(ctx.full_featured)
                    .copy_text(ctx.source.to_owned())
                    .body(col().padding(8.0).child(text(ctx.source.trim().to_owned())))
                    .build(cx),
                )
            })
            .code_actions_render(|meta, actx, cx| {
                let run_btn = block_icon_button(
                    cx,
                    format!("{}/custom-run", meta.key),
                    "Custom Run",
                    &antd_primitives::core_icons::EYE,
                    None,
                    TxHandler::from_erased(|sa, _| {
                        sa.downcast::<ExtState>().custom_action_clicks += 1;
                    }),
                );
                row()
                    .gap(2.0)
                    .center_y()
                    .child(run_btn)
                    .child(actx.default_actions.clone())
            })
    };

    let comps = build_components();
    let mut h = RuneTestHarness::new(
        ExtState {
            custom_action_clicks: 0,
            mounted: true,
            src: partial_src.to_owned(),
            streaming: true,
        },
        move |st, cx| {
            if !st.mounted {
                return col().w_full().h(200.0);
            }
            col().w_full().padding(16.0).child(
                Markdown::new("md-ext", &st.src)
                    .full_featured_code_block(true)
                    .animated(st.streaming)
                    .interactive_tasks::<ExtState>()
                    .components(comps.clone())
                    .build(cx),
            )
        },
        (1024.0, 960.0),
    );
    h.pump_until_idle(1.0 / 60.0, 60);
    h.assert_no_duplicate_keys();

    // Streaming unclosed `<antThinking>` renders expanded with unclosed title
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("Thinking... 0.2s")));

    // Switch to complete document
    h.update_state(|st, _| {
        st.src = full_src.to_owned();
        st.streaming = false;
    });
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.pump_until_idle(1.0 / 60.0, 60);
    h.assert_no_duplicate_keys();

    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Thought 0.8s")),
        "missing Thought 0.8s; texts={:?}",
        h.elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
    );
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("Custom Artifact")));
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("Custom Digest")));
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("Note")));
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("KPI Card")));
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("src/ext.rs")));

    // Click custom `code_actions_render` button on built-in Rust code block
    let run_key = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.ends_with("/custom-run")))
        .and_then(|e| e.key)
        .expect("custom-run action key");
    h.click_key(&run_key);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(h.state().custom_action_clicks, 1);

    // Custom fence copy & collapse via universal BlockChrome
    let kpi_copy = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.contains("/fence-") && k.ends_with("/copy")))
        .and_then(|e| e.key)
        .expect("metric fence copy key");
    h.click_key(&kpi_copy);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(h.host().clipboard_text().as_deref(), Some("Latency: 1.2ms"));

    // Empty `metric` fence returned None -> fell back to built-in BlockChrome code block
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Metric")),
        "empty metric fence returning None must fall back to BlockChrome code header"
    );

    // Verify 0-FPS idle and clean WidgetStore GC on unmount
    assert!(h.next_wake().is_none());
    h.update_state(|st, _| st.mounted = false);
    h.pump_grace_epochs(1.0 / 60.0);
    h.assert_store_gc_clean(1);
}

#[test]
fn markdown_streaming_prose_code_mermaid_and_reduced_motion_settle() {
    #[derive(Default)]
    struct StreamState {
        src: String,
        streaming: bool,
        motion: bool,
    }

    let full = "Hello **streaming** world\n\n```mermaid\nflowchart LR\n  A[In] --> B[Out]\n```\n";
    let partial = "Hello **stream\n\n```mermaid\nflowchart LR\n  A[In] --> B[";

    let mut h = RuneTestHarness::new(
        StreamState {
            src: partial.to_owned(),
            streaming: true,
            motion: true,
        },
        |st, cx| {
            let mut theme = cx.theme().clone();
            theme.motion = st.motion;
            let themed = cx.with_theme(theme);
            col().w_full().padding(16.0).child(
                Markdown::new("md-str", &st.src)
                    .variant(MarkdownVariant::Chat)
                    .animated(st.streaming)
                    .build(&themed),
            )
        },
        (960.0, 640.0),
    );
    h.assert_no_duplicate_keys();

    // Paused mid-stream with no external tick stays idle at 0 FPS
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(
        h.next_wake().is_none(),
        "paused mid-stream Markdown should idle at 0 FPS"
    );

    // Reduced motion completes in a single settle cycle
    h.update_state(|st, _| {
        st.motion = false;
        st.src = full.to_owned();
        st.streaming = false;
    });
    h.pump_until_idle(1.0 / 60.0, 60);
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none());
}

#[test]
fn markdown_citations_footnotes_links_and_feature_fallbacks() {
    #[derive(Default)]
    struct RefState {
        clicked_links: Vec<String>,
        clicked_cites: Vec<String>,
    }

    let src = "Read claim[^f1] and source [1] or [Docs](https://example.com).\n\n```mermaid\nflowchart LR\n  X --> Y\n```\n\n$$x^2$$\n\n[^f1]: Footnote body text.\n";
    let cites = vec![
        MarkdownCitation::new("Example Source", "https://example.com/src")
            .domain("example.com")
            .snippet("Citation snippet"),
    ];

    let mut h = RuneTestHarness::new(
        RefState::default(),
        move |_, cx| {
            col().w_full().padding(16.0).child(
                Markdown::new("md-ref", src)
                    .citations(cites.clone())
                    .enable_latex(false)
                    .enable_mermaid(false)
                    .search_highlight("claim", MarkdownCase::Insensitive)
                    .on_link::<RefState>(|st, url, _| st.clicked_links.push(url.to_owned()))
                    .on_citation_click::<RefState>(|st, c, _| st.clicked_cites.push(c.url.clone()))
                    .build(cx),
            )
        },
        (960.0, 800.0),
    );
    h.assert_no_duplicate_keys();

    // Footnote body & citation card rendered
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("Footnote body text.")));
    h.click_key("md-ref/cite-card-1");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_eq!(h.state().clicked_cites, vec!["https://example.com/src"]);

    // Click inline link Docs -> verify on_link callback
    if let Some((lx, ly)) = h.runtime().find("https://example.com") {
        h.click_at(lx, ly);
        h.pump_until_idle(1.0 / 60.0, 60);
        assert_eq!(h.state().clicked_links, vec!["https://example.com"]);
    }

    // SyntaxMarkdown convenience wrapper also builds cleanly
    let sh = RuneTestHarness::new(
        (),
        |_, cx| {
            col()
                .w_full()
                .child(SyntaxMarkdown::new("smd", "Hello **world**").build(cx))
        },
        (640.0, 240.0),
    );
    sh.assert_no_duplicate_keys();
    assert!(sh.next_wake().is_none());
}

#[test]
fn markdown_inline_svg_image_lightbox_zoom_pan_escape_and_store_gc() {
    #[derive(Default)]
    struct ImgState {
        mounted: bool,
        preview_events: Vec<bool>,
    }

    let md_src = format!("![Inline SVG]({INLINE_SVG_URI})\n");
    let mut h = RuneTestHarness::new(
        ImgState {
            mounted: true,
            preview_events: Vec::new(),
        },
        move |st, cx| {
            if !st.mounted {
                return col().w_full().h(200.0);
            }
            col().w_full().padding(16.0).child(
                Markdown::new("md-img", &md_src)
                    .on_image_preview_change::<ImgState>(|s, open, _| {
                        s.preview_events.push(open);
                    })
                    .build(cx),
            )
        },
        (960.0, 720.0),
    );
    h.pump_until_idle(1.0 / 60.0, 60);
    h.assert_no_duplicate_keys();

    let trig_key = h
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("md-img/img-")))
        .and_then(|e| e.key)
        .expect("image trigger button key");

    // Open lightbox via keyboard so focus return is testable.
    h.press_key(Key::Tab);
    let a11y_dbg = h.runtime().accessibility_json();
    let focused_key = h.runtime().presented_focus_key().map(str::to_owned);
    assert_eq!(
        focused_key.as_deref(),
        Some(trig_key.as_str()),
        "has_focus={}, a11y={a11y_dbg}",
        h.has_focus()
    );
    h.press_key(Key::Enter);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.presented("md-img/lightbox").is_some());
    assert_eq!(h.state().preview_events, vec![true]);

    // Zoom in
    h.click_key("md-img/lb-zin");
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h
        .elements()
        .into_iter()
        .any(|e| !e.exiting && e.text.as_deref() == Some("125%")));

    // Drag pan + Escape cancel rollback
    let (stage_rect, _) = h.presented("md-img/lightbox-stage").expect("stage rect");
    h.drag_and_cancel_with_escape("md-img/lightbox-stage", (80.0, 50.0), 5);
    h.pump_until_idle(1.0 / 60.0, 60);
    let (after_cancel, _) = h.presented("md-img/lightbox-stage").expect("stage after cancel");
    assert!(
        (after_cancel[0] - stage_rect[0]).abs() < 2.0
            && (after_cancel[1] - stage_rect[1]).abs() < 2.0,
        "Escape during pan drag must restore start position"
    );

    // Escape closes lightbox and returns focus to trigger
    h.press_key(Key::Escape);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert!(h.presented("md-img/lightbox").is_none());
    assert_eq!(h.state().preview_events, vec![true, false]);
    h.assert_focus_returned(&trig_key);

    // Verify WidgetStore GC reclaims unmounted entries (1 preserved `__markdown_math` client remains)
    h.update_state(|st, _| st.mounted = false);
    h.pump_grace_epochs(1.0 / 60.0);
    h.assert_store_gc_clean(1);
}
