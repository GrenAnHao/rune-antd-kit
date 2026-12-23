//! Headless end-to-end integration tests for `antd_primitives::plot` and
//! `antd_desktop::AudioWaveform` + custom Oscilloscope `PlotCanvas`.

#![forbid(unsafe_code)]

use std::cell::Cell;
use std::rc::Rc;

use antd_rune::desktop::{
    AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode, AudioWaveformRegion,
};
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle, MipmapSeries,
    MultiChannelRing, PlotCanvas, PlotController, PlotCursorPair, PlotVisualPreset, TraceLayer,
    TraceSource, TriggerConfig, TriggerEdge, TriggerMode,
};
use antd_rune::prelude::*;
use antd_rune::testing::{MatrixConfig, RuneTestHarness, run_matrix_with};
use rune::{Color, Key, col};

#[test]
fn audio_waveform_1m_samples_scrub_select_zoom_and_escape_rollback() {
    #[derive(Clone, Default)]
    struct St {
        seek_calls: usize,
        last_seek: f64,
        last_sel: Option<(f64, f64)>,
    }

    let n = 1_000_000usize;
    let mut left = vec![0.0_f32; n];
    let mut right = vec![0.0_f32; n];
    for i in 0..n {
        let s = ((i as f32 * 0.015).sin()) * 0.7;
        left[i] = s;
        right[i] = s * 0.85;
    }
    let ch = vec![
        MipmapSeries::from_audio(left, 48_000.0),
        MipmapSeries::from_audio(right, 48_000.0),
    ];
    let dur = ch[0].x_range().max;
    let ctrl = PlotController::new(PlotViewport::new(
        AxisRange::new(0.0, dur),
        AxisRange::new(-1.0, 1.0),
    ));
    let view_builds = Rc::new(Cell::new(0usize));
    let vb_clone = Rc::clone(&view_builds);
    let ctrl_view = ctrl.clone();

    let mut h = RuneTestHarness::new(
        St::default(),
        move |_, cx| {
            vb_clone.set(vb_clone.get() + 1);
            let aw = AudioWaveform::new("e2e-aw")
                .controller(ctrl_view.clone())
                .mipmap_channels(ch.clone())
                .mode(AudioWaveformMode::Mirror)
                .channel_layout(AudioWaveformChannelLayout::Stacked)
                .height(180.0)
                .default_playhead_secs(5.0)
                .default_selection_secs(Some((2.0, 4.0)))
                .regions([AudioWaveformRegion::new("r1", 6.0, 10.0, Color::srgb(0x1677FF))])
                .on_seek::<St>(|st, ph, tx| {
                    st.seek_calls += 1;
                    st.last_seek = ph;
                    tx.live_only();
                })
                .on_selection_change::<St>(|st, sel, tx| {
                    st.last_sel = sel;
                    tx.live_only();
                })
                .build(cx);
            col().size(800.0, 320.0).child(aw)
        },
        (800.0, 320.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();

    let surf_key = "e2e-aw-plot/surface";
    let surf_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(surf_key))
        .expect("waveform surface")
        .rect;

    // 1. Scrub playhead by dragging on the surface
    let ph_before = ctrl.playhead_x().unwrap_or(0.0);
    h.drag_key(surf_key, (120.0, 0.0), 4);
    let ph_after = ctrl.playhead_x().unwrap_or(0.0);
    assert!(ph_after > ph_before, "drag scrub should advance playhead: {ph_before} -> {ph_after}");
    assert!(h.state().seek_calls > 0);

    // 2. Escape mid-drag rolls back playhead to drag-start position
    let ph_pre_cancel = ctrl.playhead_x().unwrap_or(0.0);
    h.drag_and_cancel_with_escape(surf_key, (160.0, 0.0), 4);
    let ph_post_cancel = ctrl.playhead_x().unwrap_or(0.0);
    assert!(
        (ph_post_cancel - ph_pre_cancel).abs() < 0.05,
        "Escape should roll back playhead: before={ph_pre_cancel}, after={ph_post_cancel}"
    );

    // 3. Hover pointer updates overlay_rev & hover_readout with zero view rebuilds
    let builds_before = view_builds.get();
    let ov_before = ctrl.overlay_rev().get();
    let bg_before = ctrl.bg_rev().get();
    h.runtime_mut().pointer_move(surf_rect[0] + 150.0, surf_rect[1] + 60.0);
    h.pump_frames(2, 0.016);
    assert!(ctrl.overlay_rev().get() > ov_before);
    assert_eq!(ctrl.bg_rev().get(), bg_before);
    assert!(!ctrl.hover_readout().get().is_empty());
    assert_eq!(view_builds.get(), builds_before);

    // 4. Wheel zoom preserves anchored timestamp under pointer
    let zoom_x = surf_rect[0] + surf_rect[2] * 0.35;
    let zoom_y = surf_rect[1] + surf_rect[3] * 0.5;
    let vp_before = ctrl.viewport();
    let local_x = zoom_x - surf_rect[0];
    let anchor_t = vp_before.x.min + (f64::from(local_x) / f64::from(surf_rect[2])) * vp_before.x.span();
    h.runtime_mut().wheel_event(rune::WheelEvent::new(0.0, 120.0).at(zoom_x, zoom_y));
    h.pump_frames(2, 0.016);
    let vp_after = ctrl.viewport();
    assert!(vp_after.x.span() < vp_before.x.span(), "wheel up should zoom in");
    let u_after = (anchor_t - vp_after.x.min) / vp_after.x.span();
    assert!((u_after - 0.35).abs() < 0.02, "anchor drifted: u_after={u_after}");

    // 5. Reset zoom via toolbar reset button, verify zero sticky mouse focus, then Tab + ArrowRight
    h.click_key("e2e-aw-zoom-reset");
    h.pump_frames(2, 0.016);
    assert!((ctrl.viewport().x.span() - dur).abs() < 0.01);
    h.assert_no_sticky_mouse_focus();

    for _ in 0..8 {
        if h.runtime().presented_focus_key() == Some(surf_key) {
            break;
        }
        h.press_key(Key::Tab);
        h.pump_frames(1, 0.016);
    }
    assert_eq!(
        h.runtime().presented_focus_key(),
        Some(surf_key),
        "Tab navigation should reach plot surface"
    );
    let ph_kb_before = ctrl.playhead_x().unwrap_or(0.0);
    h.press_key(Key::Right);
    h.pump_frames(1, 0.016);
    assert!(ctrl.playhead_x().unwrap_or(0.0) > ph_kb_before);

    h.assert_no_duplicate_keys();
}

#[test]
fn live_ring_zero_rebuild_and_zero_fps_idle() {
    let ring = MultiChannelRing::new(2, 4096, 8_000.0);
    let seed: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.08).sin()).collect();
    ring.push_planar(&[&seed, &seed]);
    let view_builds = Rc::new(Cell::new(0usize));
    let vb = Rc::clone(&view_builds);
    let ring_v = ring.clone();

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            vb.set(vb.get() + 1);
            let aw = AudioWaveform::new("e2e-live")
                .live_ring(ring_v.clone(), 0.25)
                .playing(false)
                .height(140.0)
                .build(cx);
            col().size(640.0, 260.0).child(aw)
        },
        (640.0, 260.0),
    );
    h.pump_frames(4, 0.016);
    let builds_before = view_builds.get();
    let rev_before = ring.live_rev().get();

    ring.push_planar(&[&seed[..256], &seed[..256]]);
    h.pump_frames(2, 0.016);
    assert!(ring.live_rev().get() > rev_before);
    assert_eq!(view_builds.get(), builds_before);
    h.assert_motion_curve_and_zero_fps_idle("e2e-live-plot/surface", 0.016, 0.5);
}

#[test]
fn waveform_and_oscilloscope_8way_matrix() {
    let samples: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.8).collect();
    let ring = MultiChannelRing::new(2, 2048, 20_000.0);
    ring.push_planar(&[&samples, &samples]);

    let report = run_matrix_with(
        MatrixConfig {
            viewport: (920.0, 680.0),
            ..MatrixConfig::default()
        },
        |_| (),
        move |_, cx| {
            let aw = AudioWaveform::new("mx-aw")
                .stereo_samples(samples.clone(), samples.clone(), 48_000.0)
                .mode(AudioWaveformMode::Bars)
                .height(120.0)
                .build(cx);

            let osc_ctrl = PlotController::for_key(
                cx,
                "mx-osc",
                PlotViewport::new(AxisRange::new(0.0, 0.02), AxisRange::new(-4.0, 4.0)),
            );
            osc_ctrl.set_cursors(PlotCursorPair {
                x_a: Some(0.004),
                x_b: Some(0.012),
                y_a: Some(1.5),
                y_b: Some(-1.5),
            });
            osc_ctrl.set_trigger_level(Some(0.5));
            let trig = TriggerConfig {
                channel: 0,
                edge: TriggerEdge::Rising,
                mode: TriggerMode::Auto,
                level: 0.5,
                hysteresis: 0.05,
                pre_trigger_ratio: 0.25,
                holdoff_samples: 0,
            };
            let scope = PlotCanvas::new("mx-osc")
                .controller(osc_ctrl)
                .preset(PlotVisualPreset::InstrumentDark)
                .height(180.0)
                .x_axis(AxisConfig::default().unit(AxisUnit::Seconds))
                .y_axis(AxisConfig::default().unit(AxisUnit::Voltage))
                .layer(GridLayer::new(
                    "mx-grid",
                    GridStyle::OscilloscopeGraticule {
                        x_divs: 10,
                        y_divs: 8,
                        sub_divs: 5,
                    },
                ))
                .layer(TraceLayer::new(
                    "mx-ch1",
                    TraceSource::MultiRingChannel {
                        ring: ring.clone(),
                        channel: 0,
                        window_samples: 400,
                        trigger: Some(trig),
                    },
                ))
                .layer(CursorOverlayLayer::new("mx-ov"))
                .build(cx);

            col().w_full().gap(16.0).child(aw).child(scope)
        },
        |h, _variant| {
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(h.next_wake().is_none(), "static plot matrix cell must idle at 0 FPS");
        },
    );
    assert_eq!(report.variants.len(), 8);
}
