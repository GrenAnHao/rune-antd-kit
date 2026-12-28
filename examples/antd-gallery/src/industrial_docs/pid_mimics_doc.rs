//! Documentation page for **PID Faceplate & P&ID Mimics** (`ind-pid-mimics`).

use antd_rune::industrial::{
    FlowDirection, PIDFaceplate, PipeFlow, PipeGeometry, PumpMotor, PumpState, ValveActuator,
    ValveKind, ValveState,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ind = &s.industrial;
    let theme = cx.theme();

    let pid_row = row()
        .w_full()
        .flex_wrap()
        .gap(16.0)
        .items_start()
        .child(
            PIDFaceplate::new("doc-pid-auto")
                .tag("TIC-101")
                .label(if is_zh { "反应釜温度回路" } else { "Reactor Temp Loop" })
                .unit("°C")
                .range(0.0, 150.0)
                .build(cx),
        )
        .child(
            PIDFaceplate::new("doc-pid-level")
                .tag("LIC-204")
                .label(if is_zh { "进料液位回路" } else { "Feed Level Loop" })
                .unit("%")
                .range(0.0, 100.0)
                .default_state(antd_rune::industrial::PidState::new(48.0, 68.0, 56.0))
                .build(cx),
        );

    let pump_state = if ind.mimic_pump_running {
        PumpState::Running
    } else {
        PumpState::Stopped
    };
    let valve_state = if ind.mimic_valve_pct <= 2.0 {
        ValveState::Closed
    } else if ind.mimic_valve_pct >= 98.0 {
        ValveState::Open
    } else {
        ValveState::Modulating
    };

    let mimics_demo = col()
        .w_full()
        .gap(14.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .center_y()
                .child(
                    Button::new(if ind.mimic_sim_active {
                        if is_zh { "暂停动态仿真 (0 FPS)" } else { "Pause Flow Sim (0 FPS)" }
                    } else if is_zh {
                        "启动动态仿真"
                    } else {
                        "Start Flow Sim"
                    })
                    .key("doc-mimic-sim-btn")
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
                    text(if is_zh {
                        "默认静止 0 FPS；点击按钮启用叶轮旋转与管线流向演示。"
                    } else {
                        "Static 0 FPS by default; click to animate impeller rotation and pipe flow."
                    })
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .center_y()
                .gap(4.0)
                .child(
                    PumpMotor::new("doc-pump-1", pump_state)
                        .tag("P-101")
                        .label(if is_zh { "离心进料泵" } else { "Feed Pump" })
                        .rpm(if ind.mimic_pump_running { 1450.0 } else { 0.0 })
                        .impeller_angle_deg(ind.mimic_impeller_deg)
                        .on_toggle::<GalleryState>(|st, running, _| {
                            st.industrial.mimic_pump_running = running;
                        })
                        .build(cx),
                )
                .child(
                    PipeFlow::new("doc-pipe-h1")
                        .geometry(PipeGeometry::StraightHorizontal)
                        .flowing(ind.mimic_pump_running && ind.mimic_valve_pct > 2.0)
                        .flow_phase(ind.mimic_flow_phase)
                        .size(72.0, 44.0)
                        .build(cx),
                )
                .child(
                    ValveActuator::new("doc-valve-1", ind.mimic_valve_pct)
                        .tag("FCV-12")
                        .label(if is_zh { "调节阀" } else { "Control Valve" })
                        .kind(ValveKind::ControlGlobe)
                        .state(valve_state)
                        .on_change::<GalleryState>(|st, next, _| st.industrial.apply_valve_opening(next))
                        .build(cx),
                )
                .child(
                    PipeFlow::new("doc-pipe-tee")
                        .geometry(PipeGeometry::TeeBottom)
                        .flowing(ind.mimic_pump_running && ind.mimic_valve_pct > 2.0)
                        .flow_phase(ind.mimic_flow_phase)
                        .size(64.0, 56.0)
                        .build(cx),
                )
                .child(
                    ValveActuator::new("doc-valve-bf", 42.0)
                        .tag("BFV-08")
                        .label(if is_zh { "旁通蝶阀" } else { "Butterfly" })
                        .kind(ValveKind::Butterfly)
                        .state(ValveState::Manual)
                        .build(cx),
                )
                .child(
                    PipeFlow::new("doc-pipe-el")
                        .geometry(PipeGeometry::ElbowSW)
                        .direction(FlowDirection::Reverse)
                        .flowing(ind.mimic_pump_running)
                        .flow_phase(ind.mimic_flow_phase)
                        .size(56.0, 56.0)
                        .build(cx),
                ),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "ind-pid-faceplate-demo",
            if is_zh { "ISA-101 PID 控制回路面板" } else { "ISA-101 PIDFaceplate" },
            if is_zh {
                "同步呈现 PV / SP / MV 柱图、AUTO / MAN / CAS 切换、可拖拽 SP 与 MV 推子、Kp / Ki / Kd 参数步进与显式启停仿真（默认暂停 = 0 FPS）。"
            } else {
                "Synchronized PV/SP/MV bars, AUTO/MAN/CAS modes, draggable SP/MV faders, Kp/Ki/Kd gains, and opt-in step simulation (0 FPS paused)."
            },
            "PIDFaceplate::new(\"tic\").tag(\"TIC-101\").range(0.0, 150.0).build(cx)",
            pid_row,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "ind-pid-mimics-chain",
            if is_zh { "P&ID 工艺管路与执行器图元" } else { "P&ID Valve / Pump / Pipe Mimics" },
            if is_zh {
                "点击泵体启停，点击调节阀开关；支持直管、弯头、三通流向管段与蝶阀/调节阀，默认静止 0 FPS。"
            } else {
                "Click pump or valve to toggle. Straight/elbow/tee PipeFlow segments and globe/butterfly valves stay strictly 0 FPS until simulation starts."
            },
            "PipeFlow::new(\"p\").geometry(PipeGeometry::StraightHorizontal).build(cx)",
            mimics_demo,
        )
        .full_width(true),
    ];

    let api = vec![
        ApiRow::new("PIDFaceplate", "PV/SP/MV bars, AUTO/MAN/CAS, Kp/Ki/Kd, opt-in sim", "PidState", "paused (0 FPS)"),
        ApiRow::new("ValveActuator", "ControlGlobe / Butterfly, 0..100% opening", "ValveState", "Modulating"),
        ApiRow::new("PumpMotor", "6-blade impeller, Running/Stopped/Fault", "PumpState", "Stopped"),
        ApiRow::new("PipeFlow", "Straight/Elbow/Tee, Forward/Reverse/Stopped", "PipeGeometry", "phase=0.0"),
    ];
    let tokens = vec![
        TokenRow::new("primary/success/warning/error", "Active fluid, valve state, pump status", "Color", "theme"),
    ];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
