//! Dedicated documentation page for the multi-channel industrial **Oscilloscope** built
//! directly atop `antd_primitives::plot` (`signal-oscilloscope`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisUnit, ChannelLane, CursorOverlayLayer, GridLayer, GridStyle,
    LayerChannel, PlotCanvas, PlotDragMode, PlotInteraction, PlotLayer, PlotPaintCtx,
    PlotVisualPreset, TraceLayer, TraceSource, TriggerConfig, TriggerEdge, TriggerMode,
};
use antd_rune::prelude::*;
use rune::{Color, El, LineCap, Shape, col, el, row, text};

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
                .rect([0.0, 0.0, w, y_hi], warn.alpha(0.09))
                .segment([0.0, y_hi], [w, y_hi], 1.0, LineCap::Butt, warn.alpha(0.45));
        }
        if h - y_lo > 1.0 {
            shape = shape
                .rect([0.0, y_lo, w, h - y_lo], warn.alpha(0.09))
                .segment([0.0, y_lo], [w, y_lo], 1.0, LineCap::Butt, warn.alpha(0.45));
        }
        shape
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    let tb_s = sig.osc_timebase_ms_per_div * 10.0 * 1e-3;
    let win_samples = ((sig.osc_ring.sample_rate() * tb_s).round() as usize).clamp(64, 4096);
    let trig_cfg = TriggerConfig {
        channel: 0,
        edge: sig.osc_trigger_edge,
        mode: TriggerMode::Auto,
        level: sig.osc_trigger_level,
        hysteresis: 0.08,
        pre_trigger_ratio: 0.25,
        holdoff_samples: 0,
    };

    let ch1_half = sig.osc_ch1_vdiv * 4.0;
    let ch2_half = sig.osc_ch2_vdiv * 4.0;

    // 1. `osc-dual-channel`: Dual-channel triggered oscilloscope with phosphor glow & A/B cursors
    let scope_canvas = PlotCanvas::new("osc-main-plot")
        .controller(sig.osc_controller.clone())
        .preset(PlotVisualPreset::InstrumentDark)
        .height(264.0)
        .x_axis(AxisConfig::default().unit(AxisUnit::Seconds).visible(true))
        .y_axis(AxisConfig::default().unit(AxisUnit::Voltage).visible(true))
        .interaction(PlotInteraction {
            primary_drag: PlotDragMode::Pan,
            shift_drag: PlotDragMode::SelectRange,
            wheel_zoom_x: true,
            ctrl_wheel_zoom_y: true,
            double_click_reset: true,
            enable_crosshair: true,
            enable_cursor_drag: true,
            keyboard_nav: true,
        })
        .layer(GridLayer::new(
            "scope-grid",
            GridStyle::OscilloscopeGraticule {
                x_divs: 10,
                y_divs: 8,
                sub_divs: 5,
            },
        ))
        .layer(AlarmBandLayer {
            id: "scope-alarm".into(),
            threshold: 3.0,
        })
        .layer(
            TraceLayer::new(
                "scope-ch1",
                TraceSource::MultiRingChannel {
                    ring: sig.osc_ring.clone(),
                    channel: 0,
                    window_samples: win_samples,
                    trigger: Some(trig_cfg),
                },
            )
            .y_range(AxisRange::new(-ch1_half, ch1_half))
            .color(Color::srgb(0xFADB14))
            .stroke_width(1.75)
            .glow_alpha(0.22),
        )
        .layer(
            TraceLayer::new(
                "scope-ch2",
                TraceSource::MultiRingChannel {
                    ring: sig.osc_ring.clone(),
                    channel: 1,
                    window_samples: win_samples,
                    trigger: Some(trig_cfg),
                },
            )
            .y_range(AxisRange::new(-ch2_half, ch2_half))
            .color(Color::srgb(0x36CFC9))
            .stroke_width(1.6)
            .glow_alpha(0.20),
        )
        .layer(
            CursorOverlayLayer::new("scope-overlay")
                .show_crosshair(true)
                .show_playhead(false)
                .show_selection(true)
                .show_cursors(true)
                .show_trigger(true)
                .trigger_y_range(AxisRange::new(-ch1_half, ch1_half)),
        )
        .on_trigger_change::<GalleryState>(|st, lvl, tx| {
            st.signal.osc_trigger_level = lvl;
            tx.live_only();
        })
        .build(cx);

    let scope_toolbar = row()
        .w_full()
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
                    Button::new(if sig.osc_running { "STOP" } else { "RUN" })
                        .size(ComponentSize::Small)
                        .button_type(if sig.osc_running {
                            ButtonType::Default
                        } else {
                            ButtonType::Primary
                        })
                        .on_press(|st: &mut GalleryState| {
                            st.signal.osc_running = !st.signal.osc_running;
                        })
                        .build(cx),
                )
                .child(
                    Button::new("SINGLE")
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            st.signal.trigger_single_shot();
                        })
                        .build(cx),
                )
                .child(
                    Button::new(match sig.osc_trigger_edge {
                        TriggerEdge::Rising => if is_zh { "上升沿 ↗" } else { "Rising ↗" },
                        TriggerEdge::Falling => if is_zh { "下降沿 ↘" } else { "Falling ↘" },
                        TriggerEdge::Either => if is_zh { "双边沿 ⇅" } else { "Either ⇅" },
                    })
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.signal.osc_trigger_edge = match st.signal.osc_trigger_edge {
                            TriggerEdge::Rising => TriggerEdge::Falling,
                            TriggerEdge::Falling => TriggerEdge::Either,
                            TriggerEdge::Either => TriggerEdge::Rising,
                        };
                    })
                    .build(cx),
                )
                .children([0.5_f64, 1.0, 2.0].into_iter().map(|tb| {
                    let active = (sig.osc_timebase_ms_per_div - tb).abs() < 0.05;
                    Button::new(format!("{tb:.1} ms/div"))
                        .size(ComponentSize::Small)
                        .button_type(if active {
                            ButtonType::Primary
                        } else {
                            ButtonType::Default
                        })
                        .on_press(move |st: &mut GalleryState| {
                            st.signal.set_osc_timebase(tb);
                        })
                        .build(cx)
                })),
        )
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .px(8.0)
                        .h(22.0)
                        .radius(4.0)
                        .fill(Color::srgb(0x162230))
                        .center()
                        .child(
                            text("")
                                .w(210.0)
                                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                                .color(Color::srgb(0xFADB14))
                                .truncate()
                                .live_text(sig.osc_controller.delta_readout()),
                        ),
                )
                .child(
                    row()
                        .px(8.0)
                        .h(22.0)
                        .gap(6.0)
                        .radius(4.0)
                        .fill(Color::srgb(0x162230))
                        .border(1.0, Color::srgb(0x243445))
                        .center_y()
                        .child(
                            text("XY")
                                .font(theme.font_tabular((theme.font_size_sm - 2.0).max(9.5)))
                                .color(Color::srgb(0x6E8FA8)),
                        )
                        .child(
                            text("")
                                .w(122.0)
                                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                                .color(Color::srgb(0x36CFC9))
                                .align(rune::Align::End)
                                .truncate()
                                .live_text(sig.osc_controller.hover_readout()),
                        ),
                ),
        );

    let d_dual = col()
        .key("osc-bezel")
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(10.0)
        .radius(theme.border_radius_lg)
        .fill(Color::srgb(0x0E151E))
        .border(1.0, Color::srgb(0x243445))
        .child(scope_toolbar)
        .child(scope_canvas)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(14.0)
                .items_center()
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().w(10.0).h(3.0).radius(1.5).fill(Color::srgb(0xFADB14)))
                        .child(
                            text(format!("CH1  {:.1} V/div  ·  TRIG", sig.osc_ch1_vdiv))
                                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                                .color(Color::srgb(0xE6EEF5)),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().w(10.0).h(3.0).radius(1.5).fill(Color::srgb(0x36CFC9)))
                        .child(
                            text(format!("CH2  {:.1} V/div  ·  SYNC", sig.osc_ch2_vdiv))
                                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                                .color(Color::srgb(0xE6EEF5)),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().w(10.0).h(8.0).radius(1.5).fill(Color::srgb(0xFF4D4F).alpha(0.35)))
                        .child(
                            text(if is_zh { "外部扩展图层: AlarmBandLayer (±3.0 V)" } else { "Custom PlotLayer: AlarmBandLayer (±3.0 V)" })
                                .font(theme.font_sm())
                                .color(Color::srgb(0x8FA3B5)),
                        ),
                ),
        );

    // 2. `osc-stacked-lanes`: Independent vertical lanes via `ChannelLane::split`
    let lane0 = ChannelLane::split(0, 2, 0.08);
    let lane1 = ChannelLane::split(1, 2, 0.08);
    let stacked_plot = PlotCanvas::new("osc-stacked-plot")
        .controller(sig.osc_stacked_controller.clone())
        .preset(PlotVisualPreset::InstrumentDark)
        .height(230.0)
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
                        .color(Color::srgb(0x8FA3B5)),
                )
                .child(Tag::new("ChannelLane::split").color(TagColor::Processing).build(cx)),
        )
        .child(stacked_plot);

    let demos = vec![
        CodeBoxSpec::new(
            "osc-dual-channel",
            if is_zh { "双通道触发锁相示波器" } else { "Dual-Channel Triggered Oscilloscope" },
            if is_zh {
                "基于 antd_rune::plot 底座构建：10×8 刻度格网、自定义外部 AlarmBandLayer (±3.0 V)、CH1/CH2 亚采样边沿触发锁相、荧光晕影与可拖拽 T1/T2/V1/V2 游标。"
            } else {
                "Built atop antd_rune::plot: 10×8 graticule, custom AlarmBandLayer (±3.0 V), phase-locked sub-sample CH1/CH2 edge trigger, phosphor glow, and draggable A/B cursors."
            },
            r#"PlotCanvas::new("scope")
    .preset(PlotVisualPreset::InstrumentDark)
    .layer(GridLayer::new("grid", GridStyle::OscilloscopeGraticule { x_divs: 10, y_divs: 8, sub_divs: 5 }))
    .layer(AlarmBandLayer { id: "alarm".into(), threshold: 3.0 })
    .layer(TraceLayer::new("ch1", TraceSource::MultiRingChannel { ring, channel: 0, window_samples, trigger }))
    .layer(TraceLayer::new("ch2", TraceSource::MultiRingChannel { ring, channel: 1, window_samples, trigger }))
    .layer(CursorOverlayLayer::new("overlay"))
    .build(cx)"#,
            d_dual,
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
        ApiRow::new("GridStyle::OscilloscopeGraticule", if is_zh { "示波器主格网与中心十字细分刻度" } else { "Graticule divisions & center sub-ticks" }, "struct", "10×8 / 5"),
        ApiRow::new("TriggerConfig", if is_zh { "触发源通道、边沿、滞回与预触发比例" } else { "Trigger channel, edge, hysteresis & pre-ratio" }, "struct", "Rising / Auto"),
        ApiRow::new("TraceLayer::glow_alpha", if is_zh { "荧光晕影外扩描边透明度" } else { "Phosphor halo alpha" }, "f32", "0.0"),
        ApiRow::new("ChannelLane::split", if is_zh { "垂直多轨分区（支持独立量程）" } else { "Non-overlapping stacked vertical lanes" }, "fn", "full()"),
        ApiRow::new("PlotCursorPair", if is_zh { "T1/T2 与 V1/V2 双游标测量（ΔX / f / ΔY）" } else { "Dual A/B cursors with ΔX/f/ΔY helpers" }, "struct", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("PlotVisualPreset::InstrumentDark", if is_zh { "深色示波器面板配色与高对比荧光色板" } else { "Dark instrument bezel & phosphor palette" }, "enum", "-"),
        TokenRow::new("channel_palette", if is_zh { "CH1 黄 / CH2 青 / CH3 品红 等 6 通道默认色" } else { "6-channel trace color sequence" }, "[Color; 6]", "-"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
