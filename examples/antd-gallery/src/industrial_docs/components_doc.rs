//! Focused interactive documentation pages for all 8 Industrial Control / SCADA primitives.

use antd_rune::industrial::{
    AlarmBanner, AlarmEntry, AlarmSeverity, BitAccess, BitRegister, BitWidth, DialGauge,
    DialGaugeStyle, DigitalReadout, EStopButton, GaugeBand, KnobDragMode, LampMotion, LampShape,
    LampState, LevelFillStyle, LevelMeter, LevelOrientation, LevelThresholds, RadialGauge,
    RealtimeTrend, RotaryKnob, SafetySwitch, SevenSegment, StatusLamp,
    TankGauge, TrendAlarmBand, TrendChannel,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::CurveInterpolation;
use antd_rune::prelude::*;
use rune::{Color, El, col, el, row};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render_trend(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ind = &s.industrial;
    let theme = cx.theme();

    let trend_live = RealtimeTrend::new(
        "doc-trend-live",
        vec![
            TrendChannel::ring("temp", if is_zh { "釜温" } else { "Temp" }, Color::srgb(0xFA8C16), ind.temp_ring.clone())
                .unit("°C")
                .interpolation(CurveInterpolation::Smooth),
            TrendChannel::ring("flow", if is_zh { "流量" } else { "Flow" }, Color::srgb(0x52C41A), ind.flow_ring.clone())
                .unit("m³/h")
                .interpolation(CurveInterpolation::Linear),
        ],
    )
    .title(if is_zh { "双通道实时趋势（支持图例开关 / 冻结）" } else { "Dual-Channel Ring Trend" })
    .y_range(0.0, 160.0)
    .setpoint(ind.temp_setpoint)
    .alarm_band(TrendAlarmBand::new(132.0, 160.0, theme.error.base))
    .frozen(!ind.trend_live)
    .on_freeze_change::<GalleryState>(|st, frozen, tx| {
        st.industrial.trend_live = !frozen;
        st.industrial.trend_last_tick = None;
        if !frozen {
            tx.wake_after(std::time::Duration::from_millis(16));
        }
    })
    .build(cx);

    let trend_static = RealtimeTrend::new(
        "doc-trend-static",
        vec![TrendChannel::static_series(
            "hist",
            if is_zh { "历史负荷" } else { "Load History" },
            theme.primary.base,
            ind.doc_trend_static.clone(),
        )
        .unit("%")
        .fill_alpha(0.14)],
    )
    .title(if is_zh { "静态历史曲线（MipmapSeries）" } else { "Static MipmapSeries Trend" })
    .y_range(0.0, 120.0)
    .setpoint(85.0)
    .alarm_band(TrendAlarmBand::new(95.0, 120.0, theme.warning.base))
    .show_freeze_toggle(false)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("ind-trend-ring", if is_zh { "实时环形缓冲趋势" } else { "Ring Buffer Trend" }, if is_zh { "点击图例可显隐曲线，默认冻结保持 0-FPS 待机，点击「实时」启动采集。" } else { "Toggle channel visibility via legend pills; frozen by default at 0-FPS idle." }, "RealtimeTrend::new(\"tr\", channels).setpoint(120.0).frozen(true).build(cx)", trend_live),
        CodeBoxSpec::new("ind-trend-static", if is_zh { "静态历史趋势" } else { "Static History Trend" }, if is_zh { "直接复用 MipmapSeries 与填充区域渲染。" } else { "Reuses MipmapSeries directly with filled band rendering." }, "TrendChannel::static_series(\"hist\", \"Load\", primary, series)", trend_static),
    ];
    let api = vec![
        ApiRow::new("channels", "Vec<TrendChannel> (Ring or Static)", "—", "—"),
        ApiRow::new("setpoint", "Dashed setpoint reference line", "Option<f64>", "None"),
        ApiRow::new("alarm_bands", "High/Low horizontal warning bands", "Vec<TrendAlarmBand>", "[]"),
        ApiRow::new("windows", "Selectable time window presets", "Vec<TrendWindow>", "[]"),
    ];
    let tokens = vec![TokenRow::new("PlotVisualPreset", "Auto switches AntStandard / InstrumentDark", "enum", "auto")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_gauges(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let theme = cx.theme();
    let ind = &s.industrial;

    let dials = row()
        .w_full()
        .flex_wrap()
        .gap(16.0)
        .child(
            DialGauge::new("doc-dial-270", 72.4)
                .size(172.0)
                .sweep_270()
                .label(if is_zh { "270° 指针表盘" } else { "270° Needle Dial" })
                .unit("kPa")
                .build(cx),
        )
        .child(
            DialGauge::new("doc-dial-both", 86.2)
                .size(172.0)
                .style(DialGaugeStyle::NeedleAndArc)
                .label(if is_zh { "指针 + 弧形" } else { "Needle + Arc" })
                .unit("°C")
                .bands([
                    GaugeBand::new(0.0, 60.0, theme.success.base),
                    GaugeBand::new(60.0, 82.0, theme.warning.base),
                    GaugeBand::new(82.0, 100.0, theme.error.base),
                ])
                .build(cx),
        )
        .child(
            RadialGauge::new("doc-radial-180", 64.0)
                .size(172.0)
                .sweep_180()
                .label(if is_zh { "180° 弧形仪表" } else { "180° Radial Arc" })
                .unit("%")
                .build(cx),
        );

    let levels = row()
        .w_full()
        .flex_wrap()
        .gap(16.0)
        .items_end()
        .child(
            TankGauge::new("doc-tank-grad", ind.tank_level)
                .size(64.0, 180.0)
                .label(if is_zh { "渐变储罐" } else { "Gradient Tank" })
                .unit("%")
                .thresholds(LevelThresholds::new(12.0, 25.0, 82.0, 92.0))
                .build(cx),
        )
        .child(
            LevelMeter::new("doc-lvl-seg", 88.0)
                .size(48.0, 180.0)
                .fill_style(LevelFillStyle::Segmented)
                .label(if is_zh { "分段液位(高报)" } else { "Segmented (HI)" })
                .unit("cm")
                .thresholds(LevelThresholds::new(15.0, 30.0, 80.0, 94.0))
                .build(cx),
        )
        .child(
            el().grow(1.0).min_w(240.0).child(
                col()
                    .w_full()
                    .gap(12.0)
                    .child(
                        LevelMeter::new("doc-lvl-h1", 58.0)
                            .orientation(LevelOrientation::Horizontal)
                            .fill_style(LevelFillStyle::Gradient)
                            .label(if is_zh { "水平渐变液位" } else { "Horizontal Gradient" })
                            .unit("L")
                            .thresholds(LevelThresholds::new(10.0, 25.0, 75.0, 90.0))
                            .build(cx),
                    )
                    .child(
                        LevelMeter::new("doc-lvl-h2", 94.0)
                            .orientation(LevelOrientation::Horizontal)
                            .fill_style(LevelFillStyle::Segmented)
                            .label(if is_zh { "水平分段(高高)" } else { "Horizontal Seg (HH)" })
                            .unit("%")
                            .thresholds(LevelThresholds::new(10.0, 25.0, 75.0, 90.0))
                            .build(cx),
                    ),
            ),
        );

    let demos = vec![
        CodeBoxSpec::new("ind-dial-variants", if is_zh { "指针与弧形模拟仪表盘" } else { "Needle & Radial Gauges" }, if is_zh { "复用 4× RGSS WGSL circular_arc 抗锯齿圆弧与偶奇同心圆盘枢轴。" } else { "4× RGSS WGSL circular_arc with borderless concentric pivot hub." }, "DialGauge::new(\"g\", 72.4).sweep_270().unit(\"kPa\").build(cx)", dials),
        CodeBoxSpec::new("ind-level-variants", if is_zh { "液位计与储罐仪表" } else { "LevelMeter & TankGauge" }, if is_zh { "支持垂直/水平、渐变/分段填充与 Hi-Hi / Hi / Lo / Lo-Lo 四级报警设定线。" } else { "Vertical/horizontal orientation, gradient/segmented fills, and 4-tier thresholds." }, "TankGauge::new(\"tk\", 72.5).thresholds(LevelThresholds::new(12.0, 25.0, 82.0, 92.0)).build(cx)", levels),
    ];
    let api = vec![
        ApiRow::new("DialGaugeStyle", "Needle / Arc / NeedleAndArc", "enum", "Needle"),
        ApiRow::new("LevelOrientation", "Vertical / Horizontal", "enum", "Vertical"),
        ApiRow::new("LevelFillStyle", "Gradient / Solid / Segmented", "enum", "Gradient"),
        ApiRow::new("LevelThresholds", "lo_lo / lo / hi / hi_hi alarm levels", "struct", "None"),
    ];
    let tokens = vec![TokenRow::new("success/warning/error.base", "Zone bands & threshold fills", "Color", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_status_alarms(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ind = &s.industrial;

    let lamps = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .flex_wrap()
                .gap(18.0)
                .center_y()
                .child(StatusLamp::new("lp-run", LampState::Running).label(if is_zh { "运行中" } else { "Running" }).build(cx))
                .child(StatusLamp::new("lp-stb", LampState::Standby).label(if is_zh { "待机" } else { "Standby" }).build(cx))
                .child(StatusLamp::new("lp-wrn", LampState::Warning).label(if is_zh { "告警" } else { "Warning" }).build(cx))
                .child(StatusLamp::new("lp-flt", LampState::Fault).label(if is_zh { "故障" } else { "Fault" }).build(cx))
                .child(StatusLamp::new("lp-off", LampState::Offline).label(if is_zh { "离线" } else { "Offline" }).build(cx)),
        )
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .center_y()
                .child(StatusLamp::new("lp-sq1", LampState::Running).shape(LampShape::Square).size(18.0).label("PLC-A").build(cx))
                .child(
                    StatusLamp::new("lp-opt-blink", LampState::Fault)
                        .size(16.0)
                        .motion(if ind.doc_lamp_blink { LampMotion::Pulse } else { LampMotion::Static })
                        .label(if is_zh { "呼吸/闪烁示例" } else { "Optional Pulse" })
                        .build(cx),
                )
                .child(
                    Button::new(if ind.doc_lamp_blink {
                        if is_zh { "恢复静止 0 FPS" } else { "Stop Pulse (0 FPS)" }
                    } else if is_zh {
                        "启用低频呼吸"
                    } else {
                        "Enable Pulse"
                    })
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| st.industrial.doc_lamp_blink = !st.industrial.doc_lamp_blink)
                    .build(cx),
                ),
        );

    let alm = AlarmBanner::new(
        "doc-alarm-demo",
        vec![
            AlarmEntry::new(
                "d1",
                AlarmSeverity::Critical,
                "18:45:02",
                "PT-301",
                "Header-B",
                if is_zh { "压力超过高高报设定值" } else { "Pressure exceeded Hi-Hi setpoint" },
            ),
            AlarmEntry::new(
                "d2",
                AlarmSeverity::Warning,
                "18:41:18",
                "TT-104",
                "Chiller-1",
                if is_zh { "回水温度持续偏高" } else { "Return temp drifting high" },
            ),
            AlarmEntry::new(
                "d3",
                AlarmSeverity::Info,
                "18:30:00",
                "SYS-02",
                "Historian",
                if is_zh { "历史快照归档完成" } else { "Snapshot archived successfully" },
            )
            .acknowledged(true),
        ],
    )
    .default_expanded(false)
    .build(cx);

    let demos = vec![
        CodeBoxSpec::new("ind-lamps-demo", if is_zh { "状态指示灯（默认静止 0 FPS）" } else { "StatusLamp States" }, if is_zh { "圆形与方形五态指示灯；仅当显式启用 Pulse/Blink 时启动低频呼吸着色器。" } else { "5-state circle/square LEDs; Static by default for strict 0-FPS idle." }, "StatusLamp::new(\"lp\", LampState::Running).label(\"OK\").build(cx)", lamps),
        CodeBoxSpec::new("ind-alarm-demo", if is_zh { "多级工业告警条" } else { "AlarmBanner" }, if is_zh { "支持展开明细、全部确认、单条确认、静音与清除已确认告警（内置非受控回退）。" } else { "Expandable multi-severity alarms with Ack / Silence / Clear controls." }, "AlarmBanner::new(\"alm\", entries).build(cx)", alm),
    ];
    let api = vec![
        ApiRow::new("LampState", "Running / Standby / Warning / Fault / Offline", "enum", "Standby"),
        ApiRow::new("LampMotion", "Static (0 FPS) / Pulse / Blink", "enum", "Static"),
        ApiRow::new("AlarmSeverity", "Info / Warning / Critical", "enum", "Info"),
    ];
    let tokens = vec![TokenRow::new("colorBgContainer", "Opaque banner row surfaces", "Color", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_readouts_knobs(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ind = &s.industrial;

    let readouts = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .child(SevenSegment::new("doc-seg-1", "128.4").digits(5).digit_height(42.0).unit("°C").show_bezel(true).build(cx))
                .child(SevenSegment::new("doc-seg-2", "-04.2").digits(5).digit_height(42.0).active_color(Color::srgb(0xFF7A45)).unit("MPa").show_bezel(true).build(cx))
                .child(SevenSegment::new("doc-seg-3", "18:55").digit_height(42.0).active_color(Color::srgb(0x40A9FF)).show_bezel(true).build(cx)),
        )
        .child(
            row()
                .flex_wrap()
                .gap(12.0)
                .child(
                    el().grow(1.0).min_w(180.0).child(
                        DigitalReadout::new("doc-dr-ok", 72.5)
                            .tag("LT-101")
                            .label(if is_zh { "正常液位" } else { "Level OK" })
                            .unit("%")
                            .thresholds(LevelThresholds::new(15.0, 25.0, 80.0, 92.0))
                            .build(cx),
                    ),
                )
                .child(
                    el().grow(1.0).min_w(180.0).child(
                        DigitalReadout::new("doc-dr-hi", 142.8)
                            .tag("TT-202")
                            .label(if is_zh { "超限告警" } else { "Temp Hi-Hi" })
                            .unit("°C")
                            .thresholds(LevelThresholds::new(40.0, 60.0, 120.0, 135.0))
                            .build(cx),
                    ),
                ),
        );

    let knobs = row()
        .w_full()
        .flex_wrap()
        .gap(16.0)
        .child(
            RotaryKnob::new("doc-knob-vert")
                .value(ind.doc_knob_angle)
                .default_value(50.0)
                .range(0.0, 100.0)
                .step(1.0)
                .size(98.0)
                .label(if is_zh { "垂直拖拽旋钮" } else { "Vertical Drag" })
                .unit("%")
                .on_change::<GalleryState>(|st, v, _| st.industrial.doc_knob_angle = v)
                .build(cx),
        )
        .child(
            RotaryKnob::new("doc-knob-ang")
                .default_value(35.0)
                .range(-100.0, 100.0)
                .step(5.0)
                .size(98.0)
                .drag_mode(KnobDragMode::Angular)
                .label(if is_zh { "角度跟随旋钮" } else { "Angular Drag" })
                .unit("mV")
                .active_color(Color::srgb(0x13C2C2))
                .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new("ind-seg-demo", if is_zh { "GPU 矢量 7 段数码管与仪表读数" } else { "SevenSegment & DigitalReadout" }, if is_zh { "支持负号、小数点、冒号、未激活暗段轮廓与阈值变色。" } else { "Vector chamfered 7-segment display with ghost segments, sign, dot, colon, and alarms." }, "SevenSegment::new(\"s\", \"128.4\").unit(\"°C\").show_bezel(true).build(cx)", readouts),
        CodeBoxSpec::new("ind-knob-demo", if is_zh { "精密旋转电位器" } else { "RotaryKnob" }, if is_zh { "支持垂直/角度拖拽、Escape 回滚、滚轮调节、双击复位默认值与键盘方向键步进。" } else { "Vertical/angular DragSession with Escape rollback, wheel, double-click reset, and arrow keys." }, "RotaryKnob::new(\"k\").range(0.0, 100.0).step(1.0).default_value(50.0).build(cx)", knobs),
    ];
    let api = vec![
        ApiRow::new("SevenSegment", "value, digits, digit_height, skew_deg, unit", "—", "6° skew"),
        ApiRow::new("DigitalReadout", "mode (SevenSegment/Tabular), thresholds", "—", "SevenSegment"),
        ApiRow::new("RotaryKnob", "range, step, default_value, drag_mode", "—", "Vertical"),
    ];
    let tokens = vec![TokenRow::new("bezel_surface", "High-contrast dark LED/LCD instrument window", "Color", "#0D131A / #141C24")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}

pub fn render_safety_io(meta: &'static ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ind = &s.industrial;

    let safety = row()
        .w_full()
        .flex_wrap()
        .gap(16.0)
        .child(SafetySwitch::new("doc-sw-1").label(if is_zh { "高压回路联锁" } else { "HV Interlock" }).build(cx))
        .child(EStopButton::new("doc-es-1").size(116.0).label(if is_zh { "测试急停" } else { "Test E-Stop" }).build(cx));

    let regs = col()
        .w_full()
        .gap(12.0)
        .child(
            BitRegister::new("doc-reg-8", BitWidth::Bits8)
                .default_value(0xA5)
                .access(BitAccess::ReadOnly)
                .tag_prefix("I")
                .label(if is_zh { "8 位 DI 只读输入" } else { "8-bit DI Read-Only" })
                .build(cx),
        )
        .child(
            BitRegister::new("doc-reg-32", BitWidth::Bits32)
                .value(ind.demo_reg_32)
                .label(if is_zh { "32 位 DO 读写线圈" } else { "32-bit DO Read/Write" })
                .on_toggle::<GalleryState>(|st, _, _, next, _| st.industrial.demo_reg_32 = next)
                .build(cx),
        );

    let demos = vec![
        CodeBoxSpec::new("ind-safety-demo", if is_zh { "安全联锁开关与急停蘑菇头" } else { "SafetySwitch & EStopButton" }, if is_zh { "SafetySwitch 需先掀开黄色防护盖再投入；EStop 拍下后锁死，需横向拖拽旋转 ≥55° 或点击复位按钮解锁。" } else { "Two-step guarded cover switch and twist-to-reset emergency stop button." }, "EStopButton::new(\"es\").on_trip(trip).on_reset(reset).build(cx)", safety),
        CodeBoxSpec::new("ind-reg-demo", if is_zh { "8 / 16 / 32 位 PLC IO 寄存器矩阵" } else { "PLC BitRegister Matrix" }, if is_zh { "按字节分组显示 LED 位状态，底部同步更新 HEX / DEC / BIN 可选文本读数。" } else { "Byte-grouped bit LED matrix with synchronized HEX / DEC / BIN readouts." }, "BitRegister::new(\"reg\", BitWidth::Bits32).value(val).build(cx)", regs),
    ];
    let api = vec![
        ApiRow::new("SafetySwitchState", "Locked / Armed / Engaged", "enum", "Locked"),
        ApiRow::new("EStopButton", "latched, on_trip, on_reset, twist >= 55°", "—", "false"),
        ApiRow::new("BitWidth / BitAccess", "Bits8/16/32 × ReadOnly/ReadWrite", "enum", "Bits16 / RW"),
    ];
    let tokens = vec![TokenRow::new("error/warning/success", "Hazard shield, collar, and LED tints", "Color", "theme")];
    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
