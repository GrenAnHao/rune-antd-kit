//! Localized copy and dynamic formatters for the AI & Chat Workbench suite ([`AiLocale`]).

/// Localized labels, placeholders, action tooltips, and formatters for AI & Chat Workbench
/// components (`ChatBubble`/`ChatList`, `ChatComposer`, `ThoughtChain`/`ThinkingPanel`,
/// `WelcomeBanner`/`PromptSuggestions`, `ActionIcon`, `CodeBlock`/`Snippet`, `EditableText`,
/// `SearchBar`, `DraggablePanel`, `SideNav`, `ModelBadge`/`TokenTag`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiLocale {
    // ChatBubble / ChatList
    pub copy: String,
    pub copied: String,
    pub regenerate: String,
    pub edit: String,
    pub like: String,
    pub dislike: String,
    pub back_to_bottom: String,
    pub streaming_label: String,
    pub citations_label: String,
    pub attachments_label: String,
    pub role_user: String,
    pub role_assistant: String,
    pub role_system: String,
    // ChatComposer
    pub composer_placeholder: String,
    pub send: String,
    pub stop: String,
    pub attach: String,
    pub remove_attachment: String,
    pub composer_hint: String,
    pub chars_template: String,
    pub tokens_template: String,
    // ThoughtChain / ThinkingPanel
    pub thinking: String,
    pub thought_complete: String,
    pub thought_duration_template: String,
    pub step_pending: String,
    pub step_running: String,
    pub step_success: String,
    pub step_error: String,
    pub input_label: String,
    pub output_label: String,
    pub steps_count_template: String,
    // EditableText
    pub confirm: String,
    pub cancel: String,
    pub editable_placeholder: String,
    // SearchBar
    pub search_placeholder: String,
    pub clear_search: String,
    // CodeBlock / Snippet
    pub show_line_numbers: String,
    pub hide_line_numbers: String,
    pub wrap_lines: String,
    pub unwrap_lines: String,
    // DraggablePanel
    pub collapse_panel: String,
    pub expand_panel: String,
    pub resize_panel: String,
    // TokenTag
    pub tokens_used: String,
    pub tokens_remained: String,
    pub tokens_overload: String,
}

impl Default for AiLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl AiLocale {
    /// Built-in English (`en-US`) AI & Chat Workbench copy.
    pub fn en_us() -> Self {
        Self {
            copy: "Copy".into(),
            copied: "Copied".into(),
            regenerate: "Regenerate".into(),
            edit: "Edit".into(),
            like: "Helpful".into(),
            dislike: "Not helpful".into(),
            back_to_bottom: "Back to bottom".into(),
            streaming_label: "Generating...".into(),
            citations_label: "Sources".into(),
            attachments_label: "Attachments".into(),
            role_user: "You".into(),
            role_assistant: "Assistant".into(),
            role_system: "System".into(),
            composer_placeholder: "Ask anything... (Enter to send, Shift+Enter for newline)".into(),
            send: "Send".into(),
            stop: "Stop generating".into(),
            attach: "Attach context".into(),
            remove_attachment: "Remove attachment".into(),
            composer_hint: "Enter to send · Shift+Enter newline".into(),
            chars_template: "{count} chars".into(),
            tokens_template: "~{count} tok".into(),
            thinking: "Thinking...".into(),
            thought_complete: "Thought complete".into(),
            thought_duration_template: "Thought for {duration}".into(),
            step_pending: "Pending".into(),
            step_running: "Running".into(),
            step_success: "Completed".into(),
            step_error: "Failed".into(),
            input_label: "Input".into(),
            output_label: "Output".into(),
            steps_count_template: "{count} steps".into(),
            confirm: "Confirm".into(),
            cancel: "Cancel".into(),
            editable_placeholder: "Untitled".into(),
            search_placeholder: "Search conversations...".into(),
            clear_search: "Clear search".into(),
            show_line_numbers: "Show line numbers".into(),
            hide_line_numbers: "Hide line numbers".into(),
            wrap_lines: "Wrap lines".into(),
            unwrap_lines: "Disable wrap".into(),
            collapse_panel: "Collapse panel".into(),
            expand_panel: "Expand panel".into(),
            resize_panel: "Resize panel".into(),
            tokens_used: "Used".into(),
            tokens_remained: "Remaining".into(),
            tokens_overload: "Context limit reached".into(),
        }
    }

    /// Built-in Simplified Chinese (`zh-CN`) AI & Chat Workbench copy.
    pub fn zh_cn() -> Self {
        Self {
            copy: "复制".into(),
            copied: "已复制".into(),
            regenerate: "重新生成".into(),
            edit: "编辑".into(),
            like: "有帮助".into(),
            dislike: "需改进".into(),
            back_to_bottom: "回到底部".into(),
            streaming_label: "正在生成...".into(),
            citations_label: "引用来源".into(),
            attachments_label: "附件".into(),
            role_user: "你".into(),
            role_assistant: "助手".into(),
            role_system: "系统".into(),
            composer_placeholder: "输入你的问题…（Enter 发送，Shift+Enter 换行）".into(),
            send: "发送".into(),
            stop: "停止生成".into(),
            attach: "添加附件".into(),
            remove_attachment: "移除附件".into(),
            composer_hint: "Enter 发送 · Shift+Enter 换行".into(),
            chars_template: "{count} 字符".into(),
            tokens_template: "约 {count} tok".into(),
            thinking: "深度思考中...".into(),
            thought_complete: "已完成思考".into(),
            thought_duration_template: "已思考 {duration}".into(),
            step_pending: "待执行".into(),
            step_running: "执行中".into(),
            step_success: "已完成".into(),
            step_error: "失败".into(),
            input_label: "输入".into(),
            output_label: "输出".into(),
            steps_count_template: "{count} 个步骤".into(),
            confirm: "确认".into(),
            cancel: "取消".into(),
            editable_placeholder: "未命名".into(),
            search_placeholder: "搜索会话...".into(),
            clear_search: "清空搜索".into(),
            show_line_numbers: "显示行号".into(),
            hide_line_numbers: "隐藏行号".into(),
            wrap_lines: "自动换行".into(),
            unwrap_lines: "取消换行".into(),
            collapse_panel: "折叠面板".into(),
            expand_panel: "展开面板".into(),
            resize_panel: "调整面板尺寸".into(),
            tokens_used: "已用".into(),
            tokens_remained: "剩余".into(),
            tokens_overload: "已达上下文上限".into(),
        }
    }

    pub fn format_chars(&self, count: usize) -> String {
        self.chars_template.replace("{count}", &count.to_string())
    }

    pub fn format_tokens(&self, count: usize) -> String {
        self.tokens_template.replace("{count}", &count.to_string())
    }

    pub fn format_thought_duration(&self, duration: &str) -> String {
        self.thought_duration_template.replace("{duration}", duration)
    }

    pub fn format_steps_count(&self, count: usize) -> String {
        self.steps_count_template.replace("{count}", &count.to_string())
    }
}
