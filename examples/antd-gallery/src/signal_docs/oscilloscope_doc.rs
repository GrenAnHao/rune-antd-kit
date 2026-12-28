//! Upgraded documentation page for the full **`Oscilloscope`** widget (`signal-oscilloscope`)
//! featuring Math channels, Trigger engine + draggable `T` handle, Auto-Measurements (`Vpp`/`Vrms`/`Freq`/`Duty`),
//! `XY` Lissajous mode, `Time/div`, `V/div`, `AC/DC/GND`, plus stacked multi-lane industrial view.

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisUnit, ChannelLane, CursorOverlayLayer, GridLayer, GridStyle,
    LayerChannel, PlotCanvas, PlotLayer, PlotPaintCtx, PlotVisualPreset, TraceLayer, TraceSource,
    TriggerConfig, TriggerEdge, TriggerMode,
};
use antd_rune::prelude::*;
use antd_rune::signal::Oscilloscope;
use rune::{Color, El, LineCap, Shape, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

/// Custom external layer highlighting voltage overshoot bands (`|V| >= threshold`).
struct AlarmBandLayer {
    id: String,
    threshold: f64,
}

impl PlotLayer for AlarmBandLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        let warn = Color::srgb(0xFF4D4F);
        let y_hi = ctx.transform.y_to_px(self.threshold).clamp(0.0, h);
        let y_lo = ctx.transform.y_to_px(-self.threshold).clamp(0.0, h);
        if y_hi > 1.0 {
            shape = shape
                .rect([0.0, 0.0, w, y_hi], warn.alpha(0.08))
                .segment([0.0, y_hi], [w, y_hi], 1.0, LineCap::Butt, warn.alpha(0.45));
        }
        if h - y_lo > 1.0 {
            shape = shape
                .rect([0.0, y_lo, w, h - y_lo], warn.alpha(0.08))
                .segment([0.0, y_lo], [w, y_lo], 1.0, LineCap::Butt, warn.alpha(0.45));
        }
        shape
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    let scope = Oscilloscope::new("osc-main", sig.osc_ring.clone())
        .controller(sig.osc_controller.clone())
        .height(264.0)
        .running(sig.osc_running)
        .extra_layer(AlarmBandLayer {
            id: "scope-alarm".into(),
            threshold: 3.0,
        })
        .on_run_toggle::<GalleryState>(|st, next, _| st.signal.osc_running = next)
        .on_single::<GalleryState>(|st, _| st.signal.trigger_single_shot())
        .on_trigger_level::<GalleryState>(|st, lvl, tx| {
            st.signal.osc_trigger_level = lvl;
            tx.live_only();
        })
        .on_timebase_change::<GalleryState>(|st, tb, _| st.signal.set_osc_timebase(tb))
        .on_math_change::<GalleryState>(|st, op, _| st.signal.osc_math_op = op)
        .on_mode_change::<GalleryState>(|st, mode, _| st.signal.osc_display_mode = mode)
        .build(cx);

    let tb_s = sig.osc_timebase_ms_per_div * 10.0 * 1e-3;
    let win_samples = ((sig.osc_ring.sample_rate() * tb_s).round() as usize).clamp(64, 4096);
    let trig_cfg = TriggerConfig {
        channel: 0,
        edge: TriggerEdge::Rising,
        mode: TriggerMode::Auto,
        level: sig.osc_trigger_level,
        hysteresis: 0.08,
        pre_trigger_ratio: 0.25,
        holdoff_samples: 0,
    };

    // 2. `osc-stacked-lanes`: Independent vertical lanes via `ChannelLane::split`
    let lane0 = ChannelLane::split(0, 2, 0.08);
    let lane1 = ChannelLane::split(1, 2, 0.08);
    let stacked_plot = PlotCanvas::new("osc-stacked-plot")
        .controller(sig.osc_stacked_controller.clone())
        .preset(PlotVisualPreset::InstrumentDark)
        .height(220.0)
        .x_axis(AxisConfig::default().unit(AxisUnit::Seconds).visible(true))
        .y_axis(AxisConfig::hidden())
        .layer(
            GridLayer::new("osc-st-grid", GridStyle::Standard { x_lines: 10, y_lines: 0 })
                .lane_splits([0.5])
                .lane_zero_lines([lane0, lane1]),
        )
        .layer(
            TraceLayer::new(
                "osc-st-ch1",
                TraceSource::MultiRingChannel {
                    ring: sig.osc_ring.clone(),
                    channel: 0,
                    window_samples: win_samples,
                    trigger: Some(trig_cfg),
                },
            )
            .lane(lane0)
            .y_range(AxisRange::new(-3.2, 3.2))
            .color(Color::srgb(0xFADB14))
            .stroke_width(1.65)
            .glow_alpha(0.18),
        )
        .layer(
            TraceLayer::new(
                "osc-st-ch2",
                TraceSource::MultiRingChannel {
                    ring: sig.osc_ring.clone(),
                    channel: 1,
                    window_samples: win_samples,
                    trigger: Some(trig_cfg),
                },
            )
            .lane(lane1)
            .y_range(AxisRange::new(-3.5, 3.5))
            .color(Color::srgb(0x36CFC9))
            .stroke_width(1.65)
            .glow_alpha(0.18),
        )
        .layer(
            CursorOverlayLayer::new("osc-st-ov")
                .show_crosshair(true)
                .show_playhead(false)
                .show_selection(false)
                .show_cursors(false)
                .show_trigger(false),
        )
        .build(cx);

    let d_stacked = col()
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(8.0)
        .radius(theme.border_radius_lg)
        .fill(Color::srgb(0x0E151E))
        .border(1.0, Color::srgb(0x243445))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(if is_zh { "多传感器分轨视图（CH1 / CH2 独立量程与零基线）" } else { "Multi-Lane Split Traces (Independent Ranges & Zero Baselines)" })
                        .font(theme.font_sm())
                        .color(Color::srgb(0x9CB2C7)),
                )
                .child(Tag::new("ChannelLane::split").color(TagColor::Processing).build(cx)),
        )
        .child(stacked_plot);

    let demos = vec![
        CodeBoxSpec::new(
            "osc-dual-channel",
            if is_zh { "专业多通道示波器（Math / 触发 / 自动测量 / XY）" } else { "Pro Oscilloscope (Math / Trigger / Auto-Meas / XY)" },
            if is_zh {
                "支持 CH1+CH2 / CH1-CH2 / CH1×CH2 实时数学通道、上升/下降沿可拖拽触发手柄（TRIG'D/WAIT/STOP）、Vpp/Vrms/Freq/Duty 自动测量栏、XY 李萨如模式、Time/div、V/div 及 AC/DC/GND 耦合；默认冻结 0 FPS。"
            } else {
                "Full instrument controls: Math (CH1+CH2/CH1-CH2/CH1×CH2), draggable edge trigger handle (TRIG'D/WAIT/STOP), Vpp/Vrms/Freq/Duty auto-measurements, XY Lissajous, Time/div, V/div, and AC/DC/GND coupling. Frozen at 0 FPS by default."
            },
            r#"Oscilloscope::new("scope", ring)
    .controller(ctrl)
    .running(false)
    .extra_layer(AlarmBandLayer { id: "alarm".into(), threshold: 3.0 })
    .on_run_toggle::<AppState>(|s, run, _| s.running = run)
    .build(cx)"#,
            col().w_full().min_w(0.0).child(scope),
        ),
        CodeBoxSpec::new(
            "osc-stacked-lanes",
            if is_zh { "分轨多通道工控监测视图" } else { "Stacked Multi-Lane Industrial Traces" },
            if is_zh {
                "通过 ChannelLane::split 为每路传感器分配互不重叠的纵轴带与独立量程，共享同一触发时刻与时间轴。"
            } else {
                "Uses ChannelLane::split to assign non-overlapping vertical bands and independent ranges sharing one trigger & timebase."
            },
            r#"let lane0 = ChannelLane::split(0, 2, 0.08);
let lane1 = ChannelLane::split(1, 2, 0.08);
TraceLayer::new("ch1", src0).lane(lane0).y_range(AxisRange::new(-3.2, 3.2))
TraceLayer::new("ch2", src1).lane(lane1).y_range(AxisRange::new(-3.5, 3.5))"#,
            d_stacked,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("ScopeMathOp", if is_zh { "Off / Add / Sub / Mul 实时数学通道" } else { "Real-time math channel op" }, "enum", "Add"),
        ApiRow::new("ScopeDisplayMode", if is_zh { "TimeDomain / XyLissajous 切换" } else { "Y(t) vs XY Lissajous" }, "enum", "TimeDomain"),
        ApiRow::new("ScopeCoupling", if is_zh { "DC / AC / GND 输入耦合" } else { "Input coupling mode" }, "enum", "Dc"),
        ApiRow::new("measure_waveform", if is_zh { "计算 Vpp / Vrms / Freq / Duty" } else { "Auto-measurement solver" }, "fn", "-"),
        ApiRow::new("TriggerConfig", if is_zh { "触发源通道、边沿、滞回与预触发比例" } else { "Edge trigger config" }, "struct", "Rising / Auto"),
    ];
    let token_rows = vec![
        TokenRow::new("PlotVisualPreset::InstrumentDark", if is_zh { "深色示波器面板配色与高对比荧光色板" } else { "Dark instrument bezel & phosphor palette" }, "enum", "InstrumentDark"),
        TokenRow::new("ensure_signal_aa_contrast", if is_zh { "触发状态/测量徽章 AA 对比度" } else { "WCAG AA pill contrast" }, "fn", "4.5"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
