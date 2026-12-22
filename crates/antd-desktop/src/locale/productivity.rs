//! Localization sub-tables for the desktop productivity controls:
//! `PropertyGrid`, `CompareSlider`, `PreviewSlider`, `TimeBar`, `Magnifier`, `ScreenshotOverlay`,
//! and `Ribbon`.

/// Localized copy for `PropertyGrid`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyGridLocale {
    pub search_placeholder: String,
    pub empty_text: String,
    pub uncategorized_group: String,
    pub description_placeholder: String,
    pub bool_on: String,
    pub bool_off: String,
    pub browse_path: String,
    pub clear_search: String,
    pub read_only_hint: String,
    pub align_start: String,
    pub align_center: String,
    pub align_end: String,
    pub align_stretch: String,
    pub splitter_aria: String,
}

impl Default for PropertyGridLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl PropertyGridLocale {
    /// English (`en-US`) property grid copy.
    pub fn en_us() -> Self {
        Self {
            search_placeholder: "Search properties...".into(),
            empty_text: "No matching properties".into(),
            uncategorized_group: "Misc".into(),
            description_placeholder: "Select a property to view its description.".into(),
            bool_on: "True".into(),
            bool_off: "False".into(),
            browse_path: "Browse".into(),
            clear_search: "Clear search".into(),
            read_only_hint: "Read-only".into(),
            align_start: "Start".into(),
            align_center: "Center".into(),
            align_end: "End".into(),
            align_stretch: "Stretch".into(),
            splitter_aria: "Resize property label column".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) property grid copy.
    pub fn zh_cn() -> Self {
        Self {
            search_placeholder: "搜索属性...".into(),
            empty_text: "未找到匹配属性".into(),
            uncategorized_group: "常规".into(),
            description_placeholder: "选择一项属性以查看说明。".into(),
            bool_on: "开启".into(),
            bool_off: "关闭".into(),
            browse_path: "浏览".into(),
            clear_search: "清除搜索".into(),
            read_only_hint: "只读".into(),
            align_start: "左对齐".into(),
            align_center: "居中".into(),
            align_end: "右对齐".into(),
            align_stretch: "拉伸".into(),
            splitter_aria: "调整属性名列宽".into(),
        }
    }
}

/// Localized corner badges and accessibility copy for `CompareSlider` and `PreviewSlider`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompareSliderLocale {
    pub before_label: String,
    pub after_label: String,
    pub handle_aria: String,
    pub preview_aria: String,
    pub preview_value_template: String,
}

impl Default for CompareSliderLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl CompareSliderLocale {
    /// English (`en-US`) compare/preview slider copy.
    pub fn en_us() -> Self {
        Self {
            before_label: "Before".into(),
            after_label: "After".into(),
            handle_aria: "Comparison split handle".into(),
            preview_aria: "Preview slider".into(),
            preview_value_template: "Preview: {value}".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) compare/preview slider copy.
    pub fn zh_cn() -> Self {
        Self {
            before_label: "修改前".into(),
            after_label: "修改后".into(),
            handle_aria: "对比分割手柄".into(),
            preview_aria: "预览滑块".into(),
            preview_value_template: "预览：{value}".into(),
        }
    }

    /// Formats a preview readout string using `{value}`.
    pub fn format_preview_value(&self, value: &str) -> String {
        self.preview_value_template.replace("{value}", value)
    }
}

/// Localized labels, zoom hints, and unit suffixes for `TimeBar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeBarLocale {
    pub selected_time_label: String,
    pub hover_time_label: String,
    pub zoom_hint: String,
    pub no_hotspots: String,
    pub ruler_aria: String,
    pub unit_second: String,
    pub unit_minute: String,
    pub unit_hour: String,
    pub unit_day: String,
}

impl Default for TimeBarLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl TimeBarLocale {
    /// English (`en-US`) time bar copy.
    pub fn en_us() -> Self {
        Self {
            selected_time_label: "Selected".into(),
            hover_time_label: "Hover".into(),
            zoom_hint: "Scroll to zoom · Drag to pan".into(),
            no_hotspots: "No events in range".into(),
            ruler_aria: "Timeline ruler".into(),
            unit_second: "s".into(),
            unit_minute: "m".into(),
            unit_hour: "h".into(),
            unit_day: "d".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) time bar copy.
    pub fn zh_cn() -> Self {
        Self {
            selected_time_label: "当前时间".into(),
            hover_time_label: "悬停".into(),
            zoom_hint: "滚轮缩放 · 拖拽平移".into(),
            no_hotspots: "当前区间无热区事件".into(),
            ruler_aria: "时间轴刻度尺".into(),
            unit_second: "秒".into(),
            unit_minute: "分".into(),
            unit_hour: "时".into(),
            unit_day: "天".into(),
        }
    }
}

/// Localized accessibility label and HUD templates for `Magnifier`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MagnifierLocale {
    pub loupe_aria: String,
    pub zoom_template: String,
    pub coordinates_template: String,
}

impl Default for MagnifierLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl MagnifierLocale {
    /// English (`en-US`) magnifier copy.
    pub fn en_us() -> Self {
        Self {
            loupe_aria: "Magnifier loupe".into(),
            zoom_template: "{scale}x".into(),
            coordinates_template: "({x}, {y})".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) magnifier copy.
    pub fn zh_cn() -> Self {
        Self {
            loupe_aria: "放大镜视窗".into(),
            zoom_template: "{scale}×".into(),
            coordinates_template: "({x}, {y})".into(),
        }
    }

    /// Formats a magnification scale badge (e.g. `"6x"`, `"6×"`, `"2.5x"`).
    pub fn format_zoom(&self, scale: f32) -> String {
        let formatted = if (scale - scale.round()).abs() < 0.05 {
            format!("{}", scale.round() as i32)
        } else {
            format!("{scale:.1}")
        };
        self.zoom_template.replace("{scale}", &formatted)
    }

    /// Formats `(x, y)` coordinates using `coordinates_template`.
    pub fn format_coordinates(&self, x: u32, y: u32) -> String {
        self.coordinates_template
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string())
    }
}

/// Localized toolbar buttons, HUD hints, and ARIA labels for `ScreenshotOverlay`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenshotLocale {
    pub confirm: String,
    pub copy: String,
    pub reselect: String,
    pub cancel: String,
    pub hint: String,
    pub size_aria: String,
    pub overlay_aria: String,
}

impl Default for ScreenshotLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl ScreenshotLocale {
    /// English (`en-US`) screenshot overlay copy.
    pub fn en_us() -> Self {
        Self {
            confirm: "Capture".into(),
            copy: "Copy".into(),
            reselect: "Reselect".into(),
            cancel: "Cancel".into(),
            hint: "Drag to select · Enter to capture · Esc to cancel".into(),
            size_aria: "Selection size".into(),
            overlay_aria: "Screenshot selection overlay".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) screenshot overlay copy.
    pub fn zh_cn() -> Self {
        Self {
            confirm: "完成".into(),
            copy: "复制".into(),
            reselect: "重选".into(),
            cancel: "取消".into(),
            hint: "拖拽框选区域 · Enter 完成 · Esc 取消".into(),
            size_aria: "选区尺寸".into(),
            overlay_aria: "截图框选覆盖层".into(),
        }
    }
}

/// Localized collapse/pin tooltips, overflow labels, and KeyTip copy for `Ribbon`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RibbonLocale {
    pub collapse_ribbon: String,
    pub pin_ribbon: String,
    pub more_commands: String,
    pub quick_access_aria: String,
    pub tabs_aria: String,
    pub keytips_hint: String,
}

impl Default for RibbonLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl RibbonLocale {
    /// English (`en-US`) ribbon command bar copy.
    pub fn en_us() -> Self {
        Self {
            collapse_ribbon: "Collapse Ribbon".into(),
            pin_ribbon: "Pin Ribbon".into(),
            more_commands: "More commands".into(),
            quick_access_aria: "Quick Access Toolbar".into(),
            tabs_aria: "Ribbon tabs".into(),
            keytips_hint: "Press Alt for KeyTips".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) ribbon command bar copy.
    pub fn zh_cn() -> Self {
        Self {
            collapse_ribbon: "收起功能区".into(),
            pin_ribbon: "固定功能区".into(),
            more_commands: "更多命令".into(),
            quick_access_aria: "快捷访问工具栏".into(),
            tabs_aria: "功能区页签".into(),
            keytips_hint: "按 Alt 显示快捷键角标".into(),
        }
    }
}
