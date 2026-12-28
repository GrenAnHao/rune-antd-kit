//! Reactive state model for the **AI & Chat Workbench** gallery showcase pages.

use antd_rune::desktop::{
    BlockVariant, ChatAttachment, ChatAttachmentChip, ChatFeedback, ChatLayout, ChatRole,
    TokenTagMode,
};
use antd_rune::markdown::MarkdownCitation;
use rune::{TextEdit, Tx};

/// One message entry inside the flagship AI Workbench conversation.
#[derive(Clone, Debug)]
pub struct AiMessage {
    pub id: String,
    pub role: ChatRole,
    pub author_zh: &'static str,
    pub author_en: &'static str,
    pub timestamp: &'static str,
    pub model: Option<String>,
    pub text: String,
    pub text_en: Option<String>,
    pub markdown: bool,
    pub thought_steps: Vec<(String, String, String, u64)>, // (key, title, output, ms)
    pub thought_steps_en: Option<Vec<(String, String, String, u64)>>,
    pub citations: Vec<MarkdownCitation>,
    pub attachments: Vec<AiAtt>,
    pub feedback: ChatFeedback,
    pub streaming: bool,
}

impl AiMessage {
    pub fn display_text(&self, is_zh: bool) -> &str {
        if !is_zh
            && let Some(ref en) = self.text_en
        {
            en.as_str()
        } else {
            self.text.as_str()
        }
    }

    pub fn display_thoughts(&self, is_zh: bool) -> &[(String, String, String, u64)] {
        if !is_zh
            && let Some(ref en) = self.thought_steps_en
        {
            en.as_slice()
        } else {
            self.thought_steps.as_slice()
        }
    }
}

#[derive(Clone, Debug)]
pub struct AiAtt {
    pub id: String,
    pub label: String,
    pub meta: String,
}

impl AiAtt {
    pub fn to_chat_attachment(&self) -> ChatAttachment {
        ChatAttachment::new(self.id.clone(), self.label.clone()).meta(self.meta.clone())
    }
}

/// One conversation session in the flagship workbench sidebar.
#[derive(Clone, Debug)]
pub struct AiSession {
    pub id: String,
    pub title: String,
    pub title_en: Option<String>,
    pub model: String,
    pub tokens_used: u64,
    pub tokens_max: u64,
    pub messages: Vec<AiMessage>,
}

impl AiSession {
    pub fn display_title(&self, is_zh: bool) -> &str {
        if !is_zh
            && let Some(ref en) = self.title_en
        {
            en.as_str()
        } else {
            self.title.as_str()
        }
    }
}

const STREAM_REPLY_ZH: &str = r#"已完成 **WGSL 渲染管线** 分析，关键结论如下：

1. 所有静态卡片在无动画期间保持 **`0 FPS` 待机**，零后台定时器。
2. `BlockChrome` 与 `CodeBlock` 共享不透明预合成表面，亮/暗色对比度均满足 WCAG AA `>= 4.5:1`。

```rust title="src/frame_budget.rs"
pub fn is_idle_ready(pending_anim: bool, streaming: bool) -> bool {
    !pending_anim && !streaming
}
```

```mermaid
flowchart LR
  U[用户输入] --> T[思维链推理]
  T --> S[流式输出]
  S --> I[0-FPS 待机]
```
"#;

const STREAM_REPLY_EN: &str = r#"Completed the **WGSL render pipeline** analysis with key findings:

1. Static surfaces settle cleanly to **`0 FPS` idle** with zero background timers.
2. `BlockChrome` and `CodeBlock` share opaque pre-composited surfaces meeting WCAG AA `>= 4.5:1` contrast in both Light and Dark themes.

```rust title="src/frame_budget.rs"
pub fn is_idle_ready(pending_anim: bool, streaming: bool) -> bool {
    !pending_anim && !streaming
}
```

```mermaid
flowchart LR
  U[User Prompt] --> T[Thought Chain]
  T --> S[Token Stream]
  S --> I[0-FPS Idle]
```
"#;

/// Showcase state embedded in `GalleryState::ai`.
pub struct AiShowcaseState {
    // Flagship workbench state
    pub nav_tab: String,
    pub sessions: Vec<AiSession>,
    pub active_session_id: String,
    pub wb_search: TextEdit,
    pub wb_composer: TextEdit,
    pub wb_attachments: Vec<ChatAttachmentChip>,
    pub wb_web_search: bool,
    pub wb_model_idx: usize,
    pub wb_left_expanded: bool,
    pub wb_left_width: f32,
    pub wb_right_expanded: bool,
    pub wb_right_width: f32,
    pub wb_streaming: bool,
    pub wb_stream_msg_id: Option<String>,
    pub wb_stream_source: String,
    pub wb_stream_chars: usize,
    pub wb_stream_last_tick: f64,
    pub next_msg_seq: usize,
    pub next_sess_seq: usize,

    // Individual component demo state
    pub chat_layout: ChatLayout,
    pub chat_hover_actions: bool,
    pub composer_edit: TextEdit,
    pub composer_streaming: bool,
    pub composer_web_search: bool,
    pub composer_attachments: Vec<ChatAttachmentChip>,
    pub composer_last_sent: Option<String>,
    pub thought_running: bool,
    pub welcome_last_prompt: Option<String>,
    pub code_variant: BlockVariant,
    pub editable_title: Option<String>,
    pub editable_dbl_title: Option<String>,
    pub search_demo: TextEdit,
    pub search_submitted: Option<String>,
    pub token_mode: TokenTagMode,
    pub token_pct_idx: usize,
    pub nav_demo_selected: String,
    pub panel_demo_left_w: f32,
    pub panel_demo_right_w: f32,
    pub panel_demo_bottom_h: f32,
    pub panel_demo_right_open: bool,
    pub action_demo_pinned: bool,
    pub action_demo_starred: bool,
    pub action_demo_loading: bool,
}

pub const WB_MODELS: &[(&str, &str, u64)] = &[
    ("nova-3.5-pro", "nova", 200_000),
    ("atlas-4o", "atlas", 128_000),
    ("horizon-2.5-pro", "horizon", 1_000_000),
    ("prism-r1", "prism", 128_000),
    ("orbit-72b", "orbit", 131_072),
];

impl Default for AiShowcaseState {
    fn default() -> Self {
        let primary_md_zh = "你好！这是 **Ant Design Rune AI 工作台** 的旗舰对话演示，直接组合了 `Markdown`、`Mermaid`、`CodeBlock` 与 `ThoughtChain`：\n\n| 模块 | 状态 | 静止功耗 |\n| :--- | :---: | ---: |\n| `ChatList` | 就绪 | 0 FPS |\n| `CodeBlock` | 语法高亮 | 0 FPS |\n| `ThoughtChain` | 可折叠 | 0 FPS |\n\n```rust title=\"src/main.rs\"\npub fn greet(model: &str) -> String {\n    format!(\"Hello from {model} on Rune WGPU!\")\n}\n```\n\n```mermaid\nflowchart LR\n  A[Prompt] --> B[Reasoning]\n  B --> C[Markdown]\n  C --> D[GPU Frame]\n```";
        let primary_md_en = "Hello! This flagship **Ant Design Rune AI Workbench** demo composes `Markdown`, `Mermaid`, `CodeBlock`, and `ThoughtChain` natively:\n\n| Module | Status | Idle Cost |\n| :--- | :---: | ---: |\n| `ChatList` | Ready | 0 FPS |\n| `CodeBlock` | Highlighted | 0 FPS |\n| `ThoughtChain` | Collapsible | 0 FPS |\n\n```rust title=\"src/main.rs\"\npub fn greet(model: &str) -> String {\n    format!(\"Hello from {model} on Rune WGPU!\")\n}\n```\n\n```mermaid\nflowchart LR\n  A[Prompt] --> B[Reasoning]\n  B --> C[Markdown]\n  C --> D[GPU Frame]\n```";
        let sessions = vec![
            AiSession {
                id: "sess-arch".into(),
                title: "GPU 渲染架构评审".into(),
                title_en: Some("GPU Render Architecture".into()),
                model: "nova-3.5-pro".into(),
                tokens_used: 38_400,
                tokens_max: 200_000,
                messages: vec![
                    AiMessage {
                        id: "m-sys-1".into(),
                        role: ChatRole::System,
                        author_zh: "系统",
                        author_en: "System",
                        timestamp: "10:00",
                        model: None,
                        text: "会话已启用纯 Rust 本地语法高亮与思维链追踪".into(),
                        text_en: Some("Pure-Rust local syntax highlighting and thought-chain tracing enabled".into()),
                        markdown: false,
                        thought_steps: Vec::new(),
                        thought_steps_en: None,
                        citations: Vec::new(),
                        attachments: Vec::new(),
                        feedback: ChatFeedback::None,
                        streaming: false,
                    },
                    AiMessage {
                        id: "m-u-1".into(),
                        role: ChatRole::User,
                        author_zh: "开发者",
                        author_en: "Developer",
                        timestamp: "10:02",
                        model: None,
                        text: "请总结 antd-rune 的 AI 对话组件如何复用 BlockChrome 并保持 0-FPS 静止待机。".into(),
                        text_en: Some("Summarize how antd-rune AI chat components reuse BlockChrome and maintain 0-FPS static idle.".into()),
                        markdown: false,
                        thought_steps: Vec::new(),
                        thought_steps_en: None,
                        citations: Vec::new(),
                        attachments: vec![AiAtt {
                            id: "att-1".into(),
                            label: "block_chrome.rs".into(),
                            meta: "24 KB".into(),
                        }],
                        feedback: ChatFeedback::None,
                        streaming: false,
                    },
                    AiMessage {
                        id: "m-a-1".into(),
                        role: ChatRole::Assistant,
                        author_zh: "架构助手",
                        author_en: "Architect AI",
                        timestamp: "10:02",
                        model: Some("nova-3.5-pro".into()),
                        text: primary_md_zh.into(),
                        text_en: Some(primary_md_en.into()),
                        markdown: true,
                        thought_steps: vec![
                            (
                                "s1".into(),
                                "检索工作区底座模块".into(),
                                "matched: block_chrome.rs, markdown/render.rs, brand_icons/model_map.rs".into(),
                                180,
                            ),
                            (
                                "s2".into(),
                                "核对亮/暗色对比度与 0-FPS 策略".into(),
                                "primary.text >= 4.5:1; hover reset via on_hover_change_any + tx.live_only()".into(),
                                320,
                            ),
                        ],
                        thought_steps_en: Some(vec![
                            (
                                "s1".into(),
                                "Scan reusable workspace base modules".into(),
                                "matched: block_chrome.rs, markdown/render.rs, brand_icons/model_map.rs".into(),
                                180,
                            ),
                            (
                                "s2".into(),
                                "Verify Light/Dark contrast & 0-FPS idle".into(),
                                "primary.text >= 4.5:1; hover reset via on_hover_change_any + tx.live_only()".into(),
                                320,
                            ),
                        ]),
                        citations: vec![
                            MarkdownCitation::new("BlockChrome Design", "https://rune.local/docs/block-chrome")
                                .domain("rune.local"),
                            MarkdownCitation::new("Ant Design v6 Tokens", "https://ant.design/docs/spec/colors")
                                .domain("ant.design"),
                        ],
                        attachments: Vec::new(),
                        feedback: ChatFeedback::Liked,
                        streaming: false,
                    },
                ],
            },
            AiSession {
                id: "sess-empty".into(),
                title: "新对话（欢迎页）".into(),
                title_en: Some("New Chat (Welcome)".into()),
                model: "atlas-4o".into(),
                tokens_used: 0,
                tokens_max: 128_000,
                messages: Vec::new(),
            },
            AiSession {
                id: "sess-perf".into(),
                title: "Token 预算与上下文窗口".into(),
                title_en: Some("Token Budget & Window".into()),
                model: "prism-r1".into(),
                tokens_used: 98_200,
                tokens_max: 128_000,
                messages: vec![AiMessage {
                    id: "m-perf-1".into(),
                    role: ChatRole::Assistant,
                    author_zh: "推理助手",
                    author_en: "Reasoning AI",
                    timestamp: "09:41",
                    model: Some("prism-r1".into()),
                    text: "当前上下文已使用 **77%**，建议通过 `TokenTag` 提示用户适时压缩历史对话或切换至更大窗口模型。".into(),
                    text_en: Some("Context usage is at **77%**. Use `TokenTag` to prompt users to compact history or switch to a larger context window.".into()),
                    markdown: true,
                    thought_steps: Vec::new(),
                    thought_steps_en: None,
                    citations: Vec::new(),
                    attachments: Vec::new(),
                    feedback: ChatFeedback::None,
                    streaming: false,
                }],
            },
        ];

        Self {
            nav_tab: "chat".into(),
            sessions,
            active_session_id: "sess-arch".into(),
            wb_search: TextEdit::default(),
            wb_composer: TextEdit::default(),
            wb_attachments: vec![ChatAttachmentChip::new("ctx-1", "architecture.md").meta("12 KB")],
            wb_web_search: true,
            wb_model_idx: 0,
            wb_left_expanded: true,
            wb_left_width: 180.0,
            wb_right_expanded: true,
            wb_right_width: 228.0,
            wb_streaming: false,
            wb_stream_msg_id: None,
            wb_stream_source: String::new(),
            wb_stream_chars: 0,
            wb_stream_last_tick: 0.0,
            next_msg_seq: 10,
            next_sess_seq: 4,

            chat_layout: ChatLayout::Bubble,
            chat_hover_actions: false,
            composer_edit: TextEdit::default(),
            composer_streaming: false,
            composer_web_search: true,
            composer_attachments: vec![
                ChatAttachmentChip::new("c-att-1", "drag.rs").meta("18 KB"),
                ChatAttachmentChip::new("c-att-2", "theme.toml").meta("3 KB"),
            ],
            composer_last_sent: None,
            thought_running: false,
            welcome_last_prompt: None,
            code_variant: BlockVariant::Outlined,
            editable_title: None,
            editable_dbl_title: None,
            search_demo: TextEdit::default(),
            search_submitted: None,
            token_mode: TokenTagMode::Used,
            token_pct_idx: 0,
            nav_demo_selected: "chat".into(),
            panel_demo_left_w: 180.0,
            panel_demo_right_w: 220.0,
            panel_demo_bottom_h: 110.0,
            panel_demo_right_open: true,
            action_demo_pinned: true,
            action_demo_starred: false,
            action_demo_loading: false,
        }
    }
}

impl AiShowcaseState {
    pub fn active_session(&self) -> Option<&AiSession> {
        self.sessions
            .iter()
            .find(|s| s.id == self.active_session_id)
            .or_else(|| self.sessions.first())
    }

    pub fn active_session_mut(&mut self) -> Option<&mut AiSession> {
        let target = self.active_session_id.clone();
        if let Some(pos) = self.sessions.iter().position(|s| s.id == target) {
            self.sessions.get_mut(pos)
        } else {
            self.sessions.first_mut()
        }
    }

    pub fn create_session(&mut self, is_zh: bool) {
        self.stop_stream();
        let seq = self.next_sess_seq;
        self.next_sess_seq += 1;
        let id = format!("sess-{seq}");
        let (model, _, max_tok) = WB_MODELS[self.wb_model_idx % WB_MODELS.len()];
        self.sessions.insert(
            0,
            AiSession {
                id: id.clone(),
                title: if is_zh {
                    format!("新会话 #{seq}")
                } else {
                    format!("New Chat #{seq}")
                },
                title_en: None,
                model: model.to_owned(),
                tokens_used: 0,
                tokens_max: max_tok,
                messages: Vec::new(),
            },
        );
        self.active_session_id = id;
    }

    pub fn send_workbench_prompt(&mut self, prompt: &str, is_zh: bool) {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return;
        }
        self.stop_stream();
        let user_id = format!("m-u-{}", self.next_msg_seq);
        self.next_msg_seq += 1;
        let asst_id = format!("m-a-{}", self.next_msg_seq);
        self.next_msg_seq += 1;

        let (model_id, _, _) = WB_MODELS[self.wb_model_idx % WB_MODELS.len()];
        let atts: Vec<AiAtt> = self
            .wb_attachments
            .drain(..)
            .map(|c| AiAtt {
                id: c.id,
                label: c.label,
                meta: c.meta.unwrap_or_default(),
            })
            .collect();
        let prompt_owned = trimmed.to_owned();
        if let Some(sess) = self.active_session_mut() {
            if sess.messages.is_empty() {
                let short: String = prompt_owned.chars().take(16).collect();
                sess.title = short;
                sess.title_en = None;
            }
            sess.model = model_id.to_owned();
            sess.tokens_used = (sess.tokens_used + (prompt_owned.len() as u64).max(120)).min(sess.tokens_max);
            sess.messages.push(AiMessage {
                id: user_id,
                role: ChatRole::User,
                author_zh: "开发者",
                author_en: "Developer",
                timestamp: "10:08",
                model: None,
                text: prompt_owned,
                text_en: None,
                markdown: false,
                thought_steps: Vec::new(),
                thought_steps_en: None,
                citations: Vec::new(),
                attachments: atts,
                feedback: ChatFeedback::None,
                streaming: false,
            });
            sess.messages.push(AiMessage {
                id: asst_id.clone(),
                role: ChatRole::Assistant,
                author_zh: "架构助手",
                author_en: "Architect AI",
                timestamp: "10:08",
                model: Some(model_id.to_owned()),
                text: String::new(),
                text_en: None,
                markdown: true,
                thought_steps: vec![(
                    "plan".into(),
                    if is_zh { "规划响应结构".into() } else { "Plan response structure".into() },
                    "reuse: BlockChrome, Markdown, Mermaid".into(),
                    140,
                )],
                thought_steps_en: None,
                citations: vec![
                    MarkdownCitation::new("Runtime Architecture", "https://rune.local/arch")
                        .domain("rune.local"),
                ],
                attachments: Vec::new(),
                feedback: ChatFeedback::None,
                streaming: true,
            });
        }
        self.wb_composer = TextEdit::default();
        self.wb_streaming = true;
        self.wb_stream_msg_id = Some(asst_id);
        self.wb_stream_source = if is_zh {
            STREAM_REPLY_ZH.to_owned()
        } else {
            STREAM_REPLY_EN.to_owned()
        };
        self.wb_stream_chars = 0;
        self.wb_stream_last_tick = 0.0;
    }

    pub fn stop_stream(&mut self) {
        if !self.wb_streaming {
            return;
        }
        if let Some(target_id) = self.wb_stream_msg_id.take() {
            for sess in &mut self.sessions {
                if let Some(m) = sess.messages.iter_mut().find(|m| m.id == target_id) {
                    m.streaming = false;
                }
            }
        }
        self.wb_streaming = false;
        self.wb_stream_source.clear();
        self.wb_stream_chars = 0;
    }

    /// Advances active simulated token streaming and cleanly returns to `0-FPS` idle upon completion.
    pub fn tick_poll(&mut self, on_workbench: bool, now: f64, tx: &mut Tx) -> bool {
        if !on_workbench {
            if self.wb_streaming {
                self.stop_stream();
            }
            return false;
        }
        if !self.wb_streaming {
            return false;
        }
        if self.wb_stream_last_tick > 0.0 && now - self.wb_stream_last_tick < 0.032 {
            return false;
        }
        self.wb_stream_last_tick = now;

        let total = self.wb_stream_source.chars().count();
        let next_chars = (self.wb_stream_chars + 10).min(total);
        self.wb_stream_chars = next_chars;
        let slice: String = self.wb_stream_source.chars().take(next_chars).collect();
        let done = next_chars >= total;

        if let Some(target_id) = self.wb_stream_msg_id.clone() {
            for sess in &mut self.sessions {
                if let Some(m) = sess.messages.iter_mut().find(|m| m.id == target_id) {
                    m.text = slice.clone();
                    m.streaming = !done;
                }
            }
        }
        if done {
            self.wb_streaming = false;
            self.wb_stream_msg_id = None;
            self.wb_stream_source.clear();
        }
        tx.animated();
        true
    }
}
