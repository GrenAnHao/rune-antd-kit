//! Dedicated documentation page for the generic `antd_primitives::plot` engine
//! (`signal-plot-canvas`).

use std::sync::OnceLock;

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::{
    AxisConfig, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle, LayerChannel, PlotCanvas,
    PlotDragMode, PlotInteraction, PlotLayer, PlotLayerEntry, PlotPaintCtx, PlotVisualPreset,
    TraceLayer, TraceSource,
};
use antd_rune::prelude::*;
use rune::{Color, ElementShader, El, ImageFilter, LineCap, ShaderSpec, Shape, col, el, row, text};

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
    let chirp = sig.ensure_chirp_series();

    // 1. `spc-multi-layer`: Composable PlotLayer playground
    let controls = row()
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
                    Button::new(if sig.plot_show_grid {
                        if is_zh { "隐藏网格" } else { "Hide Grid" }
                    } else if is_zh {
                        "显示网格"
                    } else {
                        "Show Grid"
                    })
                    .size(ComponentSize::Small)
                    .button_type(if sig.plot_show_grid {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(|st: &mut GalleryState| {
                        st.signal.plot_show_grid = !st.signal.plot_show_grid;
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if sig.plot_show_band {
                        if is_zh { "隐藏警戒带" } else { "Hide Alarm Band" }
                    } else if is_zh {
                        "显示警戒带"
                    } else {
                        "Show Alarm Band"
                    })
                    .size(ComponentSize::Small)
                    .button_type(if sig.plot_show_band {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(|st: &mut GalleryState| {
                        st.signal.plot_show_band = !st.signal.plot_show_band;
                    })
                    .build(cx),
                )
                .child(
                    Button::new(if is_zh { "重置视图" } else { "Reset View" })
                        .size(ComponentSize::Small)
                        .on_press(|st: &mut GalleryState| {
                            st.signal.plot_ctrl.reset_viewport();
                        })
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    text("")
                        .w(196.0)
                        .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                        .color(theme.primary.base)
                        .align(rune::Align::End)
                        .truncate()
                        .live_text(sig.plot_ctrl.delta_readout()),
                )
                .child(
                    text("")
                        .w(132.0)
                        .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                        .color(theme.color_text_tertiary)
                        .align(rune::Align::End)
                        .truncate()
                        .live_text(sig.plot_ctrl.hover_readout()),
                ),
        );

    let mut layers: Vec<PlotLayerEntry> = Vec::new();
    if sig.plot_show_grid {
        layers.push(PlotLayerEntry::vector(
            GridLayer::new("spc-grid", GridStyle::Standard { x_lines: 5, y_lines: 4 }).show_zero_y(true),
        ));
    }
    if sig.plot_show_band {
        layers.push(PlotLayerEntry::vector(ThresholdBandLayer {
            id: "spc-band".into(),
            limit: 1.0,
        }));
    }
    layers.push(PlotLayerEntry::vector(
        TraceLayer::new("spc-chirp", TraceSource::Mipmap(chirp.clone()))
            .color(if sig.plot_preset == PlotVisualPreset::InstrumentDark {
                Color::srgb(0x36CFC9)
            } else {
                theme.primary.base
            })
            .stroke_width(1.6)
            .glow_alpha(if sig.plot_preset == PlotVisualPreset::InstrumentDark { 0.18 } else { 0.0 }),
    ));
    layers.push(PlotLayerEntry::vector(
        CursorOverlayLayer::new("spc-overlay")
            .show_crosshair(true)
            .show_playhead(false)
            .show_selection(true)
            .show_cursors(true)
            .show_trigger(false),
    ));

    let multi_plot = PlotCanvas::new("spc-main")
        .controller(sig.plot_ctrl.clone())
        .preset(sig.plot_preset)
        .height(220.0)
        .x_axis(AxisConfig::default().unit(AxisUnit::Seconds))
        .y_axis(AxisConfig::default().unit(AxisUnit::Voltage))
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
                "支持拖拽平移、滚轮围绕指针缩放、Ctrl+滚轮纵轴缩放、Shift+拖拽框选、双击复位与直接拖拽 T1/T2/V1/V2 游标。"
            } else {
                "Drag to pan, wheel to zoom X around pointer, Ctrl+wheel to zoom Y, Shift+drag to select range, double-click to reset, or drag A/B cursors directly."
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
            if is_zh { "分层可扩展绘图引擎（PlotLayer + PlotController）" } else { "Composable Layers & Live Controller" },
            if is_zh {
                "将背景网格、外部自定义 ThresholdBandLayer、数据轨迹与交互游标拆分到独立 LiveRev 通道，悬停与拖拽零 view() 重建。"
            } else {
                "Splits background grid, custom external ThresholdBandLayer, vector trace, and cursors onto independent LiveRev channels with zero view() rebuilds."
            },
            r#"PlotCanvas::new("plot")
    .controller(ctrl)
    .layer(GridLayer::new("grid", GridStyle::Standard { x_lines: 5, y_lines: 4 }))
    .layer(ThresholdBandLayer { id: "band".into(), limit: 1.0 })
    .layer(TraceLayer::new("chirp", TraceSource::Mipmap(series)))
    .layer(CursorOverlayLayer::new("overlay"))
    .build(cx)"#,
            d_multi,
        ),
        CodeBoxSpec::new(
            "spc-mipmap-lttb",
            if is_zh { "混合管线（Pixels 热力图 + WGSL Shader + 矢量叠加）" } else { "Hybrid Pipeline (Pixels + WGSL + Vector)" },
            if is_zh {
                "在同一 PlotCanvas 内同时叠加频谱热力纹理（El::pixels）、静态扫描线/暗角片段着色器（ElementShader, clock=false 保持 0 FPS 待机）与矢量 Mipmap 曲线。"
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
        ApiRow::new("PlotCanvas", if is_zh { "多通道高性能 GPU 绘图容器" } else { "Multi-layer GPU plot host" }, "antd_primitives::plot", "-"),
        ApiRow::new("PlotLayer / PlotLayerEntry", if is_zh { "自定义矢量/Pixels/WGSL 图层契约" } else { "Vector/Pixels/Shader layer contract" }, "trait / enum", "-"),
        ApiRow::new("PlotController", if is_zh { "三路 LiveRev + 定槽 LiveText 控制器" } else { "3-channel LiveRev + LiveText handle" }, "Clone", "-"),
        ApiRow::new("MipmapSeries", if is_zh { "8 叉 Min-Max-RMS LOD 金字塔" } else { "8-ary Min-Max-RMS LOD pyramid" }, "Clone + Send + Sync", "-"),
        ApiRow::new("CurveInterpolation", if is_zh { "Smooth（单调三次 Hermite）/ Linear 曲线插值" } else { "Smooth (monotone cubic Hermite) / Linear" }, "enum", "Smooth"),
        ApiRow::new("SignalRingBuffer / MultiChannelRing", if is_zh { "线程安全流式环形缓冲与亚采样触发" } else { "Thread-safe streaming ring & trigger" }, "Clone + Send + Sync", "-"),
        ApiRow::new("decimate_lttb / decimate_minmax_slice", if is_zh { "独立峰值保留与 LTTB 抽稀函数" } else { "Standalone decimators" }, "fn", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("PlotVisualPreset", if is_zh { "AntStandard / InstrumentDark 预设调色板" } else { "AntStandard / InstrumentDark presets" }, "enum", "AntStandard"),
        TokenRow::new("PlotTheme", if is_zh { "网格、游标、触发线与 6 通道默认色板" } else { "Grid, cursor, trigger & 6-channel palette" }, "struct", "-"),
        TokenRow::new("font_tabular", if is_zh { "等宽坐标轴刻度与 ΔX/ΔY 读数" } else { "Tabular axis ticks & delta HUD" }, "TextStyle", "'tnum' 1"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
