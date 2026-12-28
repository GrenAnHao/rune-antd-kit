//! Documentation page for **BargraphMeter & ThermometerGauge** (`ind-bargraph-thermometer`).

use antd_rune::industrial::{BargraphMeter, BargraphOrientation, ThermometerGauge};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ind = &s.industrial;

    let ctrl_row = |lbl: String, val_txt: String, slider: El| {
        row()
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .center_y()
            .flex_wrap()
            .child(
                text(lbl)
                    .w(112.0)
                    .shrink_by(0.0)
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
            )
            .child(el().grow(1.0).min_w(160.0).child(slider))
            .child(
                text(val_txt)
                    .w(68.0)
                    .shrink_by(0.0)
                    .font(theme.font_tabular(11.5).lh(15.0))
                    .color(theme.color_text),
            )
    };

    let bars = col()
        .w_full()
        .gap(14.0)
        .child(ctrl_row(
            if is_zh { "实时信号输入" } else { "Signal Input" }.into(),
            format!("{:.1} dB", ind.bargraph_val),
            Slider::new("doc-bg-slider", ind.bargraph_val as f32)
                .range(0.0, 100.0)
                .step(0.5)
                .on_change(|st: &mut GalleryState, v, _| {
                    st.industrial.bargraph_val = f64::from(v);
                })
                .build(cx),
        ))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(16.0)
                .items_end()
                .child(
                    BargraphMeter::new("doc-bg-v1", ind.bargraph_val)
                        .range(0.0, 100.0)
                        .segments(20)
                        .warn_at(65.0)
                        .alarm_at(85.0)
                        .label(if is_zh { "垂直光柱（峰值保持）" } else { "Vertical Peak-Hold" })
                        .unit("dB")
                        .build(cx),
                )
                .child(
                    BargraphMeter::new("doc-bg-v2", 91.5)
                        .range(0.0, 100.0)
                        .segments(20)
                        .peak_hold(96.0)
                        .warn_at(65.0)
                        .alarm_at(85.0)
                        .label(if is_zh { "超限告警段" } else { "Alarm Zone" })
                        .unit("%")
                        .build(cx),
                )
                .child(
                    BargraphMeter::new("doc-bg-h", ind.bargraph_val)
                        .orientation(BargraphOrientation::Horizontal)
                        .size(34.0, 220.0)
                        .segments(24)
                        .auto_peak_hold(true)
                        .label(if is_zh { "水平 LED 光柱" } else { "Horizontal Bargraph" })
                        .unit("kW")
                        .build(cx),
                ),
        );

    let thermos = col()
        .w_full()
        .gap(14.0)
        .child(ctrl_row(
            if is_zh { "温度设定输入" } else { "Temp Input" }.into(),
            format!("{:.1} °C", ind.thermo_temp_c),
            Slider::new("doc-th-slider", ind.thermo_temp_c as f32)
                .range(-20.0, 120.0)
                .step(0.5)
                .on_change(|st: &mut GalleryState, v, _| {
                    st.industrial.thermo_temp_c = f64::from(v);
                })
                .build(cx),
        ))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(16.0)
                .items_end()
                .child(
                    ThermometerGauge::new("doc-th-norm", ind.thermo_temp_c)
                        .range_celsius(-20.0, 120.0)
                        .alarm_low(0.0)
                        .alarm_high(95.0)
                        .label(if is_zh { "冷却回水温度" } else { "Coolant Temp" })
                        .build(cx),
                )
                .child(
                    ThermometerGauge::new("doc-th-hi", 104.2)
                        .range_celsius(-20.0, 120.0)
                        .alarm_low(0.0)
                        .alarm_high(95.0)
                        .label(if is_zh { "高温报警态" } else { "High Alarm" })
                        .build(cx),
                )
                .child(
                    ThermometerGauge::new("doc-th-lo", -8.5)
                        .range_celsius(-20.0, 120.0)
                        .alarm_low(0.0)
                        .alarm_high(95.0)
                        .label(if is_zh { "低温防冻态" } else { "Freeze Alert" })
                        .build(cx),
                ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "ind-bargraph-demo",
            if is_zh { "分段式 LED 光柱仪表（Peak-Hold）" } else { "BargraphMeter" },
            if is_zh {
                "拖动滑块实时驱动垂直/水平 LED 光柱；自动峰值保持记录最大值，点击 CLR 清零峰值。"
            } else {
                "Drag the slider to drive vertical/horizontal LED bargraphs; peak-hold tracks maxima with CLR reset."
            },
            "BargraphMeter::new(\"bg\", 74.0).segments(20).warn_at(65.0).alarm_at(85.0).build(cx)",
            bars,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ind-thermometer-demo",
            if is_zh { "玻璃球泡双刻度温度计（°C / °F）" } else { "ThermometerGauge" },
            if is_zh {
                "拖动温度滑块体验防冻低报/正常/高温报警变色；内置 °C / °F 双刻度尺、液柱高光弯月面与三角报警标记。"
            } else {
                "Sweep the slider across freeze/normal/high-alarm thresholds with dual °C / °F scales and meniscus highlight."
            },
            "ThermometerGauge::new(\"th\", 64.5).alarm_low(0.0).alarm_high(95.0).build(cx)",
            thermos,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("BargraphMeter", "orientation, segments, peak_hold, auto_peak_hold, warn_at, alarm_at", "f64", "20 seg"),
        ApiRow::new("ThermometerGauge", "range_celsius, alarm_low, alarm_high, liquid_color", "f64", "-20..120°C"),
    ];
    let tokens = vec![
        TokenRow::new("success/warning/error.base", "Segmented LED & alarm flag hues", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
