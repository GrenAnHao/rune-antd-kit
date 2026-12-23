//! Dedicated **Signal & Plot** (`信号与绘图`) documentation group housing:
//! 1. `signal-plot-canvas` — `PlotCanvas` generic GPU plotting foundation
//! 2. `signal-audio-waveform` — `AudioWaveform` stereo editor & live streaming monitor
//! 3. `signal-oscilloscope` — Multi-channel triggered industrial `Oscilloscope`

pub mod audio_waveform_doc;
pub mod oscilloscope_doc;
pub mod plot_canvas_doc;
pub mod state;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_PLOT: &[&str] = &[
    "需要构建高刷、百万级采样的自定义波形、频谱、遥测或工控曲线图时",
    "需要叠加矢量图层、Pixels 热力图与 WGSL ElementShader 的混合绘图管线时",
];
const WHEN_WAVEFORM: &[&str] = &[
    "音频剪辑、播客、配音审核等需要播放头寻址、循环选区与百万采样缩放的场景",
    "麦克风监听或实时音频流（MultiChannelRing + LiveRev 零重建刷新）",
];
const WHEN_SCOPE: &[&str] = &[
    "电机控制、传感器采集、电力电子等需要边沿触发锁相与 A/B 游标测量的工控场景",
    "多通道独立量程、荧光晕影与外部自定义警戒带图层扩展",
];

/// The 3 split **Signal & Plot** component documentation routes.
pub const SIGNAL_SUITES: [ComponentMeta; 3] = [
    ComponentMeta {
        slug: "signal-plot-canvas",
        en: "PlotCanvas",
        zh: "通用绘图底座",
        category: "signal",
        version_tag: Some("Base"),
        summary: "Composable multi-layer GPU signal base (MipmapSeries, LiveRev rings, PlotLayer trait, Pixels + WGSL shaders, and LiveText axis HUDs).",
        when_to_use: WHEN_PLOT,
        keywords: "signal plot canvas layer controller mipmap ring shader pixels lttb base",
    },
    ComponentMeta {
        slug: "signal-audio-waveform",
        en: "AudioWaveform",
        zh: "音频波形图",
        category: "signal",
        version_tag: None,
        summary: "1M-sample stereo AudioWaveform with Mirror/Bars/Line modes, Stacked/Overlay lanes, playhead scrubbing, Shift+Drag loop selection, and live rings.",
        when_to_use: WHEN_WAVEFORM,
        keywords: "audio waveform stereo mirror bars line playhead scrub loop stream ring",
    },
    ComponentMeta {
        slug: "signal-oscilloscope",
        en: "Oscilloscope",
        zh: "多通道示波器",
        category: "signal",
        version_tag: None,
        summary: "Industrial dual-channel triggered oscilloscope built atop PlotCanvas with 10×8 graticule, phosphor glow, AlarmBandLayer, and draggable A/B delta cursors.",
        when_to_use: WHEN_SCOPE,
        keywords: "oscilloscope scope trigger graticule phosphor cursor industrial multi lane",
    },
];

pub fn is_signal_slug(slug: &str) -> bool {
    find_signal_meta(slug).is_some()
}

pub fn find_signal_meta(slug: &str) -> Option<&'static ComponentMeta> {
    SIGNAL_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_signal_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_signal_meta(slug).unwrap_or(&SIGNAL_SUITES[0]);
    match meta.slug {
        "signal-plot-canvas" => plot_canvas_doc::render(meta, s, cx),
        "signal-audio-waveform" => audio_waveform_doc::render(meta, s, cx),
        _ => oscilloscope_doc::render(meta, s, cx),
    }
}
