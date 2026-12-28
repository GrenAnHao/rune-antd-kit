//! Industrial multi-channel [`Oscilloscope`] widget with:
//! - Real-time math channel (`CH1+CH2`, `CH1-CH2`, `CH1*CH2`)
//! - Trigger engine (`Rising` / `Falling` / `Either`), draggable right-edge `T` handle, status pill (`TRIG'D` / `WAIT` / `STOP`)
//! - Auto-measurements (`Vpp`, `Vrms`, `Freq`, `Duty`) selectable across `CH1` / `CH2` / `MATH`
//! - `XY` Lissajous phase plot mode toggle (`Y(t)` <-> `CH1 vs CH2`)
//! - `Time/div`, `V/div`, `AC / DC / GND` coupling controls, and strict **`0 FPS` idle when stopped**.

use std::rc::Rc;

use rune::{
    Align, Color, El, Shape, StateAccess, Tx, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::plot::{
    AxisConfig, AxisRange, AxisUnit, CursorOverlayLayer, GridLayer, GridStyle, LayerChannel,
    MultiChannelRing, PlotBounds, PlotCanvas, PlotController, PlotDragMode, PlotInteraction,
    PlotLayer, PlotPaintCtx, PlotVisualPreset, TriggerConfig, TriggerEdge, TriggerMode,
};
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;

use crate::locale::DesktopLocale;

use super::{
    ensure_signal_aa_contrast, format_freq_compact, instrument_border_color, instrument_panel_bg,
    instrument_text_muted, instrument_text_primary, signal_chip_btn,
};

/// Semantic sub-parts exposed by [`Oscilloscope`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OscilloscopePart {
    Root,
    TopBar,
    Plot,
    BottomBar,
    Measurements,
}

/// Input coupling mode for each oscilloscope channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScopeCoupling {
    #[default]
    Dc,
    Ac,
    Gnd,
}

impl ScopeCoupling {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dc => "DC",
            Self::Ac => "AC",
            Self::Gnd => "GND",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Dc => Self::Ac,
            Self::Ac => Self::Gnd,
            Self::Gnd => Self::Dc,
        }
    }
}

/// Real-time math channel derivation across `CH1` and `CH2`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScopeMathOp {
    #[default]
    Off,
    Add,
    Sub,
    Mul,
}

impl ScopeMathOp {
    pub const ALL: [Self; 4] = [Self::Off, Self::Add, Self::Sub, Self::Mul];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Add => "CH1+CH2",
            Self::Sub => "CH1-CH2",
            Self::Mul => "CH1×CH2",
        }
    }
}

/// Time-domain `Y(t)` versus phase-domain `XY` Lissajous display mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScopeDisplayMode {
    #[default]
    TimeDomain,
    XyLissajous,
}

/// Instrument trigger lock indicator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScopeTriggerState {
    #[default]
    Stopped,
    Triggered,
    Waiting,
}

/// Automatic scalar measurements computed from a captured waveform buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScopeMeasurements {
    pub v_min: f64,
    pub v_max: f64,
    pub v_pp: f64,
    pub v_rms: f64,
    pub freq_hz: Option<f64>,
    pub duty_pct: Option<f64>,
}

/// Applies input coupling (`DC` passthrough, `AC` mean subtraction, `GND` zero line).
pub fn apply_coupling(samples: &[f32], coupling: ScopeCoupling) -> Vec<f32> {
    match coupling {
        ScopeCoupling::Dc => samples.to_vec(),
        ScopeCoupling::Gnd => vec![0.0; samples.len()],
        ScopeCoupling::Ac => {
            if samples.is_empty() {
                return Vec::new();
            }
            let mean: f64 = samples.iter().map(|&v| f64::from(v)).sum::<f64>() / samples.len() as f64;
            samples.iter().map(|&v| (f64::from(v) - mean) as f32).collect()
        }
    }
}

/// Computes derived math channel samples from `ch1` and `ch2`.
pub fn compute_math_trace(ch1: &[f32], ch2: &[f32], op: ScopeMathOp) -> Vec<f32> {
    if op == ScopeMathOp::Off {
        return Vec::new();
    }
    let n = ch1.len().min(ch2.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let v = match op {
            ScopeMathOp::Off => 0.0,
            ScopeMathOp::Add => ch1[i] + ch2[i],
            ScopeMathOp::Sub => ch1[i] - ch2[i],
            ScopeMathOp::Mul => (ch1[i] * ch2[i]) * 0.5,
        };
        out.push(v);
    }
    out
}

/// Computes `Vmin`, `Vmax`, `Vpp`, `Vrms`, `Freq` (rising midpoint crossings), and `Duty %`.
pub fn measure_waveform(samples: &[f32], sample_rate: f64) -> ScopeMeasurements {
    if samples.is_empty() || !sample_rate.is_finite() || sample_rate <= 0.0 {
        return ScopeMeasurements::default();
    }
    let mut vmin = f64::INFINITY;
    let mut vmax = f64::NEG_INFINITY;
    let mut sq = 0.0_f64;
    for &s in samples {
        let v = if s.is_finite() { f64::from(s) } else { 0.0 };
        if v < vmin {
            vmin = v;
        }
        if v > vmax {
            vmax = v;
        }
        sq += v * v;
    }
    let v_pp = (vmax - vmin).max(0.0);
    let v_rms = (sq / samples.len() as f64).sqrt();
    if v_pp < 1e-4 || samples.len() < 4 {
        return ScopeMeasurements {
            v_min: vmin,
            v_max: vmax,
            v_pp,
            v_rms,
            freq_hz: None,
            duty_pct: None,
        };
    }

    let mid = 0.5 * (vmin + vmax);
    let hyst = v_pp * 0.08;
    let mut armed = f64::from(samples[0]) <= mid - hyst;
    let mut rising_edges: Vec<f64> = Vec::new();
    let mut high_samples = 0usize;
    for (i, &s) in samples.iter().enumerate() {
        let v = f64::from(s);
        if v >= mid {
            high_samples += 1;
        }
        if i == 0 {
            continue;
        }
        let prev = f64::from(samples[i - 1]);
        if !armed && v <= mid - hyst {
            armed = true;
        } else if armed && prev < mid && v >= mid {
            let denom = (v - prev).abs().max(1e-9);
            let frac = ((mid - prev) / denom).clamp(0.0, 1.0);
            rising_edges.push((i - 1) as f64 + frac);
            armed = false;
        }
    }
    let freq_hz = if rising_edges.len() >= 2 {
        let span_s = (rising_edges.last().copied().unwrap() - rising_edges[0]) / sample_rate;
        let periods = (rising_edges.len() - 1) as f64;
        (span_s > 1e-9).then_some(periods / span_s)
    } else {
        None
    };
    let duty_pct = Some((high_samples as f64 / samples.len() as f64 * 100.0).clamp(0.0, 100.0));
    ScopeMeasurements {
        v_min: vmin,
        v_max: vmax,
        v_pp,
        v_rms,
        freq_hz,
        duty_pct,
    }
}

#[derive(Clone, Copy, Debug)]
struct ScopeUiState {
    math_op: ScopeMathOp,
    display_mode: ScopeDisplayMode,
    coupling_ch1: ScopeCoupling,
    coupling_ch2: ScopeCoupling,
    ch1_vdiv: f64,
    ch2_vdiv: f64,
    timebase_ms_div: f64,
    trigger_edge: TriggerEdge,
    trigger_level: f32,
    measure_ch: u8, // 0=CH1, 1=CH2, 2=MATH
    render_sig: u64,
}

impl Default for ScopeUiState {
    fn default() -> Self {
        Self {
            math_op: ScopeMathOp::Add,
            display_mode: ScopeDisplayMode::TimeDomain,
            coupling_ch1: ScopeCoupling::Dc,
            coupling_ch2: ScopeCoupling::Dc,
            ch1_vdiv: 1.0,
            ch2_vdiv: 1.0,
            timebase_ms_div: 1.0,
            trigger_edge: TriggerEdge::Rising,
            trigger_level: 0.45,
            measure_ch: 0,
            render_sig: 0,
        }
    }
}

struct ScopeTracesLayer {
    id: String,
    ring: MultiChannelRing,
    window_samples: usize,
    trigger: TriggerConfig,
    coupling1: ScopeCoupling,
    coupling2: ScopeCoupling,
    ch1_range: AxisRange,
    ch2_range: AxisRange,
    math_op: ScopeMathOp,
    display_mode: ScopeDisplayMode,
    c1: Color,
    c2: Color,
    c_math: Color,
}

impl PlotLayer for ScopeTracesLayer {
    fn id(&self) -> &str {
        &self.id
    }

    fn channel(&self) -> LayerChannel {
        LayerChannel::Data
    }

    fn external_rev(&self) -> Option<rune::LiveRev> {
        Some(self.ring.live_rev().clone())
    }

    fn paint(&self, ctx: &PlotPaintCtx<'_>, mut shape: Shape) -> Shape {
        let [w, h] = ctx.size;
        let mut raw1 = Vec::new();
        let mut raw2 = Vec::new();
        let _ = self.ring.query_channel_triggered_into(
            &self.trigger,
            0,
            self.window_samples,
            &mut raw1,
        );
        let _ = self.ring.query_channel_triggered_into(
            &self.trigger,
            1,
            self.window_samples,
            &mut raw2,
        );
        let ch1 = apply_coupling(&raw1, self.coupling1);
        let ch2 = apply_coupling(&raw2, self.coupling2);
        let n = ch1.len().min(ch2.len());
        if n < 2 {
            return shape;
        }

        match self.display_mode {
            ScopeDisplayMode::XyLissajous => {
                // Draw subtle origin cross-axes centered at (0, 0) in data coordinates.
                let ox = ctx.transform.x_to_px(0.0).clamp(0.0, w);
                let oy = ctx.transform.y_to_px(0.0).clamp(0.0, h);
                let axis_c = Color::WHITE.alpha(0.24);
                shape = shape
                    .segment([0.0, oy], [w, oy], 1.0, rune::LineCap::Butt, axis_c)
                    .segment([ox, 0.0], [ox, h], 1.0, rune::LineCap::Butt, axis_c);
                let mut pts = Vec::with_capacity(n.min(600));
                let stride = (n / 600).max(1);
                for i in (0..n).step_by(stride) {
                    let px = ctx.transform.x_to_px(f64::from(ch1[i])).clamp(0.0, w);
                    let py = ctx.transform.y_to_px(f64::from(ch2[i])).clamp(0.0, h);
                    pts.push([px, py]);
                }
                shape = shape
                    .stroke(pts.clone(), 4.5, self.c2.alpha(0.18))
                    .stroke(pts, 1.65, self.c2);
            }
            ScopeDisplayMode::TimeDomain => {
                let draw_trace = |mut sh: Shape, data: &[f32], yr: AxisRange, col: Color, lw: f32| -> Shape {
                    let mut pts = Vec::with_capacity(data.len().min(512));
                    let stride = (data.len() / 512).max(1);
                    for (i, &v) in data.iter().enumerate().step_by(stride) {
                        let u = i as f32 / (data.len() - 1).max(1) as f32;
                        let px = u * w;
                        let py = ctx.transform.y_to_px_in_lane(f64::from(v), yr, antd_primitives::plot::ChannelLane::full()).clamp(0.0, h);
                        pts.push([px, py]);
                    }
                    sh = sh
                        .stroke(pts.clone(), lw + 3.2, col.alpha(0.16))
                        .stroke(pts, lw, col);
                    sh
                };
                shape = draw_trace(shape, &ch1, self.ch1_range, self.c1, 1.75);
                shape = draw_trace(shape, &ch2, self.ch2_range, self.c2, 1.55);
                if self.math_op != ScopeMathOp::Off {
                    let math = compute_math_trace(&ch1, &ch2, self.math_op);
                    let math_range = AxisRange::new(
                        (self.ch1_range.min + self.ch2_range.min) * 0.75,
                        (self.ch1_range.max + self.ch2_range.max) * 0.75,
                    );
                    shape = draw_trace(shape, &math, math_range, self.c_math, 1.45);
                }
            }
        }
        shape
    }
}

/// Optional custom background layer (e.g. `AlarmBandLayer`).
pub type ScopeRunToggleFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type ScopeSingleFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;
pub type ScopeTriggerLevelFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;
pub type ScopeMathChangeFn = Rc<dyn Fn(StateAccess<'_>, ScopeMathOp, &mut Tx)>;
pub type ScopeModeChangeFn = Rc<dyn Fn(StateAccess<'_>, ScopeDisplayMode, &mut Tx)>;
pub type ScopeTimebaseFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;

/// Full-featured industrial multi-channel [`Oscilloscope`] widget.
pub struct Oscilloscope {
    key: String,
    ring: MultiChannelRing,
    controller: Option<PlotController>,
    preset: PlotVisualPreset,
    height: f32,
    running: Option<bool>,
    trigger_edge: Option<TriggerEdge>,
    trigger_level: Option<f32>,
    timebase_ms_div: Option<f64>,
    ch1_vdiv: Option<f64>,
    ch2_vdiv: Option<f64>,
    coupling_ch1: Option<ScopeCoupling>,
    coupling_ch2: Option<ScopeCoupling>,
    math_op: Option<ScopeMathOp>,
    display_mode: Option<ScopeDisplayMode>,
    extra_layers: Vec<antd_primitives::plot::PlotLayerEntry>,
    on_run_toggle: Option<ScopeRunToggleFn>,
    on_single: Option<ScopeSingleFn>,
    on_trigger_level: Option<ScopeTriggerLevelFn>,
    on_math_change: Option<ScopeMathChangeFn>,
    on_mode_change: Option<ScopeModeChangeFn>,
    on_timebase_change: Option<ScopeTimebaseFn>,
    parts: PartModifiers<OscilloscopePart>,
}

impl Oscilloscope {
    pub fn new(key: impl Into<String>, ring: MultiChannelRing) -> Self {
        Self {
            key: key.into(),
            ring,
            controller: None,
            preset: PlotVisualPreset::InstrumentDark,
            height: 256.0,
            running: None,
            trigger_edge: None,
            trigger_level: None,
            timebase_ms_div: None,
            ch1_vdiv: None,
            ch2_vdiv: None,
            coupling_ch1: None,
            coupling_ch2: None,
            math_op: None,
            display_mode: None,
            extra_layers: Vec::new(),
            on_run_toggle: None,
            on_single: None,
            on_trigger_level: None,
            on_math_change: None,
            on_mode_change: None,
            on_timebase_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn controller(mut self, ctrl: PlotController) -> Self {
        self.controller = Some(ctrl);
        self
    }

    pub fn preset(mut self, preset: PlotVisualPreset) -> Self {
        self.preset = preset;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.max(140.0);
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = Some(running);
        self
    }

    pub fn trigger_edge(mut self, edge: TriggerEdge) -> Self {
        self.trigger_edge = Some(edge);
        self
    }

    pub fn trigger_level(mut self, level: f32) -> Self {
        self.trigger_level = Some(level);
        self
    }

    pub fn timebase_ms_div(mut self, ms_div: f64) -> Self {
        self.timebase_ms_div = Some(ms_div.clamp(0.2, 10.0));
        self
    }

    pub fn ch1_vdiv(mut self, vdiv: f64) -> Self {
        self.ch1_vdiv = Some(vdiv.clamp(0.2, 5.0));
        self
    }

    pub fn ch2_vdiv(mut self, vdiv: f64) -> Self {
        self.ch2_vdiv = Some(vdiv.clamp(0.2, 5.0));
        self
    }

    pub fn coupling_ch1(mut self, c: ScopeCoupling) -> Self {
        self.coupling_ch1 = Some(c);
        self
    }

    pub fn coupling_ch2(mut self, c: ScopeCoupling) -> Self {
        self.coupling_ch2 = Some(c);
        self
    }

    pub fn math_op(mut self, op: ScopeMathOp) -> Self {
        self.math_op = Some(op);
        self
    }

    pub fn display_mode(mut self, mode: ScopeDisplayMode) -> Self {
        self.display_mode = Some(mode);
        self
    }

    pub fn extra_layer(mut self, layer: impl PlotLayer) -> Self {
        self.extra_layers.push(antd_primitives::plot::PlotLayerEntry::vector(layer));
        self
    }

    pub fn on_run_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_run_toggle = Some(Rc::new(move |sa, r, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, r, tx);
            }
        }));
        self
    }

    pub fn on_single<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_single = Some(Rc::new(move |sa, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, tx);
            }
        }));
        self
    }

    pub fn on_trigger_level<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_trigger_level = Some(Rc::new(move |sa, l, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, l, tx);
            }
        }));
        self
    }

    pub fn on_math_change<S: 'static>(mut self, f: impl Fn(&mut S, ScopeMathOp, &mut Tx) + 'static) -> Self {
        self.on_math_change = Some(Rc::new(move |sa, op, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, op, tx);
            }
        }));
        self
    }

    pub fn on_mode_change<S: 'static>(mut self, f: impl Fn(&mut S, ScopeDisplayMode, &mut Tx) + 'static) -> Self {
        self.on_mode_change = Some(Rc::new(move |sa, m, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, m, tx);
            }
        }));
        self
    }

    pub fn on_timebase_change<S: 'static>(mut self, f: impl Fn(&mut S, f64, &mut Tx) + 'static) -> Self {
        self.on_timebase_change = Some(Rc::new(move |sa, tb, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, tb, tx);
            }
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<OscilloscopePart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().signal;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui_key = format!("{}::osc_ui", self.key);
        let ui = store.get_or_insert_with(&scope, &ui_key, ScopeUiState::default);

        let is_running = self.running.unwrap_or(false);
        let math_op = self.math_op.unwrap_or(ui.math_op);
        let display_mode = self.display_mode.unwrap_or(ui.display_mode);
        let coup1 = self.coupling_ch1.unwrap_or(ui.coupling_ch1);
        let coup2 = self.coupling_ch2.unwrap_or(ui.coupling_ch2);
        let vdiv1 = self.ch1_vdiv.unwrap_or(ui.ch1_vdiv);
        let vdiv2 = self.ch2_vdiv.unwrap_or(ui.ch2_vdiv);
        let tb_ms_div = self.timebase_ms_div.unwrap_or(ui.timebase_ms_div);
        let trig_edge = self.trigger_edge.unwrap_or(ui.trigger_edge);
        let trig_lvl = self.trigger_level.unwrap_or(ui.trigger_level);
        let meas_ch = ui.measure_ch;

        let mut sig = 0xCBF2_9CE4_8422_2325_u64;
        for v in [
            math_op as u64,
            display_mode as u64,
            coup1 as u64,
            coup2 as u64,
            vdiv1.to_bits(),
            vdiv2.to_bits(),
            tb_ms_div.to_bits(),
            trig_edge as u64,
            u64::from(trig_lvl.to_bits()),
        ] {
            sig ^= v;
            sig = sig.wrapping_mul(0x0100_0000_01B3);
        }
        if ui.render_sig != sig {
            store.update(&scope, &ui_key, ScopeUiState::default, |u| u.render_sig = sig);
            self.ring.live_rev().bump();
        }

        let total_s = tb_ms_div * 10.0 * 1e-3;
        let win_samples = ((self.ring.sample_rate() * total_s).round() as usize).clamp(64, 4096);
        let ch1_range = AxisRange::new(-vdiv1 * 4.0, vdiv1 * 4.0);
        let ch2_range = AxisRange::new(-vdiv2 * 4.0, vdiv2 * 4.0);
        let trig_cfg = TriggerConfig {
            channel: 0,
            edge: trig_edge,
            mode: TriggerMode::Auto,
            level: trig_lvl,
            hysteresis: 0.08,
            pre_trigger_ratio: 0.25,
            holdoff_samples: 0,
        };

        // Snapshot waveforms for trigger state & Auto-Measurements.
        let mut s1 = Vec::new();
        let mut s2 = Vec::new();
        let trig_res = self.ring.query_channel_triggered_into(&trig_cfg, 0, win_samples, &mut s1);
        let _ = self.ring.query_channel_triggered_into(&trig_cfg, 1, win_samples, &mut s2);
        let c1_sig = apply_coupling(&s1, coup1);
        let c2_sig = apply_coupling(&s2, coup2);
        let meas_sig = match meas_ch {
            1 => &c2_sig,
            2 if math_op != ScopeMathOp::Off => &compute_math_trace(&c1_sig, &c2_sig, math_op),
            _ => &c1_sig,
        };
        let meas = measure_waveform(meas_sig, self.ring.sample_rate());
        let trig_state = if !is_running {
            ScopeTriggerState::Stopped
        } else if trig_res.triggered {
            ScopeTriggerState::Triggered
        } else {
            ScopeTriggerState::Waiting
        };

        let init_vp = if display_mode == ScopeDisplayMode::XyLissajous {
            antd_primitives::plot::PlotViewport::new(ch1_range, ch2_range)
        } else {
            antd_primitives::plot::PlotViewport::new(AxisRange::new(0.0, total_s), ch1_range)
        };
        let ctrl = self
            .controller
            .unwrap_or_else(|| PlotController::for_key(cx, &self.key, init_vp));
        ctrl.set_bounds(if display_mode == ScopeDisplayMode::XyLissajous {
            PlotBounds::default().x_bounds(ch1_range).y_bounds(ch2_range)
        } else {
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, total_s))
                .x_span_limits(total_s * 0.1, total_s)
                .y_bounds(AxisRange::new(ch1_range.min * 2.0, ch1_range.max * 2.0))
        });
        ctrl.set_units(
            if display_mode == ScopeDisplayMode::XyLissajous {
                AxisUnit::Voltage
            } else {
                AxisUnit::Seconds
            },
            AxisUnit::Voltage,
        );
        ctrl.set_default_viewport(init_vp);
        ctrl.set_viewport(init_vp);
        ctrl.set_trigger_y_range(Some(ch1_range));
        ctrl.set_trigger_level(if display_mode == ScopeDisplayMode::TimeDomain {
            Some(trig_lvl)
        } else {
            None
        });

        let c_ch1 = hex(0xFADB14);
        let c_ch2 = hex(0x36CFC9);
        let c_math = hex(0xFF4D8D);

        let panel_bg = instrument_panel_bg(theme, self.preset);
        let panel_bdr = instrument_border_color(theme, self.preset);
        let fg_pri = instrument_text_primary(theme, self.preset);
        let fg_mut = instrument_text_muted(theme, self.preset);

        // Top control bar
        let (trig_lbl, trig_bg, trig_fg) = match trig_state {
            ScopeTriggerState::Triggered => (loc.trig_state_trigd.clone(), hex(0x163826), hex(0x73D13D)),
            ScopeTriggerState::Waiting => (loc.trig_state_wait.clone(), hex(0x3B2B10), hex(0xFFC53D)),
            ScopeTriggerState::Stopped => (loc.trig_state_stop.clone(), hex(0x2B2F36), hex(0xD9E2EC)),
        };

        let mut top_left = row().min_w(0.0).flex_wrap().gap(5.0).items_center();
        let cb_run = self.on_run_toggle.clone();
        top_left = top_left.child(signal_chip_btn(
            format!("{}-run", self.key),
            if is_running { &loc.osc_stop } else { &loc.osc_run },
            !is_running,
            self.preset,
            theme,
            move |sa, tx| {
                if let Some(cb) = &cb_run {
                    cb(sa, !is_running, tx);
                } else {
                    tx.live_only();
                }
            },
        ));
        if let Some(cb_single) = self.on_single.clone() {
            top_left = top_left.child(signal_chip_btn(
                format!("{}-single", self.key),
                &loc.osc_single,
                false,
                self.preset,
                theme,
                move |sa, tx| cb_single(sa, tx),
            ));
        }
        top_left = top_left.child(
            el().px(7.0)
                .h(22.0)
                .shrink_by(0.0)
                .radius(4.0)
                .fill(trig_bg)
                .center()
                .child(
                    text(trig_lbl)
                        .font(theme.font_tabular(10.0))
                        .color(ensure_signal_aa_contrast(trig_fg, trig_bg, 4.5)),
                ),
        );

        let (st_te, sc_te, uk_te) = (store.clone(), scope.clone(), ui_key.clone());
        top_left = top_left.child(signal_chip_btn(
            format!("{}-edge", self.key),
            match trig_edge {
                TriggerEdge::Rising => &loc.trig_rising,
                TriggerEdge::Falling => &loc.trig_falling,
                TriggerEdge::Either => &loc.trig_either,
            },
            false,
            self.preset,
            theme,
            move |_, _| {
                st_te.update(&sc_te, &uk_te, ScopeUiState::default, |u| {
                    u.trigger_edge = match u.trigger_edge {
                        TriggerEdge::Rising => TriggerEdge::Falling,
                        TriggerEdge::Falling => TriggerEdge::Either,
                        TriggerEdge::Either => TriggerEdge::Rising,
                    };
                });
            },
        ));

        for tb in [0.5_f64, 1.0, 2.0] {
            let active = (tb_ms_div - tb).abs() < 0.05;
            let (st_tb, sc_tb, uk_tb, cb_tb) = (
                store.clone(),
                scope.clone(),
                ui_key.clone(),
                self.on_timebase_change.clone(),
            );
            top_left = top_left.child(signal_chip_btn(
                format!("{}-tb-{tb}", self.key),
                format!("{tb:.1}ms"),
                active,
                self.preset,
                theme,
                move |sa, tx| {
                    st_tb.update(&sc_tb, &uk_tb, ScopeUiState::default, |u| u.timebase_ms_div = tb);
                    if let Some(cb) = &cb_tb {
                        cb(sa, tb, tx);
                    }
                },
            ));
        }

        let (st_xy, sc_xy, uk_xy, cb_xy) = (
            store.clone(),
            scope.clone(),
            ui_key.clone(),
            self.on_mode_change.clone(),
        );
        top_left = top_left.child(signal_chip_btn(
            format!("{}-mode", self.key),
            match display_mode {
                ScopeDisplayMode::TimeDomain => &loc.mode_xy,
                ScopeDisplayMode::XyLissajous => &loc.mode_yt,
            },
            display_mode == ScopeDisplayMode::XyLissajous,
            self.preset,
            theme,
            move |sa, tx| {
                let next = match display_mode {
                    ScopeDisplayMode::TimeDomain => ScopeDisplayMode::XyLissajous,
                    ScopeDisplayMode::XyLissajous => ScopeDisplayMode::TimeDomain,
                };
                st_xy.update(&sc_xy, &uk_xy, ScopeUiState::default, |u| u.display_mode = next);
                if let Some(cb) = &cb_xy {
                    cb(sa, next, tx);
                }
            },
        ));

        let mut math_row = row().min_w(0.0).gap(4.0).items_center().flex_wrap().child(
            text(&loc.math_label)
                .font(theme.font_tabular(10.0))
                .color(fg_mut),
        );
        for op in ScopeMathOp::ALL {
            let (st_m, sc_m, uk_m, cb_m) = (
                store.clone(),
                scope.clone(),
                ui_key.clone(),
                self.on_math_change.clone(),
            );
            math_row = math_row.child(signal_chip_btn(
                format!("{}-math-{}", self.key, op.label()),
                if op == ScopeMathOp::Off { &loc.math_off } else { op.label() },
                math_op == op,
                self.preset,
                theme,
                move |sa, tx| {
                    st_m.update(&sc_m, &uk_m, ScopeUiState::default, |u| u.math_op = op);
                    if let Some(cb) = &cb_m {
                        cb(sa, op, tx);
                    }
                },
            ));
        }

        let top_bar = self.parts.apply_part(
            OscilloscopePart::TopBar,
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .justify_between()
                .child(top_left)
                .child(math_row),
            theme,
        );

        let mut plot = PlotCanvas::new(format!("{}-canvas", self.key))
            .controller(ctrl.clone())
            .preset(self.preset)
            .height(self.height)
            .show_cursor_bar(true)
            .x_axis(AxisConfig::default().unit(if display_mode == ScopeDisplayMode::XyLissajous {
                AxisUnit::Voltage
            } else {
                AxisUnit::Seconds
            }))
            .y_axis(AxisConfig::default().unit(AxisUnit::Voltage))
            .interaction(PlotInteraction {
                primary_drag: PlotDragMode::Pan,
                shift_drag: PlotDragMode::BoxZoom,
                wheel_zoom_x: true,
                ctrl_wheel_zoom_y: true,
                double_click_reset: true,
                enable_crosshair: true,
                enable_cursor_drag: true,
                keyboard_nav: true,
            })
            .layer(GridLayer::new(
                format!("{}-grid", self.key),
                GridStyle::OscilloscopeGraticule {
                    x_divs: 10,
                    y_divs: 8,
                    sub_divs: 5,
                },
            ))
            .layers(self.extra_layers)
            .layer(ScopeTracesLayer {
                id: format!("{}-traces", self.key),
                ring: self.ring.clone(),
                window_samples: win_samples,
                trigger: trig_cfg,
                coupling1: coup1,
                coupling2: coup2,
                ch1_range,
                ch2_range,
                math_op,
                display_mode,
                c1: c_ch1,
                c2: c_ch2,
                c_math,
            })
            .layer(
                CursorOverlayLayer::new(format!("{}-ov", self.key))
                    .show_crosshair(true)
                    .show_playhead(false)
                    .show_selection(display_mode == ScopeDisplayMode::TimeDomain)
                    .show_cursors(display_mode == ScopeDisplayMode::TimeDomain)
                    .show_trigger(display_mode == ScopeDisplayMode::TimeDomain)
                    .trigger_y_range(ch1_range),
            );
        let (st_tl, sc_tl, uk_tl, cb_tl) = (
            store.clone(),
            scope.clone(),
            ui_key.clone(),
            self.on_trigger_level,
        );
        plot = plot.on_trigger_change_any(Rc::new(move |sa, lvl, tx| {
            st_tl.update(&sc_tl, &uk_tl, ScopeUiState::default, |u| u.trigger_level = lvl);
            if let Some(cb) = &cb_tl {
                cb(sa, lvl, tx);
            } else {
                tx.live_only();
            }
        }));
        let plot_el = self.parts.apply_part(OscilloscopePart::Plot, plot.build(cx), theme);

        // Bottom channel controls + Auto-Measurements bar
        let (st_c1, sc_c1, uk_c1) = (store.clone(), scope.clone(), ui_key.clone());
        let (st_c2, sc_c2, uk_c2) = (store.clone(), scope.clone(), ui_key.clone());
        let (st_v1, sc_v1, uk_v1) = (store.clone(), scope.clone(), ui_key.clone());
        let (st_v2, sc_v2, uk_v2) = (store.clone(), scope.clone(), ui_key.clone());
        let chan_row = row()
            .min_w(0.0)
            .flex_wrap()
            .gap(10.0)
            .items_center()
            .child(
                row()
                    .gap(5.0)
                    .items_center()
                    .child(el().w(10.0).h(3.0).radius(1.5).fill(c_ch1))
                    .child(text("CH1").font(theme.font_tabular(10.5)).color(fg_pri))
                    .child(signal_chip_btn(
                        format!("{}-ch1-vdiv", self.key),
                        format!("{vdiv1:.1}V/div"),
                        false,
                        self.preset,
                        theme,
                        move |_, _| {
                            st_v1.update(&sc_v1, &uk_v1, ScopeUiState::default, |u| {
                                u.ch1_vdiv = if u.ch1_vdiv < 0.7 {
                                    1.0
                                } else if u.ch1_vdiv < 1.5 {
                                    2.0
                                } else {
                                    0.5
                                };
                            });
                        },
                    ))
                    .child(signal_chip_btn(
                        format!("{}-ch1-coup", self.key),
                        coup1.label(),
                        coup1 != ScopeCoupling::Dc,
                        self.preset,
                        theme,
                        move |_, _| {
                            st_c1.update(&sc_c1, &uk_c1, ScopeUiState::default, |u| {
                                u.coupling_ch1 = u.coupling_ch1.next();
                            });
                        },
                    )),
            )
            .child(
                row()
                    .gap(5.0)
                    .items_center()
                    .child(el().w(10.0).h(3.0).radius(1.5).fill(c_ch2))
                    .child(text("CH2").font(theme.font_tabular(10.5)).color(fg_pri))
                    .child(signal_chip_btn(
                        format!("{}-ch2-vdiv", self.key),
                        format!("{vdiv2:.1}V/div"),
                        false,
                        self.preset,
                        theme,
                        move |_, _| {
                            st_v2.update(&sc_v2, &uk_v2, ScopeUiState::default, |u| {
                                u.ch2_vdiv = if u.ch2_vdiv < 0.7 {
                                    1.0
                                } else if u.ch2_vdiv < 1.5 {
                                    2.0
                                } else {
                                    0.5
                                };
                            });
                        },
                    ))
                    .child(signal_chip_btn(
                        format!("{}-ch2-coup", self.key),
                        coup2.label(),
                        coup2 != ScopeCoupling::Dc,
                        self.preset,
                        theme,
                        move |_, _| {
                            st_c2.update(&sc_c2, &uk_c2, ScopeUiState::default, |u| {
                                u.coupling_ch2 = u.coupling_ch2.next();
                            });
                        },
                    )),
            )
            .child(
                text(format!("{} {trig_lvl:+.2} V", loc.trig_level))
                    .font(theme.font_tabular(10.0))
                    .color(fg_mut),
            );

        let freq_txt = meas.freq_hz.map_or_else(|| "--".into(), format_freq_compact);
        let duty_txt = meas.duty_pct.map_or_else(|| "--".into(), |d| format!("{d:.1}%"));
        let meas_strip = row()
            .min_w(0.0)
            .flex_wrap()
            .gap(6.0)
            .items_center()
            .child(text(&loc.measure_label).font(theme.font_tabular(10.0)).color(fg_mut))
            .children([(0u8, "CH1"), (1u8, "CH2"), (2u8, "MATH")].into_iter().map(|(id, lbl)| {
                let (st_ms, sc_ms, uk_ms) = (store.clone(), scope.clone(), ui_key.clone());
                signal_chip_btn(
                    format!("{}-meas-src-{id}", self.key),
                    lbl,
                    meas_ch == id,
                    self.preset,
                    theme,
                    move |_, _| {
                        st_ms.update(&sc_ms, &uk_ms, ScopeUiState::default, |u| u.measure_ch = id);
                    },
                )
            }))
            .child(meas_pill(theme, self.preset, &loc.meas_vpp, &format!("{:.2} V", meas.v_pp)))
            .child(meas_pill(theme, self.preset, &loc.meas_vrms, &format!("{:.2} V", meas.v_rms)))
            .child(meas_pill(theme, self.preset, &loc.meas_freq, &freq_txt))
            .child(meas_pill(theme, self.preset, &loc.meas_duty, &duty_txt));

        let bottom_bar = self.parts.apply_part(
            OscilloscopePart::BottomBar,
            col()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .child(chan_row)
                .child(self.parts.apply_part(OscilloscopePart::Measurements, meas_strip, theme)),
            theme,
        );

        let root = col()
            .key(self.key)
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(panel_bg)
            .border(1.0, panel_bdr)
            .child(top_bar)
            .child(plot_el)
            .child(bottom_bar);
        let root = self.parts.apply_part(OscilloscopePart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

fn meas_pill(theme: &AntTheme, preset: PlotVisualPreset, label: &str, value: &str) -> El {
    let bg = match preset {
        PlotVisualPreset::InstrumentDark => hex(0x162230),
        PlotVisualPreset::AntStandard => theme.color_fill_tertiary,
    };
    let bdr = instrument_border_color(theme, preset);
    let lbl_c = ensure_signal_aa_contrast(
        match preset {
            PlotVisualPreset::InstrumentDark => hex(0x8FA3B5),
            PlotVisualPreset::AntStandard => theme.color_text_tertiary,
        },
        bg,
        4.5,
    );
    let val_c = ensure_signal_aa_contrast(
        match preset {
            PlotVisualPreset::InstrumentDark => hex(0xE6EEF5),
            PlotVisualPreset::AntStandard => theme.color_text,
        },
        bg,
        4.5,
    );
    row()
        .px(7.0)
        .h(22.0)
        .gap(5.0)
        .shrink_by(0.0)
        .radius(4.0)
        .fill(bg)
        .border(1.0, bdr)
        .center_y()
        .child(text(label).font(theme.font_tabular(9.5)).color(lbl_c))
        .child(
            text(value)
                .font(theme.font_tabular(10.5))
                .color(val_c)
                .align(Align::End),
        )
}
