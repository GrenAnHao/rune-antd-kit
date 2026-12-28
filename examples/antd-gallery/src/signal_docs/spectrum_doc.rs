//! Documentation page for **`SpectrumAnalyzer` / `FftPlot`** (`signal-spectrum-fft`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::signal::{FftPlot, SpectrumAnalyzer, SpectrumScale, WindowFunction};
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::signal_docs::state::{DSP_SAMPLE_RATE, SignalPresetKind};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;
    let samples = sig.ensure_dsp_signal(sig.spec_preset);

    let src_bar = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            text(if is_zh { "信号预设" } else { "Signal" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .children(
            [
                (SignalPresetKind::Multitone, if is_zh { "多音 1kHz+谐波" } else { "1kHz + Harmonics" }),
                (SignalPresetKind::Square, if is_zh { "奇次方波" } else { "Odd Square" }),
                (SignalPresetKind::AmMod, if is_zh { "AM 边带" } else { "AM Sidebands" }),
                (SignalPresetKind::Chirp, if is_zh { "扫频脉冲" } else { "Chirp" }),
            ]
            .into_iter()
            .map(|(p, lbl)| {
                Button::new(lbl)
                    .size(ComponentSize::Small)
                    .button_type(if sig.spec_preset == p {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(move |st: &mut GalleryState| st.signal.spec_preset = p)
                    .build(cx)
            }),
        );

    let main_fft = SpectrumAnalyzer::new("fft-main", samples.clone(), DSP_SAMPLE_RATE)
        .fft_size(sig.spec_fft_size)
        .window(sig.spec_window)
        .scale(sig.spec_scale)
        .height(240.0)
        .on_fft_size_change::<GalleryState>(|st, n, _| st.signal.spec_fft_size = n)
        .on_window_change::<GalleryState>(|st, w, _| st.signal.spec_window = w)
        .on_scale_change::<GalleryState>(|st, sc: SpectrumScale, _| st.signal.spec_scale = sc)
        .build(cx);

    let d_main = col().w_full().min_w(0.0).gap(10.0).child(src_bar).child(main_fft);

    let cmp_hann = FftPlot::new("fft-cmp-hann", samples.clone(), DSP_SAMPLE_RATE)
        .fft_size(1024)
        .window(WindowFunction::Hann)
        .scale(SpectrumScale::Log10)
        .height(175.0)
        .build(cx);
    let cmp_rect = FftPlot::new("fft-cmp-rect", samples, DSP_SAMPLE_RATE)
        .fft_size(1024)
        .window(WindowFunction::Rect)
        .scale(SpectrumScale::Log10)
        .height(175.0)
        .build(cx);

    let d_compare = col()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .child(Tag::new("Hann (Low Leakage)").color(TagColor::Default).build(cx))
                .child(cmp_hann),
        )
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .child(Tag::new("Rect (High Sidelobes)").color(TagColor::Default).build(cx))
                .child(cmp_rect),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "fft-analyzer-main",
            if is_zh { "Radix-2 FFT 频谱分析仪" } else { "Radix-2 FFT Spectrum Analyzer" },
            if is_zh {
                "纯 Rust Cooley-Tukey FFT 引擎（256/512/1024/2048 点）、5 种窗函数、dBFS 纵轴、Linear/Log10 横轴切换、Peak-Hold 保持包络、Top-N 峰值与 H1..H5 谐波标记及 THD/SNR 遥测。"
            } else {
                "Pure-Rust Cooley-Tukey FFT (256..2048), 5 windows, dBFS axis, Linear/Log10 frequency toggle, Peak-Hold envelope, Top-N & H1..H5 markers, and THD/SNR telemetry."
            },
            r#"SpectrumAnalyzer::new("fft", samples, 16_384.0)
    .fft_size(1024)
    .window(WindowFunction::Hann)
    .scale(SpectrumScale::Log10)
    .build(cx)"#,
            d_main,
        ),
        CodeBoxSpec::new(
            "fft-window-compare",
            if is_zh { "窗函数频谱泄漏对比（Hann vs Rect）" } else { "Window Leakage Comparison (Hann vs Rect)" },
            if is_zh {
                "对比 Hann 窗与矩形窗在对数频率横轴下的旁瓣抑制差异；同样适用于 Blackman、Hamming 与 FlatTop（幅度校准）。"
            } else {
                "Compares Hann vs Rectangular window sidelobe suppression on a Log10 frequency axis alongside Blackman, Hamming, and FlatTop."
            },
            r#"FftPlot::new("hann", samples, 16_384.0).window(WindowFunction::Hann).scale(SpectrumScale::Log10)
FftPlot::new("rect", samples, 16_384.0).window(WindowFunction::Rect).scale(SpectrumScale::Log10)"#,
            d_compare,
        ),
    ];

    let api = vec![
        ApiRow::new("fft_size", if is_zh { "FFT 点数（256 / 512 / 1024 / 2048）" } else { "FFT length" }, "usize", "1024"),
        ApiRow::new("window", if is_zh { "Hann / Hamming / Blackman / FlatTop / Rect" } else { "Spectral window" }, "WindowFunction", "Hann"),
        ApiRow::new("scale", if is_zh { "Linear / Log10 频率横轴" } else { "Frequency axis scale" }, "SpectrumScale", "Linear"),
        ApiRow::new("peak_hold", if is_zh { "峰值保持包络线开关" } else { "Peak-hold envelope" }, "bool", "true"),
        ApiRow::new("compute_fft_spectrum", if is_zh { "纯 Rust FFT 与 THD/SNR 求解函数" } else { "Pure-Rust FFT engine fn" }, "fn", "-"),
    ];
    let tokens = vec![
        TokenRow::new("db_range", if is_zh { "dBFS 动态范围下限/上限" } else { "dBFS vertical bounds" }, "(f32, f32)", "(-100, 0)"),
        TokenRow::new("PlotVisualPreset", if is_zh { "InstrumentDark / AntStandard 配色" } else { "Instrument / Ant presets" }, "enum", "InstrumentDark"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
