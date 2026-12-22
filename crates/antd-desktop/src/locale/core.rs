//! Core localization sub-tables for existing desktop chrome, menus, shortcuts, palette,
//! file pickers, virtual data grid, and dock workspace.

use super::format_count_template;

/// Localized tooltips and accessibility labels for `TitleBar` and `WindowFrame`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChromeLocale {
    pub minimize: String,
    pub maximize: String,
    pub restore: String,
    pub close: String,
    pub window_menu: String,
    pub drag_region: String,
}

impl Default for WindowChromeLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl WindowChromeLocale {
    /// English (`en-US`) window chrome copy.
    pub fn en_us() -> Self {
        Self {
            minimize: "Minimize".into(),
            maximize: "Maximize".into(),
            restore: "Restore".into(),
            close: "Close".into(),
            window_menu: "Window menu".into(),
            drag_region: "Drag window".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) window chrome copy.
    pub fn zh_cn() -> Self {
        Self {
            minimize: "最小化".into(),
            maximize: "最大化".into(),
            restore: "还原".into(),
            close: "关闭".into(),
            window_menu: "窗口菜单".into(),
            drag_region: "拖动窗口".into(),
        }
    }
}

/// Localized copy and preset edit action labels for `ContextMenu`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextMenuLocale {
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub delete: String,
    pub rename: String,
    pub empty_text: String,
    pub submenu_aria: String,
}

impl Default for ContextMenuLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl ContextMenuLocale {
    /// English (`en-US`) context menu copy.
    pub fn en_us() -> Self {
        Self {
            cut: "Cut".into(),
            copy: "Copy".into(),
            paste: "Paste".into(),
            select_all: "Select All".into(),
            delete: "Delete".into(),
            rename: "Rename".into(),
            empty_text: "No menu items".into(),
            submenu_aria: "Submenu".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) context menu copy.
    pub fn zh_cn() -> Self {
        Self {
            cut: "剪切".into(),
            copy: "复制".into(),
            paste: "粘贴".into(),
            select_all: "全选".into(),
            delete: "删除".into(),
            rename: "重命名".into(),
            empty_text: "暂无菜单项".into(),
            submenu_aria: "子菜单".into(),
        }
    }
}

/// Localized modifier names, special key labels, and conflict messages for `ShortcutRegistry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutLocale {
    pub mod_ctrl: String,
    pub mod_meta: String,
    pub mod_alt: String,
    pub mod_shift: String,
    pub mac_ctrl: String,
    pub mac_meta: String,
    pub mac_alt: String,
    pub mac_shift: String,
    pub key_enter: String,
    pub key_escape: String,
    pub key_space: String,
    pub key_backspace: String,
    pub key_delete: String,
    pub unbound: String,
    pub conflict_warning_template: String,
    pub conflict_unbound_template: String,
}

impl Default for ShortcutLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl ShortcutLocale {
    /// English (`en-US`) shortcut registry copy.
    pub fn en_us() -> Self {
        Self {
            mod_ctrl: "Ctrl".into(),
            mod_meta: "Meta".into(),
            mod_alt: "Alt".into(),
            mod_shift: "Shift".into(),
            mac_ctrl: "⌃".into(),
            mac_meta: "⌘".into(),
            mac_alt: "⌥".into(),
            mac_shift: "⇧".into(),
            key_enter: "Enter".into(),
            key_escape: "Esc".into(),
            key_space: "Space".into(),
            key_backspace: "Backspace".into(),
            key_delete: "Delete".into(),
            unbound: "Unbound".into(),
            conflict_warning_template: "Shortcut \"{chord}\" conflicts with \"{existing}\"".into(),
            conflict_unbound_template: "Shortcut \"{chord}\" is already bound".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) shortcut registry copy.
    pub fn zh_cn() -> Self {
        Self {
            mod_ctrl: "Ctrl".into(),
            mod_meta: "Meta".into(),
            mod_alt: "Alt".into(),
            mod_shift: "Shift".into(),
            mac_ctrl: "⌃".into(),
            mac_meta: "⌘".into(),
            mac_alt: "⌥".into(),
            mac_shift: "⇧".into(),
            key_enter: "Enter".into(),
            key_escape: "Esc".into(),
            key_space: "空格".into(),
            key_backspace: "Backspace".into(),
            key_delete: "Del".into(),
            unbound: "未绑定".into(),
            conflict_warning_template: "快捷键 \"{chord}\" 与 \"{existing}\" 冲突".into(),
            conflict_unbound_template: "快捷键 \"{chord}\" 已被占用".into(),
        }
    }

    /// Formats a shortcut conflict warning using `{chord}` and `{existing}`.
    pub fn format_conflict_warning(&self, chord: &str, existing: &str) -> String {
        if existing.trim().is_empty() {
            self.conflict_unbound_template.replace("{chord}", chord)
        } else {
            self.conflict_warning_template
                .replace("{chord}", chord)
                .replace("{existing}", existing)
        }
    }
}

/// Localized placeholders, group headers, hints, and result counts for `CommandPalette`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandPaletteLocale {
    pub placeholder: String,
    pub empty_text: String,
    pub recent_group: String,
    pub all_commands_group: String,
    pub results_count_one_template: String,
    pub results_count_many_template: String,
    pub navigation_hint: String,
}

impl Default for CommandPaletteLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl CommandPaletteLocale {
    /// English (`en-US`) command palette copy.
    pub fn en_us() -> Self {
        Self {
            placeholder: "Type a command or search...".into(),
            empty_text: "No matching commands".into(),
            recent_group: "Recent".into(),
            all_commands_group: "All Commands".into(),
            results_count_one_template: "{count} result".into(),
            results_count_many_template: "{count} results".into(),
            navigation_hint: "↑↓ to navigate · Enter to run · Esc to close".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) command palette copy.
    pub fn zh_cn() -> Self {
        Self {
            placeholder: "输入命令或搜索...".into(),
            empty_text: "未找到匹配命令".into(),
            recent_group: "最近使用".into(),
            all_commands_group: "全部命令".into(),
            results_count_one_template: "{count} 条结果".into(),
            results_count_many_template: "{count} 条结果".into(),
            navigation_hint: "↑↓ 选择 · Enter 执行 · Esc 关闭".into(),
        }
    }

    /// Formats matching command count (e.g., `"1 result"`, `"5 results"`, `"5 条结果"`).
    pub fn format_results_count(&self, count: usize) -> String {
        format_count_template(
            &self.results_count_one_template,
            &self.results_count_many_template,
            count,
        )
    }
}

/// Localized labels, placeholders, and validation formatters for `FilePicker`,
/// `DirectoryPicker`, `PathInput`, and `FileDropZone`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePickerLocale {
    pub choose_file: String,
    pub choose_files: String,
    pub choose_folder: String,
    pub browse: String,
    pub clear: String,
    pub drop_title: String,
    pub drop_hint: String,
    pub path_placeholder: String,
    pub invalid_extension_template: String,
    pub invalid_extension_allowed_template: String,
    pub max_files_exceeded_one_template: String,
    pub max_files_exceeded_template: String,
    pub max_files_exceeded_count_template: String,
    pub selected_files_one_template: String,
    pub selected_files_many_template: String,
}

impl Default for FilePickerLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl FilePickerLocale {
    /// English (`en-US`) file picker and drop zone copy.
    pub fn en_us() -> Self {
        Self {
            choose_file: "Choose File".into(),
            choose_files: "Choose Files".into(),
            choose_folder: "Choose Folder".into(),
            browse: "Browse".into(),
            clear: "Clear".into(),
            drop_title: "Click or drag local files here".into(),
            drop_hint: "Select files from disk or drop them here.".into(),
            path_placeholder: "Select or enter a local path...".into(),
            invalid_extension_template: "Unsupported file type: {ext}".into(),
            invalid_extension_allowed_template: "Unsupported file type: {ext} (allowed: {allowed})"
                .into(),
            max_files_exceeded_one_template: "Maximum 1 file allowed".into(),
            max_files_exceeded_template: "Maximum {max} files allowed".into(),
            max_files_exceeded_count_template: "Selected {count} files, maximum allowed is {max}"
                .into(),
            selected_files_one_template: "{count} file selected".into(),
            selected_files_many_template: "{count} files selected".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) file picker and drop zone copy.
    pub fn zh_cn() -> Self {
        Self {
            choose_file: "选择文件".into(),
            choose_files: "选择多个文件".into(),
            choose_folder: "选择文件夹".into(),
            browse: "浏览".into(),
            clear: "清除".into(),
            drop_title: "点击或将本地文件拖拽到此区域".into(),
            drop_hint: "支持从本地磁盘拖入文件或点击选择。".into(),
            path_placeholder: "选择或输入本地路径...".into(),
            invalid_extension_template: "不支持的文件类型：{ext}".into(),
            invalid_extension_allowed_template: "不支持的文件类型：{ext}（仅允许：{allowed}）"
                .into(),
            max_files_exceeded_one_template: "最多只能选择 1 个文件".into(),
            max_files_exceeded_template: "最多只能选择 {max} 个文件".into(),
            max_files_exceeded_count_template: "已选 {count} 个文件，超出上限（最多 {max} 个）"
                .into(),
            selected_files_one_template: "已选择 {count} 个文件".into(),
            selected_files_many_template: "已选择 {count} 个文件".into(),
        }
    }

    /// Formats an unsupported extension error message for `ext` and optional `allowed` list.
    pub fn format_invalid_extension<S: AsRef<str>>(&self, ext: &str, allowed: &[S]) -> String {
        if allowed.is_empty() {
            self.invalid_extension_template.replace("{ext}", ext)
        } else {
            let joined = allowed
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(", ");
            self.invalid_extension_allowed_template
                .replace("{ext}", ext)
                .replace("{allowed}", &joined)
        }
    }

    /// Formats a maximum file limit exceeded error message for `max`.
    pub fn format_max_files_exceeded(&self, max: usize) -> String {
        if max == 1 {
            self.max_files_exceeded_one_template
                .replace("{max}", &max.to_string())
        } else {
            self.max_files_exceeded_template
                .replace("{max}", &max.to_string())
        }
    }

    /// Formats a maximum file limit exceeded error message including the `attempted` file count.
    pub fn format_max_files_exceeded_count(&self, attempted: usize, max: usize) -> String {
        self.max_files_exceeded_count_template
            .replace("{count}", &attempted.to_string())
            .replace("{max}", &max.to_string())
    }

    /// Formats the selected local file count (e.g., `"1 file selected"`, `"3 files selected"`).
    pub fn format_selected_files_count(&self, count: usize) -> String {
        format_count_template(
            &self.selected_files_one_template,
            &self.selected_files_many_template,
            count,
        )
    }
}

/// Localized tooltips and empty-state copy for `SplitWorkspace` and `DockPanel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockWorkspaceLocale {
    pub close_tab: String,
    pub maximize_panel: String,
    pub restore_panel: String,
    pub collapse_panel: String,
    pub expand_panel: String,
    pub reset_split: String,
    pub empty_panel: String,
}

impl Default for DockWorkspaceLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl DockWorkspaceLocale {
    /// English (`en-US`) split and dock workspace copy.
    pub fn en_us() -> Self {
        Self {
            close_tab: "Close".into(),
            maximize_panel: "Maximize Panel".into(),
            restore_panel: "Restore Panel".into(),
            collapse_panel: "Collapse Panel".into(),
            expand_panel: "Expand Panel".into(),
            reset_split: "Reset Split Ratio".into(),
            empty_panel: "No open tabs".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) split and dock workspace copy.
    pub fn zh_cn() -> Self {
        Self {
            close_tab: "关闭".into(),
            maximize_panel: "最大化面板".into(),
            restore_panel: "还原面板".into(),
            collapse_panel: "折叠面板".into(),
            expand_panel: "展开面板".into(),
            reset_split: "重置拆分比例".into(),
            empty_panel: "暂无打开的页签".into(),
        }
    }
}
