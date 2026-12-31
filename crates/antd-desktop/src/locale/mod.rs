//! Localized copy and dynamic formatters for the native desktop widget suite ([`DesktopLocale`]).
//!
//! [`DesktopLocale`] implements [`CustomLocale`], automatically deriving Simplified Chinese copy
//! when the active language tag designates Simplified Chinese (`zh`, `zh-CN`, `zh_CN`, `zh-Hans`)
//! and falling back to `en-US` for all other tags. Applications can also override individual fields
//! or supply custom languages via [`AntLocale::with_ext`](antd_tokens::AntLocale::with_ext) and
//! [`ConfigProvider::locale`](antd_tokens::ConfigProvider::locale).

mod ai;
mod charts;
mod core;
mod data_grid;
mod devtools;
mod industrial;
mod node_graph;
mod productivity;
mod signal;

use antd_tokens::locale::{CustomLocale, is_zh_cn_tag};

pub use ai::AiLocale;
pub use charts::ChartsLocale;
pub use core::{
    CommandPaletteLocale, ContextMenuLocale, DockWorkspaceLocale, FilePickerLocale,
    ShortcutLocale, WindowChromeLocale,
};
pub use data_grid::DataGridLocale;
pub use devtools::DevtoolsLocale;
pub use industrial::IndustrialLocale;
pub use node_graph::NodeGraphLocale;
pub use productivity::{
    AudioWaveformLocale, CompareSliderLocale, MagnifierLocale, MarkdownLocale, MermaidLocale,
    PropertyGridLocale, RibbonLocale, ScreenshotLocale, TimeBarLocale, VideoPlayerLocale,
};
pub use signal::SignalLocale;

pub(crate) fn format_count_template(one: &str, many: &str, count: usize) -> String {
    let template = if count == 1 { one } else { many };
    template.replace("{count}", &count.to_string())
}

/// Complete localization bundle for all native desktop capabilities.
///
/// Resolved lazily via [`UiCtx::locale_ext::<DesktopLocale>()`](antd_primitives::UiCtx::locale_ext).
///
/// # Examples
///
/// Automatic resolution from active [`UiCtx`](antd_primitives::UiCtx) locale:
///
/// ```rust
/// use antd_desktop::prelude::*;
///
/// let en_cx = UiCtx::standalone(&AntTheme::light());
/// let en = en_cx.locale_ext::<DesktopLocale>();
/// assert_eq!(en.window_chrome.minimize, "Minimize");
/// assert_eq!(en.data_grid.format_selected_rows_count(5), "5 rows selected");
///
/// let zh_cx = en_cx.with_locale(AntLocale::zh_cn());
/// let zh = zh_cx.locale_ext::<DesktopLocale>();
/// assert_eq!(zh.window_chrome.minimize, "最小化");
/// assert_eq!(zh.data_grid.format_selected_rows_count(5), "已选择 5 项");
/// ```
///
/// Customizing copy via [`AntLocale::with_ext`](antd_tokens::AntLocale::with_ext) and
/// [`ConfigProvider::locale`](antd_tokens::ConfigProvider::locale):
///
/// ```rust
/// use antd_desktop::prelude::*;
///
/// let mut custom = DesktopLocale::zh_cn();
/// custom.command_palette.placeholder = "输入任意指令...".into();
/// custom.dock_workspace.close_tab = "关闭当前页".into();
///
/// let root_cx = UiCtx::standalone(&AntTheme::light());
/// let provider = ConfigProvider::new().locale(AntLocale::zh_cn().with_ext(custom));
/// provider.render_ctx(&root_cx, |scoped_cx| {
///     let dl = scoped_cx.locale_ext::<DesktopLocale>();
///     assert_eq!(dl.command_palette.placeholder, "输入任意指令...");
///     assert_eq!(dl.dock_workspace.close_tab, "关闭当前页");
///     assert_eq!(dl.context_menu.copy, "复制");
/// });
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopLocale {
    pub window_chrome: WindowChromeLocale,
    pub context_menu: ContextMenuLocale,
    pub shortcuts: ShortcutLocale,
    pub command_palette: CommandPaletteLocale,
    pub file_picker: FilePickerLocale,
    pub data_grid: DataGridLocale,
    pub dock_workspace: DockWorkspaceLocale,
    pub property_grid: PropertyGridLocale,
    pub compare_slider: CompareSliderLocale,
    pub time_bar: TimeBarLocale,
    pub magnifier: MagnifierLocale,
    pub screenshot: ScreenshotLocale,
    pub ribbon: RibbonLocale,
    pub audio_waveform: AudioWaveformLocale,
    pub video_player: VideoPlayerLocale,
    pub mermaid: MermaidLocale,
    pub markdown: MarkdownLocale,
    pub ai: AiLocale,
    pub industrial: IndustrialLocale,
    pub charts: ChartsLocale,
    pub devtools: DevtoolsLocale,
    pub node_graph: NodeGraphLocale,
    pub signal: SignalLocale,
}

impl Default for DesktopLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl DesktopLocale {
    /// Built-in English (`en-US`) desktop localization pack.
    pub fn en_us() -> Self {
        Self {
            window_chrome: WindowChromeLocale::en_us(),
            context_menu: ContextMenuLocale::en_us(),
            shortcuts: ShortcutLocale::en_us(),
            command_palette: CommandPaletteLocale::en_us(),
            file_picker: FilePickerLocale::en_us(),
            data_grid: DataGridLocale::en_us(),
            dock_workspace: DockWorkspaceLocale::en_us(),
            property_grid: PropertyGridLocale::en_us(),
            compare_slider: CompareSliderLocale::en_us(),
            time_bar: TimeBarLocale::en_us(),
            magnifier: MagnifierLocale::en_us(),
            screenshot: ScreenshotLocale::en_us(),
            ribbon: RibbonLocale::en_us(),
            audio_waveform: AudioWaveformLocale::en_us(),
            video_player: VideoPlayerLocale::en_us(),
            mermaid: MermaidLocale::en_us(),
            markdown: MarkdownLocale::en_us(),
            ai: AiLocale::en_us(),
            industrial: IndustrialLocale::en_us(),
            charts: ChartsLocale::en_us(),
            devtools: DevtoolsLocale::en_us(),
            node_graph: NodeGraphLocale::en_us(),
            signal: SignalLocale::en_us(),
        }
    }

    /// Built-in Simplified Chinese (`zh-CN`) desktop localization pack.
    pub fn zh_cn() -> Self {
        Self {
            window_chrome: WindowChromeLocale::zh_cn(),
            context_menu: ContextMenuLocale::zh_cn(),
            shortcuts: ShortcutLocale::zh_cn(),
            command_palette: CommandPaletteLocale::zh_cn(),
            file_picker: FilePickerLocale::zh_cn(),
            data_grid: DataGridLocale::zh_cn(),
            dock_workspace: DockWorkspaceLocale::zh_cn(),
            property_grid: PropertyGridLocale::zh_cn(),
            compare_slider: CompareSliderLocale::zh_cn(),
            time_bar: TimeBarLocale::zh_cn(),
            magnifier: MagnifierLocale::zh_cn(),
            screenshot: ScreenshotLocale::zh_cn(),
            ribbon: RibbonLocale::zh_cn(),
            audio_waveform: AudioWaveformLocale::zh_cn(),
            video_player: VideoPlayerLocale::zh_cn(),
            mermaid: MermaidLocale::zh_cn(),
            markdown: MarkdownLocale::zh_cn(),
            ai: AiLocale::zh_cn(),
            industrial: IndustrialLocale::zh_cn(),
            charts: ChartsLocale::zh_cn(),
            devtools: DevtoolsLocale::zh_cn(),
            node_graph: NodeGraphLocale::zh_cn(),
            signal: SignalLocale::zh_cn(),
        }
    }
}

impl CustomLocale for DesktopLocale {
    fn for_locale(lang_tag: &str) -> Self {
        if is_zh_cn_tag(lang_tag) {
            Self::zh_cn()
        } else {
            Self::en_us()
        }
    }
}

#[cfg(test)]
mod tests;
