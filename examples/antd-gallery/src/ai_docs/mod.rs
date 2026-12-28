//! Dedicated **AI & Chat Workbench** (`AI 与对话工作台`) documentation group housing
//! the flagship integrated AI workbench plus focused interactive docs for all 11 core primitives.

pub mod chat_docs;
pub mod primitives_docs;
pub mod state;
pub mod workbench_doc;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_WORKBENCH: &[&str] = &[
    "构建原生桌面级 AI 助手、多会话知识库问答或编码协作者工作台时",
    "需要同时串接导航轨、可拖拽检视栏、思维链、富文本消息流与流式输入器时",
];
const WHEN_CHAT: &[&str] = &[
    "展示用户/助手/系统多角色对话、Markdown/Mermaid/CodeBlock 富文本与引用来源时",
    "需要流式输出指示器（结束自动 0-FPS 待机）及自动滚底回到底部悬浮按钮时",
];
const WHEN_COMPOSER: &[&str] = &[
    "AI 对话输入区支持 Enter 发送 / Shift+Enter 换行、发送与停止生成切换时",
    "需要挂载附件/上下文 Chip、模型切换器、联网开关与 Token 计数提示时",
];
const WHEN_THOUGHT: &[&str] = &[
    "可视化深度思考过程、Agent 多步工具调用与输入/输出详情面板时",
    "需要每步独立 Pending/Running/Success/Error 状态与总耗时徽章时",
];
const WHEN_WELCOME: &[&str] = &[
    "新对话空状态展示品牌标识、欢迎标语、快捷入口与推荐提问卡片时",
    "在回答下方提供可点击的追问推荐 Chip 列表时",
];
const WHEN_CODE_SNIPPET: &[&str] = &[
    "在对话或文档中展示带语言徽章、行号开关、折叠与零定时器复制复位的代码块时",
    "需要单行可复制终端命令片段（如 $ cargo add antd-rune）时",
];
const WHEN_PRIMITIVES: &[&str] = &[
    "组装紧凑型 AI 工具栏图标按钮、就地重命名标题、带快捷键提示搜索框时",
    "需要展示模型厂商徽标与上下文窗口占用阈值告警条时",
];
const WHEN_NAV_PANEL: &[&str] = &[
    "构建带品牌 Logo 槽、激活指示条与悬浮 Tooltip 的紧凑垂直图标导航轨时",
    "需要可折叠、可零漂移拖拽调整宽/高的左/右/底侧边检视面板时",
];

/// The 8 **AI & Chat Workbench** documentation routes (Tier-2 desktop extension suite).
pub const AI_SUITES: [ComponentMeta; 8] = [
    ComponentMeta {
        slug: "ai-workbench",
        en: "AI Workbench",
        zh: "对话工作台综合演示",
        category: "ai",
        version_tag: Some("New"),
        summary: "旗舰级 AI 对话工作台综合演示：完整串接 SideNav、SearchBar、DraggablePanel、EditableText、ModelBadge/TokenTag、WelcomeBanner/PromptSuggestions、ThoughtChain、ChatList/ChatBubble（含 Markdown/Mermaid/CodeBlock）、ChatComposer 与 ActionIcon。",
        when_to_use: WHEN_WORKBENCH,
        keywords: "ai workbench chat assistant flagship streaming mermaid markdown",
    },
    ComponentMeta {
        slug: "ai-chat",
        en: "ChatBubble & ChatList",
        zh: "对话气泡与消息流",
        category: "ai",
        version_tag: None,
        summary: "支持 User/Assistant/System 角色、气泡/通栏布局、嵌入 Markdown/Mermaid/CodeBlock、流式指示器、引用来源、附件标签与自动滚底「回到底部」按钮。",
        when_to_use: WHEN_CHAT,
        keywords: "ai chat bubble item list message stream citation attachment markdown",
    },
    ComponentMeta {
        slug: "ai-composer",
        en: "ChatComposer",
        zh: "对话输入器",
        category: "ai",
        version_tag: None,
        summary: "多行自适应高度输入器，支持 Enter 发送 / Shift+Enter 换行、发送/停止切换、可移除附件 Chip、顶部/底部工具栏槽位与字符/Token 提示。",
        when_to_use: WHEN_COMPOSER,
        keywords: "ai chat composer input prompt send stop streaming attachments tokens",
    },
    ComponentMeta {
        slug: "ai-thought-chain",
        en: "ThoughtChain & ThinkingPanel",
        zh: "思维链与思考面板",
        category: "ai",
        version_tag: None,
        summary: "可折叠的深度思考与多步工具调用时间线，支持 Pending/Running/Success/Error 状态图标、耗时徽章与可展开输入/输出详情，完成后自动归零 0-FPS 待机。",
        when_to_use: WHEN_THOUGHT,
        keywords: "ai thought chain thinking panel reasoning tool call timeline",
    },
    ComponentMeta {
        slug: "ai-welcome",
        en: "Welcome & Prompts",
        zh: "欢迎与建议",
        category: "ai",
        version_tag: None,
        summary: "对话空状态欢迎横幅、响应式引导卡片网格与可点击的追问推荐 Chip 列表。",
        when_to_use: WHEN_WELCOME,
        keywords: "ai welcome banner prompt suggestions guide cards chips empty state",
    },
    ComponentMeta {
        slug: "ai-code-snippet",
        en: "CodeBlock & Snippet",
        zh: "代码块与命令片段",
        category: "ai",
        version_tag: None,
        summary: "复用 BlockChrome 的语法高亮代码块（语言徽章、行号开关、自动换行、折叠、零定时器复制复位）与单行可复制命令 Snippet。",
        when_to_use: WHEN_CODE_SNIPPET,
        keywords: "ai code block snippet highlighter copy line numbers collapse",
    },
    ComponentMeta {
        slug: "ai-workbench-primitives",
        en: "Workbench Primitives",
        zh: "工作台基础原语",
        category: "ai",
        version_tag: None,
        summary: "包含 ActionIcon、EditableText、SearchBar、ModelBadge 与 TokenTag 五个高频 AI 工作台基础交互原语。",
        when_to_use: WHEN_PRIMITIVES,
        keywords: "ai action icon editable text search bar model badge token tag",
    },
    ComponentMeta {
        slug: "ai-nav-panel",
        en: "SideNav & DraggablePanel",
        zh: "图标侧栏与可拖拽面板",
        category: "ai",
        version_tag: None,
        summary: "紧凑垂直图标轨 SideNav（品牌槽、激活指示条、Tooltip 与角标）以及支持左/右/底拖拽调整与折叠的 DraggablePanel。",
        when_to_use: WHEN_NAV_PANEL,
        keywords: "ai side nav rail draggable panel resize collapse inspector",
    },
];

pub fn is_ai_slug(slug: &str) -> bool {
    find_ai_meta(slug).is_some()
}

pub fn find_ai_meta(slug: &str) -> Option<&'static ComponentMeta> {
    AI_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_ai_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_ai_meta(slug).unwrap_or(&AI_SUITES[0]);
    match meta.slug {
        "ai-workbench" => workbench_doc::render(meta, s, cx),
        "ai-chat" => chat_docs::render_chat(meta, s, cx),
        "ai-composer" => chat_docs::render_composer(meta, s, cx),
        "ai-thought-chain" => chat_docs::render_thought_chain(meta, s, cx),
        "ai-welcome" => chat_docs::render_welcome(meta, s, cx),
        "ai-code-snippet" => primitives_docs::render_code_snippet(meta, s, cx),
        "ai-workbench-primitives" => primitives_docs::render_primitives(meta, s, cx),
        _ => primitives_docs::render_nav_panel(meta, s, cx),
    }
}
