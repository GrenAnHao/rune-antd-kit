//! Dedicated documentation page showcasing all 7 real physical-travel industrial switches
//! (`ind-mechanical-switches`) with live travel percentage / angle telemetry.

use antd_rune::industrial::{
    CircuitBreaker, EStopButton, FaderOrientation, KeyPosition, KeySwitch, KnifeSwitch,
    LinearFader, SafetySwitch, SelectorSwitch, ThrottleLever, ToggleMode, ToggleSwitch,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ind = &s.industrial;

    let telemetry_line = |txt: String| {
        text(txt)
            .font(theme.font_tabular(11.5).lh(16.0))
            .color(theme.color_text_secondary)
    };

    // Demo 1: SafetySwitch & EStopButton continuous physical travel
    let d1 = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(16.0)
                .items_start()
                .child(
                    SafetySwitch::new("msw-safety")
                        .label(if is_zh { "安全防护盖开关" } else { "Guarded Interlock" })
                        .show_telemetry(true)
                        .on_travel::<GalleryState>(|st, ct, rt, _| {
                            st.industrial.sw_cover_pct = ct * 100.0;
                            st.industrial.sw_rocker_pct = rt * 100.0;
                        })
                        .build(cx),
                )
                .child(
                    EStopButton::new("msw-estop")
                        .size(116.0)
                        .label(if is_zh { "蘑菇头急停" } else { "Twist E-Stop" })
                        .show_telemetry(true)
                        .on_travel::<GalleryState>(|st, pt, deg, _| {
                            st.industrial.estop_press_pct = pt * 100.0;
                            st.industrial.estop_twist_deg = deg;
                        })
                        .build(cx),
                ),
        )
        .child(telemetry_line(if is_zh {
            format!(
                "实时遥测 · 防护盖 {:3.0}% · 拨杆 {:3.0}% · 急停下压 {:3.0}% · 拧动 {:2.0}° / 60°",
                ind.sw_cover_pct, ind.sw_rocker_pct, ind.estop_press_pct, ind.estop_twist_deg
            )
        } else {
            format!(
                "Live Travel · Cover {:3.0}% · Rocker {:3.0}% · E-Stop Sink {:3.0}% · Twist {:2.0}° / 60°",
                ind.sw_cover_pct, ind.sw_rocker_pct, ind.estop_press_pct, ind.estop_twist_deg
            )
        }));

    // Demo 2: CircuitBreaker, KnifeSwitch (TRIP interlock + LOTO), ToggleSwitch (2/3-pos)
    let d2 = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(14.0)
                .items_start()
                .child(
                    CircuitBreaker::new("msw-breaker")
                        .state(ind.breaker_state)
                        .loto_locked(ind.breaker_loto)
                        .rated_amps(400)
                        .label(if is_zh { "主断路器 QF-01" } else { "Main Breaker QF-01" })
                        .show_telemetry(true)
                        .on_change::<GalleryState>(|st, next, _| st.industrial.breaker_state = next)
                        .on_loto_change::<GalleryState>(|st, locked, _| st.industrial.breaker_loto = locked)
                        .on_travel::<GalleryState>(|st, t, _| st.industrial.breaker_travel = t)
                        .build(cx),
                )
                .child(
                    KnifeSwitch::new("msw-knife")
                        .state(ind.knife_state)
                        .rated_amps(160)
                        .label(if is_zh { "隔离开关 QS-02" } else { "Knife Switch QS-02" })
                        .show_telemetry(true)
                        .on_change::<GalleryState>(|st, next, _| st.industrial.knife_state = next)
                        .build(cx),
                )
                .child(
                    ToggleSwitch::new("msw-tog-2")
                        .mode(ToggleMode::TwoPosition)
                        .position(ind.toggle_2pos)
                        .label(if is_zh { "2位金属拨杆" } else { "2-Pos Toggle" })
                        .show_telemetry(true)
                        .on_change::<GalleryState>(|st, p, _| st.industrial.toggle_2pos = p)
                        .build(cx),
                )
                .child(
                    ToggleSwitch::new("msw-tog-3")
                        .mode(ToggleMode::ThreePosition)
                        .position(ind.toggle_3pos)
                        .label(if is_zh { "3位 HAND/OFF/AUTO" } else { "3-Pos HOA Toggle" })
                        .show_telemetry(true)
                        .on_change::<GalleryState>(|st, p, _| st.industrial.toggle_3pos = p)
                        .on_travel::<GalleryState>(|st, a, _| st.industrial.toggle_angle_deg = a)
                        .build(cx),
                ),
        )
        .child(telemetry_line(if is_zh {
            format!(
                "实时遥测 · 断路器行程 {:3.0}% · 3位拨杆倾角 {:+.0}°",
                ind.breaker_travel * 100.0,
                ind.toggle_angle_deg
            )
        } else {
            format!(
                "Live Travel · Breaker {:3.0}% · 3-Pos Lever {:+.0}°",
                ind.breaker_travel * 100.0,
                ind.toggle_angle_deg
            )
        }));

    // Demo 3: SelectorSwitch, LinearFader / ThrottleLever (Shift fine-tune), KeySwitch (Removable + Momentary)
    let d3 = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(14.0)
                .items_start()
                .child(
                    SelectorSwitch::new("msw-selector")
                        .selected(ind.selector_idx)
                        .label(if is_zh { "凸轮选择开关" } else { "Cam Selector" })
                        .show_telemetry(true)
                        .on_change::<GalleryState>(|st, i, _| st.industrial.selector_idx = i)
                        .on_travel::<GalleryState>(|st, a, _| st.industrial.selector_angle_deg = a)
                        .build(cx),
                )
                .child(
                    ThrottleLever::new("msw-fader-v")
                        .value(ind.fader_vert)
                        .setpoint(72.0)
                        .orientation(FaderOrientation::Vertical)
                        .label(if is_zh { "节流推子 (Shift精调)" } else { "Throttle (Shift Fine)" })
                        .unit("%")
                        .on_change::<GalleryState>(|st, v, _| st.industrial.fader_vert = v)
                        .build(cx),
                )
                .child(
                    col()
                        .gap(12.0)
                        .child(
                            LinearFader::new("msw-fader-h")
                                .value(ind.fader_horiz)
                                .setpoint(65.0)
                                .orientation(FaderOrientation::Horizontal)
                                .length(196.0)
                                .label(if is_zh { "水平工业推子" } else { "Horizontal Fader" })
                                .unit("Hz")
                                .on_change::<GalleryState>(|st, v, _| st.industrial.fader_horiz = v)
                                .build(cx),
                        )
                        .child(
                            row()
                                .gap(12.0)
                                .flex_wrap()
                                .child(
                                    KeySwitch::new("msw-key-latched")
                                        .selected(ind.key_idx)
                                        .key_inserted(ind.key_inserted)
                                        .label(if is_zh { "钥匙开关（可拔出）" } else { "Key Switch" })
                                        .show_telemetry(true)
                                        .on_change::<GalleryState>(|st, i, _| st.industrial.key_idx = i)
                                        .on_key_inserted_change::<GalleryState>(|st, ins, _| st.industrial.key_inserted = ins)
                                        .on_travel::<GalleryState>(|st, a, _| st.industrial.key_angle_deg = a)
                                        .build(cx),
                                )
                                .child(
                                    KeySwitch::new("msw-key-mom")
                                        .positions(vec![
                                            KeyPosition::new(if is_zh { "关" } else { "OFF" }, 0.0, false),
                                            KeyPosition::new("RUN", 45.0, false),
                                            KeyPosition::new("TEST", 90.0, true),
                                        ])
                                        .momentary_last(true)
                                        .selected(ind.key_mom_idx)
                                        .label(if is_zh { "瞬时回弹钥匙" } else { "Spring-Return Key" })
                                        .show_telemetry(true)
                                        .on_change::<GalleryState>(|st, i, _| {
                                            if i == 2 {
                                                st.industrial.key_mom_pulses += 1;
                                            }
                                            st.industrial.key_mom_idx = i;
                                        })
                                        .build(cx),
                                ),
                        ),
                ),
        )
        .child(telemetry_line(if is_zh {
            format!(
                "实时遥测 · 选择开关 {:+.0}° · 钥匙角 {:.0}° · 瞬时测试脉冲 {} 次",
                ind.selector_angle_deg, ind.key_angle_deg, ind.key_mom_pulses
            )
        } else {
            format!(
                "Live Travel · Selector {:+.0}° · Key {:.0}° · Momentary Pulses {}",
                ind.selector_angle_deg, ind.key_angle_deg, ind.key_mom_pulses
            )
        }));

    let demos = vec![
        CodeBoxSpec::new(
            "ind-sw-safety-estop",
            if is_zh { "防护盖联锁与旋转复位急停" } else { "SafetySwitch & EStopButton" },
            if is_zh {
                "防护盖支持连续向上掀开 0..100%（≥65% 棘爪锁定，<65% 啪嗒回弹）；急停按下压缩阴影锁死为「已急停」，需连续拧动 ≥55° 才能解锁弹出。"
            } else {
                "Drag guard cover >=65% to latch open (<65% snaps closed); press E-Stop to sink and latch, then twist >=55° to reset (<55% springs back)."
            },
            "SafetySwitch::new(\"sw\").show_telemetry(true).on_travel(fn).build(cx)",
            d1,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ind-sw-breaker-toggle",
            if is_zh { "断路器 / 闸刀开关与金属拨杆开关" } else { "CircuitBreaker, KnifeSwitch & ToggleSwitch" },
            if is_zh {
                "跳闸（TRIP 0.5）状态下禁止直接向上合闸，必须先拉回分闸（OFF 0.0）复位；开启 LOTO 挂牌上锁后完全禁止拖动。"
            } else {
                "TRIP (0.5) blocks direct push to ON — pull down to OFF to reset. LOTO padlock completely inhibits actuation."
            },
            "CircuitBreaker::new(\"qf1\").state(BreakerState::Trip).show_telemetry(true).build(cx)",
            d2,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ind-sw-selector-fader-key",
            if is_zh { "凸轮选择开关、工业推子与钥匙开关" } else { "SelectorSwitch, LinearFader & KeySwitch" },
            if is_zh {
                "支持围绕圆盘旋转跨档位棘爪；推子按住 Shift 拖动进入 0.15× 精调；钥匙拔出后锁死禁转，末尾档位支持瞬时弹簧回弹。"
            } else {
                "Rotary cam detents, Shift+Drag 0.15x fine-tuning linear faders, removable key lockout, and momentary spring-return."
            },
            "ThrottleLever::new(\"th\").setpoint(72.0).on_change(fn).build(cx)",
            d3,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("SafetySwitch", "cover >= 0.65 latch, rocker >= 0.5 toggle, Escape rollback", "on_travel", "Locked"),
        ApiRow::new("EStopButton", "sink travel + 0..60° twist (>= 55° reset)", "on_travel", "false"),
        ApiRow::new("CircuitBreaker / KnifeSwitch", "OFF(0.0)/TRIP(0.5)/ON(1.0) + LOTO", "BreakerState", "Off"),
        ApiRow::new("ToggleSwitch", "TwoPosition / ThreePosition (-35°/0°/+35°)", "TogglePosition", "Center"),
        ApiRow::new("SelectorSwitch", "Multi-position rotary cam detents", "selected: usize", "0"),
        ApiRow::new("LinearFader / ThrottleLever", "Vertical/Horizontal + Shift fine-tune", "f64", "45.0"),
        ApiRow::new("KeySwitch", "Removable key + momentary_last spring-return", "Vec<KeyPosition>", "0°/45°/90°"),
    ];
    let tokens = vec![
        TokenRow::new("success/warning/error.base", "Energized, TRIP, LOTO, alarm strips", "Color", "theme"),
        TokenRow::new("recessed_surface", "Bezel cavity & telemetry pill backgrounds", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
