//! Localization sub-tables for the desktop productivity controls:
//! `PropertyGrid`, `CompareSlider`, `PreviewSlider`, `TimeBar`, `Magnifier`, `ScreenshotOverlay`,
//! `Ribbon`, `AudioWaveform`, `Mermaid`, and `Markdown`.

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
    pub tracks_column_label: String,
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
            tracks_column_label: "Tracks".into(),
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
            tracks_column_label: "轨道".into(),
            zoom_hint: "滚轮缩放 · 拖拽平移".into(),
            no_hotspots: "当前区间无热区事件".into(),
            ruler_aria: "时间轴刻度尺".into(),
            unit_second: "秒".into(),
            unit_minute: "分".into(),
            unit_hour: "小时".into(),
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

/// Localized labels, transport controls, and status badges for `AudioWaveform`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioWaveformLocale {
    pub play: String,
    pub pause: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub reset_zoom: String,
    pub clear_selection: String,
    pub time_label: String,
    pub selection_label: String,
    pub hover_label: String,
    pub live_badge: String,
    pub paused_badge: String,
    pub channel_left: String,
    pub channel_right: String,
    pub channel_mono: String,
    pub empty_text: String,
    pub waveform_aria: String,
    pub zoom_hint: String,
}

impl Default for AudioWaveformLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl AudioWaveformLocale {
    /// English (`en-US`) audio waveform copy.
    pub fn en_us() -> Self {
        Self {
            play: "Play".into(),
            pause: "Pause".into(),
            zoom_in: "Zoom in".into(),
            zoom_out: "Zoom out".into(),
            reset_zoom: "Reset zoom".into(),
            clear_selection: "Clear selection".into(),
            time_label: "Time".into(),
            selection_label: "Loop".into(),
            hover_label: "Cursor".into(),
            live_badge: "LIVE".into(),
            paused_badge: "IDLE 0 FPS".into(),
            channel_left: "L".into(),
            channel_right: "R".into(),
            channel_mono: "M".into(),
            empty_text: "No audio samples".into(),
            waveform_aria: "Audio waveform viewer".into(),
            zoom_hint: "Wheel zoom · Shift+Drag select · Double-click reset".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) audio waveform copy.
    pub fn zh_cn() -> Self {
        Self {
            play: "播放".into(),
            pause: "暂停".into(),
            zoom_in: "放大".into(),
            zoom_out: "缩小".into(),
            reset_zoom: "重置缩放".into(),
            clear_selection: "清除选区".into(),
            time_label: "时间".into(),
            selection_label: "选区".into(),
            hover_label: "游标".into(),
            live_badge: "实时流".into(),
            paused_badge: "待机 0 FPS".into(),
            channel_left: "左".into(),
            channel_right: "右".into(),
            channel_mono: "单".into(),
            empty_text: "暂无音频采样数据".into(),
            waveform_aria: "音频波形视图".into(),
            zoom_hint: "滚轮缩放 · Shift+拖拽选区 · 双击复位".into(),
        }
    }
}

/// Localized titles, toolbar actions, status labels, and lightbox hints for `Mermaid`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MermaidLocale {
    pub default_title: String,
    pub copy_code: String,
    pub copied: String,
    pub copy_svg: String,
    pub export_svg: String,
    pub expand: String,
    pub collapse: String,
    pub preview: String,
    pub close_preview: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub reset_zoom: String,
    pub show_code: String,
    pub show_diagram: String,
    pub rendering: String,
    pub empty_text: String,
    pub error_title: String,
    pub lightbox_hint: String,
}

impl Default for MermaidLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl MermaidLocale {
    /// English (`en-US`) Mermaid diagram copy.
    pub fn en_us() -> Self {
        Self {
            default_title: "Mermaid".into(),
            copy_code: "Copy Mermaid source".into(),
            copied: "Copied".into(),
            copy_svg: "Copy SVG".into(),
            export_svg: "Export SVG".into(),
            expand: "Expand diagram".into(),
            collapse: "Collapse diagram".into(),
            preview: "Open diagram preview".into(),
            close_preview: "Close preview".into(),
            zoom_in: "Zoom in".into(),
            zoom_out: "Zoom out".into(),
            reset_zoom: "Reset view".into(),
            show_code: "View source".into(),
            show_diagram: "View diagram".into(),
            rendering: "Rendering diagram...".into(),
            empty_text: "Empty diagram".into(),
            error_title: "Failed to render diagram".into(),
            lightbox_hint: "Scroll to zoom · Drag to pan · Double-click to zoom · Esc to close"
                .into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) Mermaid diagram copy.
    pub fn zh_cn() -> Self {
        Self {
            default_title: "Mermaid 图表".into(),
            copy_code: "复制 Mermaid 源码".into(),
            copied: "已复制".into(),
            copy_svg: "复制 SVG".into(),
            export_svg: "导出 SVG".into(),
            expand: "展开图表".into(),
            collapse: "收起图表".into(),
            preview: "放大预览图表".into(),
            close_preview: "关闭预览".into(),
            zoom_in: "放大".into(),
            zoom_out: "缩小".into(),
            reset_zoom: "重置视图".into(),
            show_code: "查看源码".into(),
            show_diagram: "查看图表".into(),
            rendering: "正在渲染图表...".into(),
            empty_text: "空图表".into(),
            error_title: "图表渲染失败".into(),
            lightbox_hint: "滚轮缩放 · 拖拽平移 · 双击放大 · Esc 关闭".into(),
        }
    }
}

/// Localized labels, toolbar actions, alert headings, and lightbox hints for `Markdown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownLocale {
    pub copy_code: String,
    pub copied: String,
    pub copy_table: String,
    pub expand_code: String,
    pub collapse_code: String,
    pub wrap_lines: String,
    pub unwrap_lines: String,
    pub preview_image: String,
    pub close_preview: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub reset_zoom: String,
    pub lightbox_hint: String,
    pub alert_note: String,
    pub alert_tip: String,
    pub alert_important: String,
    pub alert_warning: String,
    pub alert_caution: String,
    pub footnotes_title: String,
    pub details_summary: String,
}

impl Default for MarkdownLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl MarkdownLocale {
    /// English (`en-US`) Markdown viewer copy.
    pub fn en_us() -> Self {
        Self {
            copy_code: "Copy code".into(),
            copied: "Copied".into(),
            copy_table: "Copy table".into(),
            expand_code: "Expand code block".into(),
            collapse_code: "Collapse code block".into(),
            wrap_lines: "Wrap lines".into(),
            unwrap_lines: "Disable line wrap".into(),
            preview_image: "Preview image".into(),
            close_preview: "Close preview".into(),
            zoom_in: "Zoom in".into(),
            zoom_out: "Zoom out".into(),
            reset_zoom: "Reset zoom".into(),
            lightbox_hint: "Scroll to zoom · Drag to pan · Double-click to zoom · Esc to close"
                .into(),
            alert_note: "Note".into(),
            alert_tip: "Tip".into(),
            alert_important: "Important".into(),
            alert_warning: "Warning".into(),
            alert_caution: "Caution".into(),
            footnotes_title: "References".into(),
            details_summary: "Details".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) Markdown viewer copy.
    pub fn zh_cn() -> Self {
        Self {
            copy_code: "复制代码".into(),
            copied: "已复制".into(),
            copy_table: "复制表格".into(),
            expand_code: "展开代码块".into(),
            collapse_code: "收起代码块".into(),
            wrap_lines: "自动换行".into(),
            unwrap_lines: "取消换行".into(),
            preview_image: "预览图片".into(),
            close_preview: "关闭预览".into(),
            zoom_in: "放大".into(),
            zoom_out: "缩小".into(),
            reset_zoom: "重置缩放".into(),
            lightbox_hint: "滚轮缩放 · 拖拽平移 · 双击放大 · Esc 关闭".into(),
            alert_note: "说明".into(),
            alert_tip: "提示".into(),
            alert_important: "重要".into(),
            alert_warning: "警告".into(),
            alert_caution: "注意".into(),
            footnotes_title: "参考来源".into(),
            details_summary: "展开详情".into(),
        }
    }
}

/// Localized controls, tooltips, status badges, and accessibility labels for `VideoPlayer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoPlayerLocale {
    pub player_aria: String,
    pub play: String,
    pub pause: String,
    pub replay: String,
    pub mute: String,
    pub unmute: String,
    pub volume_aria: String,
    pub seek_aria: String,
    pub step_backward: String,
    pub step_forward: String,
    pub seek_backward: String,
    pub seek_forward: String,
    pub loop_on: String,
    pub loop_off: String,
    pub speed: String,
    pub speed_normal: String,
    pub subtitles: String,
    pub subtitles_off: String,
    pub audio_tracks: String,
    pub audio_track_default: String,
    pub chapters: String,
    pub fit_mode: String,
    pub fit_contain: String,
    pub fit_cover: String,
    pub fit_stretch: String,
    pub pip_enter: String,
    pub pip_exit: String,
    pub fullscreen_enter: String,
    pub fullscreen_exit: String,
    pub open_file: String,
    pub open_file_title: String,
    pub filmstrip_aria: String,
    pub preview_aria: String,
    pub seek_to_template: String,
    pub status_loading: String,
    pub status_buffering: String,
    pub status_ready: String,
    pub status_playing: String,
    pub status_ended: String,
    pub status_live: String,
    pub status_idle: String,
    pub status_error: String,
    pub retry: String,
    pub empty_title: String,
    pub empty_hint: String,
    pub frame_prefix: String,
    pub no_audio_track: String,
    pub error_empty_file: String,
    pub error_mp4_missing_moov: String,
    pub error_mp4_no_media_data: String,
    pub error_unsupported_container_template: String,
    pub error_unrecognized_format: String,
}

impl Default for VideoPlayerLocale {
    fn default() -> Self {
        Self::en_us()
    }
}

impl VideoPlayerLocale {
    /// English (`en-US`) video player copy.
    pub fn en_us() -> Self {
        Self {
            player_aria: "Video player".into(),
            play: "Play".into(),
            pause: "Pause".into(),
            replay: "Replay".into(),
            mute: "Mute".into(),
            unmute: "Unmute".into(),
            volume_aria: "Volume".into(),
            seek_aria: "Playback position".into(),
            step_backward: "Previous frame".into(),
            step_forward: "Next frame".into(),
            seek_backward: "Seek back 5s".into(),
            seek_forward: "Seek forward 5s".into(),
            loop_on: "Disable loop".into(),
            loop_off: "Enable loop".into(),
            speed: "Playback speed".into(),
            speed_normal: "Normal".into(),
            subtitles: "Subtitles".into(),
            subtitles_off: "Off".into(),
            audio_tracks: "Audio track".into(),
            audio_track_default: "Default".into(),
            chapters: "Chapters".into(),
            fit_mode: "Aspect fit".into(),
            fit_contain: "Contain".into(),
            fit_cover: "Cover".into(),
            fit_stretch: "Stretch".into(),
            pip_enter: "Picture in Picture".into(),
            pip_exit: "Exit Picture in Picture".into(),
            fullscreen_enter: "Expand player".into(),
            fullscreen_exit: "Exit expanded view".into(),
            open_file: "Open video".into(),
            open_file_title: "Select video file".into(),
            filmstrip_aria: "Video filmstrip".into(),
            preview_aria: "Thumbnail preview".into(),
            seek_to_template: "Seek to {time}".into(),
            status_loading: "Loading video...".into(),
            status_buffering: "Buffering...".into(),
            status_ready: "Paused".into(),
            status_playing: "Playing".into(),
            status_ended: "Ended".into(),
            status_live: "LIVE".into(),
            status_idle: "IDLE 0 FPS".into(),
            status_error: "Playback failed".into(),
            retry: "Retry".into(),
            empty_title: "No video loaded".into(),
            empty_hint: "Select a local video file or bind a media source to start playback.".into(),
            frame_prefix: "Frame".into(),
            no_audio_track: "No audio".into(),
            error_empty_file: "This video file is empty (0 bytes) and cannot be decoded.".into(),
            error_mp4_missing_moov: "This MP4 file is missing its index (moov atom) — it may still be recording, unfinalized, or corrupted.".into(),
            error_mp4_no_media_data: "This MP4 file contains no media frame data (missing mdat/moof segments).".into(),
            error_unsupported_container_template: "Container format {format} is not supported by the native media decoder.".into(),
            error_unrecognized_format: "Unrecognized video container format — the file may be corrupted or not a supported video.".into(),
        }
    }

    /// Simplified Chinese (`zh-CN`) video player copy.
    pub fn zh_cn() -> Self {
        Self {
            player_aria: "视频播放器".into(),
            play: "播放".into(),
            pause: "暂停".into(),
            replay: "重播".into(),
            mute: "静音".into(),
            unmute: "取消静音".into(),
            volume_aria: "音量".into(),
            seek_aria: "播放进度".into(),
            step_backward: "上一帧".into(),
            step_forward: "下一帧".into(),
            seek_backward: "快退 5 秒".into(),
            seek_forward: "快进 5 秒".into(),
            loop_on: "关闭循环播放".into(),
            loop_off: "开启循环播放".into(),
            speed: "倍速".into(),
            speed_normal: "正常".into(),
            subtitles: "字幕".into(),
            subtitles_off: "关闭".into(),
            audio_tracks: "音轨".into(),
            audio_track_default: "默认".into(),
            chapters: "章节".into(),
            fit_mode: "画面适配".into(),
            fit_contain: "自适应".into(),
            fit_cover: "铺满裁剪".into(),
            fit_stretch: "拉伸填充".into(),
            pip_enter: "画中画".into(),
            pip_exit: "退出画中画".into(),
            fullscreen_enter: "宽屏展开".into(),
            fullscreen_exit: "退出宽屏".into(),
            open_file: "打开视频".into(),
            open_file_title: "选择本地视频文件".into(),
            filmstrip_aria: "视频缩略图胶片条".into(),
            preview_aria: "缩略图预览".into(),
            seek_to_template: "跳转到 {time}".into(),
            status_loading: "正在加载视频...".into(),
            status_buffering: "缓冲中...".into(),
            status_ready: "已暂停".into(),
            status_playing: "播放中".into(),
            status_ended: "播放结束".into(),
            status_live: "直播".into(),
            status_idle: "待机 0 FPS".into(),
            status_error: "视频播放失败".into(),
            retry: "重试".into(),
            empty_title: "尚未加载视频".into(),
            empty_hint: "选择本地视频文件或绑定媒体源即可开始播放。".into(),
            frame_prefix: "帧".into(),
            no_audio_track: "无音轨".into(),
            error_empty_file: "该视频文件为空（0 字节），无法解码。".into(),
            error_mp4_missing_moov: "该 MP4 文件缺少索引表（moov），可能仍在录制中、尚未完成写入或已损坏。".into(),
            error_mp4_no_media_data: "该 MP4 文件不包含任何媒体帧数据（缺少 mdat/moof 分片）。".into(),
            error_unsupported_container_template: "系统原生解码器不支持 {format} 封装格式。".into(),
            error_unrecognized_format: "无法识别该文件的视频封装格式，文件可能已损坏或并非受支持的视频文件。".into(),
        }
    }

    /// Formats a seek-to accessibility label replacing `{time}`.
    pub fn format_seek_to(&self, time: &str) -> String {
        self.seek_to_template.replace("{time}", time)
    }

    /// Formats an unsupported container diagnostic replacing `{format}`.
    pub fn format_unsupported_container(&self, format: &str) -> String {
        self.error_unsupported_container_template
            .replace("{format}", format)
    }
}
