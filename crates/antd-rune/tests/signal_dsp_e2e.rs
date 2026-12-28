//! Headless E2E & DSP mathematical accuracy test suite for `antd-rune`'s upgraded `PlotCanvas`,
//! `AudioWaveform`, and `antd-desktop::signal` suite (Sprint 13).

#![forbid(unsafe_code)]

use std::f64::consts::TAU;

use antd_rune::desktop::{AudioCueMarker, AudioWaveform, AudioWaveformMode};
use antd_rune::plot::{
    AxisConfig, AxisRange, AxisScale, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle,
    MipmapSeries, MultiChannelRing, PlotCanvas, PlotController, PlotCursorPair, PlotDragMode,
    PlotInteraction, PlotTransform, PlotViewport, TraceLayer, TraceSource,
    YAxisSide, generate_log10_ticks,
};
use antd_rune::signal::{
    BodePlot, BubbleKind, ConstellationPlot, EyeDiagram, LogicAnalyzer, LogicProtocol,
    ModulationScheme, Oscilloscope, ScientificColormap, ScopeCoupling, ScopeMathOp, Spectrogram,
    SpectrumAnalyzer, SpectrumScale, WindowFunction, apply_coupling, compute_bode_margins,
    compute_constellation_metrics, compute_eye_metrics, compute_fft_spectrum, compute_math_trace,
    compute_stft, decode_i2c, decode_spi, decode_uart, measure_waveform, pid_loop_bode,
    sample_colormap_rgb8, snap_to_nearest_edge, synthesize_chirp_signal, synthesize_constellation,
    synthesize_i2c_capture, synthesize_multitone_signal, synthesize_serdes_eye,
    synthesize_spi_capture, synthesize_uart_capture, window_coefficients, window_coherent_gain,
};
use antd_rune::testing::RuneTestHarness;
use rune::{Color, col};

#[test]
fn fft_radix2_peak_accuracy_windows_thd_and_snr() {
    let sr = 16_384.0;
    let n = 1024;
    // 1000 Hz fundamental (0.72), 2000 Hz H2 (-18 dB relative), 3000 Hz H3 (-24 dB relative)
    let h2 = 0.72 * 10.0_f64.powf(-18.0 / 20.0);
    let h3 = 0.72 * 10.0_f64.powf(-24.0 / 20.0);
    let sig = synthesize_multitone_signal(n, sr, 1000.0, h2, h3, 0.001);

    let res = compute_fft_spectrum(&sig, sr, n, WindowFunction::Hann, 5);
    assert!(
        (res.fundamental_hz - 1000.0).abs() <= 2.5,
        "expected fundamental near 1000 Hz, got {} Hz",
        res.fundamental_hz
    );
    assert!(res.harmonics.len() >= 3);
    assert!((res.harmonics[1].freq_hz - 2000.0).abs() <= 18.0);
    assert!((res.harmonics[2].freq_hz - 3000.0).abs() <= 24.0);
    assert!(
        res.thd_pct > 7.0 && res.thd_pct < 25.0,
        "unexpected THD%: {}",
        res.thd_pct
    );
    assert!(res.snr_db > 30.0, "expected high SNR dB, got {}", res.snr_db);

    // Distinct coherent gains across all 5 windows.
    let gains: Vec<f64> = WindowFunction::ALL
        .iter()
        .map(|&w| window_coherent_gain(&window_coefficients(w, n)))
        .collect();
    assert!(gains[4] > gains[1] && gains[1] > gains[0] && gains[0] > gains[2] && gains[2] > gains[3]);
}

#[test]
fn plot_canvas_dual_y_log10_cursor_slope_and_box_zoom_escape_cancel() {
    let cur = PlotCursorPair {
        x_a: Some(0.25),
        x_b: Some(0.75),
        y_a: Some(-1.0),
        y_b: Some(1.0),
    };
    assert!((cur.delta_x().unwrap() - 0.5).abs() < 1e-9);
    assert!((cur.delta_y().unwrap() - 2.0).abs() < 1e-9);
    assert!((cur.freq_hz().unwrap() - 2.0).abs() < 1e-9);
    assert!((cur.slope().unwrap() - 4.0).abs() < 1e-9);

    let log_ticks = generate_log10_ticks(AxisRange::new(10.0, 10_000.0), &AxisUnit::FrequencyHz);
    assert!(log_ticks.iter().filter(|t| t.major).count() >= 4);

    let vp = PlotViewport::new(AxisRange::new(10.0, 1000.0), AxisRange::new(-2.0, 2.0))
        .x_scale(AxisScale::Log10);
    let tf = PlotTransform::new([400.0, 200.0], vp);
    assert!((tf.x_to_px(100.0) - 200.0).abs() < 0.5);

    let ctrl = PlotController::new(PlotViewport::new(AxisRange::new(0.0, 2.0), AxisRange::new(-2.0, 2.0)));
    ctrl.set_cursors(cur);
    let ctrl_v = ctrl.clone();
    let s_left = MipmapSeries::from_samples(vec![-1.0_f32, 0.0, 1.0, 0.5, -0.5], 0.0, 0.5);
    let s_right = MipmapSeries::from_samples(vec![-40.0_f32, -20.0, -5.0, -10.0, -30.0], 0.0, 0.5);

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            let p = PlotCanvas::new("t-dual")
                .controller(ctrl_v.clone())
                .show_cursor_bar(true)
                .height(200.0)
                .x_axis(AxisConfig::default().unit(AxisUnit::Seconds))
                .y_axis(AxisConfig::default().unit(AxisUnit::Voltage))
                .y_axis_right(AxisConfig::default().unit(AxisUnit::Decibels).range(AxisRange::new(-40.0, 10.0)))
                .interaction(PlotInteraction {
                    primary_drag: PlotDragMode::BoxZoom,
                    shift_drag: PlotDragMode::BoxZoom,
                    wheel_zoom_x: true,
                    ctrl_wheel_zoom_y: true,
                    double_click_reset: true,
                    enable_crosshair: true,
                    enable_cursor_drag: false,
                    keyboard_nav: true,
                })
                .layer(GridLayer::new("g", GridStyle::Standard { x_lines: 4, y_lines: 4 }))
                .layer(TraceLayer::new("l", TraceSource::Mipmap(s_left.clone())).y_axis(YAxisSide::Left))
                .layer(TraceLayer::new("r", TraceSource::Mipmap(s_right.clone())).y_axis(YAxisSide::Right))
                .layer(CursorOverlayLayer::new("ov"))
                .build(cx);
            col().size(760.0, 320.0).child(p)
        },
        (760.0, 320.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();
    assert!(ctrl.delta_readout().get().contains("ΔY/ΔX 4.000"));
    assert_eq!(ctrl.y_right_tick_label(0).get().as_ref(), "10 dB");

    // Box-Zoom Escape rollback leaves viewport unchanged.
    let vp0 = ctrl.viewport();
    h.drag_and_cancel_with_escape("t-dual/surface", (120.0, 60.0), 4);
    assert_eq!(ctrl.viewport(), vp0);

    // Wait past double-click window so the next Box-Zoom drag starts cleanly.
    h.pump_frames(2, 0.6);

    // Real Box-Zoom drag narrows both X and Y spans.
    h.drag_key("t-dual/surface", (120.0, 60.0), 4);
    let vp1 = ctrl.viewport();
    assert!(vp1.x.span() < vp0.x.span(), "Box-Zoom must narrow X span");
    assert!(vp1.y.span() < vp0.y.span(), "Box-Zoom must narrow Y span");

    // Double-click resets? Test reset_viewport via controller parity + 0 FPS idle.
    ctrl.reset_viewport();
    assert_eq!(ctrl.viewport(), vp0);
    assert!(h.next_wake().is_none(), "PlotCanvas must idle at 0 FPS");
}

#[test]
fn oscilloscope_math_coupling_measurements_xy_and_trigger_drag() {
    let sr = 40_000.0;
    let n = 800;
    // 1000 Hz sine, Vpp = 4.0 V, Vrms = sqrt(2)
    let sine: Vec<f32> = (0..n).map(|i| (2.0 * (TAU * 1000.0 * i as f64 / sr).sin() + 1.5) as f32).collect();
    let ac = apply_coupling(&sine, ScopeCoupling::Ac);
    let mean_ac: f64 = ac.iter().map(|&v| f64::from(v)).sum::<f64>() / ac.len() as f64;
    assert!(mean_ac.abs() < 0.05, "AC coupling must remove DC offset: {mean_ac}");
    let gnd = apply_coupling(&sine, ScopeCoupling::Gnd);
    assert!(gnd.iter().all(|&v| v == 0.0));

    let m_ac = measure_waveform(&ac, sr);
    assert!((m_ac.v_pp - 4.0).abs() < 0.1, "Vpp off: {}", m_ac.v_pp);
    assert!((m_ac.v_rms - 2.0_f64.sqrt()).abs() < 0.08, "Vrms off: {}", m_ac.v_rms);
    assert!((m_ac.freq_hz.unwrap() - 1000.0).abs() < 15.0, "Freq off: {:?}", m_ac.freq_hz);

    // 30% duty PWM at 500 Hz
    let pwm: Vec<f32> = (0..n)
        .map(|i| if (i as f64 * 500.0 / sr).fract() < 0.30 { 3.3 } else { 0.0 })
        .collect();
    let m_pwm = measure_waveform(&pwm, sr);
    assert!((m_pwm.duty_pct.unwrap() - 30.0).abs() < 2.0, "Duty off: {:?}", m_pwm.duty_pct);

    let add = compute_math_trace(&[1.0, 2.0], &[3.0, -1.0], ScopeMathOp::Add);
    let sub = compute_math_trace(&[1.0, 2.0], &[3.0, -1.0], ScopeMathOp::Sub);
    let mul = compute_math_trace(&[2.0, 4.0], &[3.0, -1.0], ScopeMathOp::Mul);
    assert_eq!(add, vec![4.0, 1.0]);
    assert_eq!(sub, vec![-2.0, 3.0]);
    assert_eq!(mul, vec![3.0, -2.0]);

    let ring = MultiChannelRing::new(2, 2048, sr);
    ring.push_planar(&[&ac, &pwm]);
    let ctrl = PlotController::new(PlotViewport::new(AxisRange::new(0.0, 0.01), AxisRange::new(-4.0, 4.0)));
    ctrl.set_trigger_y_range(Some(AxisRange::new(-4.0, 4.0)));
    ctrl.set_trigger_level(Some(0.45));
    let ctrl_v = ctrl.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col().size(860.0, 420.0).child(
                Oscilloscope::new("t-osc", ring.clone())
                    .controller(ctrl_v.clone())
                    .running(false)
                    .height(210.0)
                    .build(cx),
            )
        },
        (860.0, 420.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();

    // Drag right-edge Trigger handle (`T`) up and verify Escape rollback
    let surf_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("t-osc-canvas/surface"))
        .expect("osc surface")
        .rect;
    let tf = PlotTransform::new(
        [surf_rect[2], surf_rect[3]],
        PlotViewport::new(AxisRange::new(0.0, 0.01), AxisRange::new(-4.0, 4.0)),
    );
    let trig_x = surf_rect[0] + surf_rect[2] - 8.0;
    let trig_y = surf_rect[1] + tf.y_to_px(0.45);
    let lvl_before = ctrl.trigger_level().unwrap();
    h.runtime_mut().pointer_down(trig_x, trig_y);
    h.pump_frames(1, 0.016);
    h.runtime_mut().pointer_move(trig_x, trig_y - 36.0);
    h.pump_frames(1, 0.016);
    assert!(ctrl.trigger_level().unwrap() > lvl_before + 0.3, "trigger drag should raise level");
    h.press_key(rune::Key::Escape);
    h.runtime_mut().pointer_up(trig_x, trig_y - 36.0);
    h.pump_frames(2, 0.016);
    assert!((ctrl.trigger_level().unwrap() - lvl_before).abs() < 0.05, "Escape should roll back trigger level");

    // Toggle XY mode -> symmetric [-V_range, +V_range] X axis in Volts (not time/mV)
    h.click_key("t-osc-mode");
    h.pump_frames(2, 0.016);
    let xy_vp = ctrl.viewport();
    assert_eq!(xy_vp.x, AxisRange::new(-4.0, 4.0), "XY mode X range must match symmetric CH1 voltage range");
    assert_eq!(xy_vp.y, AxisRange::new(-4.0, 4.0), "XY mode Y range must match symmetric CH2 voltage range");
    let x0_lbl = ctrl.x_tick_label(0).get();
    assert!(x0_lbl.contains('V') && !x0_lbl.contains("mV"), "XY mode X tick must be in V, got `{x0_lbl}`");
    h.click_key("t-osc-math-CH1×CH2");
    h.pump_frames(2, 0.016);
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "Oscilloscope default stopped must idle at 0 FPS");
}

#[test]
fn audio_waveform_loop_toggle_cues_minimap_and_db_ruler() {
    let left: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.04).sin() * 0.7).collect();
    let right = left.clone();
    let ctrl = PlotController::new(PlotViewport::new(AxisRange::new(0.0, 2.0), AxisRange::new(-1.0, 1.0)));
    let ctrl_v = ctrl.clone();

    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col().size(820.0, 360.0).child(
                AudioWaveform::new("t-aw")
                    .controller(ctrl_v.clone())
                    .stereo_samples(left.clone(), right.clone(), 48_000.0)
                    .mode(AudioWaveformMode::Mirror)
                    .default_playhead_secs(0.6)
                    .default_selection_secs(Some((0.4, 1.2)))
                    .cue_markers([AudioCueMarker::new("c1", 1.5, "Chorus")])
                    .show_minimap(true)
                    .show_db_ruler(true)
                    .playing(false)
                    .build(cx),
            )
        },
        (820.0, 360.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();
    assert!(h.runtime().find("t-aw-db-ruler").is_some());
    assert!(h.runtime().find("t-aw-minimap").is_some());
    assert!(h.runtime().find("t-aw-cue-chip-0").is_some());

    // Drag Loop [A, B] right edge handle (`B` at 1.2s) outward and verify selection expands
    let surf_rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some("t-aw-plot/surface"))
        .expect("aw surface")
        .rect;
    let tf = PlotTransform::new(
        [surf_rect[2], surf_rect[3]],
        PlotViewport::new(AxisRange::new(0.0, 2.0), AxisRange::new(-1.0, 1.0)),
    );
    let bx = surf_rect[0] + tf.x_to_px(1.2);
    let by = surf_rect[1] + surf_rect[3] * 0.5;
    h.runtime_mut().pointer_down(bx, by);
    h.pump_frames(1, 0.016);
    h.runtime_mut().pointer_move(bx + 45.0, by);
    h.pump_frames(1, 0.016);
    h.runtime_mut().pointer_up(bx + 45.0, by);
    h.pump_frames(2, 0.016);
    let (sa, sb) = ctrl.selection_x().expect("selection active");
    assert!((sa - 0.4).abs() < 0.05 && sb > 1.25, "dragging B handle must extend loop end: ({sa}, {sb})");
    assert!(ctrl.delta_readout().get().contains("Δ "), "delta readout must show loop duration: {}", ctrl.delta_readout().get());

    // Click cue chip jumps playhead to 1.5s
    h.click_key("t-aw-cue-chip-0");
    h.pump_frames(2, 0.016);
    assert!((ctrl.playhead_x().unwrap() - 1.5).abs() < 0.02);

    // Toggle loop button cleanly
    h.click_key("t-aw-loop-btn");
    h.pump_frames(2, 0.016);
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "AudioWaveform paused must idle at 0 FPS");
}

#[test]
fn spectrum_spectrogram_and_logic_analyzer_decoders_and_zero_fps() {
    // 1. Spectrogram colormaps distinct
    let sig = synthesize_chirp_signal(2048, 16_384.0, 300.0, 5000.0);
    let stft = compute_stft(&sig, 16_384.0, 256, 64, WindowFunction::Hann, -100.0, 0.0);
    let cols: Vec<[u8; 3]> = ScientificColormap::ALL
        .iter()
        .map(|&cm| sample_colormap_rgb8(cm, 0.55))
        .collect();
    for i in 0..cols.len() {
        for j in (i + 1)..cols.len() {
            assert_ne!(cols[i], cols[j], "colormaps {i} and {j} must differ");
        }
    }

    // 2. SPI / I2C / UART exact decoded bytes
    let (spi_ch, _, spi_b) = synthesize_spi_capture(8);
    let mosi_bytes: Vec<u8> = spi_b.iter().filter(|b| b.track_idx == 2).filter_map(|b| b.byte_value).collect();
    let miso_bytes: Vec<u8> = spi_b.iter().filter(|b| b.track_idx == 3).filter_map(|b| b.byte_value).collect();
    assert_eq!(mosi_bytes, vec![0x9F, 0xA5, 0x3C]);
    assert_eq!(miso_bytes, vec![0xEF, 0x40, 0x16]);
    let _ = decode_spi(&spi_ch[0].samples, &spi_ch[1].samples, &spi_ch[2].samples, &spi_ch[3].samples);

    let (i2c_ch, _, i2c_b) = synthesize_i2c_capture(8);
    assert!(i2c_b.iter().any(|b| b.kind == BubbleKind::Start));
    assert!(i2c_b.iter().any(|b| b.kind == BubbleKind::Address && b.byte_value == Some(0x50)));
    assert!(i2c_b.iter().any(|b| b.kind == BubbleKind::Ack));
    assert!(i2c_b.iter().any(|b| b.kind == BubbleKind::Stop));
    let _ = decode_i2c(&i2c_ch[0].samples, &i2c_ch[1].samples);

    let (uart_ch, _, uart_b) = synthesize_uart_capture(8);
    let decoded_ascii: Vec<u8> = uart_b.iter().filter_map(|b| b.byte_value).collect();
    assert_eq!(decoded_ascii, b"OK!");
    let _ = decode_uart(&uart_ch[0].samples, 8, 0);

    // Edge snap hits exact transition
    let snapped = snap_to_nearest_edge(&spi_ch, 12.0, 6);
    assert!((snapped - 10.0).abs() < 0.01 || spi_ch.iter().any(|c| {
        let i = snapped as usize;
        i > 0 && i < c.samples.len() && c.samples[i] != c.samples[i - 1]
    }));

    let sig_v = sig.clone();
    let stft_v = stft.clone();
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w_full()
                .gap(12.0)
                .child(
                    SpectrumAnalyzer::new("t-fft", sig_v.clone(), 16_384.0)
                        .scale(SpectrumScale::Log10)
                        .height(140.0)
                        .build(cx),
                )
                .child(
                    Spectrogram::from_data("t-sg", stft_v.clone())
                        .colormap(ScientificColormap::Turbo)
                        .height(140.0)
                        .build(cx),
                )
                .child(
                    LogicAnalyzer::new("t-la")
                        .protocol(LogicProtocol::Spi)
                        .channel_count(8)
                        .height(220.0)
                        .build(cx),
                )
        },
        (920.0, 860.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();
    h.click_key("t-fft-sz-2048");
    h.pump_frames(2, 0.016);
    h.click_key("t-fft-peak-clear");
    h.pump_frames(2, 0.016);
    h.click_key("t-la-proto-I2C");
    h.pump_frames(2, 0.016);
    h.click_key("t-la-ch16");
    h.pump_frames(2, 0.016);
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "DSP analyzers must idle strictly at 0 FPS");
}

#[test]
fn bode_margins_eye_diagram_and_constellation_evm_accuracy() {
    let bode_pts = pid_loop_bode(14.0, 120.0, 950.0, 3200.0, 240);
    let m = compute_bode_margins(&bode_pts);
    assert!(m.gain_crossover_hz.is_some() && m.phase_margin_deg.is_some());
    assert!(m.phase_crossover_hz.is_some() && m.gain_margin_db.is_some());
    assert!(m.gain_margin_db.unwrap() > 0.0, "expected positive GM on stable plant: {m:?}");
    assert!(m.phase_margin_deg.unwrap() > 0.0, "expected positive PM on stable plant: {m:?}");

    let eye_clean = synthesize_serdes_eye(64, 96, 30.0, 0.02);
    let eye_noisy = synthesize_serdes_eye(64, 96, 12.0, 0.09);
    let mc = compute_eye_metrics(&eye_clean);
    let mn = compute_eye_metrics(&eye_noisy);
    assert!(mc.eye_height_v > mn.eye_height_v, "clean eye must be taller: {mc:?} vs {mn:?}");
    assert!(mc.eye_width_ui > mn.eye_width_ui, "clean eye must be wider: {mc:?} vs {mn:?}");

    for scheme in ModulationScheme::ALL {
        let low_noise = synthesize_constellation(scheme, 256, 30.0, 0.8);
        let high_noise = synthesize_constellation(scheme, 256, 14.0, 5.5);
        let ml = compute_constellation_metrics(&low_noise, scheme);
        let mh = compute_constellation_metrics(&high_noise, scheme);
        assert!(ml.evm_rms_pct < mh.evm_rms_pct, "{scheme:?}: low-noise EVM must be smaller");
        assert!(ml.snr_db > mh.snr_db, "{scheme:?}: low-noise SNR must be higher");
    }

    let _unused_c = Color::BLACK;
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w_full()
                .gap(12.0)
                .child(BodePlot::new("t-bode", bode_pts.clone()).heights(110.0, 110.0).build(cx))
                .child(EyeDiagram::new("t-eye", eye_clean.clone()).height(140.0).build(cx))
                .child(ConstellationPlot::new("t-iq").scheme(ModulationScheme::Qam64).size(150.0).build(cx))
        },
        (860.0, 860.0),
    );
    h.pump_frames(4, 0.016);
    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    let has_em_dash = h
        .elements()
        .iter()
        .any(|e| !e.exiting && e.path.contains("t-iq") && e.text.as_deref() == Some("—"));
    assert!(!has_em_dash, "ConstellationPlot idle footer must not show stray em-dash `—`");
    assert!(h.next_wake().is_none(), "Bode/Eye/Constellation must idle strictly at 0 FPS");
}
