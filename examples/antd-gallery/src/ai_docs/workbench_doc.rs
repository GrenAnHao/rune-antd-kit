//! Flagship integrated **AI Workbench** showcase (`ai-workbench`) combining all 11 core
//! primitives in one interactive desktop workspace.

use antd_rune::desktop::{
    ActionIcon, ActionIconSize, ActionIconVariant, BlockVariant, ChatActionsVisibility,
    ChatAttachmentChip, ChatBubble, ChatComposer, ChatFeedback, ChatLayout, ChatList,
    ChatListEntry, ChatMessageAction, CodeBlock, DraggablePanel,
    DraggablePanelPlacement, EditableText, EditableTextTrigger, ModelBadge, PromptCard,
    PromptChip, PromptSuggestions, SearchBar, SideNav, SideNavItem, Snippet, ThinkingPanel,
    ThoughtStep, ThoughtStepStatus, TokenTag, TokenTagMode, TokenTagStyle, WelcomeBanner,
    WelcomeQuickAction,
};
use antd_rune::icons::{self, AntIcon};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Cursor, El, TextStyle, col, el, row, text};

use super::state::WB_MODELS;
use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::state::GalleryState;

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let wb = build_flagship_workbench(s, cx, is_zh);

    let demos = vec![
        CodeBoxSpec::new(
            "ai-wb-flagship",
            if is_zh {
                "AI 对话工作台综合演示"
            } else {
                "Integrated AI Chat Workbench"
            },
            if is_zh {
                "完整串接 SideNav、SearchBar、DraggablePanel、EditableText、ModelBadge、TokenTag、WelcomeBanner、PromptSuggestions、ThoughtChain、ChatList/ChatBubble（内含 Markdown/Mermaid/CodeBlock）、ChatComposer 与 ActionIcon。支持切换会话、新建空白欢迎页、重命名会话、切换模型、拖拽左右面板、模拟流式生成与停止生成。"
            } else {
                "Full interactive workspace combining SideNav, SearchBar, DraggablePanel, EditableText, ModelBadge, TokenTag, WelcomeBanner, PromptSuggestions, ThoughtChain, ChatList/ChatBubble (with Markdown/Mermaid/CodeBlock), ChatComposer, and ActionIcon. Switch or create sessions, rename inline, switch models, drag side panels, and test simulated streaming + stop controls."
            },
            r#"let wb = row()
    .w_full().h(640.0)
    .child(SideNav::new("wb-nav").items(nav_items).build(cx))
    .child(DraggablePanel::new("wb-left", sessions_pane).placement(DraggablePanelPlacement::Left).build(cx))
    .child(center_pane) // EditableText + ModelBadge + TokenTag + ChatList + ChatComposer
    .child(DraggablePanel::new("wb-right", inspector_pane).placement(DraggablePanelPlacement::Right).build(cx));"#,
            wb,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("SideNav", "Vertical icon rail with active indicator bar", "56px", "items, bottom_items, selected"),
        ApiRow::new("SearchBar", "Session filter bar with Ctrl+K keycap badge", "Filled", "shortcut_hint, filter_slot"),
        ApiRow::new("DraggablePanel", "Collapsible zero-drift DragSession side/bottom pane", "Right", "placement, min_size, max_size"),
        ApiRow::new("EditableText", "Inline rename header with Enter/Escape", "Click", "trigger, on_commit"),
        ApiRow::new("ModelBadge / TokenTag", "Vendor logo pill + threshold utilization bar/ring", "Bar", "model, used, max"),
        ApiRow::new("WelcomeBanner / PromptSuggestions", "Empty-state hero, guide cards, follow-up chips", "—", "quick_actions, cards, chips"),
        ApiRow::new("ThinkingPanel / ThoughtChain", "Collapsible step timeline with tabular durations", "Filled", "thinking, steps"),
        ApiRow::new("ChatList / ChatBubble", "Rich Markdown/Mermaid/CodeBlock stream + back-to-bottom", "Bubble", "streaming, citations, on_action"),
        ApiRow::new("ChatComposer", "Multi-line Enter-send / Shift+Enter-newline composer", "Outlined", "streaming, attachments, on_send"),
        ApiRow::new("ActionIcon", "Compact square icon button with Tooltip & focus ring", "Middle", "variant, active, tooltip"),
    ];
    let tokens = vec![
        TokenRow::new("primary.text", "Active badges, links, and icon tints (WCAG AA >= 4.5:1)", "Color", "theme"),
        TokenRow::new("colorBgElevated", "Opaque pre-composited card and popup surfaces", "Color", "theme"),
        TokenRow::new("warning.text / error.text", "TokenTag >= 70% / >= 90% threshold alerts", "Color", "theme"),
    ];
    render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false)
}

fn build_flagship_workbench(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let ai = &s.ai;
    let scr = theme.screens();
    let compact = scr.width < 1080.0;
    let show_right = scr.width >= 1200.0;

    let active_sess = ai.active_session();
    let active_title = active_sess
        .map(|x| x.display_title(is_zh).to_owned())
        .unwrap_or_else(|| if is_zh { "新会话".into() } else { "New Chat".into() });
    let active_id = active_sess.map(|x| x.id.clone()).unwrap_or_default();
    let active_model_idx = active_sess
        .and_then(|x| WB_MODELS.iter().position(|(mid, _, _)| *mid == x.model))
        .unwrap_or(ai.wb_model_idx % WB_MODELS.len());
    let (model_id, model_prov, model_max) = WB_MODELS[active_model_idx];
    let tokens_used = active_sess.map_or(0, |x| x.tokens_used);
    let tokens_max = active_sess.map_or(model_max, |x| x.tokens_max.max(1));

    // 1. Left compact vertical SideNav
    let nav_rail = SideNav::new("ai-wb-sidenav")
        .width(48.0)
        .brand(
            el().size(32.0, 32.0)
                .radius(8.0)
                .fill(theme.primary.bg)
                .center()
                .child(AntIcon::new(&icons::ANT_DESIGN).size(18.0).color(theme.primary.text).build(cx)),
        )
        .selected(ai.nav_tab.clone())
        .items([
            SideNavItem::new("chat", if is_zh { "对话" } else { "Chat" }, &icons::MESSAGE)
                .badge_dot(ai.wb_streaming),
            SideNavItem::new("discover", if is_zh { "灵感提示" } else { "Prompts" }, &icons::COMPASS),
            SideNavItem::new("knowledge", if is_zh { "知识库" } else { "Knowledge" }, &icons::BOOK)
                .badge_count(3),
            SideNavItem::new("workflows", if is_zh { "思维链" } else { "Workflows" }, &icons::BRANCHES),
        ])
        .bottom_items([
            SideNavItem::new("history", if is_zh { "历史记录" } else { "History" }, &icons::HISTORY),
            SideNavItem::new("settings", if is_zh { "设置" } else { "Settings" }, &icons::SETTING),
        ])
        .on_select::<GalleryState>(|st, id, _| st.ai.nav_tab = id.to_owned())
        .on_bottom_action::<GalleryState>(|st, id, _| {
            if id == "settings" {
                st.ai.wb_right_expanded = !st.ai.wb_right_expanded;
            }
        })
        .build(cx);

    // 2. Left collapsible DraggablePanel: SearchBar + New Chat + session list
    let q_low = ai.wb_search.text.trim().to_ascii_lowercase();
    let mut sess_list_col = col().w_full().min_w(0.0).gap(4.0);
    for sess in &ai.sessions {
        let sess_title = sess.display_title(is_zh);
        if !q_low.is_empty() && !sess_title.to_ascii_lowercase().contains(&q_low) {
            continue;
        }
        let sid = sess.id.clone();
        let selected = sess.id == active_id;
        let item_row = col()
            .key(format!("ai-wb-sess-{}", sess.id))
            .role("button")
            .label(sess_title.to_owned())
            .w_full()
            .min_w(0.0)
            .px(10.0)
            .py(8.0)
            .gap(4.0)
            .radius(theme.border_radius)
            .fill(if selected {
                antd_rune::alpha_over(theme.primary.bg, theme.color_bg_container)
            } else {
                rune::Color::TRANSPARENT
            })
            .border(
                1.0,
                if selected {
                    theme.primary.border
                } else {
                    rune::Color::TRANSPARENT
                },
            )
            .hover_fill(theme.color_fill_quaternary)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(move |st: &mut GalleryState| {
                st.ai.stop_stream();
                st.ai.active_session_id = sid.clone();
                if let Some(sess) = st.ai.active_session()
                    && let Some(pos) = WB_MODELS.iter().position(|(mid, _, _)| *mid == sess.model)
                {
                    st.ai.wb_model_idx = pos;
                }
            })
            .child(
                text(sess_title.to_owned())
                    .font(if selected { theme.font_strong() } else { theme.font_base() })
                    .color(if selected { theme.primary.text } else { theme.color_text })
                    .truncate(),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        text(sess.model.clone())
                            .font(theme.font_sm())
                            .color(theme.color_text_tertiary)
                            .truncate(),
                    )
                    .child(
                        text(if is_zh {
                            format!("{} 条", sess.messages.len())
                        } else {
                            format!("{} msg", sess.messages.len())
                        })
                        .font(theme.font_tabular(11.0).lh(14.0))
                        .color(theme.color_text_tertiary),
                    ),
            );
        sess_list_col = sess_list_col.child(item_row);
    }

    let left_body = col()
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .padding(10.0)
        .gap(10.0)
        .child(
            SearchBar::controlled("ai-wb-search", &ai.wb_search)
                .placeholder(if is_zh { "搜索会话..." } else { "Search chats..." })
                .shortcut_hint("Ctrl+K")
                .size(ComponentSize::Small)
                .on_edit::<GalleryState>(|st| &mut st.ai.wb_search)
                .on_clear::<GalleryState>(|st, _| st.ai.wb_search = rune::TextEdit::default())
                .build(cx),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    Button::new(if is_zh { "新建对话" } else { "New Chat" })
                        .key("ai-wb-new-chat")
                        .size(ComponentSize::Small)
                        .primary()
                        .block(true)
                        .icon(&icons::PLUS)
                        .on_press(move |st: &mut GalleryState| st.ai.create_session(is_zh))
                        .build(cx)
                        .grow(1.0),
                ),
        )
        .child(sess_list_col);

    // 3. Center header: EditableText title + ModelBadge switcher + TokenTag
    let header_bar = row()
        .key("ai-wb-header")
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .child(
            row()
                .grow(1.0)
                .min_w(120.0)
                .gap(8.0)
                .center_y()
                .child(
                    EditableText::controlled("ai-wb-title", active_title)
                        .size(ComponentSize::Middle)
                        .trigger(EditableTextTrigger::Click)
                        .on_commit::<GalleryState>(|st, next, _| {
                            let clean = next.trim();
                            if !clean.is_empty()
                                && let Some(sess) = st.ai.active_session_mut()
                            {
                                sess.title = clean.to_owned();
                                sess.title_en = None;
                            }
                        })
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .min_w(0.0)
                .child(
                    el().key("ai-wb-model-cycle")
                        .role("button")
                        .label(if is_zh { "切换模型" } else { "Switch model" })
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .on_press(|st: &mut GalleryState| {
                            let cur_idx = st
                                .ai
                                .active_session()
                                .and_then(|sess| WB_MODELS.iter().position(|(mid, _, _)| *mid == sess.model))
                                .unwrap_or(st.ai.wb_model_idx % WB_MODELS.len());
                            let next_idx = (cur_idx + 1) % WB_MODELS.len();
                            st.ai.wb_model_idx = next_idx;
                            let (mid, _, mmax) = WB_MODELS[next_idx];
                            if let Some(sess) = st.ai.active_session_mut() {
                                sess.model = mid.to_owned();
                                sess.tokens_max = mmax;
                            }
                        })
                        .child(
                            ModelBadge::new("ai-wb-model-badge", model_id)
                                .provider(model_prov)
                                .size(ComponentSize::Small)
                                .build(cx),
                        ),
                )
                .child(
                    TokenTag::new("ai-wb-token-tag", tokens_used, tokens_max)
                        .style(TokenTagStyle::Bar)
                        .bar_width(48.0)
                        .build(cx),
                )
                .child(
                    ActionIcon::new("ai-wb-toggle-inspector", &icons::MENU_UNFOLD)
                        .size(ActionIconSize::Small)
                        .variant(ActionIconVariant::Outlined)
                        .active(ai.wb_right_expanded)
                        .tooltip(if is_zh { "切换检视栏" } else { "Toggle inspector" })
                        .on_press::<GalleryState>(|st, _| {
                            st.ai.wb_right_expanded = !st.ai.wb_right_expanded;
                        })
                        .build(cx),
                ),
        );

    // 4. Center message stream (WelcomeBanner + PromptSuggestions when empty, else ChatList)
    let entries: Vec<ChatListEntry> = active_sess
        .map(|sess| {
            let mut out = Vec::new();
            if !sess.messages.is_empty() {
                out.push(ChatListEntry::DateDivider(if is_zh {
                    "今天 · 架构评审".into()
                } else {
                    "Today · Architecture Review".into()
                }));
            }
            for msg in &sess.messages {
                let mut b = ChatBubble::new(format!("ai-wb-msg-{}", msg.id), msg.role)
                    .layout(ChatLayout::Bubble)
                    .author(if is_zh { msg.author_zh } else { msg.author_en })
                    .timestamp(msg.timestamp)
                    .streaming(msg.streaming)
                    .feedback(msg.feedback)
                    .actions_visibility(ChatActionsVisibility::Always);

                if let Some(m) = &msg.model {
                    b = b.model(m.clone()).header_addon(
                        ModelBadge::new(format!("ai-wb-mb-{}", msg.id), m.clone())
                            .variant(BlockVariant::Filled)
                            .size(ComponentSize::Small)
                            .build(cx),
                    );
                }
                if !msg.attachments.is_empty() {
                    b = b.attachments(msg.attachments.iter().map(|a| a.to_chat_attachment()));
                }
                if !msg.citations.is_empty() {
                    b = b.citations(msg.citations.clone());
                }
                let thought_steps = msg.display_thoughts(is_zh);
                if !thought_steps.is_empty() {
                    let steps: Vec<ThoughtStep> = thought_steps
                        .iter()
                        .map(|(sk, stitle, sout, sms)| {
                            ThoughtStep::new(sk.clone(), stitle.clone())
                                .status(if msg.streaming {
                                    ThoughtStepStatus::Running
                                } else {
                                    ThoughtStepStatus::Success
                                })
                                .duration_ms(*sms)
                                .output(sout.clone())
                        })
                        .collect();
                    let panel = ThinkingPanel::new(format!("ai-wb-think-{}", msg.id))
                        .thinking(msg.streaming)
                        .steps(steps)
                        .default_expand(false)
                        .variant(BlockVariant::Outlined)
                        .build(cx);
                    b = b.above_body(panel);
                }
                let body_text = msg.display_text(is_zh).to_owned();
                if msg.markdown {
                    b = b.content_markdown(body_text);
                } else {
                    b = b.content_text(body_text);
                }
                let mid = msg.id.clone();
                b = b.on_action::<GalleryState>(move |st, act, _| match act {
                    ChatMessageAction::Like => {
                        if let Some(sess) = st.ai.active_session_mut()
                            && let Some(m) = sess.messages.iter_mut().find(|x| x.id == mid)
                        {
                            m.feedback = if m.feedback == ChatFeedback::Liked {
                                ChatFeedback::None
                            } else {
                                ChatFeedback::Liked
                            };
                        }
                    }
                    ChatMessageAction::Dislike => {
                        if let Some(sess) = st.ai.active_session_mut()
                            && let Some(m) = sess.messages.iter_mut().find(|x| x.id == mid)
                        {
                            m.feedback = if m.feedback == ChatFeedback::Disliked {
                                ChatFeedback::None
                            } else {
                                ChatFeedback::Disliked
                            };
                        }
                    }
                    ChatMessageAction::Regenerate => {
                        st.ai.send_workbench_prompt(
                            if is_zh {
                                "重新总结 Render Pipeline 的 0-FPS 优化方案"
                            } else {
                                "Summarize the 0-FPS idle strategy again"
                            },
                            is_zh,
                        );
                    }
                    _ => {}
                });
                out.push(ChatListEntry::Message(b));
            }
            out
        })
        .unwrap_or_default();

    let sider_w = if scr.xl { 280.0 } else if scr.lg { 232.0 } else { 208.0 };
    let est_center_w = scr.width
        - sider_w
        - 100.0
        - 48.0
        - if !compact && ai.wb_left_expanded { ai.wb_left_width } else { 0.0 }
        - if show_right && ai.wb_right_expanded { ai.wb_right_width } else { 0.0 };
    let suggestion_cols = if est_center_w < 540.0 { 1 } else { 2 };

    let empty_view = col()
        .w_full()
        .max_w(640.0)
        .gap(16.0)
        .items_center()
        .child(
            WelcomeBanner::new(
                "ai-wb-welcome",
                if is_zh {
                    "今天想探索什么工程问题？"
                } else {
                    "What are we building today?"
                },
            )
            .icon(&icons::BULB)
            .subtitle(if is_zh {
                "基于纯 Rust GPU 渲染的原生 AI 对话工作台，内置思维链、语法高亮、Mermaid 流程图与 0-FPS 静止待机。"
            } else {
                "Native pure-Rust GPU AI workbench with reasoning timelines, syntax highlighting, Mermaid diagrams, and 0-FPS idle."
            })
            .quick_actions([
                WelcomeQuickAction::new("arch", if is_zh { "架构评审" } else { "Review Architecture" })
                    .icon(&icons::BRANCHES)
                    .primary(true),
                WelcomeQuickAction::new("perf", if is_zh { "性能剖析" } else { "Profile Frame" })
                    .icon(&icons::THUNDERBOLT),
            ])
            .on_action::<GalleryState>(move |st, id, _| {
                let prompt = if id == "arch" {
                    if is_zh { "请评审 antd-desktop 的 6-crate 分层依赖边界" } else { "Review the 6-crate DAG dependency boundaries" }
                } else if is_zh {
                    "如何验证静态页面达到 0-FPS 待机？"
                } else {
                    "How do we verify strict 0-FPS static idle?"
                };
                st.ai.send_workbench_prompt(prompt, is_zh);
            })
            .build(cx),
        )
        .child(
            PromptSuggestions::new("ai-wb-suggestions")
                .columns(suggestion_cols)
                .cards([
                    PromptCard::new(
                        "c1",
                        if is_zh { "生成 Mermaid 流程图" } else { "Draft Mermaid Flowchart" },
                        if is_zh { "绘制从输入到 0-FPS 渲染帧的完整流式管道" } else { "Diagram the full streaming token-to-GPU pipeline" },
                    )
                    .icon(&icons::BRANCHES)
                    .tag(if is_zh { "图表" } else { "Diagram" }),
                    PromptCard::new(
                        "c2",
                        if is_zh { "解释 BlockChrome 表面" } else { "Explain BlockChrome" },
                        if is_zh { "了解 Filled / Outlined / Borderless 不透明预合成机制" } else { "Inspect opaque Filled/Outlined/Borderless surface math" },
                    )
                    .icon(&icons::CODE)
                    .tag("Rust"),
                ])
                .chips([
                    PromptChip::new("ch1", if is_zh { "检查暗色对比度" } else { "Audit dark contrast" }),
                    PromptChip::new("ch2", if is_zh { "生成单元测试" } else { "Write unit tests" }),
                ])
                .centered_chips(true)
                .on_select::<GalleryState>(move |st, _, prompt, _| {
                    st.ai.send_workbench_prompt(prompt, is_zh);
                })
                .build(cx),
        );

    let chat_list = ChatList::new("ai-wb-chat-list", entries)
        .auto_scroll(true)
        .empty_slot(empty_view)
        .build(cx);

    // 5. Bottom ChatComposer
    let host_attach = std::rc::Rc::clone(cx.host());
    let host_drop = std::rc::Rc::clone(cx.host());
    let format_file_meta = |host: &dyn DesktopHost, p: &std::path::Path| -> String {
        let size_opt = host.file_metadata(p).map(|(sz, _)| sz).or_else(|| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::fs::metadata(p).ok().map(|m| m.len())
            }
            #[cfg(target_arch = "wasm32")]
            {
                None
            }
        });
        match size_opt {
            Some(b) if b >= 1024 * 1024 => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
            Some(b) if b >= 1024 => format!("{:.1} KB", b as f64 / 1024.0),
            Some(b) => format!("{b} B"),
            None => "File".to_owned(),
        }
    };
    let host_fmt_pick = std::rc::Rc::clone(cx.host());
    let host_fmt_drop = std::rc::Rc::clone(cx.host());
    let append_picked_chips = move |st: &mut GalleryState, paths: &[std::path::PathBuf], host: &dyn DesktopHost| {
        for p in paths {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| p.to_string_lossy().into_owned());
            if name.is_empty() {
                continue;
            }
            let n = st.ai.wb_attachments.len() + 1;
            let meta = format_file_meta(host, p);
            st.ai
                .wb_attachments
                .push(ChatAttachmentChip::new(format!("ctx-{n}"), name).meta(meta));
        }
    };
    let attach_btn = ActionIcon::new("ai-wb-attach", &icons::PAPER_CLIP)
        .size(ActionIconSize::Small)
        .variant(ActionIconVariant::Borderless)
        .tooltip(if is_zh { "添加附件" } else { "Add attachment" })
        .on_press_handler(rune::TxHandler::from_erased(move |sa, tx| {
            let opts = FileDialogOptions::new()
                .title(if is_zh { "选择附件" } else { "Select attachment" })
                .multiple(true);
            let h_fmt = std::rc::Rc::clone(&host_fmt_pick);
            host_attach.request_files(
                HostState::Access(sa),
                &opts,
                tx,
                Box::new(move |hst, paths, _| {
                    if let Some(st) = hst.cast::<GalleryState>() {
                        append_picked_chips(st, &paths, &*h_fmt);
                    }
                }),
            );
        }))
        .build(cx);

    let bottom_tools = row()
        .gap(4.0)
        .center_y()
        .child(attach_btn)
        .child(
            ActionIcon::new("ai-wb-web", &icons::GLOBAL)
                .size(ActionIconSize::Small)
                .variant(ActionIconVariant::Borderless)
                .active(ai.wb_web_search)
                .tooltip(if is_zh { "联网检索" } else { "Web search" })
                .on_press::<GalleryState>(|st, _| st.ai.wb_web_search = !st.ai.wb_web_search)
                .build(cx),
        );

    let composer_inner = ChatComposer::controlled("ai-wb-composer", &ai.wb_composer)
        .min_lines(2)
        .max_lines(5)
        .streaming(ai.wb_streaming)
        .attachments(ai.wb_attachments.clone())
        .bottom_toolbar(bottom_tools)
        .on_edit::<GalleryState>(|st| &mut st.ai.wb_composer)
        .on_send::<GalleryState>(move |st, msg, _| {
            st.ai.send_workbench_prompt(msg, is_zh);
        })
        .on_stop::<GalleryState>(|st, _| st.ai.stop_stream())
        .on_remove_attachment::<GalleryState>(|st, id, _| {
            st.ai.wb_attachments.retain(|c| c.id != id);
        })
        .build(cx);

    let composer = col()
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .pb(12.0)
        .pt(6.0)
        .child(composer_inner);
    let composer = host_drop.attach_file_drop(
        composer,
        FileDropHooks {
            accept_extensions: Vec::new(),
            on_drop: std::rc::Rc::new(move |hst, paths, _| {
                if let Some(st) = hst.cast::<GalleryState>() {
                    append_picked_chips(st, paths, &*host_fmt_drop);
                }
            }),
            on_rejected: None,
            on_hover: None,
            on_rejected_hover: None,
        },
    );

    let center_pane = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(theme.color_bg_container)
        .child(header_bar)
        .child(chat_list)
        .child(composer);

    // 6. Right collapsible Inspector DraggablePanel
    let inspector_body = col()
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(12.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text(if is_zh { "上下文窗口" } else { "Context Window" })
                        .font(TextStyle::new(12.0, 600.0).lh(16.0))
                        .color(theme.color_text_secondary),
                )
                .child(
                    TokenTag::new("ai-wb-insp-ring", tokens_used, tokens_max)
                        .style(TokenTagStyle::Ring)
                        .mode(TokenTagMode::Remained)
                        .build(cx),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text(if is_zh { "快速安装" } else { "Quick Install" })
                        .font(TextStyle::new(12.0, 600.0).lh(16.0))
                        .color(theme.color_text_secondary),
                )
                .child(
                    Snippet::new("ai-wb-insp-snip", "cargo add antd-rune")
                        .variant(BlockVariant::Filled)
                        .build(cx),
                ),
        )
        .child(
            CodeBlock::new(
                "ai-wb-insp-code",
                "pub struct Workbench {\n    pub model: &'static str,\n    pub idle_fps: u32,\n}\n",
            )
            .language("rust")
            .title("config.rs")
            .variant(BlockVariant::Outlined)
            .line_numbers(false)
            .wrap_lines(true)
            .allow_line_number_toggle(false)
            .allow_wrap_toggle(false)
            .font_size(11.0)
            .build(cx),
        );

    let mut shell = row()
        .key("ai-workbench-root")
        .w_full()
        .h(620.0)
        .min_w(0.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .clip_rounded(theme.border_radius_lg)
        .child(nav_rail);

    if !compact {
        shell = shell.child(
            DraggablePanel::new("ai-wb-left-panel", left_body)
                .placement(DraggablePanelPlacement::Left)
                .size(ai.wb_left_width)
                .min_size(170.0)
                .max_size(320.0)
                .expanded(ai.wb_left_expanded)
                .title(if is_zh { "会话列表" } else { "Conversations" })
                .on_size_change::<GalleryState>(|st, w, _| st.ai.wb_left_width = w)
                .on_expand_change::<GalleryState>(|st, e, _| st.ai.wb_left_expanded = e)
                .build(cx),
        );
    }

    shell = shell.child(center_pane);

    if show_right {
        shell = shell.child(
            DraggablePanel::new("ai-wb-right-panel", inspector_body)
                .placement(DraggablePanelPlacement::Right)
                .size(ai.wb_right_width)
                .min_size(180.0)
                .max_size(340.0)
                .expanded(ai.wb_right_expanded)
                .title(if is_zh { "检视面板" } else { "Inspector" })
                .on_size_change::<GalleryState>(|st, w, _| st.ai.wb_right_width = w)
                .on_expand_change::<GalleryState>(|st, e, _| st.ai.wb_right_expanded = e)
                .build(cx),
        );
    }

    shell
}
