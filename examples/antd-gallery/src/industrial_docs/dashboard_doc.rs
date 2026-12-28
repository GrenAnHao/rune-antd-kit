//! Flagship integrated **Industrial SCADA Monitoring Console** (`ind-scada-dashboard`)
//! uniting `AlarmBanner`, `StatusLamp`, `DigitalReadout`, `RealtimeTrend`, `PIDFaceplate`,
//! connected P&ID process chain (`PumpMotor -> PipeFlow -> ValveActuator -> PipeFlow -> TankGauge`),
//! `DialGauge`/`RadialGauge`, physical-travel switches, `EStopButton`, and PLC `BitRegister`,
//! with strict `0 FPS` idle by default and right-side `BackTop` safety padding.

use antd_rune::industrial::{
    AlarmBanner, BitAccess, BitRegister, BitWidth, CircuitBreaker, DialGauge, DigitalReadout,
    EStopButton, GaugeBand, KeySwitch, LampShape, LampState, LevelFillStyle, LevelThresholds,
    LinearFader, PIDFaceplate, PipeFlow, PipeGeometry, PumpMotor, PumpState, RadialGauge,
    ReadoutDisplayMode, RealtimeTrend, RotaryKnob, SafetySwitch, SafetySwitchState, SelectorSwitch,
    StatusLamp, TankGauge, ToggleMode, ToggleSwitch, TrendAlarmBand, TrendChannel, TrendWindow,
    ValveActuator, ValveState,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, el, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page_with_toc};
use crate::state::GalleryState;

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let board = build_scada_dashboard(s, cx, is_zh);

    let demos = vec![
        CodeBoxSpec::new(
            "ind-scada-flagship",
            if is_zh {
                "产线 SCADA 综合监控控制台"
            } else {
                "Integrated SCADA Control Console"
            },
            if is_zh {
                "一站式融合 PIDFaceplate 闭环控制面板、P&ID 管路工艺链（泵 → 管道 → 调节阀 → 储罐）、真实连续物理行程开关阵列、趋势图、表盘与 PLC 寄存器；默认打开处于严格 0-FPS 静止待机。"
            } else {
                "Unites PIDFaceplate, connected P&ID mimic chain (Pump -> Pipe -> Valve -> Tank), continuous physical-travel switch deck, RealtimeTrend, gauges, E-Stop, and PLC BitRegister — strictly 0-FPS idle by default."
            },
            r#"let scada = col().gap(12.0)
    .child(status_and_alarms)
    .child(trend_and_pid_row) // RealtimeTrend + PIDFaceplate
    .child(pid_mimic_chain)   // PumpMotor -> PipeFlow -> ValveActuator -> TankGauge
    .child(physical_switches_and_estop)
    .child(plc_registers);"#,
            board,
        )
        .full_width(true)
        .compact(true),
    ];

    let api = vec![
        ApiRow::new("PIDFaceplate", "ISA-101 PV/SP/MV loop faceplate + step sim", "paused", "mode, kp/ki/kd"),
        ApiRow::new("P&ID Mimics", "PumpMotor + PipeFlow + ValveActuator chain", "0 FPS", "direction, flow_phase"),
        ApiRow::new("Physical Switches", "SafetySwitch, EStop, Breaker, Toggle, Selector, Fader, Key", "travel", "on_travel, Escape"),
        ApiRow::new("RealtimeTrend / Gauges", "Ring trend, DialGauge, TankGauge, BitRegister", "Frozen", "0 FPS idle"),
    ];
    let tokens = vec![
        TokenRow::new("colorBgElevated", "Opaque pre-composited instrument cards", "Color", "theme"),
        TokenRow::new("primary.text / link.base", "WCAG AA >= 4.5:1 readout & tag contrast", "Color", "theme"),
        TokenRow::new("success / warning / error", "Semantic band & alarm status colors", "Ramp", "theme"),
    ];

    let page = render_doc_page_with_toc(meta, s, cx, false, demos, api, tokens, false);
    if s.isolate_demo.is_none() {
        let theme = cx.theme();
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

fn build_scada_dashboard(s: &GalleryState, cx: &UiCtx, is_zh: bool) -> El {
    let theme = cx.theme();
    let ind = &s.industrial;
    let wide = theme.screens().width >= 1040.0;

    // 1. Top Status Lamp Strip
    let pump_lamp_state = if ind.estop_latched {
        LampState::Fault
    } else if ind.pump_safety == SafetySwitchState::Engaged && ind.mimic_pump_running {
        LampState::Running
    } else if ind.pump_safety == SafetySwitchState::Armed {
        LampState::Warning
    } else {
        LampState::Standby
    };

    let status_bar = row()
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(8.0)
        .gap(16.0)
        .flex_wrap()
        .center_y()
        .justify_between()
        .radius(theme.border_radius_lg)
        .fill(if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        })
        .border(1.0, theme.color_border_secondary)
        .child(
            row()
                .gap(16.0)
                .flex_wrap()
                .center_y()
                .child(
                    StatusLamp::new(
                        "scada-lp-line",
                        if ind.estop_latched {
                            LampState::Fault
                        } else {
                            LampState::Running
                        },
                    )
                    .label(if is_zh { "主产线 L1" } else { "Line L1" })
                    .sub_label(if ind.estop_latched {
                        if is_zh { "急停中断" } else { "TRIPPED" }
                    } else if is_zh {
                        "自动运行"
                    } else {
                        "AUTO"
                    })
                    .build(cx),
                )
                .child(
                    StatusLamp::new("scada-lp-pump", pump_lamp_state)
                        .label(if is_zh { "循环泵 P-01" } else { "Pump P-01" })
                        .build(cx),
                )
                .child(
                    StatusLamp::new(
                        "scada-lp-valve",
                        if ind.valve_opening >= 88.0 {
                            LampState::Warning
                        } else if ind.estop_latched {
                            LampState::Offline
                        } else {
                            LampState::Standby
                        },
                    )
                    .label(if is_zh { "调节阀 V-12" } else { "Valve V-12" })
                    .build(cx),
                )
                .child(
                    StatusLamp::new("scada-lp-plc", LampState::Running)
                        .shape(LampShape::Square)
                        .label("PLC-S7-1500")
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    Button::new(if ind.mimic_sim_active {
                        if is_zh { "暂停管路仿真 (0 FPS)" } else { "Pause Mimic (0 FPS)" }
                    } else if is_zh {
                        "启动管路仿真"
                    } else {
                        "Run Mimic Sim"
                    })
                    .key("scada-mimic-sim-btn")
                    .size(ComponentSize::Small)
                    .on_press_tx(|st: &mut GalleryState, tx| {
                        st.industrial.mimic_sim_active = !st.industrial.mimic_sim_active;
                        st.industrial.mimic_last_tick = None;
                        if st.industrial.mimic_sim_active {
                            tx.wake_after(std::time::Duration::from_millis(50));
                        }
                    })
                    .build(cx),
                )
                .child(
                    Button::new("Oscilloscope")
                        .size(ComponentSize::Small)
                        .link_btn()
                        .on_press(|st: &mut GalleryState| st.open_doc("signal-oscilloscope"))
                        .build(cx),
                ),
        );

    // 2. Active AlarmBanner
    let localized_alarms: Vec<antd_rune::industrial::AlarmEntry> = ind
        .alarms
        .iter()
        .cloned()
        .map(|mut a| {
            if is_zh {
                a.message = match a.id.as_str() {
                    "alm-1" => format!("核心温度接近高报阈值 ({:.1} °C)", ind.current_temp),
                    "alm-2" => "自动批次转料周期已就绪，等待确认".into(),
                    "alm-estop" => "急停已锁存 — DO 输出线圈已互锁关闭".into(),
                    _ => a.message,
                };
            }
            a
        })
        .collect();
    let alarms = AlarmBanner::new("scada-alarms", localized_alarms)
        .silenced(ind.alarms_silenced)
        .on_ack::<GalleryState>(|st, id, _| st.industrial.ack_alarm(id))
        .on_ack_all::<GalleryState>(|st, _| st.industrial.ack_all_alarms())
        .on_silence::<GalleryState>(|st, sil, _| st.industrial.alarms_silenced = sil)
        .on_clear::<GalleryState>(|st, _| st.industrial.clear_acked_alarms())
        .build(cx);

    // 3. Top DigitalReadout KPI strip
    let readouts = row()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .flex_wrap()
        .child(
            el().grow(1.0).min_w(168.0).child(
                DigitalReadout::new("scada-dr-temp", ind.current_temp)
                    .tag("TIC-101")
                    .label(if is_zh { "反应釜温度" } else { "Reactor Temp" })
                    .unit("°C")
                    .digits(5)
                    .decimals(1)
                    .digit_height(28.0)
                    .thresholds(LevelThresholds::new(60.0, 85.0, 125.0, 140.0))
                    .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(168.0).child(
                DigitalReadout::new("scada-dr-pres", ind.current_pressure)
                    .tag("PIC-102")
                    .label(if is_zh { "釜内压力" } else { "Vessel Pressure" })
                    .unit("bar")
                    .digits(4)
                    .decimals(2)
                    .digit_height(28.0)
                    .accent_color(Color::srgb(0x40A9FF))
                    .thresholds(LevelThresholds::new(1.0, 2.0, 5.5, 6.8))
                    .build(cx),
            ),
        )
        .child(
            el().grow(1.0).min_w(168.0).child(
                DigitalReadout::new("scada-dr-flow", ind.current_flow)
                    .tag("FIC-103")
                    .label(if is_zh { "进料流量" } else { "Feed Flow" })
                    .unit("m³/h")
                    .mode(ReadoutDisplayMode::Tabular)
                    .decimals(1)
                    .digit_height(28.0)
                    .accent_color(theme.primary.base)
                    .thresholds(LevelThresholds::new(5.0, 18.0, 96.0, 112.0))
                    .build(cx),
            ),
        );

    // 4. RealtimeTrend + PIDFaceplate row
    let trend = RealtimeTrend::new(
        "scada-trend",
        vec![
            TrendChannel::ring("temp", if is_zh { "温度" } else { "Temp" }, Color::srgb(0xFA8C16), ind.temp_ring.clone())
                .unit("°C")
                .window_samples(ind.window_samples())
                .visible(ind.is_channel_visible("temp"))
                .latest_value(ind.current_temp),
            TrendChannel::ring("pres", if is_zh { "压力(×18)" } else { "Press(×18)" }, Color::srgb(0x1677FF), ind.pressure_ring.clone())
                .unit("u")
                .window_samples(ind.window_samples())
                .visible(ind.is_channel_visible("pres"))
                .latest_value(ind.current_pressure * 18.0),
            TrendChannel::ring("flow", if is_zh { "流量" } else { "Flow" }, Color::srgb(0x52C41A), ind.flow_ring.clone())
                .unit("m³/h")
                .window_samples(ind.window_samples())
                .visible(ind.is_channel_visible("flow"))
                .latest_value(ind.current_flow),
        ],
    )
    .title(if is_zh { "多通道工艺趋势" } else { "Process Trend" })
    .y_range(0.0, 160.0)
    .setpoint(ind.temp_setpoint)
    .alarm_band(TrendAlarmBand::new(132.0, 160.0, theme.error.base))
    .alarm_band(TrendAlarmBand::new(0.0, 20.0, theme.warning.base))
    .windows([
        TrendWindow::new("10s", "10s", 100),
        TrendWindow::new("30s", "30s", 220),
        TrendWindow::new("60s", "60s", 320),
    ])
    .active_window(ind.trend_window.clone())
    .frozen(!ind.trend_live)
    .height(252.0)
    .on_toggle_channel::<GalleryState>(|st, id, vis, _| st.industrial.toggle_channel(id, vis))
    .on_window_change::<GalleryState>(|st, wid, _| st.industrial.trend_window = wid.to_owned())
    .on_freeze_change::<GalleryState>(|st, frozen, tx| {
        st.industrial.trend_live = !frozen;
        st.industrial.trend_last_tick = None;
        if !frozen {
            tx.wake_after(std::time::Duration::from_millis(16));
        }
    })
    .build(cx);

    let pid_fp = PIDFaceplate::new("scada-pid")
        .tag("TIC-101")
        .label(if is_zh { "主釜温控回路" } else { "Main Temp PID" })
        .unit("°C")
        .range(0.0, 150.0)
        .state(ind.pid_state.clone())
        .on_change::<GalleryState>(|st, next, tx| {
            st.industrial.temp_setpoint = next.sp;
            st.industrial.current_temp = next.pv;
            let running = next.running;
            st.industrial.pid_state = next;
            st.industrial.pid_last_tick = None;
            if running {
                tx.wake_after(std::time::Duration::from_millis(120));
            }
        })
        .build(cx);

    let trend_row = if wide {
        row()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_stretch()
            .child(el().grow(1.0).min_w(0.0).child(trend))
            .child(pid_fp)
    } else {
        col()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .child(trend)
            .child(pid_fp)
    };

    // 5. Connected P&ID Process Mimic Chain (Pump -> Pipe -> Valve -> Pipe -> Tank + Gauges)
    let flowing = !ind.estop_latched && ind.mimic_pump_running && ind.valve_opening > 2.0;
    let mimic_chain = row()
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(6.0)
        .flex_wrap()
        .center_y()
        .radius(theme.border_radius_lg)
        .fill(if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        })
        .border(1.0, theme.color_border_secondary)
        .child(
            PumpMotor::new(
                "scada-pump-01",
                if ind.estop_latched {
                    PumpState::Fault
                } else if ind.mimic_pump_running {
                    PumpState::Running
                } else {
                    PumpState::Stopped
                },
            )
            .tag("P-01")
            .label(if is_zh { "循环泵" } else { "Circ Pump" })
            .rpm(ind.motor_rpm)
            .impeller_angle_deg(ind.mimic_impeller_deg)
            .on_toggle::<GalleryState>(|st, run, _| st.industrial.mimic_pump_running = run)
            .build(cx),
        )
        .child(
            PipeFlow::new("scada-pipe-1")
                .geometry(PipeGeometry::StraightHorizontal)
                .flowing(flowing)
                .flow_phase(ind.mimic_flow_phase)
                .size(64.0, 44.0)
                .build(cx),
        )
        .child(
            ValveActuator::new("scada-valve-12", ind.valve_opening)
                .tag("V-12")
                .label(if is_zh { "调节阀" } else { "Feed Valve" })
                .state(if ind.estop_latched {
                    ValveState::Fault
                } else if ind.valve_opening <= 2.0 {
                    ValveState::Closed
                } else {
                    ValveState::Modulating
                })
                .on_change::<GalleryState>(|st, pct, _| st.industrial.apply_valve_opening(pct))
                .build(cx),
        )
        .child(
            PipeFlow::new("scada-pipe-2")
                .geometry(PipeGeometry::StraightHorizontal)
                .flowing(flowing)
                .flow_phase(ind.mimic_flow_phase)
                .size(64.0, 44.0)
                .build(cx),
        )
        .child(
            TankGauge::new("scada-tank", ind.tank_level)
                .range(0.0, 100.0)
                .size(54.0, 132.0)
                .label(if is_zh { "原料储罐 TK-02" } else { "Feed Tank TK-02" })
                .unit("%")
                .fill_style(LevelFillStyle::Gradient)
                .thresholds(LevelThresholds::new(12.0, 25.0, 82.0, 92.0))
                .build(cx),
        )
        .child(
            DialGauge::new("scada-dial-pres", ind.current_pressure)
                .range(0.0, 8.0)
                .size(144.0)
                .sweep_270()
                .major_ticks(4)
                .minor_ticks(4)
                .decimals(2)
                .label(if is_zh { "管路压力" } else { "Line Pressure" })
                .unit("bar")
                .bands([
                    GaugeBand::new(0.0, 5.0, theme.success.base),
                    GaugeBand::new(5.0, 6.5, theme.warning.base),
                    GaugeBand::new(6.5, 8.0, theme.error.base),
                ])
                .build(cx),
        )
        .child(
            RadialGauge::new("scada-radial-rpm", ind.motor_rpm)
                .range(0.0, 2000.0)
                .size(144.0)
                .sweep_180()
                .major_ticks(4)
                .minor_ticks(2)
                .decimals(0)
                .label(if is_zh { "变频转速" } else { "Drive Speed" })
                .unit("RPM")
                .bands([
                    GaugeBand::new(0.0, 1400.0, theme.primary.base),
                    GaugeBand::new(1400.0, 1750.0, theme.warning.base),
                    GaugeBand::new(1750.0, 2000.0, theme.error.base),
                ])
                .build(cx),
        );

    // 6. Physical-Travel Switch Array + Knobs + E-Stop
    let switch_deck = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(10.0)
        .items_start()
        .child(
            CircuitBreaker::new("scada-breaker")
                .state(ind.breaker_state)
                .loto_locked(ind.breaker_loto)
                .rated_amps(400)
                .label(if is_zh { "主断路器" } else { "Main Breaker" })
                .on_change::<GalleryState>(|st, next, _| st.industrial.breaker_state = next)
                .on_loto_change::<GalleryState>(|st, l, _| st.industrial.breaker_loto = l)
                .build(cx),
        )
        .child(
            ToggleSwitch::new("scada-toggle")
                .mode(ToggleMode::ThreePosition)
                .position(ind.toggle_3pos)
                .label(if is_zh { "控制模式" } else { "Mode Lever" })
                .on_change::<GalleryState>(|st, p, _| st.industrial.toggle_3pos = p)
                .build(cx),
        )
        .child(
            SelectorSwitch::new("scada-selector")
                .selected(ind.selector_idx)
                .size(112.0)
                .label(if is_zh { "凸轮选择" } else { "Cam Selector" })
                .on_change::<GalleryState>(|st, i, _| st.industrial.selector_idx = i)
                .build(cx),
        )
        .child(
            LinearFader::new("scada-fader-valve")
                .value(ind.valve_opening)
                .setpoint(70.0)
                .length(138.0)
                .label(if is_zh { "阀门推子" } else { "Valve Fader" })
                .unit("%")
                .on_change::<GalleryState>(|st, v, _| st.industrial.apply_valve_opening(v))
                .build(cx),
        )
        .child(
            KeySwitch::new("scada-key")
                .selected(ind.key_idx)
                .key_inserted(ind.key_inserted)
                .label(if is_zh { "维护钥匙" } else { "Maint Key" })
                .on_change::<GalleryState>(|st, i, _| st.industrial.key_idx = i)
                .on_key_inserted_change::<GalleryState>(|st, ins, _| st.industrial.key_inserted = ins)
                .build(cx),
        )
        .child(
            RotaryKnob::new("scada-knob-sp")
                .value(ind.temp_setpoint)
                .default_value(120.0)
                .range(60.0, 150.0)
                .step(1.0)
                .size(82.0)
                .label(if is_zh { "温度设定" } else { "Temp SP" })
                .unit("°C")
                .decimals(0)
                .active_color(Color::srgb(0xFA8C16))
                .on_change::<GalleryState>(|st, v, _| {
                    st.industrial.temp_setpoint = v;
                    st.industrial.pid_state.sp = v;
                })
                .build(cx),
        )
        .child(
            SafetySwitch::new("scada-safety-pump")
                .state(ind.pump_safety)
                .disabled(ind.estop_latched)
                .label(if is_zh { "泵联锁使能" } else { "Pump Interlock" })
                .on_change::<GalleryState>(|st, next, _| {
                    st.industrial.pump_safety = next;
                    if next != SafetySwitchState::Engaged {
                        st.industrial.motor_rpm = 0.0;
                        st.industrial.current_flow = 0.0;
                    } else {
                        let open = st.industrial.valve_opening;
                        st.industrial.apply_valve_opening(open);
                    }
                })
                .build(cx),
        )
        .child(
            EStopButton::new("scada-estop")
                .latched(ind.estop_latched)
                .size(104.0)
                .label(if is_zh { "产线急停" } else { "Main E-Stop" })
                .on_trip::<GalleryState>(|st, _| st.industrial.trip_estop())
                .on_reset::<GalleryState>(|st, _| st.industrial.reset_estop())
                .build(cx),
        );

    // 7. PLC Digital IO BitRegister Matrix
    let do_labels = [
        "PMP", "VLV1", "VLV2", "HTR", "MIX", "FAN", "AUX1", "AUX2",
        "ALM", "BKR", "SYNC", "GATE", "LUB", "CLR", "RST", "SAFE",
    ];
    let do_reg = BitRegister::new("scada-reg-do", BitWidth::Bits16)
        .value(ind.do_register)
        .access(BitAccess::ReadWrite)
        .locked(ind.estop_latched)
        .label(if is_zh { "PLC DO 输出线圈矩阵" } else { "PLC DO Coil Register" })
        .bit_labels(do_labels)
        .on_toggle::<GalleryState>(|st, _, _, next, _| st.industrial.do_register = next)
        .build(cx);

    let di_reg = BitRegister::new("scada-reg-di", BitWidth::Bits8)
        .value(if ind.estop_latched {
            ind.di_register | 0x80
        } else {
            ind.di_register & !0x80
        })
        .access(BitAccess::ReadOnly)
        .tag_prefix("DI")
        .label(if is_zh { "PLC DI 数字输入" } else { "PLC DI Inputs" })
        .active_color(theme.info.base)
        .build(cx);

    col()
        .key("ind-scada-root")
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .child(status_bar)
        .child(alarms)
        .child(readouts)
        .child(trend_row)
        .child(mimic_chain)
        .child(switch_deck)
        .child(do_reg)
        .child(di_reg)
}
