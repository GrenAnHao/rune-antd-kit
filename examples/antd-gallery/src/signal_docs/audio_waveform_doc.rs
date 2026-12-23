//! Dedicated documentation page for `AudioWaveform` (`signal-audio-waveform`).

use antd_rune::desktop::{
    AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode, AudioWaveformRegion,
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

    // 1. `daw-audio-editor`: 1M-sample stereo AudioWaveform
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
                if is_zh { "切换叠加" } else { "Switch Overlay" }
            } else if is_zh {
                "切换分轨"
            } else {
                "Switch Stacked"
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
        .regions(regions)
        .on_play_toggle::<GalleryState>(|st, next, _| st.signal.aw_playing = next)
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
                "拖动定位播放头（Escape 回滚），Shift+拖拽框选循环区，滚轮围绕指针缩放，双击恢复全局视图。"
            } else {
                "Drag to scrub playhead (Escape rolls back), Shift+Drag to select a loop range, wheel to zoom around the cursor, double-click to reset."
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
            if is_zh { "百万采样立体声音频波形编辑器" } else { "1M-Sample Stereo Audio Waveform" },
            if is_zh {
                "基于 8 叉 Min-Max-RMS Mipmap 金字塔，缩放与拖拽始终保持 O(像素宽度) 零卡顿。支持镜像包络、柱状、折线三种样式及分轨/叠加布局。"
            } else {
                "Backed by an 8-ary Min-Max-RMS mipmap pyramid so zooming and scrubbing stay O(pixel_width) across 1,000,000+ samples per channel."
            },
            r#"AudioWaveform::new("editor")
    .stereo_samples(left, right, 48_000.0)
    .mode(AudioWaveformMode::Mirror)
    .channel_layout(AudioWaveformChannelLayout::Stacked)
    .regions([AudioWaveformRegion::new("drop", 6.0, 12.8, Color::srgb(0x1677FF))])
    .on_seek::<AppState>(|s, t, tx| { s.playhead = t; tx.live_only(); })
    .build(cx)"#,
            d_editor,
        ),
        CodeBoxSpec::new(
            "daw-live-stream",
            if is_zh { "高刷实时流音频监视器（LiveRev 零重建）" } else { "Live Streaming Ring Monitor (Zero Rebuild)" },
            if is_zh {
                "后台线程向 MultiChannelRing 原子推流并唤醒单一 LiveRev，view() 零重建刷新；暂停后严格归零到 0 FPS 待机。"
            } else {
                "Background pushes to MultiChannelRing wake a single LiveRev with zero view() rebuilds and rest strictly at 0 FPS idle when paused."
            },
            r#"let ring = MultiChannelRing::new(2, 24_000, 8_000.0);
ring.push_planar(&[&chunk_l, &chunk_r]);
AudioWaveform::new("live")
    .live_ring(ring, 3.0)
    .playing(is_running)
    .build(cx)"#,
            d_live,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("samples / stereo_samples / mipmap_channels", if is_zh { "静态音频采样或预构建金字塔" } else { "Static PCM samples or mipmap pyramid" }, "Arc<[f32]>", "-"),
        ApiRow::new("live_ring", if is_zh { "绑定实时 MultiChannelRing 环形缓冲" } else { "Attach live MultiChannelRing" }, "(MultiChannelRing, f64)", "-"),
        ApiRow::new("mode", if is_zh { "波形形态（Mirror / Bars / Line）" } else { "Waveform visual mode" }, "AudioWaveformMode", "Mirror"),
        ApiRow::new("channel_layout", if is_zh { "声道排布（Stacked / Overlay）" } else { "Multi-channel layout" }, "AudioWaveformChannelLayout", "Stacked"),
        ApiRow::new("regions", if is_zh { "段落/循环高亮区列表" } else { "Region marker bands" }, "Vec<AudioWaveformRegion>", "[]"),
        ApiRow::new("extra_layer / extra_layer_entry", if is_zh { "向底层 PlotCanvas 注入扩展图层" } else { "Inject custom PlotLayer" }, "PlotLayerEntry", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("primary.base", if is_zh { "已播放波形、播放头与选区边框" } else { "Played progress, playhead & selection" }, "Color", "colorPrimary"),
        TokenRow::new("font_tabular", if is_zh { "等宽时间码与选区读数" } else { "Tabular timecode & loop readouts" }, "TextStyle", "'tnum' 1"),
        TokenRow::new("AudioWaveformLocale", if is_zh { "播放器按钮与声道标识国际化" } else { "Localized controls & channel badges" }, "CustomLocale", "en-US / zh-CN"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
