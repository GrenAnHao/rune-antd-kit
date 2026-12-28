//! Headless `RuneTestHarness` E2E integration tests for the **Industrial Control / SCADA /
//! Telemetry Suite** (`antd_rune::industrial` / `antd_desktop::industrial`).

#![forbid(unsafe_code)]

use antd_rune::industrial::{
    AlarmBanner, AlarmEntry, AlarmSeverity, AnalogMultimeter, AttitudeIndicator, BargraphMeter,
    BitAccess, BitRegister, BitWidth, BreakerState, CircuitBreaker, CompassHeading, DialGauge,
    DialGaugeStyle, DigitalReadout, EStopButton, FaderOrientation, GaugeBand, KeyPosition,
    KeySwitch, LampMotion, LampShape, LampState, LevelFillStyle, LevelMeter, LevelOrientation,
    LevelThresholds, LinearFader, PIDFaceplate, PidMode, PidState, PipeFlow, PipeGeometry,
    PumpMotor, PumpState, RadialGauge, ReadoutDisplayMode, RealtimeTrend, RotaryKnob,
    SafetySwitch, SafetySwitchState, SelectorSwitch, SevenSegment, StatusLamp, Synchroscope,
    TankGauge, ThermometerGauge, ToggleMode, TogglePosition, ToggleSwitch, TrendAlarmBand,
    TrendChannel, TrendWindow, ValveActuator, ValveState, ensure_industrial_aa_contrast,
};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::plot::SignalRingBuffer;
use antd_rune::testing::{MatrixConfig, MatrixLocale, RuneTestHarness, run_matrix_with};
use antd_rune::types::contrast_ratio;
use antd_rune::AntTheme;
use rune::{Color, Key, Mods, PhysicalInput, col, el, row};

#[test]
fn industrial_suite_8way_matrix_zero_dup_keys_and_zero_fps_idle() {
    let ring = SignalRingBuffer::new(128, 10.0);
    for i in 0..80 {
        ring.push(55.0 + (i as f32 * 0.2).sin() * 20.0);
    }
    let report = run_matrix_with(
        MatrixConfig {
            viewport: (1080.0, 920.0),
            ..MatrixConfig::default()
        },
        |_| (),
        move |_, cx| {
            let zh = is_zh_cn_tag(cx.locale().lang_tag());
            let theme = cx.theme();
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .child(
                    AlarmBanner::new(
                        "e2e-alm",
                        vec![AlarmEntry::new(
                            "a1",
                            AlarmSeverity::Warning,
                            "18:00:00",
                            "TIC-01",
                            "Line-1",
                            if zh { "温度接近高限" } else { "Temp approaching HI" },
                        )],
                    )
                    .build(cx),
                )
                .child(
                    RealtimeTrend::new(
                        "e2e-tr",
                        vec![TrendChannel::ring("t", "Temp", Color::srgb(0xFA8C16), ring.clone()).unit("°C")],
                    )
                    .title(if zh { "工艺趋势" } else { "Process Trend" })
                    .y_range(0.0, 120.0)
                    .setpoint(70.0)
                    .alarm_band(TrendAlarmBand::new(95.0, 120.0, theme.error.base))
                    .windows([TrendWindow::new("10s", "10s", 40), TrendWindow::new("30s", "30s", 80)])
                    .frozen(true)
                    .height(160.0)
                    .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(10.0)
                        .child(DialGauge::new("e2e-dg", 64.0).size(136.0).label("Press").unit("bar").bands([GaugeBand::new(0.0, 60.0, theme.success.base), GaugeBand::new(60.0, 100.0, theme.error.base)]).build(cx))
                        .child(RadialGauge::new("e2e-rg", 52.0).size(136.0).sweep_180().label("RPM").unit("%").build(cx))
                        .child(TankGauge::new("e2e-tk", 71.0).size(44.0, 120.0).thresholds(LevelThresholds::new(10.0, 20.0, 80.0, 90.0)).label("Tank").build(cx))
                        .child(LevelMeter::new("e2e-lh", 48.0).orientation(LevelOrientation::Horizontal).fill_style(LevelFillStyle::Segmented).label("Aux").build(cx))
                        .child(StatusLamp::new("e2e-lp", LampState::Running).shape(LampShape::Square).motion(LampMotion::Static).label("OK").build(cx))
                        .child(SevenSegment::new("e2e-7s", "-12.5").digits(5).digit_height(30.0).show_bezel(true).build(cx))
                        .child(DigitalReadout::new("e2e-dr", 88.2).label("Core").unit("°C").build(cx))
                        .child(RotaryKnob::new("e2e-kn").default_value(40.0).size(78.0).label("SP").build(cx))
                        .child(SafetySwitch::new("e2e-sw").label("Gate").build(cx))
                        .child(EStopButton::new("e2e-es").size(92.0).label("EStop").build(cx)),
                )
                .child(
                    BitRegister::new("e2e-reg", BitWidth::Bits16)
                        .default_value(0x0A55)
                        .access(BitAccess::ReadWrite)
                        .label("DO")
                        .build(cx),
                )
        },
        |h, variant| {
            let zh = variant.locale == MatrixLocale::ZhCn;
            assert_eq!(is_zh_cn_tag(h.locale().lang_tag()), zh);
            h.assert_no_duplicate_keys();
            h.assert_no_sticky_mouse_focus();
            assert!(
                h.next_wake().is_none(),
                "industrial SCADA suite must idle at strict 0 FPS in {}",
                variant.id()
            );
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn industrial_wcag_aa_contrast_light_and_dark() {
    for theme in [AntTheme::light(), AntTheme::dark()] {
        let surf = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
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
fn industrial_narrow_viewport_zero_overflow_and_interlock_e2e() {
    #[derive(Default)]
    struct S {
        sp: f64,
        safety: SafetySwitchState,
        estop: bool,
        do_reg: u32,
        acked: bool,
    }
    let mut h = RuneTestHarness::new(
        S {
            sp: 60.0,
            safety: SafetySwitchState::Locked,
            estop: false,
            do_reg: 0b0000_0101,
            acked: false,
        },
        |st, cx| {
            col()
                .w(460.0)
                .min_w(0.0)
                .padding(10.0)
                .gap(10.0)
                .child(
                    AlarmBanner::new(
                        "alm",
                        vec![AlarmEntry::new(
                            "e1",
                            AlarmSeverity::Critical,
                            "12:00:00",
                            "SIS",
                            "Line",
                            "Over-temp warning",
                        )
                        .acknowledged(st.acked)],
                    )
                    .on_ack::<S>(|s, _, _| s.acked = true)
                    .build(cx),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(
                            RotaryKnob::new("kn")
                                .value(st.sp)
                                .default_value(50.0)
                                .range(0.0, 100.0)
                                .step(5.0)
                                .on_change::<S>(|s, v, _| s.sp = v)
                                .build(cx),
                        )
                        .child(
                            SafetySwitch::new("sw")
                                .state(st.safety)
                                .disabled(st.estop)
                                .on_change::<S>(|s, next, _| s.safety = next)
                                .build(cx),
                        )
                        .child(
                            EStopButton::new("es")
                                .latched(st.estop)
                                .on_trip::<S>(|s, _| {
                                    s.estop = true;
                                    s.do_reg = 0;
                                    s.safety = SafetySwitchState::Locked;
                                })
                                .on_reset::<S>(|s, _| s.estop = false)
                                .build(cx),
                        ),
                )
                .child(
                    el().w_full().min_w(0.0).child(
                        BitRegister::new("do", BitWidth::Bits8)
                            .value(st.do_reg)
                            .locked(st.estop)
                            .on_toggle::<S>(|s, _, _, next, _| s.do_reg = next)
                            .build(cx),
                    ),
                )
        },
        (460.0, 640.0),
    );
    // Knob drag + Escape cancel
    let (kx, ky) = h.find("kn/dial").unwrap();
    h.runtime_mut().pointer_down(kx, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(kx, ky - 40.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.state().sp > 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.state().sp - 60.0).abs() < 1e-6);

    // Toggle bit 1 before E-Stop
    h.click_key("do/bit-1");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(h.state().do_reg, 0b0000_0111);

    // Arm & Engage safety switch
    h.click_key("sw/cover");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.click_key("sw/actuator");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(h.state().safety, SafetySwitchState::Engaged);

    // Latch E-Stop -> locks DO register & drops safety switch to Locked
    h.click_key("es/cap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop);
    assert_eq!(h.state().do_reg, 0);
    assert_eq!(h.state().safety, SafetySwitchState::Locked);

    // Attempting to click bit while locked must be blocked
    h.click_key("do/bit-0");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert_eq!(h.state().do_reg, 0);

    // Twist reset button restores normal mode
    h.click_key("es/reset");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().estop);

    // Ack alarm
    h.click_key("alm/ack-all");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().acked);

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(
        h.overflow_warnings().is_empty(),
        "narrow 460px SCADA controls overflowed: {:?}",
        h.overflow_warnings()
    );
    assert!(h.next_wake().is_none());
    let _ = DialGaugeStyle::Needle;
}

#[test]
fn sprint12_all_physical_travel_switches_and_pid_e2e() {
    #[derive(Default)]
    struct S {
        sw: SafetySwitchState,
        estop: bool,
        breaker: BreakerState,
        loto: bool,
        toggle3: TogglePosition,
        selector: usize,
        fader: f64,
        key_idx: usize,
        key_in: bool,
        key_mom_hits: usize,
        pid: PidState,
    }

    let mut h = RuneTestHarness::new(
        S {
            sw: SafetySwitchState::Locked,
            estop: false,
            breaker: BreakerState::Trip,
            loto: false,
            toggle3: TogglePosition::Down,
            selector: 0,
            fader: 50.0,
            key_idx: 0,
            key_in: false,
            key_mom_hits: 0,
            pid: PidState::new(50.0, 80.0, 40.0),
        },
        |st, cx| {
            col()
                .w(1180.0)
                .padding(12.0)
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(10.0)
                        .items_start()
                        .child(
                            SafetySwitch::new("sw")
                                .state(st.sw)
                                .show_telemetry(true)
                                .on_change::<S>(|s, n, _| s.sw = n)
                                .build(cx),
                        )
                        .child(
                            EStopButton::new("es")
                                .latched(st.estop)
                                .show_telemetry(true)
                                .on_trip::<S>(|s, _| s.estop = true)
                                .on_reset::<S>(|s, _| s.estop = false)
                                .build(cx),
                        )
                        .child(
                            CircuitBreaker::new("brk")
                                .state(st.breaker)
                                .loto_locked(st.loto)
                                .show_telemetry(true)
                                .on_change::<S>(|s, n, _| s.breaker = n)
                                .on_loto_change::<S>(|s, l, _| s.loto = l)
                                .build(cx),
                        )
                        .child(
                            ToggleSwitch::new("tog")
                                .mode(ToggleMode::ThreePosition)
                                .position(st.toggle3)
                                .on_change::<S>(|s, p, _| s.toggle3 = p)
                                .build(cx),
                        )
                        .child(
                            SelectorSwitch::new("sel")
                                .selected(st.selector)
                                .on_change::<S>(|s, i, _| s.selector = i)
                                .build(cx),
                        )
                        .child(
                            LinearFader::new("fad")
                                .value(st.fader)
                                .range(0.0, 100.0)
                                .step(1.0)
                                .fine_step(0.1)
                                .orientation(FaderOrientation::Vertical)
                                .length(160.0)
                                .on_change::<S>(|s, v, _| s.fader = v)
                                .build(cx),
                        )
                        .child(
                            KeySwitch::new("key")
                                .positions(vec![
                                    KeyPosition::new("OFF", 0.0, false),
                                    KeyPosition::new("RUN", 45.0, false),
                                    KeyPosition::new("TEST", 90.0, true),
                                ])
                                .selected(st.key_idx)
                                .key_inserted(st.key_in)
                                .on_change::<S>(|s, i, _| {
                                    if i == 2 {
                                        s.key_mom_hits += 1;
                                    }
                                    s.key_idx = i;
                                })
                                .on_key_inserted_change::<S>(|s, ins, _| s.key_in = ins)
                                .build(cx),
                        )
                        .child(
                            PIDFaceplate::new("pid")
                                .state(st.pid.clone())
                                .range(0.0, 120.0)
                                .on_change::<S>(|s, n, _| s.pid = n)
                                .build(cx),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(10.0)
                        .child(BargraphMeter::new("bg", 72.0).label("BG").build(cx))
                        .child(ThermometerGauge::new("th", 58.0).label("TH").build(cx))
                        .child(PumpMotor::new("pmp", PumpState::Stopped).label("P1").build(cx))
                        .child(PipeFlow::new("pip").geometry(PipeGeometry::StraightHorizontal).build(cx))
                        .child(ValveActuator::new("vlv", 55.0).state(ValveState::Modulating).label("V1").build(cx))
                        .child(CompassHeading::new("cmp", 45.0).size(130.0).build(cx))
                        .child(AttitudeIndicator::new("adi", 5.0, -10.0).size(130.0).build(cx))
                        .child(Synchroscope::new("syn", 2.0).size(130.0).build(cx))
                        .child(AnalogMultimeter::new("mm", 12.0).width(196.0).build(cx)),
                )
        },
        (1240.0, 900.0),
    );
    h.pump_rendered_frames(2, 1.0 / 60.0);
    // Strict 0 FPS idle on initial load for ALL new gauges/switches/mimics/PID
    assert!(h.next_wake().is_none(), "Sprint 12 industrial suite must idle at 0 FPS");

    // 1. SafetySwitch: drag cover < 65% springs back to Locked
    let (cx0, cy0) = h.find("sw/cover").unwrap();
    h.runtime_mut().pointer_down(cx0, cy0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(cx0, cy0 - 30.0); // ~42% < 65%
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(cx0, cy0 - 30.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sw, SafetySwitchState::Locked);

    // Drag cover >= 65% latches Armed
    let (cx1, cy1) = h.find("sw/cover").unwrap();
    h.runtime_mut().pointer_down(cx1, cy1);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(cx1, cy1 - 60.0); // ~83% >= 65%
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(cx1, cy1 - 60.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sw, SafetySwitchState::Armed);

    // Drag inner rocker upward across 0.5 latches Engaged
    let (rx, ry) = h.find("sw/actuator").unwrap();
    h.runtime_mut().pointer_down(rx, ry);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(rx, ry - 36.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(rx, ry - 36.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().sw, SafetySwitchState::Engaged);

    // 2. EStopButton: press latches; twist <55° springs back; Escape stays latched; twist >=55° unlocks
    h.click_key("es/cap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop);

    let (ex, ey) = h.find("es/cap").unwrap();
    h.runtime_mut().pointer_down(ex, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ex + 30.0, ey); // ~31° < 55°
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(ex + 30.0, ey);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop, "E-Stop twist <55° must spring back and stay latched");

    h.runtime_mut().pointer_down(ex, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ex + 70.0, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop, "Escape mid-twist must keep E-Stop latched");

    h.runtime_mut().pointer_down(ex, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ex + 65.0, ey); // >55°
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(ex + 65.0, ey);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().estop, "E-Stop twist >=55° must unlock");

    // 3. CircuitBreaker: TRIP refuses direct push to ON; pull down resets to OFF; push up closes ON; LOTO blocks
    let (bx, by) = h.find("brk/handle").unwrap();
    h.runtime_mut().pointer_down(bx, by);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx, by - 60.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx, by - 60.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().breaker, BreakerState::Trip, "TRIP must reject direct ON push");

    // Pull down to OFF
    let (bx2, by2) = h.find("brk/handle").unwrap();
    h.runtime_mut().pointer_down(bx2, by2);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx2, by2 + 48.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx2, by2 + 48.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().breaker, BreakerState::Off, "pulling TRIP down resets to OFF");

    // Push OFF -> ON
    let (bx3, by3) = h.find("brk/handle").unwrap();
    h.runtime_mut().pointer_down(bx3, by3);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx3, by3 - 76.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx3, by3 - 76.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().breaker, BreakerState::On);

    // Engage LOTO padlock -> blocks drag
    h.click_key("brk/loto-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().loto);
    let (bx4, by4) = h.find("brk/handle").unwrap();
    h.runtime_mut().pointer_down(bx4, by4);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(bx4, by4 + 76.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(bx4, by4 + 76.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().breaker, BreakerState::On, "LOTO must block breaker drag");

    // 4. ToggleSwitch 3-pos drag Down -> Center -> Up
    let (tx, ty) = h.find("tog/lever").unwrap();
    h.runtime_mut().pointer_down(tx, ty);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(tx, ty - 38.0); // ~+36° from -35° => ~+1° Center
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(tx, ty - 38.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().toggle3, TogglePosition::Center);

    h.runtime_mut().pointer_down(tx, ty);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(tx, ty - 40.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(tx, ty - 40.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().toggle3, TogglePosition::Up);

    // 5. SelectorSwitch drag rotation across detents
    let (sx, sy) = h.find("sel/cam").unwrap();
    h.runtime_mut().pointer_down(sx, sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(sx + 55.0, sy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(sx + 55.0, sy);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().selector >= 2, "SelectorSwitch drag must advance detent, got {}", h.state().selector);

    // 6. LinearFader: normal drag vs Shift fine-tune drag
    let (fx, fy) = h.find("fad/track").unwrap();
    h.runtime_mut().pointer_down(fx, fy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(fx, fy - 42.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(fx, fy - 42.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_normal = h.state().fader;
    assert!(after_normal > 68.0, "normal drag up must jump significantly, got {after_normal}");

    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    h.runtime_mut().pointer_down(fx, fy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(fx, fy - 42.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(fx, fy - 42.0);
    h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::default()));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let fine_delta = (h.state().fader - after_normal).abs();
    assert!(
        fine_delta < 8.0,
        "Shift fine-tune drag must move much less than normal drag, delta={fine_delta}"
    );

    // 7. KeySwitch: blocked when removed; insert -> drag to 90° momentary fires & springs back to 45° RUN
    let (kx, ky) = h.find("key/cylinder").unwrap();
    h.runtime_mut().pointer_down(kx, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(kx + 80.0, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(kx + 80.0, ky);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().key_idx, 0, "removed key must block rotation");

    h.click_key("key/key-toggle");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().key_in);

    h.runtime_mut().pointer_down(kx, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(kx + 85.0, ky); // ~90° TEST (momentary)
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(kx + 85.0, ky);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().key_mom_hits >= 1, "momentary detent must emit pulse");
    assert_eq!(h.state().key_idx, 1, "momentary 90° must spring back to 45° RUN on release");

    // 8. PIDFaceplate: step updates PV, switching to Manual allows direct MV drag
    let pv0 = h.state().pid.pv;
    h.click_key("pid/sim-step");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().pid.pv != pv0, "PID step must advance PV");
    h.click_key("pid/mode-man");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().pid.mode, PidMode::Manual);
    h.click_key("pid/sim-toggle");
    h.pump_rendered_frames(1, 1.0 / 60.0);
    assert!(h.state().pid.running);
    h.click_key("pid/sim-toggle");
    h.pump_rendered_frames(10, 0.025);
    assert!(!h.state().pid.running);

    h.assert_no_duplicate_keys();
    h.assert_no_sticky_mouse_focus();
    assert!(h.next_wake().is_none(), "suite must return to 0 FPS idle after interactions");
    let _ = (DialGaugeStyle::Needle, ReadoutDisplayMode::Tabular);
}
