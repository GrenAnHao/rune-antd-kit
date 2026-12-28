//! Interactive Desktop Showcase for native `Markdown` (`desktop-markdown`).

use antd_rune::icons as core_icons;
use antd_rune::desktop::{
    BlockChrome, BlockVariant, Markdown, MarkdownCitation, MarkdownComponents, MarkdownVariant,
    block_icon_button,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, TxHandler, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub const MARKDOWN_STREAM_SAMPLE: &str = r#"### Streaming AI Response

Analyzing the **GPU pipeline** with zero-flicker open fences:

```rust
pub fn settle_frame(elapsed_ms: f32) -> bool {
    elapsed_ms <= 16.6
}
```

```mermaid
flowchart LR
  P[Prompt] --> T[Token Stream]
  T --> M[Markdown AST]
  M --> G[GPU Frame]
```

All blocks settled cleanly at **0-FPS idle**.
"#;

const SAMPLE_VARIANTS: &str = r#"# Ant Design Rune Markdown

Built on **rune-kit-core** with balanced typography presets, inline `code` chips, and *smooth* styling.

## Subheading Level 2

- **Default**: `16px / 1.8 / headerMultiple 1.0 / marginMultiple 2.0`
- **Chat**: `14px / 1.6 / headerMultiple 0.25 / marginMultiple 1.0`

> Pure Rust rendering without WebView, DOM, or external runtime.
"#;

const SAMPLE_CODE_MERMAID: &str = r#"```rust title="src/render_answer.rs"
use antd_rune::desktop::{Markdown, MarkdownVariant};

pub fn render_answer(source: &str, cx: &UiCtx) -> El {
    Markdown::new("reply", source)
        .variant(MarkdownVariant::Chat)
        .full_featured_code_block(true)
        .build(cx)
}
```

```diff
- let mode = RenderMode::Fallback;
+ let mode = RenderMode::NativeGpu;
+ let idle_fps = 0;
```

```mermaid
sequenceDiagram
  User->>Agent: Render Markdown
  Agent->>RuneKit: Parse + Highlight + Math
  RuneKit-->>User: 0-FPS Idle Frame
```
"#;

const SAMPLE_GFM_LATEX: &str = r#"### GFM Alerts & Disclosures

> [!NOTE]
> Native segmenter extracts alerts outside fenced code blocks.

> [!TIP]
> Hover over a table to reveal its floating Copy Table TSV action.

> [!IMPORTANT] Custom Priority
> Purple accent follows Ant Design light/dark contrast tokens.

> [!WARNING]
> Background LaTeX worker runs inside a sandboxed worker runtime.

> [!CAUTION]
> Keep `thread_local!` caches out of production widget state.

<details open>
<summary>Pipeline Checkpoints (Interactive Disclosure)</summary>

- [x] Fence-aware segment extraction
- [x] Interactive `WidgetStore` task overrides
- [ ] Review final DX12 visual capture

</details>

| Stage | Engine | Budget | Status |
| :--- | :--- | ---: | :---: |
| AST Parse | `rune-markdown` | 0.4 ms | Ready |
| Highlight | `rune-highlights` | 0.6 ms | Ready |
| Math | Sandboxed LaTeX | Off-thread | Ready |

Inline math $E = mc^2$ and $\sum_{i=1}^{n} i = \frac{n(n+1)}{2}$ plus display formula:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$
"#;

const SAMPLE_CITATIONS_MEDIA: &str = r#"The GPU renderer delivers deterministic layout[^layout] and sandboxed math[1] with zero WebView overhead[2].

![Vector Architecture Badge](data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%22420%22%20height%3D%22132%22%20viewBox%3D%220%200%20420%20132%22%3E%3Cdefs%3E%3ClinearGradient%20id%3D%22g%22%20x1%3D%220%22%20y1%3D%220%22%20x2%3D%221%22%20y2%3D%221%22%3E%3Cstop%20offset%3D%220%25%22%20stop-color%3D%22%231677ff%22%2F%3E%3Cstop%20offset%3D%22100%25%22%20stop-color%3D%22%23722ed1%22%2F%3E%3C%2FlinearGradient%3E%3C%2Fdefs%3E%3Crect%20width%3D%22420%22%20height%3D%22132%22%20rx%3D%2214%22%20fill%3D%22url(%23g)%22%2F%3E%3Crect%20x%3D%2222%22%20y%3D%2222%22%20width%3D%22376%22%20height%3D%2288%22%20rx%3D%2210%22%20fill%3D%22rgba(255%2C255%2C255%2C0.14)%22%20stroke%3D%22rgba(255%2C255%2C255%2C0.32)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2242%22%20width%3D%22140%22%20height%3D%2212%22%20rx%3D%226%22%20fill%3D%22rgba(255%2C255%2C255%2C0.92)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2264%22%20width%3D%22210%22%20height%3D%228%22%20rx%3D%224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.62)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2280%22%20width%3D%22170%22%20height%3D%228%22%20rx%3D%224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.42)%22%2F%3E%3Ccircle%20cx%3D%22340%22%20cy%3D%2266%22%20r%3D%2224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.20)%22%20stroke%3D%22rgba(255%2C255%2C255%2C0.65)%22%20stroke-width%3D%222%22%2F%3E%3Ccircle%20cx%3D%22337%22%20cy%3D%2263%22%20r%3D%228%22%20fill%3D%22none%22%20stroke%3D%22%23ffffff%22%20stroke-width%3D%222.5%22%2F%3E%3Cline%20x1%3D%22343%22%20y1%3D%2269%22%20x2%3D%22350%22%20y2%3D%2276%22%20stroke%3D%22%23ffffff%22%20stroke-width%3D%222.5%22%20stroke-linecap%3D%22round%22%2F%3E%3C%2Fsvg%3E)

[^layout]: Measured via Taffy layout with fixed-topology animation layers.
"#;

const SAMPLE_EXTENSIONS: &str = r#"<antThinking duration="1.2s">
Checking **frame budget** and verifying single-border `BlockChrome` composition before emitting the artifact card.
</antThinking>

<antArtifact identifier="gpu-budget" type="application/vnd.ant.card" title="GPU Frame Budget Artifact" open>
Every sub-renderer shares the same **universal `BlockChrome` base** with collapsible header, copy feedback reset, and AntTheme surfaces:

- [x] `code` / `diff` / disabled `mermaid` share `BlockChrome`
- [x] Nested Markdown renders inside `<antArtifact>` via `ctx.render_inner(cx)`
</antArtifact>

```metric title="Render Pipeline KPIs"
Frame CPU: 0.43 ms
Idle Power: 0 FPS
Cache Hits: 98.4%
```

```rust title="src/plugin.rs"
// Custom header actions plug straight into BlockChrome via `code_actions_render`.
pub fn register(c: MarkdownComponents) -> MarkdownComponents {
    c.fence_renderer("metric", render_metric_card)
}
```
"#;

fn build_extension_bundle(is_zh: bool) -> MarkdownComponents {
    MarkdownComponents::new()
        .tag_renderer("antThinking", move |ctx, cx| {
            let ant = cx.theme();
            let dur = ctx
                .attrs
                .get("duration")
                .map(|d| format!(" · {d}"))
                .unwrap_or_default();
            let title = if is_zh {
                format!("深度思考{dur}")
            } else {
                format!("Thinking{dur}")
            };
            let body = col()
                .w_full()
                .px(12.0)
                .py(10.0)
                .child(ctx.render_inner(cx));
            BlockChrome::new(ctx.key.clone(), title)
                .variant(BlockVariant::Filled)
                .icon(&core_icons::BULB)
                .icon_color(ant.primary.text)
                .default_expand(false)
                .copy_text(ctx.inner.to_owned())
                .body(body)
                .build(cx)
        })
        .tag_renderer("antArtifact", |ctx, cx| {
            let ant = cx.theme();
            let title = ctx
                .attrs
                .get("title")
                .map(String::as_str)
                .unwrap_or("Artifact");
            let id_badge = ctx
                .attrs
                .get("identifier")
                .map(|id| id.to_owned())
                .unwrap_or_default();
            let default_open = ctx.attrs.contains_key("open") || ctx.unclosed;
            let body = col()
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(6.0)
                .child(
                    if !id_badge.is_empty() {
                        row().gap(6.0).center_y().child(
                            el().px(6.0)
                                .py(1.0)
                                .radius(ant.border_radius_sm)
                                .fill(ant.primary.bg)
                                .child(
                                    text(format!("id: {id_badge}"))
                                        .font(ant.font_sm())
                                        .color(ant.primary.text),
                                ),
                        )
                    } else {
                        row()
                    },
                )
                .child(ctx.render_inner(cx));
            BlockChrome::new(ctx.key.clone(), title.to_owned())
                .variant(BlockVariant::Outlined)
                .icon(&core_icons::FILE_TEXT)
                .icon_color(ant.primary.text)
                .default_expand(default_open)
                .copy_text(ctx.inner.to_owned())
                .body(body)
                .build(cx)
        })
        .fence_renderer("metric", |ctx, cx| {
            let ant = cx.theme();
            let pairs: Vec<(&str, &str)> = ctx
                .source
                .lines()
                .filter_map(|line| {
                    let (k, v) = line.split_once(':')?;
                    Some((k.trim(), v.trim()))
                })
                .collect();
            if pairs.is_empty() {
                return None;
            }
            let mut grid = row().w_full().flex_wrap().gap(10.0).padding(12.0);
            for (label, val) in pairs {
                grid = grid.child(
                    col()
                        .grow(1.0)
                        .min_w(140.0)
                        .px(12.0)
                        .py(10.0)
                        .gap(2.0)
                        .radius(ant.border_radius)
                        .fill(ant.color_bg_container)
                        .border(1.0, ant.color_border_secondary)
                        .child(
                            text(label.to_owned())
                                .font(ant.font_sm())
                                .color(ant.color_text_secondary),
                        )
                        .child(
                            text(val.to_owned())
                                .font(ant.font_tabular(20.0))
                                .color(ant.primary.text),
                        ),
                );
            }
            Some(
                BlockChrome::new(
                    ctx.key.clone(),
                    ctx.title.unwrap_or("Metrics").to_owned(),
                )
                .variant(ctx.variant)
                .full_featured(ctx.full_featured)
                .icon(&core_icons::BAR_CHART)
                .icon_color(ant.success.base)
                .language_badge("metric")
                .copy_text(ctx.source.to_owned())
                .body(grid)
                .build(cx),
            )
        })
        .code_actions_render(move |meta, actx, cx| {
            let ant = cx.theme();
            let run_label = if is_zh { "预览运行" } else { "Preview Run" };
            let src_len = meta.source.len();
            let lang = meta.language.to_owned();
            let run_btn = block_icon_button(
                cx,
                format!("{}/run", meta.key),
                run_label,
                &core_icons::EYE,
                Some(ant.primary.text),
                TxHandler::from_erased(move |sa, _| {
                    let st = sa.downcast::<GalleryState>();
                    st.desktop.markdown_last_event = format!("Run {lang} ({src_len} B)");
                }),
            );
            row()
                .gap(2.0)
                .center_y()
                .child(run_btn)
                .child(actx.default_actions.clone())
        })
}

pub fn doc_markdown(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // 1. Variants & Typography
    let variant_bar = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if is_zh { "Default 排版" } else { "Default" })
                .key("dmd-var-default")
                .button_type(if ds.markdown_variant == MarkdownVariant::Default {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.markdown_variant = MarkdownVariant::Default;
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "Chat 对话排版" } else { "Chat" })
                .key("dmd-var-chat")
                .button_type(if ds.markdown_variant == MarkdownVariant::Chat {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.markdown_variant = MarkdownVariant::Chat;
                })
                .build(cx),
        )
        .child(
            Tag::new(if ds.markdown_variant == MarkdownVariant::Default {
                "16px · lh 1.8 · hm 1.0 · mm 2.0"
            } else {
                "14px · lh 1.6 · hm 0.25 · mm 1.0"
            })
            .color(TagColor::Processing)
            .build(cx),
        );

    let d_variants = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(variant_bar)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(16.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    Markdown::new("dmd-variants-view", SAMPLE_VARIANTS)
                        .variant(ds.markdown_variant)
                        .build(cx),
                ),
        );

    // 2. Streaming incremental render
    let stream_total = MARKDOWN_STREAM_SAMPLE.len();
    let stream_len = ds.markdown_stream_len.min(stream_total);
    let stream_slice = &MARKDOWN_STREAM_SAMPLE[..stream_len];
    let stream_incomplete = stream_len < stream_total;

    let stream_ctrl = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if is_zh {
                "重新流式播放"
            } else {
                "Restart Stream"
            })
            .key("dmd-stream-start")
            .button_type(ButtonType::Primary)
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.start_markdown_stream();
            })
            .build(cx),
        )
        .child(
            Button::new(if ds.markdown_stream_active {
                if is_zh { "暂停" } else { "Pause" }
            } else if is_zh {
                "继续"
            } else {
                "Resume"
            })
            .key("dmd-stream-toggle")
            .size(ComponentSize::Small)
            .disabled(!stream_incomplete)
            .on_press(|st: &mut GalleryState| {
                if st.desktop.markdown_stream_active {
                    st.desktop.pause_markdown_stream();
                } else {
                    st.desktop.resume_markdown_stream();
                }
            })
            .build(cx),
        )
        .child(
            Button::new(if is_zh { "立即完成" } else { "Finish" })
                .key("dmd-stream-finish")
                .size(ComponentSize::Small)
                .disabled(!stream_incomplete)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.finish_markdown_stream();
                })
                .build(cx),
        )
        .child(
            Tag::new(format!("{stream_len}/{stream_total} B"))
                .color(if ds.markdown_stream_active {
                    TagColor::Processing
                } else {
                    TagColor::Success
                })
                .build(cx),
        );

    let d_streaming = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(stream_ctrl)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(16.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    Markdown::new("dmd-streaming-view", stream_slice)
                        .variant(MarkdownVariant::Chat)
                        .animated(stream_incomplete)
                        .full_featured_code_block(true)
                        .reveal(if ds.markdown_stream_active { 0.14 } else { -1.0 })
                        .build(cx),
                ),
        );

    // 3. Code blocks, Diff & Embedded Mermaid (unified BlockChrome + variant switcher)
    let code_opts = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if ds.markdown_full_featured {
                if is_zh {
                    "FullFeatured: 开"
                } else {
                    "FullFeatured: ON"
                }
            } else if is_zh {
                "FullFeatured: 关"
            } else {
                "FullFeatured: OFF"
            })
            .key("dmd-toggle-full")
            .button_type(if ds.markdown_full_featured {
                ButtonType::Primary
            } else {
                ButtonType::Default
            })
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.markdown_full_featured = !st.desktop.markdown_full_featured;
            })
            .build(cx),
        )
        .child(
            Button::new(if ds.markdown_wrap_code {
                if is_zh {
                    "自动换行: 开"
                } else {
                    "Wrap: ON"
                }
            } else if is_zh {
                "自动换行: 关"
            } else {
                "Wrap: OFF"
            })
            .key("dmd-toggle-wrap")
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.markdown_wrap_code = !st.desktop.markdown_wrap_code;
            })
            .build(cx),
        )
        .child(
            Button::new(if ds.markdown_enable_mermaid {
                if is_zh {
                    "Mermaid: 开"
                } else {
                    "Mermaid: ON"
                }
            } else if is_zh {
                "Mermaid: 关"
            } else {
                "Mermaid: OFF"
            })
            .key("dmd-toggle-mmd")
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.markdown_enable_mermaid = !st.desktop.markdown_enable_mermaid;
            })
            .build(cx),
        )
        .child(
            Button::new("Filled")
                .key("dmd-var-filled")
                .button_type(if ds.markdown_code_variant == BlockVariant::Filled {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.markdown_code_variant = BlockVariant::Filled;
                })
                .build(cx),
        )
        .child(
            Button::new("Outlined")
                .key("dmd-var-outlined")
                .button_type(if ds.markdown_code_variant == BlockVariant::Outlined {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.markdown_code_variant = BlockVariant::Outlined;
                })
                .build(cx),
        )
        .child(
            Button::new("Borderless")
                .key("dmd-var-borderless")
                .button_type(if ds.markdown_code_variant == BlockVariant::Borderless {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.markdown_code_variant = BlockVariant::Borderless;
                })
                .build(cx),
        )
        .child(
            Tag::new(ds.markdown_last_event.clone())
                .color(TagColor::Default)
                .build(cx),
        );

    let d_code_mermaid = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(code_opts)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(16.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    Markdown::new("dmd-code-mermaid-view", SAMPLE_CODE_MERMAID)
                        .variant(MarkdownVariant::Chat)
                        .code_variant(ds.markdown_code_variant)
                        .full_featured_code_block(ds.markdown_full_featured)
                        .wrap_code(ds.markdown_wrap_code)
                        .enable_mermaid(ds.markdown_enable_mermaid)
                        .on_copy_code::<GalleryState>(|st, lang, code, _| {
                            st.desktop.markdown_last_event =
                                format!("Copied {lang} ({} B)", code.len());
                        })
                        .build(cx),
                ),
        );

    // 4. GFM Alerts, Details, Tasks, Hover Table TSV Copy & LaTeX Math
    let latex_ctrl = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if ds.markdown_enable_latex {
                if is_zh {
                    "LaTeX 渲染: 开"
                } else {
                    "LaTeX: ON"
                }
            } else if is_zh {
                "LaTeX 渲染: 关"
            } else {
                "LaTeX: OFF"
            })
            .key("dmd-toggle-latex")
            .button_type(if ds.markdown_enable_latex {
                ButtonType::Primary
            } else {
                ButtonType::Default
            })
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.markdown_enable_latex = !st.desktop.markdown_enable_latex;
            })
            .build(cx),
        );

    let d_gfm_latex = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(latex_ctrl)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(16.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    Markdown::new("dmd-gfm-latex-view", SAMPLE_GFM_LATEX)
                        .variant(MarkdownVariant::Default)
                        .enable_latex(ds.markdown_enable_latex)
                        .interactive_tasks::<GalleryState>()
                        .build(cx),
                ),
        );

    // 5. Citations, Footnotes & Image Lightbox
    let citations = vec![
        MarkdownCitation::new(
            "Sandboxed LaTeX Math Worker",
            "https://ant.design/docs/spec/math",
        )
        .domain("ant.design")
        .snippet("Zero-startup-cost sandboxed math rasterizer"),
        MarkdownCitation::new("Ant Design Rune Desktop Suite", "https://ant.design")
            .domain("ant.design")
            .snippet("Pure Rust GPU rendering without WebView"),
    ];

    let d_citations_media = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(16.0)
                .radius(theme.border_radius_lg)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border_secondary)
                .child(
                    Markdown::new("dmd-citations-view", SAMPLE_CITATIONS_MEDIA)
                        .variant(MarkdownVariant::Chat)
                        .citations(citations)
                        .on_citation_click::<GalleryState>(|st, cite, _| {
                            st.desktop.markdown_cite_event = format!("Citation: {}", cite.title);
                        })
                        .on_link::<GalleryState>(|st, url, _| {
                            st.desktop.markdown_cite_event = format!("Link: {url}");
                        })
                        .build(cx),
                ),
        )
        .child(
            text(if is_zh {
                format!("最近事件：{}", ds.markdown_cite_event)
            } else {
                format!("Event: {}", ds.markdown_cite_event)
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary),
        );

    // 6. Extensible Sub-Renderers & Universal BlockChrome
    let ext_bundle = build_extension_bundle(is_zh);
    let d_extensions = col()
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .child(
            Markdown::new("dmd-extensions-view", SAMPLE_EXTENSIONS)
                .variant(MarkdownVariant::Chat)
                .code_variant(ds.markdown_code_variant)
                .full_featured_code_block(true)
                .interactive_tasks::<GalleryState>()
                .components(ext_bundle)
                .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "dmd-variants",
            if is_zh {
                "Default 与 Chat 双排版变体"
            } else {
                "Default & Chat Variants"
            },
            if is_zh {
                "内置排版乘数（字号、行高、标题缩放与段落间距），无缝接入 AntTheme 明暗色板。"
            } else {
                "Built-in typography multipliers (fontSize, lineHeight, headerMultiple, marginMultiple) wired to AntTheme."
            },
            r#"Markdown::new("doc", source)
    .variant(MarkdownVariant::Chat)
    .build(cx)"#,
            d_variants,
        ),
        CodeBoxSpec::new(
            "dmd-streaming",
            if is_zh {
                "流式增量渲染与无闪烁围栏"
            } else {
                "Streaming Incremental Render"
            },
            if is_zh {
                "支持 word/grapheme 渐显动画，未闭合代码块与 Mermaid 围栏平滑生长，结束回落 0-FPS 空闲。"
            } else {
                "Incremental block cache with reveal animations, flicker-free open code/Mermaid fences, and 0-FPS idle settle."
            },
            r#"Markdown::new("stream", partial)
    .animated(is_streaming)
    .reveal(0.14)
    .build(cx)"#,
            d_streaming,
        ),
        CodeBoxSpec::new(
            "dmd-code-mermaid",
            if is_zh {
                "统一 BlockChrome：代码块、Diff 与内嵌 Mermaid"
            } else {
                "Unified BlockChrome: Code, Diff & Mermaid"
            },
            if is_zh {
                "代码块（支持 title 文件名）、Diff 与 Mermaid 共享统一 Filled / Outlined / Borderless 底座、单层边框与右侧折叠操作。"
            } else {
                "Code fences (with title filenames), diffs, and Mermaid share the unified BlockChrome base with Filled/Outlined/Borderless variants and single-border surfaces."
            },
            r#"Markdown::new("code", source)
    .code_variant(BlockVariant::Filled)
    .full_featured_code_block(true)
    .wrap_code(wrap)
    .enable_mermaid(true)
    .build(cx)"#,
            d_code_mermaid,
        ),
        CodeBoxSpec::new(
            "dmd-gfm-latex",
            if is_zh {
                "GFM 扩展、Alerts、折叠块与 LaTeX 公式"
            } else {
                "GFM Alerts, Disclosures, Tasks & LaTeX"
            },
            if is_zh {
                "支持 GFM 5 类 Alert 告警块、交互式 <details> 折叠（含内部可勾选任务列表）、悬浮表格 TSV 复制及沙盒 LaTeX 公式。"
            } else {
                "GFM Alerts ([!NOTE]..[!CAUTION]), interactive <details> with nested tasks, hover Copy Table TSV, and sandboxed LaTeX math."
            },
            r#"Markdown::new("rich", source)
    .enable_latex(true)
    .interactive_tasks::<AppState>()
    .build(cx)"#,
            d_gfm_latex,
        ),
        CodeBoxSpec::new(
            "dmd-citations-media",
            if is_zh {
                "AI 引用卡片、脚注与图片灯箱预览"
            } else {
                "Citations, Footnotes & Image Lightbox"
            },
            if is_zh {
                "内联脚注/引用角标、底部 SearchResultCards 来源卡片、data:image/* 解码与支持缩放/平移/Esc 回滚的图片灯箱。"
            } else {
                "Inline superscript footnote/citation pills, footer source cards, data-URI decoding, and zoom/pan modal lightbox."
            },
            r#"Markdown::new("refs", source)
    .citations(cards)
    .on_citation_click::<AppState>(|s, c, _| ...)
    .build(cx)"#,
            d_citations_media,
        ),
        CodeBoxSpec::new(
            "dmd-extensions",
            if is_zh {
                "可扩展子渲染注册表与通用 BlockChrome"
            } else {
                "Extensible Sub-Renderers & BlockChrome"
            },
            if is_zh {
                "通过 MarkdownComponents 注册自定义 XML 标签（<antThinking>/<antArtifact>）、自定义围栏（metric）与 code_actions_render 动作按钮，全部复用通用 BlockChrome 底座。"
            } else {
                "Register custom block tags (<antThinking>, <antArtifact>), fenced renderers (metric), and code_actions_render hooks via MarkdownComponents on top of BlockChrome."
            },
            r#"let comps = MarkdownComponents::new()
    .tag_renderer("antThinking", |ctx, cx| BlockChrome::new(...).body(ctx.render_inner(cx)).build(cx))
    .fence_renderer("metric", |ctx, cx| Some(BlockChrome::new(...).build(cx)));
Markdown::new("ext", src).components(comps).build(cx)"#,
            d_extensions,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("variant", if is_zh { "排版密度变体" } else { "Typography preset" }, "MarkdownVariant", "Default"),
        ApiRow::new("code_variant", if is_zh { "统一代码块/Diff/Mermaid 视觉变体" } else { "Shared block chrome variant" }, "BlockVariant", "Filled"),
        ApiRow::new("full_featured_code_block", if is_zh { "可折叠代码块头栏模式" } else { "Collapsible code header chrome" }, "bool", "false"),
        ApiRow::new("components", if is_zh { "可扩展子渲染器注册表（fence/tag/alert/math/actions）" } else { "Extensible sub-renderer registry bundle" }, "MarkdownComponents", "default"),
        ApiRow::new("BlockChrome", if is_zh { "供内置与自定义块复用的通用可折叠底座" } else { "Universal collapsible block container" }, "struct", "-"),
        ApiRow::new("fence_renderer / tag_renderer / alert_renderer", if is_zh { "自定义围栏、HTML/XML 块标签与告警渲染钩子" } else { "Custom fence, tag & alert hooks" }, "fn", "-"),
        ApiRow::new("animated / reveal", if is_zh { "流式增量解析与渐显时长" } else { "Streaming & reveal duration" }, "bool / f32", "false / -1.0"),
        ApiRow::new("citations / on_citation_click", if is_zh { "AI 引用来源卡片列表与回调" } else { "Source citation cards & click hook" }, "Vec<MarkdownCitation>", "[]"),
        ApiRow::new("interactive_tasks::<S>", if is_zh { "基于 WidgetStore 的可交互任务列表（支持嵌套块）" } else { "Uncontrolled task toggles incl. nested tags" }, "fn", "-"),
        ApiRow::new("attach_waker / tick", if is_zh { "LaTeX 后台 worker 唤醒与轮询" } else { "Background math worker wake/poll" }, "fn(&WidgetStore, ...)", "-"),
    ];

    let token_rows = vec![
        TokenRow::new("color_text / color_text_secondary", if is_zh { "正文、标题与静音说明文字" } else { "Body, heading and muted text" }, "Color", "colorText"),
        TokenRow::new("color_bg_container / color_fill_quaternary", if is_zh { "Outlined / Filled 统一表面底色（合成不透明 RGB）" } else { "Opaque composited surface fills" }, "Color", "colorBgContainer"),
        TokenRow::new("primary.base / success / warning / error", if is_zh { "链接与 GFM Alert 语义色" } else { "Links and alert semantics" }, "Color", "colorPrimary"),
        TokenRow::new("border_radius / border_radius_lg", if is_zh { "表格、告警与 BlockChrome 圆角裁剪" } else { "Table, alert and BlockChrome clip radii" }, "f32", "borderRadius"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
