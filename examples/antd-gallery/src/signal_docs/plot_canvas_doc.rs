//! Upgraded documentation page for `antd_primitives::plot::PlotCanvas` (`signal-plot-canvas`)
//! highlighting dual Y-axes (`Left | Right`), `Linear`/`Log10` independent axis scales,
//! draggable `C1`/`C2` cursors (`ΔX` / `ΔY` / `1/ΔX Hz` / `Slope`), and Box-Zoom + double-click reset.

use std::sync::OnceLock;

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisScale, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle,
    LayerChannel, PlotCanvas, PlotDragMode, PlotInteraction, PlotLayer, PlotLayerEntry,
    PlotPaintCtx, PlotVisualPreset, TraceLayer, TraceSource, YAxisSide,
};
use antd_rune::prelude::*;
use rune::{Color, El, ElementShader, ImageFilter, LineCap, ShaderSpec, Shape, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

const SCANLINE_VIGNETTE_WGSL: &str = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let d = in.uv - vec2<f32>(0.5, 0.5);
    let vig = clamp(dot(d, d) * 1.15, 0.0, 0.42);
    let scan = 0.04 * (0.5 + 0.5 * sin(in.uv.y * u_rune.pixel_size.y * 1.5));
    let alpha = clamp(vig * 0.55 + scan, 0.0, 0.35);
    return rune_from_srgb(vec4<f32>(0.02, 0.05, 0.09, alpha));
}
"#;

fn scanline_shader() -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC
        .get_or_init(|| ShaderSpec::new(SCANLINE_VIGNETTE_WGSL))
        .clone();
    ElementShader::new(spec).clock(false)
}

/// Custom third-party layer proving arbitrary user extensions plug straight into `PlotCanvas`.
struct ThresholdBandLayer {
    id: String,
    limit: f64,
}

impl PlotLayer for ThresholdBandLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        let warn = Color::srgb(0xFF4D4F);
        let y_hi = ctx.transform.y_to_px(self.limit).clamp(0.0, h);
        let y_lo = ctx.transform.y_to_px(-self.limit).clamp(0.0, h);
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
    let chirp = if sig.plot_x_scale == AxisScale::Log10 || sig.plot_y_scale == AxisScale::Log10 {
        sig.ensure_log_series()
    } else {
        sig.ensure_chirp_series()
    };
    let right_series = sig.ensure_right_axis_series();

    // 1. `spc-multi-layer`: Dual Y-Axis, Log10, Box-Zoom & C1/C2 Slope Cursors
    let controls = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .justify_between()
        .child(
            row()
                .flex_wrap()
                .gap(5.0)
                .items_center()
                .child(
                    Button::new(if sig.plot_preset == PlotVisualPreset::AntStandard {
                        if is_zh { "仪表暗色" } else { "Instrument Dark" }
                    } else if is_zh {
                        "Ant 自适应"
                    } else {
                        "Ant Standard"
                    })
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| {
                        st.signal.plot_preset = match st.signal.plot_preset {
                            PlotVisualPreset::AntStandard => PlotVisualPreset::InstrumentDark,
                            PlotVisualPreset::InstrumentDark => PlotVisualPreset::AntStandard,
                        };
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if sig.plot_dual_y {
                        if is_zh { "双 Y 轴开" } else { "Dual-Y ON" }
                    } else if is_zh {
                        "双 Y 轴关"
                    } else {
                        "Dual-Y OFF"
                    })
                    .size(ComponentSize::Small)
                    .button_type(if sig.plot_dual_y {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(|st: &mut GalleryState| st.signal.plot_dual_y = !st.signal.plot_dual_y)
                    .build(cx),
                )
                .child(
                    Button::new(if sig.plot_x_scale == AxisScale::Log10 { "X: Log10" } else { "X: Linear" })
                        .size(ComponentSize::Small)
                        .button_type(if sig.plot_x_scale == AxisScale::Log10 {
                            ButtonType::Primary
                        } else {
                            ButtonType::Default
                        })
                        .on_press(|st: &mut GalleryState| {
                            st.signal.plot_x_scale = match st.signal.plot_x_scale {
                                AxisScale::Linear => AxisScale::Log10,
                                AxisScale::Log10 => AxisScale::Linear,
                            };
                            let mut vp = st.signal.plot_ctrl.viewport();
                            vp.x = if st.signal.plot_x_scale == AxisScale::Log10 {
                                AxisRange::new(0.05, 2.0)
                            } else {
                                AxisRange::new(0.0, 2.0)
                            };
                            vp.x_scale = st.signal.plot_x_scale;
                            st.signal.plot_ctrl.set_viewport(vp);
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if sig.plot_y_scale == AxisScale::Log10 { "Y: Log10" } else { "Y: Linear" })
                        .size(ComponentSize::Small)
                        .button_type(if sig.plot_y_scale == AxisScale::Log10 {
                            ButtonType::Primary
                        } else {
                            ButtonType::Default
                        })
                        .on_press(|st: &mut GalleryState| {
                            st.signal.plot_y_scale = match st.signal.plot_y_scale {
                                AxisScale::Linear => AxisScale::Log10,
                                AxisScale::Log10 => AxisScale::Linear,
                            };
                            let mut vp = st.signal.plot_ctrl.viewport();
                            vp.y = if st.signal.plot_y_scale == AxisScale::Log10 {
                                AxisRange::new(0.1, 2.0)
                            } else {
                                AxisRange::new(-1.5, 1.5)
                            };
                            vp.y_scale = st.signal.plot_y_scale;
                            st.signal.plot_ctrl.set_viewport(vp);
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if sig.plot_drag_mode == PlotDragMode::BoxZoom {
                        if is_zh { "框选缩放" } else { "Box Zoom" }
                    } else if is_zh {
                        "平移"
                    } else {
                        "Pan"
                    })
                    .size(ComponentSize::Small)
                    .button_type(if sig.plot_drag_mode == PlotDragMode::BoxZoom {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(|st: &mut GalleryState| {
                        st.signal.plot_drag_mode = match st.signal.plot_drag_mode {
                            PlotDragMode::Pan => PlotDragMode::BoxZoom,
                            _ => PlotDragMode::Pan,
                        };
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if sig.plot_show_band {
                        if is_zh { "警戒带" } else { "Alarm Band" }
                    } else if is_zh {
                        "无警戒带"
                    } else {
                        "No Band"
                    })
                    .size(ComponentSize::Small)
                    .on_press(|st: &mut GalleryState| st.signal.plot_show_band = !st.signal.plot_show_band)
                    .build(cx),
                )
                .child(
                    Button::new(if is_zh { "复位视图" } else { "Reset" })
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            st.signal.plot_ctrl.reset_viewport();
                        })
                        .build(cx),
                ),
        );

    let mut layers: Vec<PlotLayerEntry> = Vec::new();
    if sig.plot_show_grid {
        layers.push(PlotLayerEntry::vector(
            GridLayer::new("spc-grid", GridStyle::Standard { x_lines: 5, y_lines: 4 }).show_zero_y(true),
        ));
    }
    if sig.plot_show_band && sig.plot_y_scale == AxisScale::Linear {
        layers.push(PlotLayerEntry::vector(ThresholdBandLayer {
            id: "spc-band".into(),
            limit: 1.0,
        }));
    }
    layers.push(PlotLayerEntry::vector(
        TraceLayer::new("spc-chirp", TraceSource::Mipmap(chirp.clone()))
            .y_axis(YAxisSide::Left)
            .color(if sig.plot_preset == PlotVisualPreset::InstrumentDark {
                Color::srgb(0x36CFC9)
            } else {
                theme.primary.base
            })
            .stroke_width(1.6)
            .glow_alpha(if sig.plot_preset == PlotVisualPreset::InstrumentDark { 0.18 } else { 0.0 }),
    ));
    if sig.plot_dual_y {
        layers.push(PlotLayerEntry::vector(
            TraceLayer::new("spc-right-db", TraceSource::Mipmap(right_series))
                .y_axis(YAxisSide::Right)
                .color(if sig.plot_preset == PlotVisualPreset::InstrumentDark {
                    Color::srgb(0xFAAD14)
                } else {
                    Color::srgb(0x08979C)
                })
                .stroke_width(1.45),
        ));
    }
    layers.push(PlotLayerEntry::vector(
        CursorOverlayLayer::new("spc-overlay")
            .show_crosshair(true)
            .show_playhead(false)
            .show_selection(true)
            .show_cursors(true)
            .show_trigger(false),
    ));

    let y_right_cfg = if sig.plot_dual_y {
        AxisConfig::default()
            .unit(AxisUnit::Decibels)
            .range(AxisRange::new(-40.0, 10.0))
    } else {
        AxisConfig::hidden()
    };

    let multi_plot = PlotCanvas::new("spc-main")
        .controller(sig.plot_ctrl.clone())
        .preset(sig.plot_preset)
        .height(230.0)
        .show_cursor_bar(true)
        .x_axis(AxisConfig::default().unit(AxisUnit::Seconds).scale(sig.plot_x_scale))
        .y_axis(AxisConfig::default().unit(AxisUnit::Voltage).scale(sig.plot_y_scale))
        .y_axis_right(y_right_cfg)
        .interaction(PlotInteraction {
            primary_drag: sig.plot_drag_mode,
            shift_drag: PlotDragMode::BoxZoom,
            wheel_zoom_x: true,
            ctrl_wheel_zoom_y: true,
            double_click_reset: true,
            enable_crosshair: true,
            enable_cursor_drag: true,
            keyboard_nav: true,
        })
        .layers(layers)
        .build(cx);

    let d_multi = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(controls)
        .child(multi_plot)
        .child(
            text(if is_zh {
                "支持双 Y 轴（左 V / 右 dB）、X/Y 独立 Linear/Log10 对数刻度、框选缩放（Shift+拖拽或切换框选模式，Escape 取消）、双击复位与 C1/C2 游标实时计算 ΔX / ΔY / 1/ΔX / Slope。"
            } else {
                "Supports dual Y axes (Left V / Right dB), independent Linear/Log10 scales, Box-Zoom drag (Escape cancels), double-click reset, and C1/C2 cursors reporting ΔX, ΔY, 1/ΔX (Hz), and Slope."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        );

    // 2. `spc-mipmap-lttb`: Hybrid Pixels + WGSL ElementShader + Vector MipmapSeries composition
    let hybrid_plot = PlotCanvas::new("spc-hybrid")
        .controller(sig.plot_hybrid_ctrl.clone())
        .preset(PlotVisualPreset::InstrumentDark)
        .height(190.0)
        .x_axis(AxisConfig::default().unit(AxisUnit::Seconds))
        .y_axis(AxisConfig::default().unit(AxisUnit::Plain))
        .layer_entry(PlotLayerEntry::pixels_with(
            "spc-heatmap",
            sig.plot_heatmap_pixels.0.clone(),
            ImageFilter::Linear,
            0.90,
        ))
        .layer_entry(PlotLayerEntry::shader("spc-scanline", scanline_shader()))
        .layer(GridLayer::new(
            "spc-hybrid-grid",
            GridStyle::Standard { x_lines: 5, y_lines: 4 },
        ))
        .layer(
            TraceLayer::new("spc-hybrid-trace", TraceSource::Mipmap(chirp))
                .color(Color::srgb(0xFFFFFF).alpha(0.92))
                .stroke_width(1.35),
        )
        .layer(
            CursorOverlayLayer::new("spc-hybrid-ov")
                .show_crosshair(true)
                .show_playhead(false)
                .show_selection(true)
                .show_cursors(false)
                .show_trigger(false),
        )
        .build(cx);

    let d_hybrid = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .child(Tag::new("Pixels Spectrogram").color(TagColor::Processing).build(cx))
                .child(Tag::new("WGSL ElementShader (clock=false)").color(TagColor::Success).build(cx))
                .child(Tag::new("MipmapSeries Vector Overlay").color(TagColor::Warning).build(cx)),
        )
        .child(
            el().w_full()
                .min_w(0.0)
                .padding(10.0)
                .radius(theme.border_radius_lg)
                .fill(Color::srgb(0x0E151E))
                .border(1.0, Color::srgb(0x243445))
                .child(hybrid_plot),
        );

    let demos = vec![
        CodeBoxSpec::new(
            "spc-multi-layer",
            if is_zh { "双 Y 轴、对数刻度、框选缩放与斜率游标" } else { "Dual-Y, Log10, Box-Zoom & Slope Cursors" },
            if is_zh {
                "将左右双 Y 轴、对数主次网格、框选缩放（Escape 回滚）与 C1/C2 测量条（ΔX / 1/ΔX / ΔY / ΔY÷ΔX）统一在零重建 LiveRev 管线内。"
            } else {
                "Unifies independent Left/Right Y axes, Log10 decade grids, Box-Zoom with Escape rollback, and C1/C2 cursor slope HUD on zero-rebuild LiveRev channels."
            },
            r#"PlotCanvas::new("plot")
    .controller(ctrl)
    .show_cursor_bar(true)
    .x_axis(AxisConfig::default().unit(AxisUnit::Seconds).scale(AxisScale::Log10))
    .y_axis_right(AxisConfig::default().unit(AxisUnit::Decibels).range(AxisRange::new(-40.0, 10.0)))
    .layer(TraceLayer::new("v", TraceSource::Mipmap(s0)).y_axis(YAxisSide::Left))
    .layer(TraceLayer::new("db", TraceSource::Mipmap(s1)).y_axis(YAxisSide::Right))
    .build(cx)"#,
            d_multi,
        ),
        CodeBoxSpec::new(
            "spc-mipmap-lttb",
            if is_zh { "混合管线（Pixels 热力图 + WGSL + 矢量）" } else { "Hybrid Pipeline (Pixels + WGSL + Vector)" },
            if is_zh {
                "在同一 PlotCanvas 内叠加频谱热力纹理、静态 WGSL 扫描线着色器（clock=false 保持 0 FPS 待机）与矢量 Mipmap 曲线。"
            } else {
                "Composes a spectrogram pixel buffer, static WGSL vignette/scanline shader (clock=false for 0-FPS idle), and vector MipmapSeries trace inside one PlotCanvas."
            },
            r#"PlotCanvas::new("hybrid")
    .layer_entry(PlotLayerEntry::pixels_with("heatmap", pixels, ImageFilter::Linear, 0.9))
    .layer_entry(PlotLayerEntry::shader("scanline", ElementShader::new(wgsl).clock(false)))
    .layer(TraceLayer::new("trace", TraceSource::Mipmap(series)))
    .build(cx)"#,
            d_hybrid,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("y_axis_right", if is_zh { "独立右副轴量程、刻度与单位" } else { "Independent right Y-axis config" }, "AxisConfig", "hidden"),
        ApiRow::new("YAxisSide::Left | Right", if is_zh { "轨迹绑定主轴或副轴" } else { "Bind TraceLayer to Left or Right Y" }, "enum", "Left"),
        ApiRow::new("AxisScale::Linear | Log10", if is_zh { "X/Y 独立对数刻度与主次网格" } else { "Independent Linear/Log10 scale" }, "enum", "Linear"),
        ApiRow::new("PlotDragMode::BoxZoom", if is_zh { "框选放大与 Escape 取消" } else { "Box-zoom drag & Escape cancel" }, "enum", "Pan"),
        ApiRow::new("show_cursor_bar", if is_zh { "C1/C2 顶部测量条（ΔX / 1/ΔX / ΔY / Slope）" } else { "Top C1/C2 delta & slope bar" }, "bool", "false"),
        ApiRow::new("PlotCursorPair::slope", if is_zh { "计算 (y_b - y_a) / (x_b - x_a)" } else { "Compute cursor slope" }, "fn", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("PlotVisualPreset", if is_zh { "AntStandard / InstrumentDark 预设调色板" } else { "AntStandard / InstrumentDark presets" }, "enum", "AntStandard"),
        TokenRow::new("generate_log10_ticks", if is_zh { "对数主次网格刻度生成器" } else { "Log10 decade tick generator" }, "fn", "-"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
