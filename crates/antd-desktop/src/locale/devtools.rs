//! Localized copy and formatters for the Developer & Productivity Workbench suite
//! ([`DevtoolsLocale`]).

/// Localized copy for `DiffViewer`, `LogViewer`, `JsonTree`, `KeyValueEditor`,
/// `KanbanBoard`, `FileTree`, `TerminalPanel`, and `DiagnosticsPanel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevtoolsLocale {
    // DiffViewer
    pub diff_split: String,
    pub diff_unified: String,
    pub diff_prev_hunk: String,
    pub diff_next_hunk: String,
    pub diff_expand_context: String,
    pub diff_collapse_context: String,
    pub diff_no_changes: String,
    pub diff_old_label: String,
    pub diff_new_label: String,
    pub diff_hunk_template: String,
    pub diff_word_wrap: String,
    pub diff_ignore_ws: String,
    pub diff_stage_hunk: String,
    pub diff_unstage_hunk: String,
    pub diff_revert_hunk: String,
    pub diff_restore_hunk: String,
    pub diff_staged_template: String,
    pub diff_reverted_badge: String,
    // LogViewer
    pub log_search_placeholder: String,
    pub log_timestamps: String,
    pub log_follow_tail: String,
    pub log_paused: String,
    pub log_prev_match: String,
    pub log_next_match: String,
    pub log_no_matches: String,
    pub log_clear_filter: String,
    pub log_lines_template: String,
    pub log_regex: String,
    pub log_case_sensitive: String,
    pub log_invalid_regex: String,
    pub log_start_burst: String,
    pub log_pause_burst: String,
    pub log_live_badge: String,
    pub log_clear: String,
    pub log_copy_filtered: String,
    pub log_copied: String,
    pub log_detail_payload: String,
    pub log_detail_stacktrace: String,
    pub log_col_line: String,
    pub log_col_time: String,
    pub log_col_level: String,
    pub log_col_module: String,
    pub log_col_message: String,
    pub log_showing_template: String,
    // JsonTree
    pub json_expand_all: String,
    pub json_collapse_all: String,
    pub json_search_placeholder: String,
    pub json_copy_path: String,
    pub json_copy_value: String,
    pub json_copied: String,
    pub json_empty: String,
    pub json_depth_all: String,
    pub json_view_tree: String,
    pub json_view_raw: String,
    pub json_prev_match: String,
    pub json_next_match: String,
    pub json_edit_hint: String,
    pub json_invalid_value: String,
    // KeyValueEditor
    pub kv_key_placeholder: String,
    pub kv_value_placeholder: String,
    pub kv_add_row: String,
    pub kv_delete_row: String,
    pub kv_show_secret: String,
    pub kv_hide_secret: String,
    pub kv_duplicate_warning_template: String,
    pub kv_export_preview: String,
    pub kv_hide_preview: String,
    pub kv_copy_export: String,
    pub kv_enable_row: String,
    pub kv_mode_table: String,
    pub kv_mode_bulk: String,
    pub kv_bulk_hint: String,
    pub kv_move_up: String,
    pub kv_move_down: String,
    pub kv_valid_badge: String,
    pub kv_invalid_key_badge: String,
    pub kv_presets_label: String,
    pub kv_export_curl: String,
    // KanbanBoard
    pub kanban_add_card: String,
    pub kanban_new_card_placeholder: String,
    pub kanban_move_left: String,
    pub kanban_move_right: String,
    pub kanban_move_up: String,
    pub kanban_move_down: String,
    pub kanban_wip_exceeded: String,
    pub kanban_cancel: String,
    pub kanban_confirm: String,
    pub kanban_priority_low: String,
    pub kanban_priority_medium: String,
    pub kanban_priority_high: String,
    pub kanban_priority_urgent: String,
    pub kanban_search_placeholder: String,
    pub kanban_all_priorities: String,
    pub kanban_all_assignees: String,
    pub kanban_add_column: String,
    pub kanban_new_col_placeholder: String,
    pub kanban_collapse_col: String,
    pub kanban_expand_col: String,
    pub kanban_drop_here: String,
    pub kanban_drawer_title: String,
    pub kanban_field_title: String,
    pub kanban_field_desc: String,
    pub kanban_field_priority: String,
    pub kanban_field_tag: String,
    pub kanban_field_assignee: String,
    pub kanban_save: String,
    pub kanban_delete_card: String,
    pub kanban_close: String,
    // FileTree
    pub tree_filter_placeholder: String,
    pub tree_expand_all: String,
    pub tree_collapse_all: String,
    pub tree_empty: String,
    pub tree_new_file: String,
    pub tree_new_folder: String,
    pub tree_rename: String,
    pub tree_delete: String,
    pub tree_new_file_placeholder: String,
    pub tree_new_folder_placeholder: String,
    pub tree_changes_template: String,
    // TerminalPanel
    pub term_title: String,
    pub term_placeholder: String,
    pub term_clear: String,
    pub term_copy: String,
    pub term_copied: String,
    pub term_idle_badge: String,
    // DiagnosticsPanel
    pub diag_title: String,
    pub diag_all: String,
    pub diag_errors: String,
    pub diag_warnings: String,
    pub diag_info: String,
    pub diag_search_placeholder: String,
    pub diag_empty: String,
}

impl Default for DevtoolsLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl DevtoolsLocale {
    /// Built-in English (`en-US`) devtools workbench localization pack.
    pub fn en_us() -> Self {
        Self {
            diff_split: "Split".into(),
            diff_unified: "Unified".into(),
            diff_prev_hunk: "Prev Hunk".into(),
            diff_next_hunk: "Next Hunk".into(),
            diff_expand_context: "Expand {count} unchanged lines".into(),
            diff_collapse_context: "Collapse context".into(),
            diff_no_changes: "No differences".into(),
            diff_old_label: "Original".into(),
            diff_new_label: "Modified".into(),
            diff_hunk_template: "Hunk {idx}/{total}".into(),
            diff_word_wrap: "Wrap".into(),
            diff_ignore_ws: "Ignore WS".into(),
            diff_stage_hunk: "Stage Hunk".into(),
            diff_unstage_hunk: "Unstage".into(),
            diff_revert_hunk: "Revert Hunk".into(),
            diff_restore_hunk: "Restore".into(),
            diff_staged_template: "Staged {n}/{total}".into(),
            diff_reverted_badge: "Reverted".into(),

            log_search_placeholder: "Filter logs...".into(),
            log_timestamps: "Timestamps".into(),
            log_follow_tail: "Follow Tail".into(),
            log_paused: "0 FPS IDLE".into(),
            log_prev_match: "Previous match".into(),
            log_next_match: "Next match".into(),
            log_no_matches: "No matching log entries".into(),
            log_clear_filter: "Clear".into(),
            log_lines_template: "{shown} / {total} lines".into(),
            log_regex: "Regex".into(),
            log_case_sensitive: "Match Case".into(),
            log_invalid_regex: "Invalid regex".into(),
            log_start_burst: "Start".into(),
            log_pause_burst: "Pause".into(),
            log_live_badge: "LIVE".into(),
            log_clear: "Clear".into(),
            log_copy_filtered: "Copy Filtered".into(),
            log_copied: "Copied".into(),
            log_detail_payload: "Payload (JSON)".into(),
            log_detail_stacktrace: "Stacktrace".into(),
            log_col_line: "#".into(),
            log_col_time: "TIME".into(),
            log_col_level: "LEVEL".into(),
            log_col_module: "MODULE".into(),
            log_col_message: "MESSAGE".into(),
            log_showing_template: "Showing {shown} / {total}".into(),

            json_expand_all: "Expand All".into(),
            json_collapse_all: "Collapse All".into(),
            json_search_placeholder: "Filter keys or values...".into(),
            json_copy_path: "Copy Path".into(),
            json_copy_value: "Copy Value".into(),
            json_copied: "Copied".into(),
            json_empty: "No matching fields".into(),
            json_depth_all: "All".into(),
            json_view_tree: "Tree".into(),
            json_view_raw: "Raw JSON".into(),
            json_prev_match: "Prev".into(),
            json_next_match: "Next".into(),
            json_edit_hint: "Click primitive value to edit".into(),
            json_invalid_value: "Invalid value".into(),

            kv_key_placeholder: "KEY".into(),
            kv_value_placeholder: "Value".into(),
            kv_add_row: "Add Variable".into(),
            kv_delete_row: "Delete row".into(),
            kv_show_secret: "Show secret".into(),
            kv_hide_secret: "Hide secret".into(),
            kv_duplicate_warning_template: "Duplicate key detected: {keys}".into(),
            kv_export_preview: "Export Preview".into(),
            kv_hide_preview: "Hide Preview".into(),
            kv_copy_export: "Copy".into(),
            kv_enable_row: "Enable row".into(),
            kv_mode_table: "Table".into(),
            kv_mode_bulk: "Bulk .env".into(),
            kv_bulk_hint: "KEY=VALUE per line (# comments become disabled rows)".into(),
            kv_move_up: "Move up".into(),
            kv_move_down: "Move down".into(),
            kv_valid_badge: "Valid".into(),
            kv_invalid_key_badge: "Invalid key".into(),
            kv_presets_label: "Presets".into(),
            kv_export_curl: "cURL".into(),

            kanban_add_card: "Add Card".into(),
            kanban_new_card_placeholder: "Card title...".into(),
            kanban_move_left: "Move left".into(),
            kanban_move_right: "Move right".into(),
            kanban_move_up: "Move up".into(),
            kanban_move_down: "Move down".into(),
            kanban_wip_exceeded: "WIP limit exceeded".into(),
            kanban_cancel: "Cancel".into(),
            kanban_confirm: "Add".into(),
            kanban_priority_low: "Low".into(),
            kanban_priority_medium: "Medium".into(),
            kanban_priority_high: "High".into(),
            kanban_priority_urgent: "Urgent".into(),
            kanban_search_placeholder: "Filter tasks...".into(),
            kanban_all_priorities: "All".into(),
            kanban_all_assignees: "All".into(),
            kanban_add_column: "Add Column".into(),
            kanban_new_col_placeholder: "Column name...".into(),
            kanban_collapse_col: "Collapse column".into(),
            kanban_expand_col: "Expand column".into(),
            kanban_drop_here: "Drop here".into(),
            kanban_drawer_title: "Card Details".into(),
            kanban_field_title: "Title".into(),
            kanban_field_desc: "Description".into(),
            kanban_field_priority: "Priority".into(),
            kanban_field_tag: "Tag".into(),
            kanban_field_assignee: "Assignee".into(),
            kanban_save: "Save".into(),
            kanban_delete_card: "Delete".into(),
            kanban_close: "Close".into(),

            tree_filter_placeholder: "Filter files...".into(),
            tree_expand_all: "Expand All".into(),
            tree_collapse_all: "Collapse All".into(),
            tree_empty: "No matching files".into(),
            tree_new_file: "New File".into(),
            tree_new_folder: "New Folder".into(),
            tree_rename: "Rename".into(),
            tree_delete: "Delete".into(),
            tree_new_file_placeholder: "filename.rs".into(),
            tree_new_folder_placeholder: "folder_name".into(),
            tree_changes_template: "{count} changes".into(),

            term_title: "Terminal".into(),
            term_placeholder: "Type a command (try help, status, cargo check, ls)...".into(),
            term_clear: "Clear".into(),
            term_copy: "Copy".into(),
            term_copied: "Copied".into(),
            term_idle_badge: "0 FPS IDLE".into(),

            diag_title: "Problems".into(),
            diag_all: "All".into(),
            diag_errors: "Errors".into(),
            diag_warnings: "Warnings".into(),
            diag_info: "Info".into(),
            diag_search_placeholder: "Filter problems...".into(),
            diag_empty: "No problems have been detected in the workspace.".into(),
        }
    }

    /// Built-in Simplified Chinese (`zh-CN`) devtools workbench localization pack.
    pub fn zh_cn() -> Self {
        Self {
            diff_split: "并排".into(),
            diff_unified: "统一".into(),
            diff_prev_hunk: "上一处".into(),
            diff_next_hunk: "下一处".into(),
            diff_expand_context: "展开 {count} 行未变更上下文".into(),
            diff_collapse_context: "折叠上下文".into(),
            diff_no_changes: "无差异".into(),
            diff_old_label: "原始版本".into(),
            diff_new_label: "修改版本".into(),
            diff_hunk_template: "变更 {idx}/{total}".into(),
            diff_word_wrap: "换行".into(),
            diff_ignore_ws: "忽略空白".into(),
            diff_stage_hunk: "暂存".into(),
            diff_unstage_hunk: "取消暂存".into(),
            diff_revert_hunk: "还原".into(),
            diff_restore_hunk: "撤销还原".into(),
            diff_staged_template: "已暂存 {n}/{total}".into(),
            diff_reverted_badge: "已还原".into(),

            log_search_placeholder: "搜索日志关键字或正则...".into(),
            log_timestamps: "时间戳".into(),
            log_follow_tail: "跟随末尾".into(),
            log_paused: "0 FPS 静止".into(),
            log_prev_match: "上一条命中".into(),
            log_next_match: "下一条命中".into(),
            log_no_matches: "暂无匹配日志".into(),
            log_clear_filter: "清除".into(),
            log_lines_template: "{shown} / {total} 行".into(),
            log_regex: "正则".into(),
            log_case_sensitive: "区分大小写".into(),
            log_invalid_regex: "正则语法无效".into(),
            log_start_burst: "开始模拟".into(),
            log_pause_burst: "暂停".into(),
            log_live_badge: "实时流".into(),
            log_clear: "清空".into(),
            log_copy_filtered: "复制过滤结果".into(),
            log_copied: "已复制".into(),
            log_detail_payload: "结构化 Payload (JSON)".into(),
            log_detail_stacktrace: "调用栈 (Stacktrace)".into(),
            log_col_line: "#".into(),
            log_col_time: "时间".into(),
            log_col_level: "级别".into(),
            log_col_module: "模块".into(),
            log_col_message: "消息内容".into(),
            log_showing_template: "显示 {shown} / {total}".into(),

            json_expand_all: "全部".into(),
            json_collapse_all: "折叠".into(),
            json_search_placeholder: "过滤键或值...".into(),
            json_copy_path: "复制路径".into(),
            json_copy_value: "复制值".into(),
            json_copied: "已复制".into(),
            json_empty: "无匹配字段".into(),
            json_depth_all: "全部".into(),
            json_view_tree: "树视图".into(),
            json_view_raw: "Raw JSON".into(),
            json_prev_match: "上一个".into(),
            json_next_match: "下一个".into(),
            json_edit_hint: "点击原语值即可内联编辑".into(),
            json_invalid_value: "格式无效".into(),

            kv_key_placeholder: "变量名".into(),
            kv_value_placeholder: "变量值".into(),
            kv_add_row: "新增行".into(),
            kv_delete_row: "删除行".into(),
            kv_show_secret: "显示明文".into(),
            kv_hide_secret: "隐藏密钥".into(),
            kv_duplicate_warning_template: "检测到重复键名：{keys}".into(),
            kv_export_preview: "导出预览".into(),
            kv_hide_preview: "收起预览".into(),
            kv_copy_export: "复制".into(),
            kv_enable_row: "启用行".into(),
            kv_mode_table: "表格".into(),
            kv_mode_bulk: "批量 .env".into(),
            kv_bulk_hint: "每行 KEY=VALUE（# 注释自动同步为禁用行）".into(),
            kv_move_up: "上移".into(),
            kv_move_down: "下移".into(),
            kv_valid_badge: "校验通过".into(),
            kv_invalid_key_badge: "键名非法".into(),
            kv_presets_label: "预设".into(),
            kv_export_curl: "cURL".into(),

            kanban_add_card: "快速新增".into(),
            kanban_new_card_placeholder: "输入任务标题...".into(),
            kanban_move_left: "左移".into(),
            kanban_move_right: "右移".into(),
            kanban_move_up: "上移".into(),
            kanban_move_down: "下移".into(),
            kanban_wip_exceeded: "超出 WIP 上限".into(),
            kanban_cancel: "取消".into(),
            kanban_confirm: "添加".into(),
            kanban_priority_low: "低".into(),
            kanban_priority_medium: "中".into(),
            kanban_priority_high: "高".into(),
            kanban_priority_urgent: "紧急".into(),
            kanban_search_placeholder: "搜索任务...".into(),
            kanban_all_priorities: "全部".into(),
            kanban_all_assignees: "全部".into(),
            kanban_add_column: "新增列".into(),
            kanban_new_col_placeholder: "输入列名...".into(),
            kanban_collapse_col: "折叠列".into(),
            kanban_expand_col: "展开列".into(),
            kanban_drop_here: "松开放置于此".into(),
            kanban_drawer_title: "卡片详情".into(),
            kanban_field_title: "标题".into(),
            kanban_field_desc: "描述".into(),
            kanban_field_priority: "优先级".into(),
            kanban_field_tag: "标签".into(),
            kanban_field_assignee: "负责人".into(),
            kanban_save: "保存".into(),
            kanban_delete_card: "删除卡片".into(),
            kanban_close: "关闭".into(),

            tree_filter_placeholder: "过滤文件...".into(),
            tree_expand_all: "展开".into(),
            tree_collapse_all: "折叠".into(),
            tree_empty: "无匹配文件".into(),
            tree_new_file: "新建文件".into(),
            tree_new_folder: "新建文件夹".into(),
            tree_rename: "重命名".into(),
            tree_delete: "删除".into(),
            tree_new_file_placeholder: "输入文件名...".into(),
            tree_new_folder_placeholder: "输入目录名...".into(),
            tree_changes_template: "{count} 项变更".into(),

            term_title: "终端".into(),
            term_placeholder: "输入命令（支持 help / status / cargo check / ls / env）...".into(),
            term_clear: "清空".into(),
            term_copy: "复制".into(),
            term_copied: "已复制".into(),
            term_idle_badge: "0 FPS 静止".into(),

            diag_title: "问题".into(),
            diag_all: "全部".into(),
            diag_errors: "错误".into(),
            diag_warnings: "警告".into(),
            diag_info: "提示".into(),
            diag_search_placeholder: "过滤问题诊断...".into(),
            diag_empty: "当前工作区未检测到问题。".into(),
        }
    }

    pub fn format_expand_context(&self, count: usize) -> String {
        self.diff_expand_context.replace("{count}", &count.to_string())
    }

    pub fn format_hunk(&self, idx: usize, total: usize) -> String {
        self.diff_hunk_template
            .replace("{idx}", &idx.to_string())
            .replace("{total}", &total.to_string())
    }

    pub fn format_staged(&self, n: usize, total: usize) -> String {
        self.diff_staged_template
            .replace("{n}", &n.to_string())
            .replace("{total}", &total.to_string())
    }

    pub fn format_log_lines(&self, shown: usize, total: usize) -> String {
        self.log_lines_template
            .replace("{shown}", &shown.to_string())
            .replace("{total}", &total.to_string())
    }

    pub fn format_showing(&self, shown: usize, total: usize) -> String {
        self.log_showing_template
            .replace("{shown}", &format_with_commas(shown))
            .replace("{total}", &format_with_commas(total))
    }

    pub fn format_duplicate_keys(&self, keys: &str) -> String {
        self.kv_duplicate_warning_template.replace("{keys}", keys)
    }

    pub fn format_changes(&self, count: usize) -> String {
        self.tree_changes_template
            .replace("{count}", &count.to_string())
    }
}

/// Formats an integer with ASCII thousands separators (`100_000` -> `"100,000"`).
pub fn format_with_commas(n: usize) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}
