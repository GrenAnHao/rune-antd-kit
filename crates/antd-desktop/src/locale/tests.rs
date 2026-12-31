use std::rc::Rc;

use super::*;
use antd_primitives::context::UiCtx;
use antd_primitives::theme_ext::ConfigProviderCtxExt;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::{AntTheme, ConfigProvider};

#[test]
fn default_and_builtin_packs_cover_all_desktop_subtables() {
    let en = DesktopLocale::en_us();
    let zh = DesktopLocale::zh_cn();

    assert_eq!(DesktopLocale::default(), en);
    assert_eq!(WindowChromeLocale::default(), en.window_chrome);
    assert_eq!(ContextMenuLocale::default(), en.context_menu);
    assert_eq!(ShortcutLocale::default(), en.shortcuts);
    assert_eq!(CommandPaletteLocale::default(), en.command_palette);
    assert_eq!(FilePickerLocale::default(), en.file_picker);
    assert_eq!(DataGridLocale::default(), en.data_grid);
    assert_eq!(DockWorkspaceLocale::default(), en.dock_workspace);
    assert_eq!(PropertyGridLocale::default(), en.property_grid);
    assert_eq!(CompareSliderLocale::default(), en.compare_slider);
    assert_eq!(TimeBarLocale::default(), en.time_bar);
    assert_eq!(MagnifierLocale::default(), en.magnifier);
    assert_eq!(ScreenshotLocale::default(), en.screenshot);
    assert_eq!(RibbonLocale::default(), en.ribbon);
    assert_eq!(AudioWaveformLocale::default(), en.audio_waveform);
    assert_eq!(VideoPlayerLocale::default(), en.video_player);
    assert_eq!(en.video_player.play, "Play");
    assert_eq!(zh.video_player.play, "播放");
    assert_eq!(en.video_player.subtitles, "Subtitles");
    assert_eq!(zh.video_player.subtitles, "字幕");
    assert_eq!(en.video_player.format_seek_to("01:23"), "Seek to 01:23");
    assert_eq!(zh.video_player.format_seek_to("01:23"), "跳转到 01:23");
    assert_eq!(MermaidLocale::default(), en.mermaid);
    assert_eq!(MarkdownLocale::default(), en.markdown);
    assert_eq!(AiLocale::default(), en.ai);
    assert_eq!(en.ai.back_to_bottom, "Back to bottom");
    assert_eq!(zh.ai.back_to_bottom, "回到底部");
    assert_eq!(en.ai.stop, "Stop generating");
    assert_eq!(zh.ai.stop, "停止生成");
    assert_eq!(ChartsLocale::default(), en.charts);
    assert_eq!(DevtoolsLocale::default(), en.devtools);
    assert_eq!(NodeGraphLocale::default(), en.node_graph);
    assert_eq!(SignalLocale::default(), en.signal);
    assert_eq!(zh.signal.drag_box_zoom, "框选缩放");
    assert_eq!(en.signal.drag_box_zoom, "Box Zoom");
    assert_eq!(zh.signal.frozen_idle, "静止 · 0 FPS");
    assert_eq!(en.signal.frozen_idle, "Frozen · 0 FPS");
    assert_eq!(zh.industrial.estop_latched_cap, "已急停");
    assert_eq!(en.industrial.estop_latched_cap, "STOP");
    assert_eq!(zh.industrial.trend_hover_hint, "悬停读数");
    assert_eq!(en.industrial.trend_hover_hint, "Hover");
    assert_eq!(zh.charts.total, "总计");
    assert_eq!(zh.charts.mode_stacked_percent, "百分比堆叠");
    assert_eq!(zh.charts.heatmap_calendar, "日历");
    assert_eq!(zh.charts.graph_org, "组织架构");
    assert_eq!(zh.charts.map_china, "中国");
    assert_eq!(en.charts.wave_off, "Static 0 FPS");
    assert_eq!(zh.devtools.diff_split, "并排");
    assert_eq!(zh.node_graph.preset_ai, "AI Agent 流程");

    let pairs: &[(&str, &str, &str, &str)] = &[
        ("window.min", &en.window_chrome.minimize, &zh.window_chrome.minimize, "Minimize|最小化"),
        ("window.max", &en.window_chrome.maximize, &zh.window_chrome.maximize, "Maximize|最大化"),
        ("window.rst", &en.window_chrome.restore, &zh.window_chrome.restore, "Restore|还原"),
        ("window.cls", &en.window_chrome.close, &zh.window_chrome.close, "Close|关闭"),
        ("window.menu", &en.window_chrome.window_menu, &zh.window_chrome.window_menu, "Window menu|窗口菜单"),
        ("window.drag", &en.window_chrome.drag_region, &zh.window_chrome.drag_region, "Drag window|拖动窗口"),
        ("ctx.cut", &en.context_menu.cut, &zh.context_menu.cut, "Cut|剪切"),
        ("ctx.copy", &en.context_menu.copy, &zh.context_menu.copy, "Copy|复制"),
        ("ctx.paste", &en.context_menu.paste, &zh.context_menu.paste, "Paste|粘贴"),
        ("ctx.all", &en.context_menu.select_all, &zh.context_menu.select_all, "Select All|全选"),
        ("ctx.del", &en.context_menu.delete, &zh.context_menu.delete, "Delete|删除"),
        ("ctx.ren", &en.context_menu.rename, &zh.context_menu.rename, "Rename|重命名"),
        ("ctx.empty", &en.context_menu.empty_text, &zh.context_menu.empty_text, "No menu items|暂无菜单项"),
        ("ctx.sub", &en.context_menu.submenu_aria, &zh.context_menu.submenu_aria, "Submenu|子菜单"),
        ("sc.ctrl", &en.shortcuts.mod_ctrl, &zh.shortcuts.mod_ctrl, "Ctrl|Ctrl"),
        ("sc.meta", &en.shortcuts.mod_meta, &zh.shortcuts.mod_meta, "Meta|Meta"),
        ("sc.alt", &en.shortcuts.mod_alt, &zh.shortcuts.mod_alt, "Alt|Alt"),
        ("sc.shift", &en.shortcuts.mod_shift, &zh.shortcuts.mod_shift, "Shift|Shift"),
        ("sc.unbound", &en.shortcuts.unbound, &zh.shortcuts.unbound, "Unbound|未绑定"),
        ("cp.ph", &en.command_palette.placeholder, &zh.command_palette.placeholder, "Type a command or search...|输入命令或搜索..."),
        ("cp.empty", &en.command_palette.empty_text, &zh.command_palette.empty_text, "No matching commands|未找到匹配命令"),
        ("cp.recent", &en.command_palette.recent_group, &zh.command_palette.recent_group, "Recent|最近使用"),
        ("cp.all", &en.command_palette.all_commands_group, &zh.command_palette.all_commands_group, "All Commands|全部命令"),
        ("fp.one", &en.file_picker.choose_file, &zh.file_picker.choose_file, "Choose File|选择文件"),
        ("fp.many", &en.file_picker.choose_files, &zh.file_picker.choose_files, "Choose Files|选择多个文件"),
        ("fp.dir", &en.file_picker.choose_folder, &zh.file_picker.choose_folder, "Choose Folder|选择文件夹"),
        ("fp.clr", &en.file_picker.clear, &zh.file_picker.clear, "Clear|清除"),
        ("dg.empty", &en.data_grid.empty_text, &zh.data_grid.empty_text, "No data|暂无数据"),
        ("dg.asc", &en.data_grid.sort_asc, &zh.data_grid.sort_asc, "Click to sort ascending|点击升序"),
        ("dg.desc", &en.data_grid.sort_desc, &zh.data_grid.sort_desc, "Click to sort descending|点击降序"),
        ("dg.cancel", &en.data_grid.cancel_sort, &zh.data_grid.cancel_sort, "Click to cancel sorting|取消排序"),
        ("dg.filter", &en.data_grid.filter_title, &zh.data_grid.filter_title, "Filter|筛选"),
        ("dg.copy", &en.data_grid.copy_selection, &zh.data_grid.copy_selection, "Copy Selection|复制选中内容"),
        ("dg.fit", &en.data_grid.auto_fit_column, &zh.data_grid.auto_fit_column, "Auto-fit Column Width|自适应列宽"),
        ("dock.cls", &en.dock_workspace.close_tab, &zh.dock_workspace.close_tab, "Close|关闭"),
        ("dock.max", &en.dock_workspace.maximize_panel, &zh.dock_workspace.maximize_panel, "Maximize Panel|最大化面板"),
        ("dock.rst", &en.dock_workspace.restore_panel, &zh.dock_workspace.restore_panel, "Restore Panel|还原面板"),
        ("dock.col", &en.dock_workspace.collapse_panel, &zh.dock_workspace.collapse_panel, "Collapse Panel|折叠面板"),
        ("dock.exp", &en.dock_workspace.expand_panel, &zh.dock_workspace.expand_panel, "Expand Panel|展开面板"),
        ("dock.split", &en.dock_workspace.reset_split, &zh.dock_workspace.reset_split, "Reset Split Ratio|重置拆分比例"),
        ("dock.empty", &en.dock_workspace.empty_panel, &zh.dock_workspace.empty_panel, "No open tabs|暂无打开的页签"),
        ("pg.search", &en.property_grid.search_placeholder, &zh.property_grid.search_placeholder, "Search properties...|搜索属性..."),
        ("pg.empty", &en.property_grid.empty_text, &zh.property_grid.empty_text, "No matching properties|未找到匹配属性"),
        ("pg.misc", &en.property_grid.uncategorized_group, &zh.property_grid.uncategorized_group, "Misc|常规"),
        ("pg.desc", &en.property_grid.description_placeholder, &zh.property_grid.description_placeholder, "Select a property to view its description.|选择一项属性以查看说明。"),
        ("cs.before", &en.compare_slider.before_label, &zh.compare_slider.before_label, "Before|修改前"),
        ("cs.after", &en.compare_slider.after_label, &zh.compare_slider.after_label, "After|修改后"),
        ("tb.sel", &en.time_bar.selected_time_label, &zh.time_bar.selected_time_label, "Selected|当前时间"),
        ("tb.cur", &en.time_bar.hover_time_label, &zh.time_bar.hover_time_label, "Hover|悬停"),
        ("tb.trk", &en.time_bar.tracks_column_label, &zh.time_bar.tracks_column_label, "Tracks|轨道"),
        ("tb.empty", &en.time_bar.no_hotspots, &zh.time_bar.no_hotspots, "No events in range|当前区间无热区事件"),
        ("ss.ok", &en.screenshot.confirm, &zh.screenshot.confirm, "Capture|完成"),
        ("ss.copy", &en.screenshot.copy, &zh.screenshot.copy, "Copy|复制"),
        ("ss.re", &en.screenshot.reselect, &zh.screenshot.reselect, "Reselect|重选"),
        ("ss.cancel", &en.screenshot.cancel, &zh.screenshot.cancel, "Cancel|取消"),
        ("rb.col", &en.ribbon.collapse_ribbon, &zh.ribbon.collapse_ribbon, "Collapse Ribbon|收起功能区"),
        ("rb.pin", &en.ribbon.pin_ribbon, &zh.ribbon.pin_ribbon, "Pin Ribbon|固定功能区"),
        ("rb.more", &en.ribbon.more_commands, &zh.ribbon.more_commands, "More commands|更多命令"),
        ("aw.play", &en.audio_waveform.play, &zh.audio_waveform.play, "Play|播放"),
        ("aw.pause", &en.audio_waveform.pause, &zh.audio_waveform.pause, "Pause|暂停"),
        ("aw.live", &en.audio_waveform.live_badge, &zh.audio_waveform.live_badge, "LIVE|实时流"),
        ("aw.idle", &en.audio_waveform.paused_badge, &zh.audio_waveform.paused_badge, "IDLE 0 FPS|待机 0 FPS"),
        ("mm.title", &en.mermaid.default_title, &zh.mermaid.default_title, "Mermaid|Mermaid 图表"),
        ("mm.copy", &en.mermaid.copy_code, &zh.mermaid.copy_code, "Copy Mermaid source|复制 Mermaid 源码"),
        ("mm.copied", &en.mermaid.copied, &zh.mermaid.copied, "Copied|已复制"),
        ("mm.export", &en.mermaid.export_svg, &zh.mermaid.export_svg, "Export SVG|导出 SVG"),
        ("mm.render", &en.mermaid.rendering, &zh.mermaid.rendering, "Rendering diagram...|正在渲染图表..."),
        ("mm.empty", &en.mermaid.empty_text, &zh.mermaid.empty_text, "Empty diagram|空图表"),
        ("md.copy", &en.markdown.copy_code, &zh.markdown.copy_code, "Copy code|复制代码"),
        ("md.copied", &en.markdown.copied, &zh.markdown.copied, "Copied|已复制"),
        ("md.tbl", &en.markdown.copy_table, &zh.markdown.copy_table, "Copy table|复制表格"),
        ("md.note", &en.markdown.alert_note, &zh.markdown.alert_note, "Note|说明"),
        ("md.tip", &en.markdown.alert_tip, &zh.markdown.alert_tip, "Tip|提示"),
        ("md.imp", &en.markdown.alert_important, &zh.markdown.alert_important, "Important|重要"),
        ("md.warn", &en.markdown.alert_warning, &zh.markdown.alert_warning, "Warning|警告"),
        ("md.caut", &en.markdown.alert_caution, &zh.markdown.alert_caution, "Caution|注意"),
        ("md.refs", &en.markdown.footnotes_title, &zh.markdown.footnotes_title, "References|参考来源"),
        ("md.det", &en.markdown.details_summary, &zh.markdown.details_summary, "Details|展开详情"),
    ];
    for (name, got_en, got_zh, expected) in pairs {
        let (exp_en, exp_zh) = expected.split_once('|').unwrap();
        assert_eq!(*got_en, exp_en, "en mismatch for {name}");
        assert_eq!(*got_zh, exp_zh, "zh mismatch for {name}");
    }
    assert!(!en.command_palette.navigation_hint.is_empty());
    assert!(!zh.command_palette.navigation_hint.is_empty());
    assert!(!en.file_picker.drop_title.is_empty() && !zh.file_picker.drop_title.is_empty());
    assert!(!en.file_picker.drop_hint.is_empty() && !zh.file_picker.drop_hint.is_empty());
    assert!(!en.file_picker.path_placeholder.is_empty() && !zh.file_picker.path_placeholder.is_empty());
    assert!(!en.screenshot.hint.is_empty() && !zh.screenshot.hint.is_empty());
    assert!(!en.ribbon.keytips_hint.is_empty() && !zh.ribbon.keytips_hint.is_empty());
}

#[test]
fn automatic_language_resolution_and_ui_ctx_switching() {
    let (zh, en) = (DesktopLocale::zh_cn(), DesktopLocale::en_us());
    for tag in ["zh", "zh-CN", "zh_CN", "zh-Hans", "zh-Hans-CN"] {
        assert_eq!(DesktopLocale::for_locale(tag), zh, "tag={tag}");
    }
    for tag in ["en-US", "en", "fr-FR", "ja-JP", ""] {
        assert_eq!(DesktopLocale::for_locale(tag), en, "tag={tag}");
    }

    let en_cx = UiCtx::standalone(&AntTheme::light());
    let cached_a = en_cx.locale_ext::<DesktopLocale>();
    let cached_b = en_cx.locale_ext::<DesktopLocale>();
    assert!(Rc::ptr_eq(&cached_a, &cached_b));
    assert_eq!(cached_a.window_chrome.close, "Close");
    assert_eq!(cached_a.compare_slider.before_label, "Before");
    assert_eq!(cached_a.screenshot.confirm, "Capture");
    assert_eq!(cached_a.ribbon.collapse_ribbon, "Collapse Ribbon");

    let zh_cx = en_cx.with_locale(AntLocale::zh_cn());
    assert_eq!(zh_cx.locale_ext::<DesktopLocale>().window_chrome.close, "关闭");
    assert_eq!(zh_cx.locale_ext::<DesktopLocale>().compare_slider.before_label, "修改前");
    assert_eq!(zh_cx.locale_ext::<DesktopLocale>().screenshot.confirm, "完成");
    assert_eq!(zh_cx.locale_ext::<DesktopLocale>().ribbon.collapse_ribbon, "收起功能区");
    assert_eq!(en_cx.locale_ext::<DesktopLocale>().window_chrome.close, "Close");

    let tag_zh_cx = en_cx.with_locale(AntLocale::from_lang_tag("zh_CN"));
    assert_eq!(tag_zh_cx.locale_ext::<DesktopLocale>().context_menu.paste, "粘贴");
    assert_eq!(tag_zh_cx.locale_ext::<DesktopLocale>().property_grid.uncategorized_group, "常规");

    let fallback_cx = zh_cx.with_locale(AntLocale::from_lang_tag("fr-FR"));
    assert_eq!(fallback_cx.locale_ext::<DesktopLocale>().context_menu.paste, "Paste");
    assert_eq!(fallback_cx.locale_ext::<DesktopLocale>().property_grid.uncategorized_group, "Misc");
}

#[test]
fn dynamic_formatters_cover_singular_plural_and_messages() {
    let (en, zh) = (DesktopLocale::en_us(), DesktopLocale::zh_cn());

    assert_eq!(en.shortcuts.format_conflict_warning("Ctrl+K", "Find"), "Shortcut \"Ctrl+K\" conflicts with \"Find\"");
    assert_eq!(zh.shortcuts.format_conflict_warning("Ctrl+K", "查找"), "快捷键 \"Ctrl+K\" 与 \"查找\" 冲突");
    assert_eq!(en.shortcuts.format_conflict_warning("Ctrl+K", ""), "Shortcut \"Ctrl+K\" is already bound");
    assert_eq!(zh.shortcuts.format_conflict_warning("Ctrl+K", ""), "快捷键 \"Ctrl+K\" 已被占用");

    assert_eq!(en.command_palette.format_results_count(0), "0 results");
    assert_eq!(en.command_palette.format_results_count(1), "1 result");
    assert_eq!(en.command_palette.format_results_count(12), "12 results");
    assert_eq!(zh.command_palette.format_results_count(0), "0 条结果");
    assert_eq!(zh.command_palette.format_results_count(12), "12 条结果");

    assert_eq!(en.file_picker.format_invalid_extension(".exe", &[".json", ".yaml"]), "Unsupported file type: .exe (allowed: .json, .yaml)");
    assert_eq!(zh.file_picker.format_invalid_extension(".exe", &[".json", ".yaml"]), "不支持的文件类型：.exe（仅允许：.json, .yaml）");
    assert_eq!(en.file_picker.format_invalid_extension(".bin", &[] as &[&str]), "Unsupported file type: .bin");
    assert_eq!(zh.file_picker.format_invalid_extension(".bin", &[] as &[&str]), "不支持的文件类型：.bin");

    assert_eq!(en.file_picker.format_max_files_exceeded(1), "Maximum 1 file allowed");
    assert_eq!(en.file_picker.format_max_files_exceeded(5), "Maximum 5 files allowed");
    assert_eq!(zh.file_picker.format_max_files_exceeded(5), "最多只能选择 5 个文件");
    assert_eq!(en.file_picker.format_max_files_exceeded_count(8, 5), "Selected 8 files, maximum allowed is 5");
    assert_eq!(zh.file_picker.format_max_files_exceeded_count(8, 5), "已选 8 个文件，超出上限（最多 5 个）");

    assert_eq!(en.file_picker.format_selected_files_count(0), "0 files selected");
    assert_eq!(en.file_picker.format_selected_files_count(1), "1 file selected");
    assert_eq!(en.file_picker.format_selected_files_count(4), "4 files selected");
    assert_eq!(zh.file_picker.format_selected_files_count(4), "已选择 4 个文件");

    assert_eq!(en.data_grid.format_selected_rows_count(0), "0 rows selected");
    assert_eq!(en.data_grid.format_selected_rows_count(1), "1 row selected");
    assert_eq!(en.data_grid.format_selected_rows_count(5), "5 rows selected");
    assert_eq!(zh.data_grid.format_selected_rows_count(5), "已选择 5 项");

    assert_eq!(en.data_grid.format_selected_cells_count(1), "1 cell selected");
    assert_eq!(en.data_grid.format_selected_cells_count(9), "9 cells selected");
    assert_eq!(zh.data_grid.format_selected_cells_count(9), "已选择 9 个单元格");

    assert_eq!(en.compare_slider.format_preview_value("750"), "Preview: 750");
    assert_eq!(zh.compare_slider.format_preview_value("750"), "预览：750");
    assert_eq!(en.magnifier.format_zoom(6.0), "6x");
    assert_eq!(zh.magnifier.format_zoom(6.0), "6×");
    assert_eq!(en.magnifier.format_zoom(2.5), "2.5x");
    assert_eq!(en.magnifier.format_coordinates(120, 80), "(120, 80)");
}

#[test]
fn custom_override_takes_precedence_and_clears_cleanly() {
    let mut custom_zh = DesktopLocale::zh_cn();
    custom_zh.window_chrome.close = "退出窗口".into();
    custom_zh.data_grid.selected_rows_many_template = "选中 {count} 行".into();
    custom_zh.ribbon.collapse_ribbon = "折叠功能区".into();

    let mut locale = AntLocale::zh_cn().with_ext(custom_zh);
    assert_eq!(locale.ext::<DesktopLocale>().window_chrome.close, "退出窗口");
    assert_eq!(locale.ext::<DesktopLocale>().data_grid.format_selected_rows_count(5), "选中 5 行");
    assert_eq!(locale.ext::<DesktopLocale>().dock_workspace.maximize_panel, "最大化面板");
    assert_eq!(locale.ext::<DesktopLocale>().ribbon.collapse_ribbon, "折叠功能区");

    let root_cx = UiCtx::standalone(&AntTheme::light());
    ConfigProvider::new()
        .locale(locale.clone())
        .render_ctx(&root_cx, |scoped_cx| {
            let dl = scoped_cx.locale_ext::<DesktopLocale>();
            assert_eq!(dl.window_chrome.close, "退出窗口");
            assert_eq!(dl.data_grid.format_selected_rows_count(3), "选中 3 行");
            assert_eq!(dl.ribbon.collapse_ribbon, "折叠功能区");
        });
    assert_eq!(root_cx.locale_ext::<DesktopLocale>().window_chrome.close, "Close");

    assert!(locale.extensions.remove::<DesktopLocale>());
    assert_eq!(locale.ext::<DesktopLocale>().window_chrome.close, "关闭");
    assert_eq!(locale.ext::<DesktopLocale>().data_grid.format_selected_rows_count(5), "已选择 5 项");
    assert_eq!(locale.ext::<DesktopLocale>().ribbon.collapse_ribbon, "收起功能区");
}
