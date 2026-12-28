//! Flagship **Signal & DSP Lab** (`signal-dsp-lab`) integrating `Oscilloscope` (Math + Auto-Meas),
//! `SpectrumAnalyzer` (linked waveform & window), `Spectrogram` (5 scientific colormaps + colorbar),
//! and `LogicAnalyzer` (`SPI`/`I2C`/`UART`). `allow_toc = false` with `BackTop` safety padding and
//! strict **`0 FPS` idle by default**.

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::signal::{
    LogicAnalyzer, LogicProtocol, Oscilloscope, ScientificColormap, Spectrogram, SpectrumAnalyzer,
};
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::signal_docs::state::{DSP_SAMPLE_RATE, SignalPresetKind};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    let preset_bar = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .justify_between()
        .child(
            row()
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .child(
                    text(if is_zh { "输入激励" } else { "Signal Source" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                )
                .children(
                    [
                        (SignalPresetKind::Multitone, if is_zh { "多音谐波" } else { "Multi-Tone" }),
                        (SignalPresetKind::Square, if is_zh { "方波谐波" } else { "Square" }),
                        (SignalPresetKind::AmMod, if is_zh { "AM 调制" } else { "AM Mod" }),
                        (SignalPresetKind::Chirp, if is_zh { "线性扫频" } else { "Chirp" }),
                    ]
                    .into_iter()
                    .map(|(p, lbl)| {
                        Button::new(lbl)
                            .size(ComponentSize::Small)
                            .button_type(if sig.lab_preset == p {
                                ButtonType::Primary
                            } else {
                                ButtonType::Default
                            })
                            .on_press(move |st: &mut GalleryState| st.signal.lab_preset = p)
                            .build(cx)
                    }),
                ),
        )
        .child(
            Tag::new(if sig.lab_running {
                if is_zh { "实时采集中" } else { "LIVE" }
            } else if is_zh {
                "默认冻结 · 0 FPS 待机"
            } else {
                "Frozen · 0 FPS Idle"
            })
            .color(if sig.lab_running {
                TagColor::Success
            } else {
                TagColor::Default
            })
            .build(cx),
        );

    let scope = Oscilloscope::new("lab-scope", sig.osc_ring.clone())
        .controller(sig.osc_controller.clone())
        .height(210.0)
        .running(sig.lab_running)
        .on_run_toggle::<GalleryState>(|st, next, _| st.signal.lab_running = next)
        .on_single::<GalleryState>(|st, _| st.signal.trigger_single_shot())
        .build(cx);

    let samples = sig.ensure_dsp_signal(sig.lab_preset);
    let spectrum = SpectrumAnalyzer::new("lab-spectrum", samples, DSP_SAMPLE_RATE)
        .fft_size(sig.lab_fft_size)
        .window(sig.lab_window)
        .height(190.0)
        .on_fft_size_change::<GalleryState>(|st, n, _| st.signal.lab_fft_size = n)
        .on_window_change::<GalleryState>(|st, w, _| st.signal.lab_window = w)
        .build(cx);

    let stft = sig.ensure_stft(match sig.lab_preset {
        SignalPresetKind::Chirp => 0,
        SignalPresetKind::AmMod => 1,
        _ => 2,
    });
    let spectrogram = Spectrogram::from_data("lab-spectrogram", stft)
        .colormap(sig.lab_colormap)
        .height(195.0)
        .on_colormap_change::<GalleryState>(|st, cm: ScientificColormap, _| st.signal.lab_colormap = cm)
        .build(cx);

    let logic = LogicAnalyzer::new("lab-logic")
        .protocol(sig.lab_protocol)
        .height(230.0)
        .on_protocol_change::<GalleryState>(|st, p: LogicProtocol, _| st.signal.lab_protocol = p)
        .build(cx);

    let wide = theme.screens().width >= 1040.0;
    let body = if wide {
        col()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .child(preset_bar)
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(12.0)
                    .items_start()
                    .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(scope))
                    .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(spectrum)),
            )
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(12.0)
                    .items_start()
                    .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(spectrogram))
                    .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(logic)),
            )
    } else {
        col()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .child(preset_bar)
            .child(scope)
            .child(spectrum)
            .child(spectrogram)
            .child(logic)
    };

    let demos = vec![
        CodeBoxSpec::new(
            "dsp-lab-flagship",
            if is_zh { "Signal & DSP Lab 综合实验台" } else { "Signal & DSP Lab Workbench" },
            if is_zh {
                "一站式融合多通道示波器（Math + 自动测量 + XY）、Radix-2 FFT 频谱仪、2D GPU 时频瀑布图与 8/16 通道逻辑分析仪；默认全冻结处于严格 0-FPS 静止待机。"
            } else {
                "Unites Oscilloscope (Math + Auto-Meas + XY), Radix-2 FFT SpectrumAnalyzer, 2D GPU Spectrogram, and LogicAnalyzer (SPI/I2C/UART) — strictly 0-FPS idle by default."
            },
            r#"let lab = col().gap(12.0)
    .child(Oscilloscope::new("scope", ring))
    .child(SpectrumAnalyzer::new("fft", samples, 16_384.0))
    .child(Spectrogram::from_data("stft", stft))
    .child(LogicAnalyzer::new("la").protocol(LogicProtocol::Spi));"#,
            body,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("Oscilloscope", if is_zh { "Math / Trigger / Auto-Meas / XY 示波器" } else { "Math/Trigger/Auto-Meas/XY scope" }, "Widget", "STOP (0 FPS)"),
        ApiRow::new("SpectrumAnalyzer / FftPlot", if is_zh { "Radix-2 FFT、5 种窗函数、THD/SNR/谐波" } else { "Radix-2 FFT, 5 windows, THD/SNR" }, "Widget", "Hann / 1024"),
        ApiRow::new("Spectrogram / WaterfallPlot", if is_zh { "GPU Pixels 热力瀑布图与 5 套科学配色" } else { "GPU Pixels heatmap & 5 colormaps" }, "Widget", "Viridis"),
        ApiRow::new("LogicAnalyzer", if is_zh { "8/16 通道 SPI/I2C/UART 协议气泡解码" } else { "8/16-ch SPI/I2C/UART decoder" }, "Widget", "8-ch / SPI"),
    ];
    let tokens = vec![
        TokenRow::new("PlotVisualPreset::InstrumentDark", if is_zh { "高对比仪器深色控制台表面" } else { "High-contrast instrument dark console" }, "enum", "InstrumentDark"),
        TokenRow::new("ensure_signal_aa_contrast", if is_zh { "所有徽章/数值自动确保 WCAG AA >= 4.5:1" } else { "WCAG AA >= 4.5:1 text helper" }, "fn", "4.5"),
    ];

    let page = render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false);
    if s.isolate_demo.is_none() {
        let safe_pr = if theme.screens().xl {
            56.0
        } else if theme.screens().md {
            48.0
        } else {
            0.0
        };
        page.pr(safe_pr)
    } else {
        page
    }
}
