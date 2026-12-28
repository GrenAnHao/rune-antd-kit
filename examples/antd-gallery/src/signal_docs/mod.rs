//! Dedicated **Signal & DSP** (`信号与绘图`) documentation group housing 8 routes:
//! 1. `signal-dsp-lab` — Flagship integrated `Signal & DSP Lab`
//! 2. `signal-plot-canvas` — Upgraded `PlotCanvas` (Dual-Y, Log10, Box-Zoom, C1/C2 Slope)
//! 3. `signal-oscilloscope` — Upgraded `Oscilloscope` (Math, Trigger, Auto-Meas, XY)
//! 4. `signal-audio-waveform` — Upgraded `AudioWaveform` (Stereo Peak+RMS, Loop, Cues, Minimap, dB)
//! 5. `signal-spectrum-fft` — `SpectrumAnalyzer` / `FftPlot`
//! 6. `signal-spectrogram` — `Spectrogram` / `WaterfallPlot`
//! 7. `signal-logic-analyzer` — `LogicAnalyzer` (8/16-ch + SPI/I2C/UART)
//! 8. `signal-bode-rf` — `BodePlot`, `EyeDiagram` & `ConstellationPlot`

pub mod audio_waveform_doc;
pub mod bode_rf_doc;
pub mod dsp_lab_doc;
pub mod logic_analyzer_doc;
pub mod oscilloscope_doc;
pub mod plot_canvas_doc;
pub mod spectrogram_doc;
pub mod spectrum_doc;
pub mod state;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_LAB: &[&str] = &[
    "需要在一屏内联动观察时域示波器、FFT 频谱仪、2D 时频瀑布图与数字协议逻辑分析仪时",
];
const WHEN_PLOT: &[&str] = &[
    "需要双 Y 轴、独立 Linear/Log10 对数坐标、框选缩放与 C1/C2 斜率测量游标时",
    "需要叠加矢量图层、Pixels 热力图与 WGSL ElementShader 的混合绘图管线时",
];
const WHEN_WAVEFORM: &[&str] = &[
    "音频剪辑、播客、配音审核等需要播放头寻址、Loop [A,B] 把手、Cue 标记与全局缩略导航条的场景",
    "麦克风监听或实时音频流（MultiChannelRing + LiveRev 零重建刷新，暂停 0 FPS）",
];
const WHEN_SCOPE: &[&str] = &[
    "电机控制、传感器采集、电力电子等需要边沿触发、Math 运算通道与自动测量栏的工控场景",
    "需要切换 Y(t) 时域与 XY 李萨如相位图及 AC/DC/GND 输入耦合",
];
const WHEN_FFT: &[&str] = &[
    "谐波失真（THD）、信噪比（SNR）、频谱泄漏与窗函数对比分析",
];
const WHEN_STFT: &[&str] = &[
    "扫频信号、语音共振峰、跳频通信等非平稳信号的时频能量分布分析",
];
const WHEN_LA: &[&str] = &[
    "嵌入式开发调试 SPI / I2C / UART 总线帧、并行总线 Hex 值及边沿时序 Δt/f 测量",
];
const WHEN_BODE: &[&str] = &[
    "控制系统环路稳定性分析（GM / PM 自动计算）与高速 SerDes/QAM 链路质量评估（眼高/眼宽/EVM）",
];

/// All 8 **Signal & DSP** component documentation routes.
pub const SIGNAL_SUITES: [ComponentMeta; 8] = [
    ComponentMeta {
        slug: "signal-dsp-lab",
        en: "Signal & DSP Lab",
        zh: "DSP 综合实验室",
        category: "signal",
        version_tag: Some("Lab"),
        summary: "旗舰四合一信号与 DSP 分析工作台：融合多通道示波器、Radix-2 FFT 频谱仪、2D GPU 时频瀑布图与多协议逻辑分析仪，默认全冻结严格 0 FPS。",
        when_to_use: WHEN_LAB,
        keywords: "dsp lab signal workbench oscilloscope fft spectrum spectrogram logic analyzer",
    },
    ComponentMeta {
        slug: "signal-plot-canvas",
        en: "PlotCanvas",
        zh: "通用绘图底座",
        category: "signal",
        version_tag: Some("Base"),
        summary: "支持双 Y 轴、Linear/Log10 对数坐标、Box-Zoom 框选缩放、C1/C2 双游标（ΔX/ΔY/1/ΔX/Slope）与 Pixels+WGSL 混合管线的高性能 GPU 绘图底座。",
        when_to_use: WHEN_PLOT,
        keywords: "signal plot canvas dual y log10 box zoom cursor slope mipmap ring shader",
    },
    ComponentMeta {
        slug: "signal-oscilloscope",
        en: "Oscilloscope",
        zh: "多通道示波器",
        category: "signal",
        version_tag: None,
        summary: "工业级多通道示波器，内置 Math 数学通道（±/×）、可拖拽触发手柄与状态指示、Vpp/Vrms/Freq/Duty 自动测量栏、XY 李萨如及 AC/DC/GND 耦合。",
        when_to_use: WHEN_SCOPE,
        keywords: "oscilloscope scope math trigger lissajous xy vpp vrms duty ac dc gnd",
    },
    ComponentMeta {
        slug: "signal-audio-waveform",
        en: "AudioWaveform",
        zh: "音频波形图",
        category: "signal",
        version_tag: None,
        summary: "百万采样立体声音频波形图，支持峰值+RMS 包络、可拖拽 Loop [A,B] 循环把手、命名 Cue 标记、全局缩略导航条与右侧 dB 幅度标尺。",
        when_to_use: WHEN_WAVEFORM,
        keywords: "audio waveform stereo loop cue marker minimap db ruler playhead scrub ring",
    },
    ComponentMeta {
        slug: "signal-spectrum-fft",
        en: "Spectrum Analyzer & FFT",
        zh: "频谱分析仪与 FFT",
        category: "signal",
        version_tag: Some("DSP"),
        summary: "纯 Rust Radix-2 Cooley-Tukey FFT 频谱仪（256..2048 点），支持 5 种窗函数、dBFS/Log10、Peak-Hold 包络、H1..H5 谐波与 THD/SNR 遥测。",
        when_to_use: WHEN_FFT,
        keywords: "spectrum analyzer fft radix2 hann hamming blackman flattop thd snr peak hold",
    },
    ComponentMeta {
        slug: "signal-spectrogram",
        en: "Spectrogram & Waterfall",
        zh: "语谱图与瀑布图",
        category: "signal",
        version_tag: Some("DSP"),
        summary: "基于 STFT 与 GPU Pixels 纹理上传的 2D 时频热力瀑布图，内置 Viridis/Magma/Inferno/Plasma/Turbo 五套配色、dB 色标与十字准线读数。",
        when_to_use: WHEN_STFT,
        keywords: "spectrogram waterfall stft viridis magma inferno plasma turbo colorbar",
    },
    ComponentMeta {
        slug: "signal-logic-analyzer",
        en: "Logic Analyzer & Protocols",
        zh: "逻辑分析仪与协议解码",
        category: "signal",
        version_tag: Some("DSP"),
        summary: "8/16 通道堆叠数字方波逻辑分析仪，内置纯 Rust SPI/I2C/UART 彩色气泡解码器、可折叠并行 Bus Hex 轨道与边沿吸附游标 T1/T2。",
        when_to_use: WHEN_LA,
        keywords: "logic analyzer spi i2c uart protocol decoder bubble bus hex edge snap",
    },
    ComponentMeta {
        slug: "signal-bode-rf",
        en: "Bode, Eye & Constellation",
        zh: "伯德图、眼图与星座图",
        category: "signal",
        version_tag: Some("RF"),
        summary: "控制与通信分析套件：上下联动 Log10 伯德图（自动标注 GM/PM 裕度）、2-UI 高速 SerDes 眼图与 QPSK/16-QAM/64-QAM 星座图（EVM/SNR）。",
        when_to_use: WHEN_BODE,
        keywords: "bode plot gain margin phase margin eye diagram constellation qam qpsk evm snr",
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
        "signal-dsp-lab" => dsp_lab_doc::render(meta, s, cx),
        "signal-plot-canvas" => plot_canvas_doc::render(meta, s, cx),
        "signal-audio-waveform" => audio_waveform_doc::render(meta, s, cx),
        "signal-oscilloscope" => oscilloscope_doc::render(meta, s, cx),
        "signal-spectrum-fft" => spectrum_doc::render(meta, s, cx),
        "signal-spectrogram" => spectrogram_doc::render(meta, s, cx),
        "signal-logic-analyzer" => logic_analyzer_doc::render(meta, s, cx),
        _ => bode_rf_doc::render(meta, s, cx),
    }
}
