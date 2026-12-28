//! Documentation pages for `ai-chat`, `ai-composer`, `ai-thought-chain`, and `ai-welcome`.

use antd_rune::desktop::{
    ActionIcon, ActionIconSize, BlockVariant, ChatActionsVisibility,
    ChatAttachment, ChatAttachmentChip, ChatBubble, ChatComposer, ChatLayout, ChatList,
    ChatListEntry, ChatRole, ModelBadge, PromptCard, PromptChip, PromptSuggestions,
    ThinkingPanel, ThoughtChain, ThoughtStep, ThoughtStepStatus, WelcomeBanner,
    WelcomeQuickAction,
};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::markdown::MarkdownCitation;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render_chat(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ai = &s.ai;

    let toolbar = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Segmented::new(
                "ai-chat-layout-seg",
                vec![
                    SegmentedOption::new("bubble", if is_zh { "气泡布局" } else { "Bubble" }),
                    SegmentedOption::new("docs", if is_zh { "通栏布局" } else { "Docs" }),
                ],
                match ai.chat_layout {
                    ChatLayout::Bubble => "bubble",
                    ChatLayout::Docs => "docs",
                },
            )
            .on_change(|st: &mut GalleryState, val, _| {
                st.ai.chat_layout = if val == "docs" {
                    ChatLayout::Docs
                } else {
                    ChatLayout::Bubble
                };
            })
            .build(cx),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    text(if is_zh { "悬停显示操作栏" } else { "Hover actions" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                )
                .child(
                    Switch::new("ai-chat-hover-sw", ai.chat_hover_actions)
                        .small(true)
                        .on_change(|st: &mut GalleryState| {
                            st.ai.chat_hover_actions = !st.ai.chat_hover_actions;
                        })
                        .build(cx),
                ),
        );

    let vis = if ai.chat_hover_actions {
        ChatActionsVisibility::HoverOnly
    } else {
        ChatActionsVisibility::Always
    };

    let sample_stream = ChatList::new(
        "ai-chat-demo-list",
        vec![
            ChatListEntry::DateDivider(if is_zh { "今天" } else { "Today" }.into()),
            ChatListEntry::Message(
                ChatBubble::new("ai-chat-sys", ChatRole::System)
                    .content_text(if is_zh {
                        "已启用原生 GPU Markdown、Mermaid 与引用追踪"
                    } else {
                        "Native GPU Markdown, Mermaid, and citation tracking enabled"
                    }),
            ),
            ChatListEntry::Message(
                ChatBubble::new("ai-chat-u1", ChatRole::User)
                    .layout(ai.chat_layout)
                    .author(if is_zh { "开发者" } else { "Developer" })
                    .timestamp("14:02")
                    .attachments([ChatAttachment::new("a1", "renderer.rs").meta("14 KB")])
                    .actions_visibility(vis)
                    .content_text(if is_zh {
                        "请给出一段 Rust 示例代码和架构流程图。"
                    } else {
                        "Share a concise Rust example and an architecture flowchart."
                    }),
            ),
            ChatListEntry::Message(
                ChatBubble::new("ai-chat-a1", ChatRole::Assistant)
                    .layout(ai.chat_layout)
                    .model("atlas-4o")
                    .author("Atlas-4o")
                    .timestamp("14:02")
                    .header_addon(
                        ModelBadge::new("ai-chat-a1-mb", "atlas-4o")
                            .variant(BlockVariant::Filled)
                            .build(cx),
                    )
                    .actions_visibility(vis)
                    .citations([
                        MarkdownCitation::new("Rune Layout Docs", "https://rune.local/layout")
                            .domain("rune.local"),
                        MarkdownCitation::new("WCAG AA Contrast", "https://w3.org/WAI")
                            .domain("w3.org"),
                    ])
                    .content_markdown(
                        "```rust title=\"src/idle.rs\"\npub fn zero_fps_idle(active: bool) -> u32 {\n    if active { 60 } else { 0 }\n}\n```\n\n```mermaid\nflowchart LR\n  Input --> Model --> Frame\n```",
                    ),
            ),
        ],
    )
    .auto_scroll(false)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "ai-chat-stream",
            if is_zh { "多角色对话流与富文本消息" } else { "Multi-Role Stream & Rich Content" },
            if is_zh {
                "支持 User/Assistant/System 角色、气泡/通栏布局切换、附件标签、引用来源、嵌入 Markdown/Mermaid/CodeBlock 与操作栏悬停显隐。"
            } else {
                "Supports User/Assistant/System roles, Bubble/Docs layouts, attachments, citations, embedded Markdown/Mermaid/CodeBlock, and hover-only actions."
            },
            r#"ChatList::new("list", vec![
    ChatListEntry::DateDivider("Today".into()),
    ChatListEntry::Message(ChatBubble::new("a1", ChatRole::Assistant).model("atlas-4o").content_markdown(md)),
]).build(cx);"#,
            col()
                .w_full()
                .gap(12.0)
                .child(toolbar)
                .child(
                    el().w_full()
                        .h(540.0)
                        .radius(theme.border_radius_lg)
                        .fill(theme.color_bg_container)
                        .border(1.0, theme.color_border_secondary)
                        .child(sample_stream),
                ),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("role", "User / Assistant / System", "Assistant", "ChatRole"),
        ApiRow::new("layout", "Directional bubbles vs full-width docs", "Bubble", "ChatLayout"),
        ApiRow::new("streaming", "Mounts pulsing 3-dot indicator; 0-FPS idle when false", "false", "bool"),
        ApiRow::new("citations", "Clickable source pill strip below body", "[]", "Vec<MarkdownCitation>"),
        ApiRow::new("auto_scroll", "Stick-to-bottom lock + floating back-to-bottom pill", "true", "bool"),
    ];
    let tokens = vec![
        TokenRow::new("primary.bg / primary.text", "User bubble tint and active action ink", "Color", "theme"),
        TokenRow::new("colorFillQuaternary", "Assistant opaque pre-composited bubble fill", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_composer(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ai = &s.ai;

    let bottom_tools = row()
        .gap(4.0)
        .center_y()
        .child(
            ActionIcon::new("ai-cmp-attach", &icons::PAPER_CLIP)
                .size(ActionIconSize::Small)
                .tooltip(if is_zh { "添加附件" } else { "Attach file" })
                .on_press::<GalleryState>(|st, _| {
                    let n = st.ai.composer_attachments.len() + 1;
                    st.ai.composer_attachments.push(
                        ChatAttachmentChip::new(format!("c-att-{n}"), format!("spec-{n}.md"))
                            .meta("4 KB"),
                    );
                })
                .build(cx),
        )
        .child(
            ActionIcon::new("ai-cmp-web", &icons::GLOBAL)
                .size(ActionIconSize::Small)
                .active(ai.composer_web_search)
                .tooltip(if is_zh { "联网搜索" } else { "Web search" })
                .on_press::<GalleryState>(|st, _| {
                    st.ai.composer_web_search = !st.ai.composer_web_search;
                })
                .build(cx),
        )
        .child(
            ModelBadge::new("ai-cmp-model", "nova-3.5-pro")
                .variant(BlockVariant::Filled)
                .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "ai-composer-basic",
            if is_zh { "多行自适应对话输入器" } else { "Multi-Line Auto-Grow Composer" },
            if is_zh {
                "Enter 发送、Shift+Enter 换行，支持发送/停止流式状态切换、可移除附件 Chip、工具栏槽位与字符/Token 提示。"
            } else {
                "Enter sends and Shift+Enter inserts a newline, with Send/Stop toggle, removable attachment chips, toolbar slots, and char/token counter."
            },
            r#"ChatComposer::controlled("cmp", &state.edit)
    .streaming(state.streaming)
    .attachments(state.chips.clone())
    .bottom_toolbar(tools)
    .on_send::<State>(|s, msg, _| s.send(msg))
    .on_stop::<State>(|s, _| s.streaming = false)
    .build(cx);"#,
            col()
                .w_full()
                .gap(12.0)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            Button::new(if ai.composer_streaming {
                                if is_zh { "模拟完成" } else { "Finish stream" }
                            } else if is_zh {
                                "模拟流式生成"
                            } else {
                                "Simulate streaming"
                            })
                            .key("ai-cmp-toggle-stream")
                            .size(ComponentSize::Small)
                            .on_press(|st: &mut GalleryState| {
                                st.ai.composer_streaming = !st.ai.composer_streaming;
                            })
                            .build(cx),
                        )
                        .child(
                            text(match &ai.composer_last_sent {
                                Some(m) => {
                                    if is_zh {
                                        format!("已发送：{m}")
                                    } else {
                                        format!("Sent: {m}")
                                    }
                                }
                                None => {
                                    if is_zh {
                                        "按 Enter 或点击发送按钮测试".into()
                                    } else {
                                        "Press Enter or click Send to test".into()
                                    }
                                }
                            })
                            .font(theme.font_sm())
                            .color(theme.color_text_secondary)
                            .truncate(),
                        ),
                )
                .child(
                    ChatComposer::controlled("ai-cmp-demo", &ai.composer_edit)
                        .streaming(ai.composer_streaming)
                        .attachments(ai.composer_attachments.clone())
                        .bottom_toolbar(bottom_tools)
                        .on_edit::<GalleryState>(|st| &mut st.ai.composer_edit)
                        .on_send::<GalleryState>(|st, msg, _| {
                            st.ai.composer_last_sent = Some(msg.to_owned());
                            st.ai.composer_edit = rune::TextEdit::default();
                        })
                        .on_stop::<GalleryState>(|st, _| st.ai.composer_streaming = false)
                        .on_remove_attachment::<GalleryState>(|st, id, _| {
                            st.ai.composer_attachments.retain(|c| c.id != id);
                        })
                        .build(cx),
                ),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("min_lines / max_lines", "Auto-growing line count bounds", "2 / 7", "usize"),
        ApiRow::new("streaming", "Switches Send button to Stop Streaming button", "false", "bool"),
        ApiRow::new("attachments", "Removable context/file chip list", "[]", "Vec<ChatAttachmentChip>"),
        ApiRow::new("top_toolbar / bottom_toolbar", "Extensible toolbar slots", "None", "Slot"),
        ApiRow::new("token_count", "Optional explicit token count + limit override", "auto", "(usize, Option<usize>)"),
    ];
    let tokens = vec![
        TokenRow::new("colorBorder / primary.base", "FieldChrome resting and focus outline", "Color", "theme"),
        TokenRow::new("error.base", "Stop Streaming button fill", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_thought_chain(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let running = s.ai.thought_running;

    let steps = vec![
        ThoughtStep::new("s1", if is_zh { "解析用户问题与意图" } else { "Parse user intent" })
            .status(ThoughtStepStatus::Success)
            .duration_ms(145)
            .description(if is_zh {
                "识别为 UI 组件架构设计请求，提取 11 个核心原语。"
            } else {
                "Identified UI suite design task and extracted 11 core primitives."
            })
            .output(r#"{"components": 11, "idle_fps": 0}"#),
        ThoughtStep::new(
            "s2",
            if is_zh { "扫描现有底座组件复用点" } else { "Inspect reusable workspace bases" },
        )
        .status(if running {
            ThoughtStepStatus::Running
        } else {
            ThoughtStepStatus::Success
        })
        .duration_ms(320)
        .default_expand(true)
        .input(r#"{"scan": ["block_chrome.rs", "markdown/render.rs", "brand_icons/"]}"#)
        .output(r#"{"reused": ["BlockChrome", "Markdown", "Mermaid", "CircularArc"]}"#),
        ThoughtStep::new(
            "s3",
            if is_zh { "验证对比度约束（失败示例）" } else { "Contrast check (error sample)" },
        )
        .status(ThoughtStepStatus::Error)
        .duration_ms(88)
        .description(if is_zh {
            "示例错误步骤：将 primary.base 替换为 primary.text 以满足 WCAG AA。"
        } else {
            "Sample error step: swap primary.base -> primary.text for WCAG AA."
        }),
        ThoughtStep::new("s4", if is_zh { "输出最终回答" } else { "Emit final answer" })
            .status(if running {
                ThoughtStepStatus::Pending
            } else {
                ThoughtStepStatus::Success
            })
            .duration_ms(210),
    ];

    let panel_steps = vec![
        ThoughtStep::new("p1", if is_zh { "检索主题令牌" } else { "Load design tokens" })
            .status(if running { ThoughtStepStatus::Running } else { ThoughtStepStatus::Success })
            .duration_ms(190)
            .output("AntTheme::dark() -> color_bg_elevated"),
        ThoughtStep::new("p2", if is_zh { "合成回答草稿" } else { "Compose response draft" })
            .status(ThoughtStepStatus::Success)
            .duration_ms(540),
    ];

    let demos = vec![
        CodeBoxSpec::new(
            "ai-thought-demo",
            if is_zh { "思维链与可折叠思考面板" } else { "ThoughtChain & ThinkingPanel" },
            if is_zh {
                "支持 Pending / Running / Success / Error 四种状态图标、等宽耗时徽章与可展开输入/输出详情；非 Running 状态下自动保持 0-FPS 待机。"
            } else {
                "Four step states (Pending / Running / Success / Error), tabular duration badges, expandable input/output details, and automatic 0-FPS idle once settled."
            },
            r#"ThinkingPanel::new("think")
    .thinking(running)
    .steps(steps)
    .default_expand(true)
    .build(cx);"#,
            col()
                .w_full()
                .gap(14.0)
                .child(
                    Button::new(if running {
                        if is_zh { "停止运行（回到 0 FPS）" } else { "Finish (settle to 0 FPS)" }
                    } else if is_zh {
                        "模拟思考中状态"
                    } else {
                        "Simulate running state"
                    })
                    .key("ai-thought-toggle")
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| st.ai.thought_running = !st.ai.thought_running)
                    .build(cx),
                )
                .child(
                    ThinkingPanel::new("ai-thinking-panel-demo")
                        .thinking(running)
                        .steps(panel_steps)
                        .variant(BlockVariant::Outlined)
                        .default_expand(true)
                        .build(cx),
                )
                .child(ThoughtChain::new("ai-thought-chain-demo", steps).build(cx)),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("status", "Pending / Running / Success / Error", "Pending", "ThoughtStepStatus"),
        ApiRow::new("duration_ms", "Tabular duration badge", "None", "Option<u64>"),
        ApiRow::new("input / output", "Expandable syntax-highlighted JSON detail boxes", "None", "Option<String>"),
        ApiRow::new("thinking", "Spins header icon only while true", "false", "bool"),
    ];
    let tokens = vec![
        TokenRow::new("success.text / error.text / primary.text", "Status icon contrast tokens", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_welcome(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();

    let demos = vec![
        CodeBoxSpec::new(
            "ai-welcome-demo",
            if is_zh { "欢迎横幅、引导卡片与追问推荐" } else { "WelcomeBanner, Cards & Follow-Up Chips" },
            if is_zh {
                "用于对话空状态和回答末尾追问推荐，点击任意入口或推荐项均会实时触发回调。"
            } else {
                "Designed for empty chat states and post-reply follow-up prompts; every button, card, and chip is interactive."
            },
            r#"WelcomeBanner::new("welcome", "What can I help with?")
    .icon(&icons::BULB)
    .quick_actions(actions)
    .build(cx);"#,
            col()
                .w_full()
                .gap(16.0)
                .child(
                    WelcomeBanner::new(
                        "ai-wel-demo-banner",
                        if is_zh { "你好，欢迎使用 AI 研发助手" } else { "Welcome to the AI Engineering Assistant" },
                    )
                    .variant(BlockVariant::Outlined)
                    .icon(&icons::BULB)
                    .subtitle(if is_zh {
                        "快速生成 Rust 组件代码、架构 Mermaid 图表、性能排查清单或交互测试。"
                    } else {
                        "Draft Rust widgets, Mermaid diagrams, performance checklists, and headless interaction tests."
                    })
                    .quick_actions([
                        WelcomeQuickAction::new("code", if is_zh { "编写组件" } else { "Build Widget" })
                            .icon(&icons::CODE)
                            .primary(true),
                        WelcomeQuickAction::new("doc", if is_zh { "生成文档" } else { "Write Docs" })
                            .icon(&icons::FILE_TEXT),
                    ])
                    .on_action::<GalleryState>(|st, id, _| {
                        st.ai.welcome_last_prompt = Some(format!("action:{id}"));
                    })
                    .build(cx),
                )
                .child(
                    PromptSuggestions::new("ai-wel-demo-sug")
                        .title(if is_zh { "推荐引导" } else { "Suggested Prompts" })
                        .cards([
                            PromptCard::new(
                                "pc1",
                                if is_zh { "零漂移拖拽" } else { "Zero-Drift Drag" },
                                if is_zh { "基于 DragSession 实现 Escape 回滚面板" } else { "Build an Escape-cancellable resize panel" },
                            )
                            .icon(&icons::BRANCHES)
                            .tag("Guide"),
                            PromptCard::new(
                                "pc2",
                                if is_zh { "暗色主题审计" } else { "Dark Mode Audit" },
                                if is_zh { "检查 WCAG AA 对比度与不透明表面" } else { "Check WCAG AA contrast and opaque fills" },
                            )
                            .icon(&icons::STAR)
                            .tag("A11y"),
                            PromptCard::new(
                                "pc3",
                                if is_zh { "流式 Markdown" } else { "Streaming Markdown" },
                                if is_zh { "零闪烁渲染代码围栏与 Mermaid" } else { "Render open code fences & Mermaid smoothly" },
                            )
                            .icon(&icons::CODE)
                            .tag("UI"),
                        ])
                        .chips([
                            PromptChip::new("ch1", if is_zh { "补齐 E2E 测试" } else { "Add E2E tests" }),
                            PromptChip::new("ch2", if is_zh { "总结设计变量" } else { "Summarize tokens" }),
                            PromptChip::new("ch3", if is_zh { "优化渲染帧率" } else { "Optimize frame rate" }),
                        ])
                        .on_select::<GalleryState>(|st, _, prompt, _| {
                            st.ai.welcome_last_prompt = Some(prompt.to_owned());
                        })
                        .build(cx),
                )
                .child(
                    text(match &s.ai.welcome_last_prompt {
                        Some(p) => {
                            if is_zh {
                                format!("最近选中：{p}")
                            } else {
                                format!("Last selected: {p}")
                            }
                        }
                        None => {
                            if is_zh {
                                "点击任意按钮、卡片或追问 Chip".into()
                            } else {
                                "Click any action, card, or follow-up chip".into()
                            }
                        }
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
                ),
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("WelcomeBanner::quick_actions", "Pill quick-entry buttons", "[]", "Vec<WelcomeQuickAction>"),
        ApiRow::new("PromptSuggestions::cards", "Responsive 1/2/3-col guide card grid", "[]", "Vec<PromptCard>"),
        ApiRow::new("PromptSuggestions::chips", "Wrapped follow-up suggestion pills", "[]", "Vec<PromptChip>"),
    ];
    let tokens = vec![
        TokenRow::new("primary.bg / primary.border_hover", "Hover accents on cards and chips", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
