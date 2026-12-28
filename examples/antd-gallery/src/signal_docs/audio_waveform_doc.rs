//! Upgraded documentation page for `AudioWaveform` (`signal-audio-waveform`) highlighting
//! Stereo L/R Peak+RMS envelopes, draggable Loop `[A, B]` handles & toggle, Cue Markers (`+ Cue`
//! & jump), Overview Minimap Scrub Bar, and right-side dB Amplitude Ruler.

use antd_rune::desktop::{
    AudioCueMarker, AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode,
    AudioWaveformRegion,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    // 1. `daw-audio-editor`: 1M-sample stereo AudioWaveform with Loop, Cues, Minimap, dB ruler
    let channels = sig.ensure_audio_channels();
    let mode_btns = row()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            Button::new(if is_zh { "镜像包络" } else { "Mirror" })
                .size(ComponentSize::Small)
                .button_type(if sig.aw_mode == AudioWaveformMode::Mirror {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(|st: &mut GalleryState| st.signal.aw_mode = AudioWaveformMode::Mirror)
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "柱状 Bars" } else { "Bars" })
                .size(ComponentSize::Small)
                .button_type(if sig.aw_mode == AudioWaveformMode::Bars {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(|st: &mut GalleryState| st.signal.aw_mode = AudioWaveformMode::Bars)
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "折线 Line" } else { "Line" })
                .size(ComponentSize::Small)
                .button_type(if sig.aw_mode == AudioWaveformMode::Line {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(|st: &mut GalleryState| st.signal.aw_mode = AudioWaveformMode::Line)
                .build(cx),
        )
        .child(
            Button::new(if sig.aw_layout == AudioWaveformChannelLayout::Stacked {
                if is_zh { "切换叠加" } else { "Overlay" }
            } else if is_zh {
                "切换分轨"
            } else {
                "Stacked"
            })
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.signal.aw_layout = match st.signal.aw_layout {
                    AudioWaveformChannelLayout::Stacked => AudioWaveformChannelLayout::Overlay,
                    AudioWaveformChannelLayout::Overlay => AudioWaveformChannelLayout::Stacked,
                };
            })
            .build(cx),
        )
        .child(Tag::new("1M × 2 ch @ 48 kHz").color(TagColor::Processing).build(cx));

    let regions = vec![
        AudioWaveformRegion::new("intro", 0.5, 3.5, Color::srgb(0x52C41A)).label("Intro"),
        AudioWaveformRegion::new("drop", 6.0, 12.8, Color::srgb(0x1677FF)).label("Drop"),
        AudioWaveformRegion::new("bridge", 13.0, 16.0, Color::srgb(0xFAAD14)).label("Bridge"),
    ];

    let editor_aw = AudioWaveform::new("daw-editor-aw")
        .controller(sig.aw_controller.clone())
        .mipmap_channels(channels)
        .mode(sig.aw_mode)
        .channel_layout(sig.aw_layout)
        .height(178.0)
        .playing(sig.aw_playing)
        .loop_enabled(sig.aw_loop_enabled)
        .show_minimap(sig.aw_show_minimap)
        .show_db_ruler(sig.aw_show_db_ruler)
        .cue_markers(sig.aw_cues.clone())
        .regions(regions)
        .on_play_toggle::<GalleryState>(|st, next, _| st.signal.aw_playing = next)
        .on_loop_toggle::<GalleryState>(|st, next, _| st.signal.aw_loop_enabled = next)
        .on_cue_add::<GalleryState>(|st, marker: AudioCueMarker, _| st.signal.aw_cues.push(marker))
        .on_seek::<GalleryState>(|st, ph, tx| {
            st.signal.aw_playhead_secs = ph;
            tx.live_only();
        })
        .on_selection_change::<GalleryState>(|st, sel, tx| {
            st.signal.aw_selection = sel;
            tx.live_only();
        })
        .build(cx);

    let d_editor = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(mode_btns)
        .child(editor_aw)
        .child(
            text(if is_zh {
                "拖动定位播放头（Escape 回滚），直接拖动循环选区 A/B 两端把手调节区间，点击下方 Cue 标记跳转或添加新标记，拖动全局缩略导航条平移缩放视口。"
            } else {
                "Drag to scrub playhead (Escape rolls back), drag A/B loop handles directly, click/add Cue Markers below, or scrub the Overview Minimap to pan zoomed views."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        );

    // 2. `daw-live-stream`: Real-time rolling MultiChannelRing AudioWaveform
    let live_controls = row()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(if sig.aw_live_running {
                if is_zh { "暂停实时流" } else { "Pause Stream" }
            } else if is_zh {
                "启动实时流"
            } else {
                "Start Stream"
            })
            .size(ComponentSize::Small)
            .button_type(if sig.aw_live_running {
                ButtonType::Default
            } else {
                ButtonType::Primary
            })
            .on_press(|st: &mut GalleryState| {
                st.signal.aw_live_running = !st.signal.aw_live_running;
            })
            .build(cx),
        )
        .child(
            Tag::new(if sig.aw_live_running {
                if is_zh { "LiveRev 高刷推送中" } else { "LiveRev Streaming" }
            } else if is_zh {
                "已暂停 · 0 FPS 待机"
            } else {
                "Paused · 0 FPS Idle"
            })
            .color(if sig.aw_live_running {
                TagColor::Success
            } else {
                TagColor::Default
            })
            .build(cx),
        );

    let live_aw = AudioWaveform::new("daw-live-aw")
        .controller(sig.aw_live_controller.clone())
        .live_ring(
            sig.aw_live_ring.clone(),
            super::state::LIVE_AUDIO_WINDOW_SECS,
        )
        .mode(AudioWaveformMode::Mirror)
        .channel_layout(AudioWaveformChannelLayout::Stacked)
        .height(142.0)
        .playing(sig.aw_live_running)
        .show_db_ruler(true)
        .show_minimap(false)
        .on_play_toggle::<GalleryState>(|st, next, _| st.signal.aw_live_running = next)
        .build(cx);

    let d_live = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(live_controls)
        .child(live_aw);

    let demos = vec![
        CodeBoxSpec::new(
            "daw-audio-editor",
            if is_zh { "立体声音频编辑器（Loop / Cue / 缩略图 / dB）" } else { "Stereo Audio Editor (Loop / Cues / Minimap / dB)" },
            if is_zh {
                "基于 8 叉 Min-Max-RMS Mipmap 金字塔，新增可拖拽 Loop [A, B] 把手与开关、命名 Cue 标记旗标、全局缩略图导航条与右侧 dB 幅度标尺。"
            } else {
                "8-ary Min-Max-RMS mipmap stereo waveform upgraded with draggable Loop [A, B] handles, named Cue Markers, overview minimap scrub bar, and dB amplitude ruler."
            },
            r#"AudioWaveform::new("editor")
    .stereo_samples(left, right, 48_000.0)
    .loop_enabled(true)
    .show_minimap(true)
    .show_db_ruler(true)
    .cue_markers([AudioCueMarker::new("c1", 2.2, "Intro")])
    .build(cx)"#,
            d_editor,
        ),
        CodeBoxSpec::new(
            "daw-live-stream",
            if is_zh { "高刷实时流音频监视器（0 FPS 待机）" } else { "Live Streaming Ring Monitor (0 FPS Idle)" },
            if is_zh {
                "后台向 MultiChannelRing 原子推流并唤醒单一 LiveRev，view() 零重建刷新；暂停后严格归零到 0 FPS 待机。"
            } else {
                "Background pushes to MultiChannelRing wake a single LiveRev with zero view() rebuilds and rest strictly at 0 FPS idle when paused."
            },
            r#"AudioWaveform::new("live")
    .live_ring(ring, 3.0)
    .show_db_ruler(true)
    .playing(is_running)
    .build(cx)"#,
            d_live,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("loop_enabled / on_loop_toggle", if is_zh { "循环播放开关与 A/B 拖拽选区" } else { "Loop toggle & draggable A/B handles" }, "bool", "true"),
        ApiRow::new("cue_markers / on_cue_add", if is_zh { "命名标记点旗标与点击跳转" } else { "Named cue marker flags" }, "Vec<AudioCueMarker>", "[]"),
        ApiRow::new("show_minimap", if is_zh { "显示全局缩略图导航条" } else { "Show overview minimap" }, "bool", "true (static)"),
        ApiRow::new("show_db_ruler", if is_zh { "右侧 0 / -6 / -12 / -24 / -∞ dB 标尺" } else { "Right dB amplitude ruler" }, "bool", "true"),
        ApiRow::new("mode / channel_layout", if is_zh { "Mirror/Bars/Line 及 Stacked/Overlay" } else { "Wave mode & channel layout" }, "enum", "Mirror / Stacked"),
    ];
    let token_rows = vec![
        TokenRow::new("primary.base", if is_zh { "已播放波形、播放头与选区边框" } else { "Played progress, playhead & selection" }, "Color", "colorPrimary"),
        TokenRow::new("SignalLocale", if is_zh { "Loop/Cue/Minimap 国际化标签" } else { "Loop/Cue/Minimap localization" }, "struct", "en-US / zh-CN"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
