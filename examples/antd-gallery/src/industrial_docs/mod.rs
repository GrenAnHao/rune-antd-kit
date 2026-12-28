//! Dedicated **Industrial & SCADA** (`工控与仪表`) documentation group housing
//! the flagship integrated SCADA console plus focused interactive docs for all 10 suites.

pub mod components_doc;
pub mod dashboard_doc;
pub mod meters_doc;
pub mod nav_power_doc;
pub mod pid_mimics_doc;
pub mod state;
pub mod switches_doc;

use antd_rune::prelude::*;
use rune::El;

use crate::catalog::ComponentMeta;
use crate::state::GalleryState;

const WHEN_SCADA: &[&str] = &[
    "构建纯 Rust WGPU 原生工业上位机、产线监控、SCADA 控制台与自动化测试台时",
    "需要同时联动告警条、状态指示灯、实时工艺趋势、PID 回路面板、P&ID 管路工艺链、真实物理行程开关与 PLC IO 寄存器时",
];
const WHEN_TREND: &[&str] = &[
    "在工业上位机中实时监控温度、压力、流量等多通道工艺曲线与设定值偏差时",
    "需要图例显隐切换、高/低警戒带、时间窗口切换、悬停十字准星与冻结 0-FPS 分析时",
];
const WHEN_GAUGES: &[&str] = &[
    "需要 270°/180° 抗锯齿圆弧模拟表盘（指针/进度弧）及正常/告警/危险分段色带时",
    "展示储罐、液池或管道液位并需要 Hi-Hi / Hi / Lo / Lo-Lo 四级报警线与工程量读数时",
];
const WHEN_STATUS: &[&str] = &[
    "集中呈现设备运行/待机/告警/故障/离线状态灯（默认静止 0 FPS，可选呼吸/闪烁）时",
    "需要置顶多级工业告警条并支持确认 (Ack)、静音 (Silence) 与清除已确认告警时",
];
const WHEN_READOUTS: &[&str] = &[
    "在深色仪表框内展示抗锯齿纯 GPU 矢量 7 段数码管（含小数点、负号、暗段轮廓）与高/低告警变色时",
    "需要垂直/角度拖拽、滚轮微调、双击复位与键盘方向键步进的精密设定值旋钮时",
];
const WHEN_SAFETY: &[&str] = &[
    "需要双步解锁防护盖联锁开关（Locked -> Armed -> Engaged）防止误触发时",
    "需要经典红底黄圈急停蘑菇头按钮（拍下锁死 + 旋转复位）与 8/16/32 位 PLC DI/DO 寄存器矩阵时",
];
const WHEN_SWITCHES: &[&str] = &[
    "需要真实连续物理行程、机械棘爪卡位、弹簧回弹与 Escape 回滚的工业操作开关阵列时",
    "覆盖防护盖联锁、旋转复位急停、三态断路器/闸刀（TRIP 复位互锁 + LOTO）、金属拨杆、凸轮选择开关、Shift 精调推子与可拔出钥匙开关时",
];
const WHEN_PID_MIMICS: &[&str] = &[
    "需要在上位机面板中直接调节 ISA-101 PID 回路 SP/MV/Kp/Ki/Kd 并进行单步或连续闭环仿真时",
    "构建包含离心泵、调节阀/蝶阀与直管/弯头/三通流向管的静态 0-FPS P&ID 工艺流程图时",
];
const WHEN_METERS: &[&str] = &[
    "展示带 Peak-Hold 峰值保持标线与绿/黄/红报警段的垂直/水平 LED 光柱表时",
    "展示具备 °C / °F 双刻度尺、液柱弯月面质感及高/低温三角报警标记的玻璃球泡温度计时",
];
const WHEN_NAV_POWER: &[&str] = &[
    "在无人机/船舶/机器人地面站中展示 360° 罗盘航向仪（可调 Heading Bug）与人工地平仪 ADI 时",
    "在电力并网与仪表检修场景中使用同步指示表（SLOW ← 12点 → FAST）与防视差镜像带指针万用表时",
];

/// The 10 **Industrial & SCADA** documentation routes (Tier-2 native desktop extension suite).
pub const INDUSTRIAL_SUITES: [ComponentMeta; 10] = [
    ComponentMeta {
        slug: "ind-scada-dashboard",
        en: "SCADA Dashboard",
        zh: "综合监控面板",
        category: "industrial",
        version_tag: Some("New"),
        summary: "旗舰级工控 SCADA 综合监控面板：一站式融合 AlarmBanner、StatusLamp、RealtimeTrend、PIDFaceplate、P&ID 工艺链（泵 → 管道 → 阀 → 罐）、DialGauge/RadialGauge、全套真实物理行程开关与 PLC BitRegister，默认打开处于严格 0-FPS 待机。",
        when_to_use: WHEN_SCADA,
        keywords: "industrial scada telemetry plc dashboard trend gauge tank estop register pid mimic",
    },
    ComponentMeta {
        slug: "ind-mechanical-switches",
        en: "Mechanical Switches & Travel",
        zh: "机械开关与物理行程",
        category: "industrial",
        version_tag: Some("New"),
        summary: "7 大真实连续可拖拉物理行程开关集中演示与实时遥测：SafetySwitch、EStopButton、CircuitBreaker/KnifeSwitch、ToggleSwitch、SelectorSwitch、LinearFader/ThrottleLever 与 KeySwitch。",
        when_to_use: WHEN_SWITCHES,
        keywords: "safety switch estop circuit breaker knife loto toggle selector fader throttle key momentary travel",
    },
    ComponentMeta {
        slug: "ind-pid-mimics",
        en: "PID Faceplate & P&ID Mimics",
        zh: "PID 面板与工艺图元",
        category: "industrial",
        version_tag: Some("New"),
        summary: "ISA-101 PID 控制回路面板（PV/SP/MV、AUTO/MAN/CAS、Kp/Ki/Kd 与闭环仿真）以及调节阀/蝶阀、离心泵与直管/弯头/三通流向管段图元（默认静止 0 FPS）。",
        when_to_use: WHEN_PID_MIMICS,
        keywords: "pid faceplate pv sp mv auto man cas valve actuator pump motor pipe flow mimic",
    },
    ComponentMeta {
        slug: "ind-bargraph-thermometer",
        en: "Bargraph & Thermometer",
        zh: "光柱表与温度计",
        category: "industrial",
        version_tag: Some("New"),
        summary: "带峰值保持（Peak-Hold）与绿/黄/红报警段的分段式 LED 光柱仪表（BargraphMeter），以及 °C / °F 双刻度玻璃球泡液柱温度计（ThermometerGauge）。",
        when_to_use: WHEN_METERS,
        keywords: "bargraph led peak hold thermometer celsius fahrenheit bulb meniscus",
    },
    ComponentMeta {
        slug: "ind-compass-power",
        en: "Compass, Attitude & Power Meters",
        zh: "罗盘、姿态与电力仪表",
        category: "industrial",
        version_tag: Some("New"),
        summary: "360° 航向罗盘（CompassHeading）、人工地平仪（AttitudeIndicator）、发电机并网同步指示表（Synchroscope）与带防视差镜像带的指针万用表（AnalogMultimeter）。",
        when_to_use: WHEN_NAV_POWER,
        keywords: "compass heading bug attitude horizon adi synchroscope slow fast analog multimeter mirror",
    },
    ComponentMeta {
        slug: "ind-realtime-trend",
        en: "RealtimeTrend",
        zh: "实时工艺趋势图",
        category: "industrial",
        version_tag: None,
        summary: "直接构建于 PlotCanvas + SignalRingBuffer 的多通道工艺趋势图，支持图例开关、设定值虚线、高/低警戒带、时间窗口切换、十字准星与 Live/Freeze 切换。",
        when_to_use: WHEN_TREND,
        keywords: "trend chart signal ring buffer setpoint alarm band freeze crosshair",
    },
    ComponentMeta {
        slug: "ind-gauges-levels",
        en: "DialGauge & LevelMeter",
        zh: "仪表盘与液位计",
        category: "industrial",
        version_tag: None,
        summary: "基于 4× RGSS WGSL circular_arc 的 270°/180° 模拟表盘（DialGauge/RadialGauge）及垂直/水平液位计与储罐仪表（LevelMeter/TankGauge）。",
        when_to_use: WHEN_GAUGES,
        keywords: "dial gauge radial arc needle level meter tank hi-hi lo-lo",
    },
    ComponentMeta {
        slug: "ind-status-alarms",
        en: "StatusLamp & AlarmBanner",
        zh: "指示灯与告警条",
        category: "industrial",
        version_tag: None,
        summary: "五态圆形/方形状态指示灯（默认静止 0 FPS，可选呼吸/闪烁）与多级严重度工业告警条（支持确认、静音与清除）。",
        when_to_use: WHEN_STATUS,
        keywords: "status lamp led indicator alarm banner ack silence clear critical",
    },
    ComponentMeta {
        slug: "ind-readouts-knobs",
        en: "DigitalReadout & Knob",
        zh: "数码管与旋转旋钮",
        category: "industrial",
        version_tag: None,
        summary: "纯 GPU 矢量 7 段数码管（SevenSegment）、等宽工业读数面板（DigitalReadout）与零漂移精密旋转电位器旋钮（RotaryKnob）。",
        when_to_use: WHEN_READOUTS,
        keywords: "seven segment digital readout lcd led rotary knob potentiometer",
    },
    ComponentMeta {
        slug: "ind-safety-io",
        en: "Safety & BitRegister",
        zh: "安全联锁与寄存器",
        category: "industrial",
        version_tag: None,
        summary: "连续物理行程双步防护盖联锁开关（SafetySwitch）、红底黄圈旋转复位急停按钮（EStopButton）及 8/16/32 位 PLC 数字量 IO 寄存器矩阵（BitRegister）。",
        when_to_use: WHEN_SAFETY,
        keywords: "safety switch guard estop mushroom twist reset plc bit register hex bin dec",
    },
];

pub fn is_industrial_slug(slug: &str) -> bool {
    find_industrial_meta(slug).is_some()
}

pub fn find_industrial_meta(slug: &str) -> Option<&'static ComponentMeta> {
    INDUSTRIAL_SUITES.iter().find(|m| m.slug == slug)
}

pub fn render_industrial_doc(slug: &str, s: &GalleryState, cx: &UiCtx) -> El {
    let meta = find_industrial_meta(slug).unwrap_or(&INDUSTRIAL_SUITES[0]);
    match meta.slug {
        "ind-scada-dashboard" => dashboard_doc::render(meta, s, cx),
        "ind-mechanical-switches" => switches_doc::render(meta, s, cx),
        "ind-pid-mimics" => pid_mimics_doc::render(meta, s, cx),
        "ind-bargraph-thermometer" => meters_doc::render(meta, s, cx),
        "ind-compass-power" => nav_power_doc::render(meta, s, cx),
        "ind-realtime-trend" => components_doc::render_trend(meta, s, cx),
        "ind-gauges-levels" => components_doc::render_gauges(meta, s, cx),
        "ind-status-alarms" => components_doc::render_status_alarms(meta, s, cx),
        "ind-readouts-knobs" => components_doc::render_readouts_knobs(meta, s, cx),
        _ => components_doc::render_safety_io(meta, s, cx),
    }
}
