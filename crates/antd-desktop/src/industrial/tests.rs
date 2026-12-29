//! Unit tests for the Industrial Control / SCADA suite (`antd_desktop::industrial`).

use antd_primitives::plot::SignalRingBuffer;
use antd_primitives::testing::RuneTestHarness;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::contrast_ratio;
use rune::{Key, col, row};

use super::bit_register::{format_grouped_binary, format_register_hex};
use super::*;

#[test]
fn formatting_thresholds_and_register_helpers() {
    assert_eq!(format_eng_value(-0.0001, 2), "0.00");
    assert_eq!(format_eng_value(42.349, 1), "42.3");
    assert_eq!(format_eng_value(f64::NAN, 1), "---");

    let th = LevelThresholds::new(10.0, 25.0, 75.0, 90.0);
    assert_eq!(th.evaluate(5.0), ThresholdZone::LoLo);
    assert_eq!(th.evaluate(20.0), ThresholdZone::Lo);
    assert_eq!(th.evaluate(50.0), ThresholdZone::Normal);
    assert_eq!(th.evaluate(80.0), ThresholdZone::Hi);
    assert_eq!(th.evaluate(95.0), ThresholdZone::HiHi);

    assert_eq!(format_register_hex(0xA5, BitWidth::Bits8), "0xA5");
    assert_eq!(format_grouped_binary(0xA5, BitWidth::Bits8), "10100101");
    assert_eq!(format_register_hex(0x00C3, BitWidth::Bits16), "0x00C3");
    assert_eq!(
        format_grouped_binary(0x01C3, BitWidth::Bits16),
        "00000001 11000011"
    );
}

#[test]
fn light_and_dark_industrial_aa_contrast() {
    for theme in [AntTheme::light(), AntTheme::dark()] {
        let surf = panel_surface(&theme);
        assert!(contrast_ratio(theme.color_text, surf) >= 4.5);
        for fg in [
            theme.primary.text,
            theme.link.base,
            theme.success.text,
            theme.warning.text,
            theme.error.text,
        ] {
            let safe = ensure_industrial_aa_contrast(fg, surf, theme.dark);
            assert!(contrast_ratio(safe, surf) >= 4.5);
        }
    }
}

#[test]
fn rotary_knob_drag_escape_rollback_and_keyboard() {
    #[derive(Default)]
    struct S {
        val: f64,
    }
    let mut h = RuneTestHarness::new(
        S { val: 40.0 },
        |st, cx| {
            col().padding(16.0).child(
                RotaryKnob::new("knob")
                    .value(st.val)
                    .default_value(25.0)
                    .range(0.0, 100.0)
                    .step(5.0)
                    .label("Setpoint")
                    .on_change::<S>(|s, v, _| s.val = v)
                    .build(cx),
            )
        },
        (240.0, 240.0),
    );
    let (kx, ky) = h.find("knob/dial").unwrap();
    // Vertical drag UP increases value
    h.runtime_mut().pointer_down(kx, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(kx, ky - 56.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.state().val > 60.0, "expected >60 after drag up, got {}", h.state().val);

    // Escape cancels and rolls back exact 40.0 start snapshot
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.state().val - 40.0).abs() < 1e-6);

    // Mouse click must NOT leave sticky focus; keyboard focus tunes cleanly with Arrow keys.
    h.pump_rendered_frames(1, 0.6);
    h.click_key("knob/dial");
    h.assert_no_sticky_mouse_focus();
    h.runtime_mut().update(|_, tx| tx.focus("knob/dial", true));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Up);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        (h.state().val - 45.0).abs() < 1e-6,
        "expected 45.0 after Key::Up, got {}",
        h.state().val
    );

    // Rapid double-click resets cleanly to default_value (25.0).
    h.pump_rendered_frames(1, 0.6);
    h.click_key("knob/dial");
    h.pump_rendered_frames(1, 0.05);
    h.click_key("knob/dial");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(
        (h.state().val - 25.0).abs() < 1e-6,
        "expected 25.0 after double-click reset, got {}",
        h.state().val
    );
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none(), "RotaryKnob must idle at 0 FPS");
}

#[test]
fn safety_switch_two_step_and_estop_latch_twist_reset() {
    #[derive(Default)]
    struct S {
        sw: SafetySwitchState,
        estop: bool,
        trips: usize,
        resets: usize,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            row()
                .padding(16.0)
                .gap(16.0)
                .child(
                    SafetySwitch::new("sw")
                        .state(st.sw)
                        .label("Pump Enable")
                        .on_change::<S>(|s, next, _| s.sw = next)
                        .build(cx),
                )
                .child(
                    EStopButton::new("es")
                        .latched(st.estop)
                        .label("Main E-Stop")
                        .on_trip::<S>(|s, _| {
                            s.estop = true;
                            s.trips += 1;
                        })
                        .on_reset::<S>(|s, _| {
                            s.estop = false;
                            s.resets += 1;
                        })
                        .build(cx),
                )
        },
        (460.0, 280.0),
    );
    // Step 1: clicking guard cover arms, does not engage
    h.click_key("sw/cover");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sw, SafetySwitchState::Armed);

    // Step 2: clicking actuator engages
    h.click_key("sw/actuator");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sw, SafetySwitchState::Engaged);

    // Step 3: E-Stop press latches immediately
    h.click_key("es/cap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop);
    assert_eq!(h.state().trips, 1);

    // Clicking latched cap must NOT accidentally reset
    h.click_key("es/cap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop);

    // Dragging/twisting cap horizontally >= threshold resets E-Stop
    let (ex, ey) = h.find("es/cap").unwrap();
    h.runtime_mut().pointer_down(ex, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ex + 60.0, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(ex + 60.0, ey);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().estop);
    assert_eq!(h.state().resets, 1);
    assert!(h.next_wake().is_none());
}

#[test]
fn bit_register_toggle_and_alarm_banner_ack_clear() {
    #[derive(Default)]
    struct S {
        reg: u32,
        acked: usize,
        silenced: bool,
        cleared: usize,
    }
    let mut h = RuneTestHarness::new(
        S {
            reg: 0b0000_0001,
            acked: 0,
            silenced: false,
            cleared: 0,
        },
        |st, cx| {
            col()
                .w(560.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    AlarmBanner::new(
                        "alm",
                        vec![AlarmEntry::new(
                            "a1",
                            AlarmSeverity::Critical,
                            "18:40:01",
                            "TIC-101",
                            "Reactor-A",
                            "Temp high",
                        )
                        .acknowledged(st.acked > 0)],
                    )
                    .silenced(st.silenced)
                    .on_ack::<S>(|s, _, _| s.acked += 1)
                    .on_silence::<S>(|s, sil, _| s.silenced = sil)
                    .on_clear::<S>(|s, _| s.cleared += 1)
                    .build(cx),
                )
                .child(
                    BitRegister::new("do", BitWidth::Bits8)
                        .value(st.reg)
                        .label("DO Bank")
                        .on_toggle::<S>(|s, _, _, next, _| s.reg = next)
                        .build(cx),
                )
        },
        (600.0, 320.0),
    );
    h.click_key("do/bit-3");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().reg, 0b0000_1001);

    h.click_key("alm/ack-all");
    h.click_key("alm/silence");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().acked, 1);
    assert!(h.state().silenced);

    h.click_key("alm/clear");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().cleared, 1);
    assert!(h.next_wake().is_none());
}

#[test]
fn static_trend_and_gauges_settle_strict_zero_fps_idle() {
    let ring = SignalRingBuffer::new(128, 10.0);
    for i in 0..64 {
        ring.push((i as f32 * 0.15).sin() * 20.0 + 50.0);
    }
    let mut h = RuneTestHarness::new(
        (),
        move |_, cx| {
            col()
                .w(640.0)
                .padding(12.0)
                .gap(10.0)
                .child(
                    RealtimeTrend::new(
                        "tr",
                        vec![TrendChannel::ring("t1", "Temp", rune::Color::srgb(0x1677FF), ring.clone()).unit("°C")],
                    )
                    .title("Reactor Trend")
                    .y_range(0.0, 100.0)
                    .setpoint(65.0)
                    .frozen(true)
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    row()
                        .gap(12.0)
                        .child(DialGauge::new("g1", 62.5).label("Pressure").unit("bar").build(cx))
                        .child(TankGauge::new("tk", 72.0).label("Tank A").build(cx))
                        .child(StatusLamp::new("lp", LampState::Running).label("OK").build(cx))
                        .child(DigitalReadout::new("dr", 128.4).unit("°C").label("Core").build(cx)),
                )
        },
        (720.0, 480.0),
    );
    h.pump_until_idle(1.0 / 60.0, 60);
    h.assert_no_duplicate_keys();
    assert!(h.next_wake().is_none(), "static SCADA widgets must settle to 0-FPS idle");
}

#[test]
fn estop_button_localizes_latched_cap_text_zh_and_en() {
    let run_case = |locale: antd_tokens::locale::AntLocale, expected_idle: &str, expected_latched: &str| {
        let mut h = RuneTestHarness::new(
            false,
            move |latched, cx| {
                let loc_cx = cx.with_locale(locale.clone());
                col().padding(16.0).child(
                    EStopButton::new("es-loc")
                        .latched(*latched)
                        .label("E-Stop")
                        .on_trip::<bool>(|s, _| *s = true)
                        .on_reset::<bool>(|s, _| *s = false)
                        .build(&loc_cx),
                )
            },
            (240.0, 260.0),
        );
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let texts_idle: Vec<String> = h
            .runtime_mut()
            .elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect();
        assert!(
            texts_idle.iter().any(|t| t == expected_idle),
            "expected idle cap text {expected_idle:?} in {texts_idle:?}"
        );

        h.click_key("es-loc/cap");
        h.pump_rendered_frames(2, 1.0 / 60.0);
        let texts_latched: Vec<String> = h
            .runtime_mut()
            .elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect();
        assert!(
            texts_latched.iter().any(|t| t == expected_latched),
            "expected latched cap text {expected_latched:?} in {texts_latched:?}"
        );
        if expected_latched != "STOP" {
            assert!(
                !texts_latched.iter().any(|t| t == "STOP"),
                "zh-CN latched EStopButton must not fall back to English 'STOP': {texts_latched:?}"
            );
        }
    };

    run_case(antd_tokens::locale::AntLocale::zh_cn(), "急停", "已急停");
    run_case(antd_tokens::locale::AntLocale::en_us(), "E-STOP", "STOP");
}

#[test]
fn pid_state_step_breaker_travel_and_synchroscope_window() {
    let mut pid = PidState::new(40.0, 80.0, 20.0);
    assert!(!pid.running, "PID must default to paused (0 FPS)");
    for _ in 0..20 {
        pid.step(0.2, 0.0, 120.0);
    }
    assert!(pid.pv > 45.0, "Auto PID step must drive PV toward SP, got {}", pid.pv);

    // Manual mode preserves explicit MV and tracks integral bumplessly.
    pid.mode = PidMode::Manual;
    pid.mv = 65.0;
    pid.step(0.2, 0.0, 120.0);
    assert!((pid.mv - 65.0).abs() < 1e-6);

    assert_eq!(BreakerState::Off.travel(), 0.0);
    assert_eq!(BreakerState::Trip.travel(), 0.5);
    assert_eq!(BreakerState::On.travel(), 1.0);

    assert!(Synchroscope::new("s1", 4.0).sync_window_deg(10.0).is_in_sync());
    assert!(Synchroscope::new("s2", -9.5).sync_window_deg(10.0).is_in_sync());
    assert!(!Synchroscope::new("s3", 18.0).sync_window_deg(10.0).is_in_sync());
}

#[test]
fn sprint34_dial_gauge_180_and_270_readout_zero_overlap_with_ticks() {
    let rect_gap = |a: [f32; 4], b: [f32; 4]| -> f32 {
        let dx = (a[0] - (b[0] + b[2])).max(b[0] - (a[0] + a[2])).max(0.0);
        let dy = (a[1] - (b[1] + b[3])).max(b[1] - (a[1] + a[3])).max(0.0);
        let intersects = a[0] < b[0] + b[2]
            && b[0] < a[0] + a[2]
            && a[1] < b[1] + b[3]
            && b[1] < a[1] + a[3];
        if intersects { -1.0 } else { dx.hypot(dy) }
    };

    for dark in [false, true] {
        let mut cfg = antd_tokens::theme::ThemeConfig::default();
        if dark {
            cfg.algorithms.push(antd_tokens::theme::ThemeAlgorithm::Dark);
        }
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                let theme = cx.theme();
                row()
                    .padding(16.0)
                    .gap(16.0)
                    .child(
                        RadialGauge::new("scada-radial-rpm", 1420.0)
                            .range(0.0, 2000.0)
                            .size(144.0)
                            .sweep_180()
                            .major_ticks(4)
                            .minor_ticks(2)
                            .decimals(0)
                            .label("Drive Speed")
                            .unit("RPM")
                            .bands([
                                GaugeBand::new(0.0, 1400.0, theme.primary.base),
                                GaugeBand::new(1400.0, 1750.0, theme.warning.base),
                                GaugeBand::new(1750.0, 2000.0, theme.error.base),
                            ])
                            .build(cx),
                    )
                    .child(
                        DialGauge::new("scada-dial-pres", 4.35)
                            .range(0.0, 8.0)
                            .size(144.0)
                            .sweep_270()
                            .major_ticks(4)
                            .minor_ticks(4)
                            .decimals(2)
                            .label("Line Pressure")
                            .unit("bar")
                            .build(cx),
                    )
                    .child(
                        RadialGauge::new("doc-radial-180", 64.0)
                            .size(172.0)
                            .sweep_180()
                            .label("180° Arc")
                            .unit("%")
                            .build(cx),
                    )
                    .child(
                        DialGauge::new("doc-dial-both", 86.2)
                            .size(172.0)
                            .style(DialGaugeStyle::NeedleAndArc)
                            .label("Needle + Arc")
                            .unit("°C")
                            .build(cx),
                    )
            },
            (860.0, 320.0),
            cfg,
            antd_tokens::locale::AntLocale::en_us(),
        );
        h.pump_until_idle(1.0 / 60.0, 30);
        assert!(
            !h.runtime_mut().animating() && h.next_wake().is_none(),
            "dark={dark}: DialGauge must settle to 0 FPS idle"
        );

        let els = h.elements();
        for (key, major_ticks) in [
            ("scada-radial-rpm", 4usize),
            ("scada-dial-pres", 4usize),
            ("doc-radial-180", 5usize),
            ("doc-dial-both", 5usize),
        ] {
            let dial_r = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("{key}/dial")))
                .unwrap_or_else(|| panic!("dark={dark}: missing `{key}/dial`"))
                .rect;
            assert!(
                (dial_r[2] - dial_r[3]).abs() < 0.5,
                "dark={dark} {key}/dial must stay square for circular_arc shader regressions: {dial_r:?}"
            );
            let readout_r = els
                .iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(&format!("{key}/readout")))
                .unwrap_or_else(|| panic!("dark={dark}: missing `{key}/readout`"))
                .rect;
            assert!(
                readout_r[1] + readout_r[3] <= dial_r[1] + dial_r[3] + 2.0,
                "dark={dark} {key}: readout {readout_r:?} overflows dial bottom {dial_r:?}"
            );
            for i in 0..=major_ticks {
                let tick_key = format!("{key}/tick-lbl-{i}");
                let tick_r = els
                    .iter()
                    .find(|e| !e.exiting && e.key.as_deref() == Some(tick_key.as_str()))
                    .unwrap_or_else(|| panic!("dark={dark}: missing `{tick_key}`"))
                    .rect;
                let gap = rect_gap(readout_r, tick_r);
                assert!(
                    gap >= 6.0,
                    "dark={dark} {key}: readout {readout_r:?} too close to {tick_key} {tick_r:?} (gap={gap:.2}px < 6.0px)"
                );
            }
        }
    }
}
