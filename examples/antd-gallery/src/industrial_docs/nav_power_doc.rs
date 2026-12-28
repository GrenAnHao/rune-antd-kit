//! Documentation page for **CompassHeading, AttitudeIndicator, Synchroscope & AnalogMultimeter**
//! (`ind-compass-power`).

use antd_rune::industrial::{
    AnalogMultimeter, AttitudeIndicator, CompassHeading, Synchroscope,
};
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
                    .w(96.0)
                    .shrink_by(0.0)
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
            )
            .child(el().grow(1.0).min_w(140.0).child(slider))
            .child(
                text(val_txt)
                    .w(56.0)
                    .shrink_by(0.0)
                    .font(theme.font_tabular(11.5).lh(15.0))
                    .color(theme.color_text),
            )
    };

    let nav_row = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .child(el().grow(1.0).min_w(240.0).child(ctrl_row(
                    if is_zh { "航向 HDG" } else { "Heading" }.into(),
                    format!("{:03.0}°", ind.compass_hdg),
                    Slider::new("doc-hdg-slider", ind.compass_hdg as f32)
                        .range(0.0, 360.0)
                        .step(1.0)
                        .on_change(|st: &mut GalleryState, v, _| {
                            st.industrial.compass_hdg = f64::from(v);
                        })
                        .build(cx),
                )))
                .child(el().grow(1.0).min_w(240.0).child(ctrl_row(
                    if is_zh { "俯仰 Pitch" } else { "Pitch" }.into(),
                    format!("{:+.0}°", ind.adi_pitch),
                    Slider::new("doc-pitch-slider", ind.adi_pitch as f32)
                        .range(-40.0, 40.0)
                        .step(1.0)
                        .on_change(|st: &mut GalleryState, v, _| {
                            st.industrial.adi_pitch = f64::from(v);
                        })
                        .build(cx),
                )))
                .child(el().grow(1.0).min_w(240.0).child(ctrl_row(
                    if is_zh { "横滚 Roll" } else { "Roll" }.into(),
                    format!("{:+.0}°", ind.adi_roll),
                    Slider::new("doc-roll-slider", ind.adi_roll as f32)
                        .range(-60.0, 60.0)
                        .step(1.0)
                        .on_change(|st: &mut GalleryState, v, _| {
                            st.industrial.adi_roll = f64::from(v);
                        })
                        .build(cx),
                ))),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(16.0)
                .items_start()
                .child(
                    CompassHeading::new("doc-compass", ind.compass_hdg)
                        .heading_bug(ind.compass_bug)
                        .label(if is_zh { "磁罗盘航向仪（可拖目标游标）" } else { "CompassHeading" })
                        .on_bug_change::<GalleryState>(|st, b, _| st.industrial.compass_bug = b)
                        .build(cx),
                )
                .child(
                    AttitudeIndicator::new("doc-adi-1", ind.adi_pitch, ind.adi_roll)
                        .label(if is_zh { "人工地平仪 ADI" } else { "AttitudeIndicator" })
                        .build(cx),
                )
                .child(
                    AttitudeIndicator::new("doc-adi-level", 0.0, 0.0)
                        .label(if is_zh { "水平配平态" } else { "Level Attitude" })
                        .build(cx),
                ),
        );

    let power_row = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(
                    Button::new(if ind.sync_sim_active {
                        if is_zh { "暂停同步表旋转 (0 FPS)" } else { "Pause Sync Sim (0 FPS)" }
                    } else if is_zh {
                        "启用同步旋转仿真"
                    } else {
                        "Start Sync Sim"
                    })
                    .key("doc-sync-sim-btn")
                    .size(ComponentSize::Small)
                    .on_press_tx(|st: &mut GalleryState, tx| {
                        st.industrial.sync_sim_active = !st.industrial.sync_sim_active;
                        st.industrial.sync_last_tick = None;
                        if st.industrial.sync_sim_active {
                            tx.wake_after(std::time::Duration::from_millis(60));
                        }
                    })
                    .build(cx),
                )
                .child(el().grow(1.0).min_w(220.0).child(ctrl_row(
                    if is_zh { "相位角" } else { "Phase" }.into(),
                    format!("{:+.0}°", ind.sync_phase_deg),
                    Slider::new("doc-sync-slider", ind.sync_phase_deg as f32)
                        .range(-180.0, 180.0)
                        .step(1.0)
                        .on_change(|st: &mut GalleryState, v, _| {
                            st.industrial.sync_phase_deg = f64::from(v);
                        })
                        .build(cx),
                )))
                .child(el().grow(1.0).min_w(220.0).child(ctrl_row(
                    if is_zh { "测量值" } else { "Meter Val" }.into(),
                    format!("{:.1}", ind.mm_value),
                    Slider::new("doc-mm-slider", ind.mm_value as f32)
                        .range(0.0, 250.0)
                        .step(0.5)
                        .on_change(|st: &mut GalleryState, v, _| {
                            st.industrial.mm_value = f64::from(v);
                        })
                        .build(cx),
                ))),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(16.0)
                .items_start()
                .child(
                    Synchroscope::new("doc-sync-1", ind.sync_phase_deg)
                        .freq_delta_hz(0.08)
                        .volt_delta_v(1.2)
                        .label(if is_zh { "发电机同步指示表" } else { "Synchroscope" })
                        .build(cx),
                )
                .child(
                    Synchroscope::new("doc-sync-ok", 2.0)
                        .freq_delta_hz(0.00)
                        .volt_delta_v(0.2)
                        .label(if is_zh { "允许并网窗口" } else { "In-Sync Window" })
                        .build(cx),
                )
                .child(
                    AnalogMultimeter::new("doc-mm-1", ind.mm_value)
                        .selected_range(ind.mm_range_idx)
                        .label(if is_zh { "指针式万用表（可旋量程）" } else { "AnalogMultimeter" })
                        .on_range_change::<GalleryState>(|st, idx, _| st.industrial.mm_range_idx = idx)
                        .build(cx),
                ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "ind-compass-adi-demo",
            if is_zh { "罗盘航向仪与人工地平仪" } else { "CompassHeading & AttitudeIndicator" },
            if is_zh {
                "拖动滑块实时旋转航向、俯仰与横滚；直接拖动罗盘表盘或按左右方向键调整洋红目标航向游标（Heading Bug）。"
            } else {
                "Drive heading, pitch, and roll live with sliders; drag the compass dial or press Left/Right arrows to adjust the heading bug."
            },
            "CompassHeading::new(\"hdg\", 42.0).heading_bug(90.0).build(cx)",
            nav_row,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ind-sync-multimeter-demo",
            if is_zh { "同步指示表与指针万用表" } else { "Synchroscope & AnalogMultimeter" },
            if is_zh {
                "同步表清晰标注 SLOW ← 12点同步窗 → FAST（默认静止 0 FPS）；通过滑块调节相位角与测量值，旋转底部量程旋钮切换 V/A/Ω 刻度。"
            } else {
                "Synchroscope marks SLOW ← 12-o'clock window → FAST (static 0 FPS default); tune phase and meter input live and rotate the range knob."
            },
            "AnalogMultimeter::new(\"mm\", 12.4).selected_range(0).build(cx)",
            power_row,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("CompassHeading", "heading_deg, heading_bug, on_bug_change", "f64", "0..360°"),
        ApiRow::new("AttitudeIndicator", "pitch_deg (-45..45), roll_deg (-90..90)", "f64", "0°, 0°"),
        ApiRow::new("Synchroscope", "phase_deg, sync_window_deg, freq_delta_hz, volt_delta_v", "f64", "±10°"),
        ApiRow::new("AnalogMultimeter", "value, ranges, selected_range, on_range_change", "Vec<MultimeterRange>", "DC 20V"),
    ];
    let tokens = vec![
        TokenRow::new("circular_arc", "Prewarmed 4× RGSS outer bezel & sync band shader", "ShaderSpec", "builtin"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
