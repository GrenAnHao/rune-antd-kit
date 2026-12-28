//! Reactive state and strictly `0-FPS`-when-paused poll driver for the **Industrial & SCADA**
//! showcase pages (`ind-*`).

use std::time::Duration;

use antd_rune::industrial::{
    AlarmEntry, AlarmSeverity, BreakerState, PidMode, PidState, SafetySwitchState, TogglePosition,
};
use antd_rune::plot::{MipmapSeries, SignalRingBuffer};
use rune::Tx;

pub const IND_RING_CAP: usize = 600;

/// Reactive SCADA plant state embedded in `GalleryState::industrial`.
pub struct IndustrialShowcaseState {
    // Live process rings (strictly 0-FPS unless `trend_live == true`)
    pub temp_ring: SignalRingBuffer,
    pub pressure_ring: SignalRingBuffer,
    pub flow_ring: SignalRingBuffer,
    pub trend_live: bool,
    pub trend_window: String,
    pub trend_hidden_channels: Vec<String>,
    pub trend_last_tick: Option<f64>,
    pub sample_phase: f64,

    // Setpoints & measured plant values
    pub temp_setpoint: f64,
    pub valve_opening: f64,
    pub current_temp: f64,
    pub current_pressure: f64,
    pub current_flow: f64,
    pub tank_level: f64,
    pub motor_rpm: f64,

    // Safety interlocks & emergency stop
    pub pump_safety: SafetySwitchState,
    pub estop_latched: bool,

    // Mechanical physical-travel switches & live telemetry
    pub breaker_state: BreakerState,
    pub breaker_loto: bool,
    pub knife_state: BreakerState,
    pub toggle_2pos: TogglePosition,
    pub toggle_3pos: TogglePosition,
    pub selector_idx: usize,
    pub fader_vert: f64,
    pub fader_horiz: f64,
    pub key_idx: usize,
    pub key_inserted: bool,
    pub key_mom_idx: usize,
    pub key_mom_pulses: usize,
    pub sw_cover_pct: f32,
    pub sw_rocker_pct: f32,
    pub estop_press_pct: f32,
    pub estop_twist_deg: f32,
    pub breaker_travel: f32,
    pub toggle_angle_deg: f32,
    pub selector_angle_deg: f32,
    pub key_angle_deg: f32,

    // PID faceplate & P&ID mimic simulation (strictly paused = 0 FPS by default)
    pub pid_state: PidState,
    pub pid_last_tick: Option<f64>,
    pub mimic_sim_active: bool,
    pub mimic_last_tick: Option<f64>,
    pub mimic_flow_phase: f32,
    pub mimic_impeller_deg: f32,
    pub mimic_valve_pct: f64,
    pub mimic_pump_running: bool,

    // Bargraph & Thermometer
    pub bargraph_val: f64,
    pub bargraph_peak: f64,
    pub thermo_temp_c: f64,

    // Navigation & Power meters
    pub compass_hdg: f64,
    pub compass_bug: f64,
    pub adi_pitch: f64,
    pub adi_roll: f64,
    pub sync_phase_deg: f64,
    pub sync_sim_active: bool,
    pub sync_last_tick: Option<f64>,
    pub mm_value: f64,
    pub mm_range_idx: usize,

    // PLC registers
    pub do_register: u32,
    pub di_register: u32,
    pub demo_reg_32: u32,

    // Plant alarms
    pub alarms: Vec<AlarmEntry>,
    pub alarms_silenced: bool,

    // Component doc page demo states
    pub doc_knob_angle: f64,
    pub doc_lamp_blink: bool,
    pub doc_trend_static: MipmapSeries,
}

impl Default for IndustrialShowcaseState {
    fn default() -> Self {
        let temp_ring = SignalRingBuffer::new(IND_RING_CAP, 10.0);
        let pressure_ring = SignalRingBuffer::new(IND_RING_CAP, 10.0);
        let flow_ring = SignalRingBuffer::new(IND_RING_CAP, 10.0);

        for i in 0..320 {
            let t = i as f64 * 0.12;
            let temp = 118.0 + (t * 0.85).sin() * 9.5 + (t * 0.21).cos() * 4.2;
            let pres = 4.2 + (t * 0.55).cos() * 0.9 + (t * 1.1).sin() * 0.25;
            let flow = 74.0 + (t * 0.42).sin() * 14.0 + (t * 0.95).cos() * 3.0;
            temp_ring.push(temp as f32);
            pressure_ring.push((pres * 18.0) as f32);
            flow_ring.push(flow as f32);
        }

        let static_samples: Vec<f32> = (0..400)
            .map(|i| {
                let x = i as f32 * 0.04;
                68.0 + (x * 1.3).sin() * 18.0 + (x * 0.35).cos() * 7.0
            })
            .collect();
        let doc_trend_static = MipmapSeries::from_samples(static_samples, 0.0, 0.25);

        let alarms = vec![
            AlarmEntry::new(
                "alm-1",
                AlarmSeverity::Warning,
                "18:42:11",
                "TIC-101",
                "Reactor-A",
                "Core temperature approaching high band (126.4 °C)",
            ),
            AlarmEntry::new(
                "alm-2",
                AlarmSeverity::Info,
                "18:38:04",
                "LIC-204",
                "FeedTank-2",
                "Automated batch transfer cycle ready for confirmation",
            ),
        ];

        Self {
            temp_ring,
            pressure_ring,
            flow_ring,
            trend_live: false, // Default Frozen -> strict 0-FPS idle on open
            trend_window: "30s".into(),
            trend_hidden_channels: Vec::new(),
            trend_last_tick: None,
            sample_phase: 320.0 * 0.12,

            temp_setpoint: 120.0,
            valve_opening: 68.0,
            current_temp: 126.4,
            current_pressure: 4.35,
            current_flow: 78.2,
            tank_level: 72.5,
            motor_rpm: 1420.0,

            pump_safety: SafetySwitchState::Engaged,
            estop_latched: false,

            breaker_state: BreakerState::On,
            breaker_loto: false,
            knife_state: BreakerState::Trip,
            toggle_2pos: TogglePosition::Up,
            toggle_3pos: TogglePosition::Center,
            selector_idx: 2,
            fader_vert: 62.0,
            fader_horiz: 48.0,
            key_idx: 1,
            key_inserted: true,
            key_mom_idx: 1,
            key_mom_pulses: 0,
            sw_cover_pct: 0.0,
            sw_rocker_pct: 0.0,
            estop_press_pct: 0.0,
            estop_twist_deg: 0.0,
            breaker_travel: 1.0,
            toggle_angle_deg: 0.0,
            selector_angle_deg: 20.0,
            key_angle_deg: 45.0,

            pid_state: PidState {
                pv: 112.0,
                sp: 120.0,
                mv: 64.0,
                mode: PidMode::Auto,
                kp: 1.6,
                ki: 0.35,
                kd: 0.08,
                integral: 12.0,
                prev_error: 8.0,
                running: false,
            },
            pid_last_tick: None,
            mimic_sim_active: false,
            mimic_last_tick: None,
            mimic_flow_phase: 0.25,
            mimic_impeller_deg: 0.0,
            mimic_valve_pct: 68.0,
            mimic_pump_running: true,

            bargraph_val: 74.0,
            bargraph_peak: 88.0,
            thermo_temp_c: 64.5,

            compass_hdg: 42.0,
            compass_bug: 90.0,
            adi_pitch: 8.0,
            adi_roll: -14.0,
            sync_phase_deg: -18.0,
            sync_sim_active: false,
            sync_last_tick: None,
            mm_value: 12.4,
            mm_range_idx: 0,

            do_register: 0b0000_0101_1010_0011,
            di_register: 0b1101_0010,
            demo_reg_32: 0x0A5F_30C9,

            alarms,
            alarms_silenced: false,

            doc_knob_angle: 54.0,
            doc_lamp_blink: false,
            doc_trend_static,
        }
    }
}

impl IndustrialShowcaseState {
    pub fn window_samples(&self) -> usize {
        match self.trend_window.as_str() {
            "10s" => 100,
            "60s" => 320,
            _ => 220,
        }
    }

    pub fn is_channel_visible(&self, id: &str) -> bool {
        !self.trend_hidden_channels.iter().any(|h| h == id)
    }

    pub fn toggle_channel(&mut self, id: &str, visible: bool) {
        if visible {
            self.trend_hidden_channels.retain(|h| h != id);
        } else if !self.trend_hidden_channels.iter().any(|h| h == id) {
            self.trend_hidden_channels.push(id.to_owned());
        }
    }

    pub fn trip_estop(&mut self) {
        self.estop_latched = true;
        self.trend_live = false;
        self.mimic_sim_active = false;
        self.pid_state.running = false;
        self.sync_sim_active = false;
        self.pump_safety = SafetySwitchState::Locked;
        self.mimic_pump_running = false;
        self.do_register = 0;
        self.motor_rpm = 0.0;
        self.current_flow = 0.0;
        if !self.alarms.iter().any(|a| a.id == "alm-estop") {
            self.alarms.insert(
                0,
                AlarmEntry::new(
                    "alm-estop",
                    AlarmSeverity::Critical,
                    "18:55:00",
                    "SIS-001",
                    "Mainline",
                    "Emergency stop latched — DO outputs locked out",
                ),
            );
        }
    }

    pub fn reset_estop(&mut self) {
        self.estop_latched = false;
        self.mimic_pump_running = true;
        self.motor_rpm = 1420.0 * (self.valve_opening / 100.0).max(0.25);
        self.current_flow = 80.0 * (self.valve_opening / 100.0).max(0.15);
        self.alarms.retain(|a| a.id != "alm-estop");
    }

    pub fn apply_valve_opening(&mut self, pct: f64) {
        self.valve_opening = pct.clamp(0.0, 100.0);
        self.mimic_valve_pct = self.valve_opening;
        if !self.estop_latched && self.pump_safety == SafetySwitchState::Engaged {
            self.current_flow = 15.0 + self.valve_opening * 0.92;
            self.motor_rpm = 600.0 + self.valve_opening * 12.0;
            self.tank_level = (28.0 + self.valve_opening * 0.66).clamp(8.0, 96.0);
        }
    }

    pub fn ack_alarm(&mut self, id: &str) {
        if let Some(a) = self.alarms.iter_mut().find(|x| x.id == id) {
            a.acknowledged = true;
        }
    }

    pub fn ack_all_alarms(&mut self) {
        for a in &mut self.alarms {
            a.acknowledged = true;
        }
    }

    pub fn clear_acked_alarms(&mut self) {
        self.alarms.retain(|a| !a.acknowledged);
    }

    pub fn pause(&mut self) {
        self.trend_live = false;
        self.trend_last_tick = None;
        self.pid_state.running = false;
        self.pid_last_tick = None;
        self.mimic_sim_active = false;
        self.mimic_last_tick = None;
        self.sync_sim_active = false;
        self.sync_last_tick = None;
    }

    /// Drives live telemetry, PID step loop, P&ID flow animation, or synchroscope drift ONLY
    /// when viewing the matching page AND explicitly enabled. Strictly `0 FPS` otherwise.
    pub fn tick_poll(&mut self, active_doc: &str, now: f64, tx: &mut Tx) -> bool {
        let on_scada = active_doc == "ind-scada-dashboard";
        let on_trend = active_doc == "ind-realtime-trend";
        let on_pid = active_doc == "ind-pid-mimics";
        let on_power = active_doc == "ind-compass-power";
        let mut changed = false;

        // 1. Live trend ring buffer
        if (on_scada || on_trend) && self.trend_live && !(on_scada && self.estop_latched) {
            const INTERVAL_S: f64 = 0.10;
            let push_sample = |st: &mut Self, step: f64| {
                st.sample_phase += step;
                let t = st.sample_phase;
                let temp = st.temp_setpoint + (t * 0.85).sin() * 7.5 + (t * 0.21).cos() * 3.8;
                let pres = 4.0 + (t * 0.55).cos() * 0.9 + (t * 1.1).sin() * 0.25;
                let flow = 15.0 + st.valve_opening * 0.92 + (t * 0.42).sin() * 6.0;
                st.current_temp = temp;
                st.current_pressure = pres;
                st.current_flow = flow;
                st.temp_ring.push(temp as f32);
                st.pressure_ring.push((pres * 18.0) as f32);
                st.flow_ring.push(flow as f32);
            };
            match self.trend_last_tick {
                None => {
                    push_sample(self, 0.16);
                    self.trend_last_tick = Some(now);
                    tx.wake_after(Duration::from_millis(100));
                    changed = true;
                }
                Some(prev) => {
                    let elapsed = now - prev;
                    if elapsed < 0.095 {
                        tx.wake_after(Duration::from_secs_f64((INTERVAL_S - elapsed).max(0.01)));
                    } else {
                        push_sample(self, 0.14);
                        push_sample(self, 0.14);
                        self.trend_last_tick = Some(now);
                        tx.wake_after(Duration::from_millis(100));
                        changed = true;
                    }
                }
            }
        } else {
            self.trend_last_tick = None;
        }

        // 2. PID closed-loop step simulation (SCADA dashboard)
        if on_scada && self.pid_state.running && !self.estop_latched {
            let dt = self.pid_last_tick.map_or(0.12, |p| (now - p).max(0.0));
            if self.pid_last_tick.is_none() || dt >= 0.11 {
                self.pid_state.step(dt.clamp(0.05, 0.5), 0.0, 150.0);
                self.current_temp = self.pid_state.pv;
                self.pid_last_tick = Some(now);
                changed = true;
            }
            tx.wake_after(Duration::from_millis(120));
        } else {
            self.pid_last_tick = None;
        }

        // 3. P&ID pipe flow & pump impeller animation (opt-in only)
        if (on_scada || on_pid) && self.mimic_sim_active && self.mimic_pump_running {
            let dt = self.mimic_last_tick.map_or(0.05, |p| (now - p).max(0.0));
            if self.mimic_last_tick.is_none() || dt >= 0.045 {
                let speed = (self.mimic_valve_pct / 100.0).max(0.15) as f32;
                self.mimic_flow_phase = (self.mimic_flow_phase + dt as f32 * 0.85 * speed).rem_euclid(1.0);
                self.mimic_impeller_deg = (self.mimic_impeller_deg + dt as f32 * 220.0 * speed).rem_euclid(360.0);
                self.mimic_last_tick = Some(now);
                changed = true;
            }
            tx.wake_after(Duration::from_millis(50));
        } else {
            self.mimic_last_tick = None;
        }

        // 4. Synchroscope rotation drift (opt-in only)
        if on_power && self.sync_sim_active {
            let dt = self.sync_last_tick.map_or(0.06, |p| (now - p).max(0.0));
            if self.sync_last_tick.is_none() || dt >= 0.055 {
                let mut p = (self.sync_phase_deg + dt * 42.0).rem_euclid(360.0);
                if p > 180.0 {
                    p -= 360.0;
                }
                self.sync_phase_deg = p;
                self.sync_last_tick = Some(now);
                changed = true;
            }
            tx.wake_after(Duration::from_millis(60));
        } else {
            self.sync_last_tick = None;
        }

        changed
    }
}
