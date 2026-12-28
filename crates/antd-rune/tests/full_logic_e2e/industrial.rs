//! Interactive E2E state-machine tests for Industrial Control & SCADA widgets.

use antd_rune::industrial::{
    BitAccess, BitRegister, BitWidth, DigitalReadout, EStopButton, RealtimeTrend, RotaryKnob,
    SafetySwitch, SafetySwitchState, TrendChannel,
};
use antd_rune::plot::SignalRingBuffer;
use antd_rune::testing::RuneTestHarness;
use rune::{Color, Key, col, row};

#[test]
fn rotary_knob_drag_wheel_keys_dblclick_reset_and_readout_sync() {
    #[derive(Default)]
    struct S {
        setpoint: f64,
    }
    let mut h = RuneTestHarness::new(
        S { setpoint: 50.0 },
        |st, cx| {
            row()
                .padding(16.0)
                .gap(16.0)
                .child(
                    RotaryKnob::new("kn")
                        .value(st.setpoint)
                        .default_value(40.0)
                        .range(0.0, 100.0)
                        .step(5.0)
                        .label("SP")
                        .on_change::<S>(|s, v, _| s.setpoint = v)
                        .build(cx),
                )
                .child(
                    DigitalReadout::new("dr", st.setpoint)
                        .decimals(0)
                        .unit("C")
                        .label("Target")
                        .build(cx),
                )
        },
        (440.0, 220.0),
    );

    // 1. Vertical drag up increases setpoint and updates readout
    let (kx, ky) = h.find("kn/dial").unwrap();
    h.runtime_mut().pointer_down(kx, ky);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(kx, ky - 42.0);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(kx, ky - 42.0);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_drag = h.state().setpoint;
    assert!(after_drag > 50.0, "expected >50 after upward drag, got {after_drag}");

    // 2. Mouse wheel up (positive dy in Rune/winit convention) steps +5; down steps -5
    let (wx, wy) = h.find("kn/dial").unwrap();
    h.runtime_mut().pointer_move(wx, wy);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut()
        .wheel_event(rune::WheelEvent::new(0.0, 120.0).at(wx, wy));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_wheel_up = h.state().setpoint;
    assert!(
        (after_wheel_up - (after_drag + 5.0)).abs() < 1e-6,
        "expected wheel up to step +5 ({after_drag} -> {after_wheel_up})"
    );
    h.runtime_mut()
        .wheel_event(rune::WheelEvent::new(0.0, -120.0).at(wx, wy));
    h.pump_rendered_frames(2, 1.0 / 60.0);
    let after_wheel = h.state().setpoint;
    assert!(
        (after_wheel - after_drag).abs() < 1e-6,
        "expected wheel down to step -5 ({after_wheel_up} -> {after_wheel})"
    );

    // 3. Keyboard ArrowDown / ArrowUp stepping
    h.runtime_mut().update(|_, tx| tx.focus("kn/dial", true));
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.press_key(Key::Down);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.state().setpoint - (after_wheel - 5.0)).abs() < 1e-6);
    h.press_key(Key::Up);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.state().setpoint - after_wheel).abs() < 1e-6);

    // 4. Double-click resets to default_value (40.0) and readout stays synced
    h.pump_rendered_frames(1, 0.6);
    h.click_key("kn/dial");
    h.pump_rendered_frames(1, 0.05);
    h.click_key("kn/dial");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!((h.state().setpoint - 40.0).abs() < 1e-6);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.contains("40"))),
        "DigitalReadout must stay synchronized with reset setpoint 40"
    );
    assert!(h.next_wake().is_none());
}

#[test]
fn safety_switch_locked_armed_engaged_relock_state_machine() {
    #[derive(Default)]
    struct S {
        state: SafetySwitchState,
    }
    let mut h = RuneTestHarness::new(
        S::default(),
        |st, cx| {
            col().padding(16.0).child(
                SafetySwitch::new("sw")
                    .state(st.state)
                    .label("Interlock")
                    .on_change::<S>(|s, next, _| s.state = next)
                    .build(cx),
            )
        },
        (260.0, 260.0),
    );

    assert_eq!(h.state().state, SafetySwitchState::Locked);
    // Clicking the guarded switch while Locked must NOT engage directly;
    // it only lifts the protective yellow cover into Armed.
    h.click_key("sw/actuator");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().state, SafetySwitchState::Armed);
    assert_ne!(h.state().state, SafetySwitchState::Engaged);

    // Click actuator while Armed -> Engaged
    h.click_key("sw/actuator");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().state, SafetySwitchState::Engaged);

    // Click actuator while Engaged -> disengages back to Armed (cover stays open)
    h.click_key("sw/actuator");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().state, SafetySwitchState::Armed);

    // Click relock button while Armed -> closes cover and locks back to Locked
    h.click_key("sw/relock-btn");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().state, SafetySwitchState::Locked);
    assert!(h.next_wake().is_none());
}

#[test]
fn estop_latched_interlocks_bit_register_until_twist_reset() {
    #[derive(Default)]
    struct S {
        estop: bool,
        reg: u32,
    }
    let mut h = RuneTestHarness::new(
        S {
            estop: false,
            reg: 0,
        },
        |st, cx| {
            col()
                .w(560.0)
                .padding(16.0)
                .gap(12.0)
                .child(
                    EStopButton::new("es")
                        .latched(st.estop)
                        .label("E-Stop")
                        .on_trip::<S>(|s, _| s.estop = true)
                        .on_reset::<S>(|s, _| s.estop = false)
                        .build(cx),
                )
                .child(
                    BitRegister::new("reg", BitWidth::Bits8)
                        .value(st.reg)
                        .locked(st.estop)
                        .access(BitAccess::ReadWrite)
                        .on_toggle::<S>(|s, _, _, next, _| s.reg = next)
                        .build(cx),
                )
        },
        (600.0, 360.0),
    );

    // Normal operation: bit 0 flips freely
    h.click_key("reg/bit-0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().reg, 0x01);

    // Latch E-Stop -> interlock locks register
    h.click_key("es/cap");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().estop);

    // Clicking bit 1 or bit 0 while locked must NOT mutate register
    h.click_key("reg/bit-1");
    h.click_key("reg/bit-0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().reg, 0x01, "latched E-Stop must block BitRegister writes");

    // Twist reset unlocks register again
    let (ex, ey) = h.find("es/cap").unwrap();
    h.runtime_mut().pointer_down(ex, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(ex + 64.0, ey);
    h.pump_rendered_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(ex + 64.0, ey);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().estop);

    h.click_key("reg/bit-2");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().reg, 0x05, "unlocked register must accept writes again");
    assert!(h.next_wake().is_none());
}

#[test]
fn bit_register_bit_flips_sync_hex_dec_bin_readouts() {
    #[derive(Default)]
    struct S {
        reg: u32,
    }
    let mut h = RuneTestHarness::new(
        S { reg: 0 },
        |st, cx| {
            col().w(760.0).padding(16.0).child(
                BitRegister::new("do16", BitWidth::Bits16)
                    .value(st.reg)
                    .access(BitAccess::ReadWrite)
                    .on_toggle::<S>(|s, _, _, next, _| s.reg = next)
                    .build(cx),
            )
        },
        (820.0, 260.0),
    );

    let assert_bases = |hs: &RuneTestHarness<S>, want: u32| {
        let hex_s = format!("0x{want:04X}");
        let dec_s = want.to_string();
        let bin_s = format!("{:08b} {:08b}", (want >> 8) & 0xFF, want & 0xFF);
        let texts: Vec<String> = hs
            .elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter_map(|e| e.text)
            .collect();
        assert!(texts.iter().any(|t| t == &hex_s), "missing HEX {hex_s} in {texts:?}");
        assert!(texts.iter().any(|t| t == &dec_s), "missing DEC {dec_s} in {texts:?}");
        assert!(texts.iter().any(|t| t == &bin_s), "missing BIN {bin_s} in {texts:?}");
    };

    assert_bases(&h, 0);
    for (bit, expected) in [(0, 1u32), (3, 9), (7, 137), (12, 4233), (3, 4225)] {
        h.click_key(&format!("do16/bit-{bit}"));
        h.pump_rendered_frames(2, 1.0 / 60.0);
        assert_eq!(h.state().reg, expected);
        assert_bases(&h, expected);
    }
    assert!(h.next_wake().is_none());
}

#[test]
fn realtime_trend_live_streaming_then_freeze_zero_fps() {
    struct S {
        ring: SignalRingBuffer,
        frozen: bool,
    }
    let ring = SignalRingBuffer::new(64, 10.0);
    for i in 0..24 {
        ring.push(30.0 + i as f32);
    }
    let mut h = RuneTestHarness::new(
        S {
            ring,
            frozen: false,
        },
        |st, cx| {
            col().w(620.0).padding(16.0).child(
                RealtimeTrend::new(
                    "tr",
                    vec![TrendChannel::ring("ch1", "Temp", Color::srgb(0x1677FF), st.ring.clone())],
                )
                .title("Live Process")
                .y_range(0.0, 120.0)
                .frozen(st.frozen)
                .on_freeze_change::<S>(|s, fr, _| s.frozen = fr)
                .height(180.0)
                .build(cx),
            )
        },
        (660.0, 280.0),
    );

    // Push live samples across frames and confirm ring advances
    let before = h.state().ring.total_written();
    for v in [70.0_f32, 74.0, 78.0, 82.0] {
        h.state().ring.push(v);
        h.pump_rendered_frames(2, 1.0 / 60.0);
    }
    assert!(h.state().ring.total_written() > before);

    // Toggle Freeze -> stops live updates & settles strictly to 0-FPS idle
    h.click_key("tr/freeze-btn");
    h.pump_until_idle(1.0 / 60.0, 40);
    assert!(h.state().frozen);
    assert!(
        !h.runtime().animating() && h.next_wake().is_none(),
        "frozen RealtimeTrend must strictly idle at 0 FPS"
    );
}
