//! Documentation page for **`BodePlot`**, **`EyeDiagram`**, and **`ConstellationPlot`**
//! (`signal-bode-rf`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::signal::{
    BodePlot, ConstellationPlot, EyeDiagram, ModulationScheme, pid_loop_bode,
    second_order_rlc_bode, synthesize_serdes_eye,
};
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    // 1. Linked BodePlot (Magnitude + Phase + GM/PM)
    let bode_pts = if sig.bode_preset == 0 {
        pid_loop_bode(14.0, 120.0, 950.0, 3200.0, 220)
    } else {
        second_order_rlc_bode(1200.0, 2.4, 220)
    };
    let bode_ctrl = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            Button::new(if is_zh { "3 极点控制环（GM/PM）" } else { "3-Pole Control Loop" })
                .size(ComponentSize::Small)
                .button_type(if sig.bode_preset == 0 {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(|st: &mut GalleryState| st.signal.bode_preset = 0)
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "2 阶谐振 RLC" } else { "2nd-Order RLC" })
                .size(ComponentSize::Small)
                .button_type(if sig.bode_preset == 1 {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(|st: &mut GalleryState| st.signal.bode_preset = 1)
                .build(cx),
        );
    let bode = BodePlot::new("bode-main", bode_pts)
        .heights(160.0, 150.0)
        .build(cx);
    let d_bode = col().w_full().min_w(0.0).gap(10.0).child(bode_ctrl).child(bode);

    // 2. EyeDiagram + ConstellationPlot
    let snr_ctrl = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            text(if is_zh { "信道 SNR" } else { "Channel SNR" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .children([14.0_f64, 20.0, 26.0, 32.0].into_iter().map(|snr| {
            let active = (sig.rf_snr_db - snr).abs() < 0.5;
            Button::new(format!("{snr:.0} dB"))
                .size(ComponentSize::Small)
                .button_type(if active {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(move |st: &mut GalleryState| st.signal.rf_snr_db = snr)
                .build(cx)
        }))
        .child(
            text(if is_zh { "调制" } else { "Mod" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .children(ModulationScheme::ALL.into_iter().map(|sc| {
            Button::new(sc.label())
                .size(ComponentSize::Small)
                .button_type(if sig.rf_scheme == sc {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                })
                .on_press(move |st: &mut GalleryState| st.signal.rf_scheme = sc)
                .build(cx)
        }));

    let jitter = if sig.rf_snr_db < 18.0 { 0.085 } else { 0.032 };
    let eye_traces = synthesize_serdes_eye(64, 96, sig.rf_snr_db, jitter);
    let eye = EyeDiagram::new("rf-eye", eye_traces).height(220.0).build(cx);
    let const_plot = ConstellationPlot::new("rf-const")
        .scheme(sig.rf_scheme)
        .rf_params(sig.rf_snr_db, if sig.rf_snr_db < 18.0 { 5.0 } else { 1.8 })
        .size(220.0)
        .build(cx);

    let rf_grid = if theme.screens().width >= 960.0 {
        row()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_start()
            .child(col().grow(1.15).flex_basis(0.0).min_w(0.0).child(eye))
            .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).child(const_plot))
    } else {
        col().w_full().min_w(0.0).gap(12.0).child(eye).child(const_plot)
    };
    let d_rf = col().w_full().min_w(0.0).gap(10.0).child(snr_ctrl).child(rf_grid);

    let demos = vec![
        CodeBoxSpec::new(
            "bode-gm-pm-demo",
            if is_zh { "联动伯德图（GM / PM 稳定裕度）" } else { "Linked Bode Plot (GM / PM Margins)" },
            if is_zh {
                "幅频（dB）与相频（°）上下双子图对数横轴（10 Hz .. 100 kHz）联动悬停，自动检测并标绘增益裕度 GM 与相位裕度 PM 交点。"
            } else {
                "Linked Magnitude (dB) and Phase (°) Log10 subplots (10 Hz .. 100 kHz) with automatic Gain Margin (GM) and Phase Margin (PM) crossover detection."
            },
            r#"let pts = pid_loop_bode(14.0, 120.0, 950.0, 3200.0, 220);
BodePlot::new("bode", pts).heights(160.0, 150.0).build(cx)"#,
            d_bode,
        ),
        CodeBoxSpec::new(
            "rf-eye-constellation-demo",
            if is_zh { "高速眼图与 QAM 星座图" } else { "SerDes Eye Diagram & QAM Constellation" },
            if is_zh {
                "2-UI 叠加眼图（Eye Height / Eye Width / Jitter / Q 因子与合规六边形模板）及 QPSK / 16-QAM / 64-QAM 星座散点图（实时 EVM % 与 SNR dB）。"
            } else {
                "2-UI SerDes EyeDiagram (height/width/jitter/mask) paired with QPSK / 16-QAM / 64-QAM ConstellationPlot (live EVM % & SNR dB)."
            },
            r#"EyeDiagram::new("eye", traces).show_mask(true).build(cx);
ConstellationPlot::new("iq").scheme(ModulationScheme::Qam16).rf_params(24.0, 1.8).build(cx);"#,
            d_rf,
        ),
    ];

    let api = vec![
        ApiRow::new("BodePlot / compute_bode_margins", if is_zh { "自动计算 GM(dB) 与 PM(°)" } else { "Auto GM/PM computation" }, "Widget / fn", "-"),
        ApiRow::new("EyeDiagram / compute_eye_metrics", if is_zh { "眼高 / 眼宽 / 抖动 / Q 因子" } else { "Eye height/width/jitter" }, "Widget / fn", "show_mask=true"),
        ApiRow::new("ConstellationPlot / ModulationScheme", if is_zh { "QPSK / 16-QAM / 64-QAM 散点与 EVM" } else { "QPSK/16-QAM/64-QAM EVM" }, "Widget / enum", "Qam16"),
    ];
    let tokens = vec![
        TokenRow::new("PlotVisualPreset", if is_zh { "InstrumentDark / AntStandard 配色" } else { "Instrument / Ant presets" }, "enum", "InstrumentDark"),
        TokenRow::new("ensure_signal_aa_contrast", if is_zh { "裕度与遥测标签 AA >= 4.5:1 对比度" } else { "WCAG AA margin tags" }, "fn", "4.5"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
