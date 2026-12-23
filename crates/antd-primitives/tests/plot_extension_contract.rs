//! External black-box contract test for `antd_primitives::plot`.
//!
//! Strictly depends ONLY on `antd_primitives`, `antd_tokens`, and `rune` — proving third-party
//! crates can author custom `PlotLayer`s, stream from background threads via `SignalRingBuffer` /
//! `MultiChannelRing` with zero `view()` rebuilds, attach `Pixels` & `ElementShader` layers, and
//! rest cleanly at 0 FPS idle.

#![forbid(unsafe_code)]

use std::cell::Cell;
use std::rc::Rc;

use antd_primitives::plot::{
    AxisConfig, AxisRange, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle, LayerChannel,
    PlotCanvas, PlotController, PlotLayer, PlotLayerEntry, PlotPaintCtx, PlotViewport,
    PlotVisualPreset, SignalRingBuffer, TraceLayer, TraceSource, TriggerConfig, TriggerEdge,
    TriggerMode,
};
use antd_primitives::testing::RuneTestHarness;
use rune::{Color, ElementShader, Pixels, Shape, col};

struct ThresholdBandLayer {
    id: String,
    limit: f64,
    paint_count: Rc<Cell<usize>>,
}

impl PlotLayer for ThresholdBandLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Background
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        self.paint_count.set(self.paint_count.get() + 1);
        let [w, h] = ctx.size;
        let y_hi = ctx.transform.y_to_px(self.limit).clamp(0.0, h);
        shape = shape.rect([0.0, 0.0, w, y_hi], Color::srgb(0xFF4D4F).alpha(0.15));
        shape
    }
}

#[test]
fn external_custom_layer_streaming_thread_pixels_and_shader_contract() {
    let ring = SignalRingBuffer::new(2048, 10_000.0);
    let init_data: Vec<f32> = (0..512).map(|i| (i as f32 * 0.1).sin()).collect();
    ring.push_slice(&init_data);

    let vp = PlotViewport::new(AxisRange::new(0.0, 0.05), AxisRange::new(-2.0, 2.0));
    let ctrl = PlotController::new(vp);
    let paints = Rc::new(Cell::new(0usize));
    let view_builds = Rc::new(Cell::new(0usize));

    let bg_pixels = Pixels::from_rgba(2, 2, vec![16, 24, 32, 80, 16, 24, 32, 80, 16, 24, 32, 80, 16, 24, 32, 80]);
    let shader = ElementShader::new(
        "@fragment fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> { return vec4<f32>(0.0, 0.0, 0.0, 0.0); }",
    );

    let ring_view = ring.clone();
    let ctrl_view = ctrl.clone();
    let paints_view = Rc::clone(&paints);
    let vb_view = Rc::clone(&view_builds);
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            vb_view.set(vb_view.get() + 1);
            let canvas = PlotCanvas::new("ext-plot")
                .controller(ctrl_view.clone())
                .preset(PlotVisualPreset::InstrumentDark)
                .height(220.0)
                .x_axis(AxisConfig::default().unit(AxisUnit::Seconds))
                .y_axis(AxisConfig::default().unit(AxisUnit::Voltage))
                .layer(GridLayer::new(
                    "ext-grid",
                    GridStyle::OscilloscopeGraticule {
                        x_divs: 10,
                        y_divs: 8,
                        sub_divs: 5,
                    },
                ))
                .layer(ThresholdBandLayer {
                    id: "ext-thresh".into(),
                    limit: 1.0,
                    paint_count: Rc::clone(&paints_view),
                })
                .layer_entry(PlotLayerEntry::pixels("ext-px", bg_pixels.clone()))
                .layer_entry(PlotLayerEntry::shader("ext-sh", shader.clone()))
                .layer(TraceLayer::new(
                    "ext-trace",
                    TraceSource::Ring {
                        ring: ring_view.clone(),
                        window_samples: 256,
                        trigger: Some(TriggerConfig {
                            channel: 0,
                            edge: TriggerEdge::Rising,
                            mode: TriggerMode::Auto,
                            level: 0.0,
                            hysteresis: 0.05,
                            pre_trigger_ratio: 0.25,
                            holdoff_samples: 0,
                        }),
                    },
                ))
                .layer(CursorOverlayLayer::new("ext-overlay"))
                .build(cx);
            col().size(640.0, 280.0).child(canvas)
        },
        (640.0, 280.0),
    );

    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();
    let builds_before = view_builds.get();
    let rev_before = ring.live_rev().get();

    // Push samples from a background OS thread — must advance LiveRev without view rebuilds.
    let ring_bg = ring.clone();
    std::thread::spawn(move || {
        let burst: Vec<f32> = (0..128).map(|i| (i as f32 * 0.2).cos()).collect();
        ring_bg.push_slice(&burst);
    })
    .join()
    .expect("producer thread joined");

    h.pump_frames(3, 0.016);
    assert!(ring.live_rev().get() > rev_before);
    assert_eq!(
        view_builds.get(),
        builds_before,
        "streaming ring push must never rebuild view()"
    );

    // Moving hover cursor updates only overlay_rev and hover_readout with zero view rebuilds.
    let ov_before = ctrl.overlay_rev().get();
    let bg_before = ctrl.bg_rev().get();
    ctrl.set_hover_px(Some([200.0, 100.0]));
    h.pump_frames(2, 0.016);
    assert!(ctrl.overlay_rev().get() > ov_before);
    assert_eq!(ctrl.bg_rev().get(), bg_before);
    assert!(!ctrl.hover_readout().get().is_empty());
    assert_eq!(view_builds.get(), builds_before);
    h.assert_motion_curve_and_zero_fps_idle("ext-plot/surface", 0.016, 0.5);
}
