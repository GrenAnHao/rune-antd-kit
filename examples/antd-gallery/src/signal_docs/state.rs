//! State, lazy signal synthesis, and strict 0-FPS-idle live poll drivers for the **Signal & DSP**
//! component group (8 pages: `signal-dsp-lab`, `signal-plot-canvas`, `signal-oscilloscope`,
//! `signal-audio-waveform`, `signal-spectrum-fft`, `signal-spectrogram`, `signal-logic-analyzer`,
//! `signal-bode-rf`).

use std::cell::RefCell;
use std::f64::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use antd_rune::desktop::{AudioCueMarker, AudioWaveformChannelLayout, AudioWaveformMode};
use antd_rune::plot::{
    AxisRange, AxisScale, AxisUnit, MipmapSeries, MultiChannelRing, PlotBounds, PlotController,
    PlotCursorPair, PlotDragMode, PlotViewport, PlotVisualPreset, TriggerEdge,
};
use antd_rune::signal::{
    LogicProtocol, ModulationScheme, ScientificColormap, ScopeCoupling, ScopeDisplayMode,
    ScopeMathOp, SpectrogramData, SpectrumScale, WindowFunction, compute_stft,
    synthesize_am_signal, synthesize_chirp_signal, synthesize_formant_signal,
    synthesize_fsk_signal, synthesize_multitone_signal, synthesize_noisy_square_signal,
};
use rune::{Color, Pixels, Tx};

pub const AUDIO_SAMPLE_RATE: f64 = 48_000.0;
pub const AUDIO_SAMPLE_COUNT: usize = 1_000_000; // ~20.83 s stereo master
pub const LIVE_AUDIO_SR: f64 = 8_000.0;
pub const LIVE_AUDIO_WINDOW_SECS: f64 = 3.0;
pub const OSC_SAMPLE_RATE: f64 = 50_000.0;
pub const OSC_RING_CAP: usize = 16_384;
pub const DSP_SAMPLE_RATE: f64 = 16_384.0;

/// `Clone` + `Debug` wrapper around `rune::Pixels` for gallery state structs.
#[derive(Clone)]
pub struct DebugPixels(pub Pixels);

impl std::fmt::Debug for DebugPixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugPixels").finish()
    }
}

/// Shared waveform preset selector for `Signal & DSP Lab` and `Spectrum Analyzer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SignalPresetKind {
    #[default]
    Multitone,
    Square,
    AmMod,
    Chirp,
}

/// Reactive showcase state for all 8 Signal & DSP pages (default strictly `0 FPS` idle).
#[derive(Clone, Debug)]
pub struct SignalShowcaseState {
    // 0. Flagship Signal & DSP Lab (`signal-dsp-lab`)
    pub lab_running: bool,
    pub lab_preset: SignalPresetKind,
    pub lab_window: WindowFunction,
    pub lab_fft_size: usize,
    pub lab_colormap: ScientificColormap,
    pub lab_protocol: LogicProtocol,

    // 1. PlotCanvas (`signal-plot-canvas`)
    pub plot_preset: PlotVisualPreset,
    pub plot_show_grid: bool,
    pub plot_show_band: bool,
    pub plot_dual_y: bool,
    pub plot_x_scale: AxisScale,
    pub plot_y_scale: AxisScale,
    pub plot_drag_mode: PlotDragMode,
    pub plot_ctrl: PlotController,
    pub plot_hybrid_ctrl: PlotController,
    pub plot_chirp: Rc<RefCell<Option<MipmapSeries>>>,
    pub plot_right_series: Rc<RefCell<Option<MipmapSeries>>>,
    pub plot_log_series: Rc<RefCell<Option<MipmapSeries>>>,
    pub plot_heatmap_pixels: DebugPixels,

    // 2. AudioWaveform (`signal-audio-waveform`)
    pub aw_channels: Rc<RefCell<Option<Vec<MipmapSeries>>>>,
    pub aw_mode: AudioWaveformMode,
    pub aw_layout: AudioWaveformChannelLayout,
    pub aw_playing: bool,
    pub aw_loop_enabled: bool,
    pub aw_show_minimap: bool,
    pub aw_show_db_ruler: bool,
    pub aw_cues: Vec<AudioCueMarker>,
    pub aw_playhead_secs: f64,
    pub aw_selection: Option<(f64, f64)>,
    pub aw_controller: PlotController,
    aw_last_tick: Option<f64>,

    pub aw_live_ring: MultiChannelRing,
    pub aw_live_running: bool,
    pub aw_live_phase: f64,
    pub aw_live_controller: PlotController,
    aw_live_last_tick: Option<f64>,

    // 3. Oscilloscope (`signal-oscilloscope`)
    pub osc_ring: MultiChannelRing,
    pub osc_running: bool,
    pub osc_single_armed: bool,
    pub osc_phase: f64,
    pub osc_trigger_edge: TriggerEdge,
    pub osc_trigger_level: f32,
    pub osc_timebase_ms_per_div: f64,
    pub osc_ch1_vdiv: f64,
    pub osc_ch2_vdiv: f64,
    pub osc_math_op: ScopeMathOp,
    pub osc_display_mode: ScopeDisplayMode,
    pub osc_coupling_ch1: ScopeCoupling,
    pub osc_coupling_ch2: ScopeCoupling,
    pub osc_controller: PlotController,
    pub osc_stacked_controller: PlotController,
    osc_last_tick: Option<f64>,

    // 4. Spectrum Analyzer (`signal-spectrum-fft`)
    pub spec_preset: SignalPresetKind,
    pub spec_window: WindowFunction,
    pub spec_fft_size: usize,
    pub spec_scale: SpectrumScale,
    pub spec_cache_multitone: Rc<RefCell<Option<Vec<f32>>>>,
    pub spec_cache_square: Rc<RefCell<Option<Vec<f32>>>>,
    pub spec_cache_am: Rc<RefCell<Option<Vec<f32>>>>,
    pub spec_cache_chirp: Rc<RefCell<Option<Vec<f32>>>>,

    // 5. Spectrogram (`signal-spectrogram`)
    pub stft_kind: u8, // 0=chirp, 1=formant, 2=fsk
    pub stft_colormap: ScientificColormap,
    pub stft_chirp: Rc<RefCell<Option<SpectrogramData>>>,
    pub stft_formant: Rc<RefCell<Option<SpectrogramData>>>,
    pub stft_fsk: Rc<RefCell<Option<SpectrogramData>>>,

    // 6. Logic Analyzer (`signal-logic-analyzer`)
    pub la_protocol: LogicProtocol,
    pub la_channels: usize,

    // 7. Bode / Eye / Constellation (`signal-bode-rf`)
    pub bode_preset: u8, // 0=PID 3-pole, 1=RLC resonant
    pub rf_scheme: ModulationScheme,
    pub rf_snr_db: f64,
}

impl Default for SignalShowcaseState {
    fn default() -> Self {
        let plot_vp = PlotViewport::new(AxisRange::new(0.0, 2.0), AxisRange::new(-1.5, 1.5));
        let plot_ctrl = PlotController::new(plot_vp);
        plot_ctrl.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, 2.0))
                .x_span_limits(0.05, 2.0)
                .y_bounds(AxisRange::new(-3.0, 3.0))
                .y_span_limits(0.4, 6.0),
        );
        plot_ctrl.set_units(AxisUnit::Seconds, AxisUnit::Voltage);
        plot_ctrl.set_y_right(Some(AxisRange::new(-40.0, 10.0)), AxisScale::Linear, AxisUnit::Decibels);
        plot_ctrl.set_cursors(PlotCursorPair {
            x_a: Some(0.45),
            x_b: Some(1.15),
            y_a: Some(0.95),
            y_b: Some(-0.95),
        });

        let hybrid_vp = PlotViewport::new(AxisRange::new(0.0, 2.0), AxisRange::new(-1.2, 1.2));
        let hybrid_ctrl = PlotController::new(hybrid_vp);
        hybrid_ctrl.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, 2.0))
                .x_span_limits(0.05, 2.0)
                .y_bounds(AxisRange::new(-1.2, 1.2)),
        );
        hybrid_ctrl.set_units(AxisUnit::Seconds, AxisUnit::Plain);

        let dur = AUDIO_SAMPLE_COUNT as f64 / AUDIO_SAMPLE_RATE;
        let aw_vp = PlotViewport::new(AxisRange::new(0.0, dur), AxisRange::new(-1.0, 1.0));
        let aw_ctrl = PlotController::new(aw_vp);
        aw_ctrl.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, dur))
                .x_span_limits(0.01, dur)
                .y_bounds(AxisRange::new(-1.0, 1.0)),
        );
        aw_ctrl.set_units(AxisUnit::Timecode, AxisUnit::Plain);
        aw_ctrl.set_playhead_tints_data(true);
        aw_ctrl.set_playhead(Some(7.4));
        aw_ctrl.set_selection(Some((6.0, 11.5)));

        let live_cap = (LIVE_AUDIO_SR * LIVE_AUDIO_WINDOW_SECS) as usize;
        let live_ring = MultiChannelRing::new(2, live_cap, LIVE_AUDIO_SR);
        let mut live_phase = 0.0;
        let (prefill_l, prefill_r) = synthesize_live_audio_chunk(live_cap, &mut live_phase);
        live_ring.push_planar(&[&prefill_l, &prefill_r]);

        let live_vp = PlotViewport::new(
            AxisRange::new(0.0, LIVE_AUDIO_WINDOW_SECS),
            AxisRange::new(-1.0, 1.0),
        );
        let live_ctrl = PlotController::new(live_vp);
        live_ctrl.set_units(AxisUnit::Timecode, AxisUnit::Plain);

        let tb_ms_div = 1.0_f64;
        let total_s = (tb_ms_div * 10.0) * 1e-3;
        let osc_ring = MultiChannelRing::new(2, OSC_RING_CAP, OSC_SAMPLE_RATE);
        let mut osc_phase = 0.0;
        let (ch1, ch2) = synthesize_osc_chunk(2048, &mut osc_phase);
        osc_ring.push_planar(&[&ch1, &ch2]);

        let osc_vp = PlotViewport::new(AxisRange::new(0.0, total_s), AxisRange::new(-4.0, 4.0));
        let osc_ctrl = PlotController::new(osc_vp);
        osc_ctrl.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, total_s))
                .x_span_limits(total_s * 0.1, total_s)
                .y_bounds(AxisRange::new(-8.0, 8.0))
                .y_span_limits(0.5, 16.0),
        );
        osc_ctrl.set_units(AxisUnit::Seconds, AxisUnit::Voltage);
        osc_ctrl.set_trigger_y_range(Some(AxisRange::new(-4.0, 4.0)));
        osc_ctrl.set_trigger_level(Some(0.45));
        osc_ctrl.set_cursors(PlotCursorPair {
            x_a: Some(total_s * 0.25),
            x_b: Some(total_s * 0.50),
            y_a: Some(1.95),
            y_b: Some(-1.65),
        });

        let osc_stacked_ctrl = PlotController::new(osc_vp);
        osc_stacked_ctrl.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, total_s))
                .x_span_limits(total_s * 0.1, total_s)
                .y_bounds(AxisRange::new(-4.0, 4.0)),
        );
        osc_stacked_ctrl.set_units(AxisUnit::Seconds, AxisUnit::Voltage);

        let aw_cues = vec![
            AudioCueMarker::new("c1", 2.2, "Intro").color(Color::srgb(0x52C41A)),
            AudioCueMarker::new("c2", 6.0, "Drop").color(Color::srgb(0x1677FF)),
            AudioCueMarker::new("c3", 13.0, "Bridge").color(Color::srgb(0xFAAD14)),
        ];

        Self {
            lab_running: false,
            lab_preset: SignalPresetKind::Multitone,
            lab_window: WindowFunction::Hann,
            lab_fft_size: 1024,
            lab_colormap: ScientificColormap::Viridis,
            lab_protocol: LogicProtocol::Spi,

            plot_preset: PlotVisualPreset::AntStandard,
            plot_show_grid: true,
            plot_show_band: true,
            plot_dual_y: true,
            plot_x_scale: AxisScale::Linear,
            plot_y_scale: AxisScale::Linear,
            plot_drag_mode: PlotDragMode::Pan,
            plot_ctrl,
            plot_hybrid_ctrl: hybrid_ctrl,
            plot_chirp: Rc::new(RefCell::new(None)),
            plot_right_series: Rc::new(RefCell::new(None)),
            plot_log_series: Rc::new(RefCell::new(None)),
            plot_heatmap_pixels: build_spectrogram_pixels(),

            aw_channels: Rc::new(RefCell::new(None)),
            aw_mode: AudioWaveformMode::Mirror,
            aw_layout: AudioWaveformChannelLayout::Stacked,
            aw_playing: false,
            aw_loop_enabled: true,
            aw_show_minimap: true,
            aw_show_db_ruler: true,
            aw_cues,
            aw_playhead_secs: 7.4,
            aw_selection: Some((6.0, 11.5)),
            aw_controller: aw_ctrl,
            aw_last_tick: None,

            aw_live_ring: live_ring,
            aw_live_running: false,
            aw_live_phase: live_phase,
            aw_live_controller: live_ctrl,
            aw_live_last_tick: None,

            osc_ring,
            osc_running: false,
            osc_single_armed: false,
            osc_phase,
            osc_trigger_edge: TriggerEdge::Rising,
            osc_trigger_level: 0.45,
            osc_timebase_ms_per_div: tb_ms_div,
            osc_ch1_vdiv: 1.0,
            osc_ch2_vdiv: 1.0,
            osc_math_op: ScopeMathOp::Add,
            osc_display_mode: ScopeDisplayMode::TimeDomain,
            osc_coupling_ch1: ScopeCoupling::Dc,
            osc_coupling_ch2: ScopeCoupling::Dc,
            osc_controller: osc_ctrl,
            osc_stacked_controller: osc_stacked_ctrl,
            osc_last_tick: None,

            spec_preset: SignalPresetKind::Multitone,
            spec_window: WindowFunction::Hann,
            spec_fft_size: 1024,
            spec_scale: SpectrumScale::Linear,
            spec_cache_multitone: Rc::new(RefCell::new(None)),
            spec_cache_square: Rc::new(RefCell::new(None)),
            spec_cache_am: Rc::new(RefCell::new(None)),
            spec_cache_chirp: Rc::new(RefCell::new(None)),

            stft_kind: 0,
            stft_colormap: ScientificColormap::Viridis,
            stft_chirp: Rc::new(RefCell::new(None)),
            stft_formant: Rc::new(RefCell::new(None)),
            stft_fsk: Rc::new(RefCell::new(None)),

            la_protocol: LogicProtocol::Spi,
            la_channels: 8,

            bode_preset: 0,
            rf_scheme: ModulationScheme::Qam16,
            rf_snr_db: 24.0,
        }
    }
}

impl SignalShowcaseState {
    pub fn ensure_chirp_series(&self) -> MipmapSeries {
        let mut slot = self.plot_chirp.borrow_mut();
        if let Some(s) = slot.as_ref() {
            return s.clone();
        }
        let n = 40_000usize;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / (n as f64 / 2.0); // 0..2s
            let freq = 2.0 + 18.0 * (t * 0.5);
            let env = 0.35 + 0.65 * (TAU * 0.8 * t).sin().abs();
            let v = env * (TAU * freq * t).sin() + 0.18 * (TAU * 31.0 * t).cos();
            samples.push(v.clamp(-1.1, 1.1) as f32);
        }
        let built = MipmapSeries::from_samples(samples, 0.0, 2.0 / n as f64);
        *slot = Some(built.clone());
        built
    }

    pub fn ensure_right_axis_series(&self) -> MipmapSeries {
        let mut slot = self.plot_right_series.borrow_mut();
        if let Some(s) = slot.as_ref() {
            return s.clone();
        }
        let n = 2_000usize;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / (n as f64 / 2.0);
            let db = -32.0 + 30.0 * (-(t - 0.85).powi(2) * 3.8).exp() + 4.0 * (TAU * 1.6 * t).sin();
            samples.push(db as f32);
        }
        let built = MipmapSeries::from_samples(samples, 0.0, 2.0 / n as f64);
        *slot = Some(built.clone());
        built
    }

    pub fn ensure_log_series(&self) -> MipmapSeries {
        let mut slot = self.plot_log_series.borrow_mut();
        if let Some(s) = slot.as_ref() {
            return s.clone();
        }
        let n = 1_024usize;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let x = 0.05 + (i as f64 / n as f64) * 1.95;
            let v = 0.15 + 1.15 * (-((x - 0.55).abs() * 2.5)).exp() + 0.12 * (TAU * 6.0 * x).sin().abs();
            samples.push(v as f32);
        }
        let built = MipmapSeries::from_samples(samples, 0.05, 1.95 / n as f64);
        *slot = Some(built.clone());
        built
    }

    pub fn ensure_dsp_signal(&self, preset: SignalPresetKind) -> Vec<f32> {
        let slot = match preset {
            SignalPresetKind::Multitone => &self.spec_cache_multitone,
            SignalPresetKind::Square => &self.spec_cache_square,
            SignalPresetKind::AmMod => &self.spec_cache_am,
            SignalPresetKind::Chirp => &self.spec_cache_chirp,
        };
        let mut guard = slot.borrow_mut();
        if let Some(v) = guard.as_ref() {
            return v.clone();
        }
        let built = match preset {
            SignalPresetKind::Multitone => synthesize_multitone_signal(2048, DSP_SAMPLE_RATE, 1000.0, 0.095, 0.048, 0.002),
            SignalPresetKind::Square => synthesize_noisy_square_signal(2048, DSP_SAMPLE_RATE, 640.0),
            SignalPresetKind::AmMod => synthesize_am_signal(2048, DSP_SAMPLE_RATE),
            SignalPresetKind::Chirp => synthesize_chirp_signal(2048, DSP_SAMPLE_RATE, 250.0, 5200.0),
        };
        *guard = Some(built.clone());
        built
    }

    pub fn ensure_stft(&self, kind: u8) -> SpectrogramData {
        let slot = match kind {
            1 => &self.stft_formant,
            2 => &self.stft_fsk,
            _ => &self.stft_chirp,
        };
        let mut guard = slot.borrow_mut();
        if let Some(d) = guard.as_ref() {
            return d.clone();
        }
        let sig = match kind {
            1 => synthesize_formant_signal(6144, DSP_SAMPLE_RATE),
            2 => synthesize_fsk_signal(6144, DSP_SAMPLE_RATE),
            _ => synthesize_chirp_signal(6144, DSP_SAMPLE_RATE, 250.0, 6200.0),
        };
        let built = compute_stft(&sig, DSP_SAMPLE_RATE, 256, 64, WindowFunction::Hann, -100.0, 0.0);
        *guard = Some(built.clone());
        built
    }

    /// Lazily synthesizes the 1M-sample stereo audio track on first visit to `AudioWaveform`.
    pub fn ensure_audio_channels(&self) -> Vec<MipmapSeries> {
        let mut slot = self.aw_channels.borrow_mut();
        if let Some(ch) = slot.as_ref() {
            return ch.clone();
        }
        let (left, right) = synthesize_master_track(AUDIO_SAMPLE_COUNT, AUDIO_SAMPLE_RATE);
        let built = vec![
            MipmapSeries::from_audio(left, AUDIO_SAMPLE_RATE),
            MipmapSeries::from_audio(right, AUDIO_SAMPLE_RATE),
        ];
        *slot = Some(built.clone());
        built
    }

    pub fn set_osc_timebase(&mut self, ms_per_div: f64) {
        self.osc_timebase_ms_per_div = ms_per_div.clamp(0.2, 5.0);
        let total_s = self.osc_timebase_ms_per_div * 10.0 * 1e-3;
        let v_half = self.osc_ch1_vdiv * 4.0;
        let vp = PlotViewport::new(AxisRange::new(0.0, total_s), AxisRange::new(-v_half, v_half));
        self.osc_controller.set_bounds(
            PlotBounds::default()
                .x_bounds(AxisRange::new(0.0, total_s))
                .x_span_limits(total_s * 0.1, total_s)
                .y_bounds(AxisRange::new(-v_half * 2.0, v_half * 2.0))
                .y_span_limits(0.5, v_half * 4.0),
        );
        self.osc_controller.set_default_viewport(vp);
        self.osc_controller.set_viewport(vp);
        self.osc_controller.set_cursors(PlotCursorPair {
            x_a: Some(total_s * 0.25),
            x_b: Some(total_s * 0.50),
            ..self.osc_controller.cursors()
        });
        self.osc_stacked_controller.set_default_viewport(vp);
        self.osc_stacked_controller.set_viewport(vp);
    }

    pub fn trigger_single_shot(&mut self) {
        let (ch1, ch2) = synthesize_osc_chunk(1024, &mut self.osc_phase);
        self.osc_ring.push_planar(&[&ch1, &ch2]);
        self.osc_running = false;
        self.osc_single_armed = false;
    }

    pub fn pause_all(&mut self) {
        self.lab_running = false;
        self.aw_playing = false;
        self.aw_live_running = false;
        self.osc_running = false;
        self.aw_last_tick = None;
        self.aw_live_last_tick = None;
        self.osc_last_tick = None;
    }

    /// Drives active playback / streaming timers strictly on the matching route.
    /// Returns `false` (strict 0-FPS idle) whenever paused or on any other route.
    pub fn tick_poll(
        &mut self,
        active_doc: &str,
        isolate_demo: Option<&str>,
        now: f64,
        tx: &mut Tx,
    ) -> bool {
        let on_audio = active_doc == "signal-audio-waveform";
        let on_osc = active_doc == "signal-oscilloscope";
        let on_lab = active_doc == "signal-dsp-lab";
        if !on_audio && !on_osc && !on_lab {
            self.aw_last_tick = None;
            self.aw_live_last_tick = None;
            self.osc_last_tick = None;
            return false;
        }
        let mut active = false;

        if on_audio {
            let allow_editor = isolate_demo.is_none_or(|d| d == "daw-audio-editor");
            let allow_live = isolate_demo.is_none_or(|d| d == "daw-live-stream");

            if allow_editor && self.aw_playing {
                let dt = self
                    .aw_last_tick
                    .map_or(0.016, |prev| (now - prev).clamp(0.0, 0.05));
                self.aw_last_tick = Some(now);
                let dur = AUDIO_SAMPLE_COUNT as f64 / AUDIO_SAMPLE_RATE;
                let mut next = self.aw_controller.playhead_x().unwrap_or(self.aw_playhead_secs) + dt;
                if self.aw_loop_enabled
                    && let Some((a, b)) = self.aw_controller.selection_x()
                    && b - a > 0.05
                    && next >= b
                {
                    next = a;
                } else if next >= dur {
                    next = 0.0;
                }
                self.aw_playhead_secs = next;
                self.aw_controller.set_playhead(Some(next));
                active = true;
            } else {
                self.aw_last_tick = None;
            }

            if allow_live && self.aw_live_running {
                let dt = self
                    .aw_live_last_tick
                    .map_or(0.016, |prev| (now - prev).clamp(0.004, 0.05));
                self.aw_live_last_tick = Some(now);
                let count = ((dt * LIVE_AUDIO_SR).round() as usize).clamp(32, 600);
                let (l, r) = synthesize_live_audio_chunk(count, &mut self.aw_live_phase);
                self.aw_live_ring.push_planar(&[&l, &r]);
                active = true;
            } else {
                self.aw_live_last_tick = None;
            }
        } else {
            self.aw_last_tick = None;
            self.aw_live_last_tick = None;
        }

        if (on_osc && self.osc_running) || (on_lab && self.lab_running) {
            let dt = self
                .osc_last_tick
                .map_or(0.016, |prev| (now - prev).clamp(0.004, 0.05));
            self.osc_last_tick = Some(now);
            let count = ((dt * OSC_SAMPLE_RATE).round() as usize).clamp(128, 1200);
            let (ch1, ch2) = synthesize_osc_chunk(count, &mut self.osc_phase);
            self.osc_ring.push_planar(&[&ch1, &ch2]);
            active = true;
        } else {
            self.osc_last_tick = None;
        }

        if active {
            tx.live_only();
            tx.wake_after(Duration::from_millis(16));
        }
        active
    }
}

fn build_spectrogram_pixels() -> DebugPixels {
    let (w, h) = (128u32, 64u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let v = 1.0 - (y as f32 / (h - 1) as f32);
        for x in 0..w {
            let u = x as f32 / (w - 1) as f32;
            let ridge = 0.14 + 0.70 * u;
            let dist = (v - ridge).abs();
            let ridge2 = 0.82 - 0.55 * u;
            let dist2 = (v - ridge2).abs();
            let energy = ((-(dist * dist) * 28.0).exp() * 0.92
                + (-(dist2 * dist2) * 34.0).exp() * 0.42
                + 0.08 * ((u * 24.0).sin() * (v * 14.0).cos()).abs())
            .clamp(0.0, 1.0);
            let (r, g, b) = if energy < 0.35 {
                let k = energy / 0.35;
                (10.0 + 18.0 * k, 18.0 + 62.0 * k, 36.0 + 82.0 * k)
            } else if energy < 0.7 {
                let k = (energy - 0.35) / 0.35;
                (28.0 + 180.0 * k, 80.0 + 110.0 * k, 118.0 - 40.0 * k)
            } else {
                let k = (energy - 0.7) / 0.3;
                (208.0 + 44.0 * k, 190.0 - 95.0 * k, 78.0 - 25.0 * k)
            };
            rgba.extend_from_slice(&[r.round() as u8, g.round() as u8, b.round() as u8, 220]);
        }
    }
    DebugPixels(Pixels::from_rgba(w, h, rgba))
}

fn synthesize_master_track(len: usize, sample_rate: f64) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    let mut rng = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next_noise = || -> f64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        ((rng & 0xFFFF) as f64 / 32768.0) - 1.0
    };

    for i in 0..len {
        let t = i as f64 / sample_rate;
        let beat_pos = (t * 2.0).fract();
        let section_gain = if t < 3.5 {
            0.32 + 0.14 * (t / 3.5)
        } else if t < 6.0 {
            0.46 + 0.36 * ((t - 3.5) / 2.5)
        } else if t < 13.0 {
            0.88 + 0.10 * (t * 0.7).sin()
        } else if t < 16.0 {
            0.38 + 0.12 * (t * 1.1).cos()
        } else {
            (0.68 * (1.0 - (t - 16.0) / 5.2)).max(0.12)
        };
        let kick_env = (-beat_pos * 10.5).exp();
        let kick = (TAU * (52.0 + 95.0 * (-beat_pos * 18.0).exp()) * beat_pos).sin() * kick_env * 0.65;
        let off_pos = (t * 2.0 + 0.5).fract();
        let snare_env = if (6.0..13.5).contains(&t) {
            (-off_pos * 22.0).exp() * 0.42
        } else {
            (-off_pos * 34.0).exp() * 0.14
        };
        let noise = next_noise() * snare_env;
        let chord_l = 0.28 * (TAU * 110.0 * t).sin()
            + 0.18 * (TAU * 220.4 * t + 0.4).sin()
            + 0.12 * (TAU * 330.0 * t + 0.8 * (t * 0.8).sin()).sin();
        let chord_r = 0.28 * (TAU * 110.2 * t + 0.35).sin()
            + 0.18 * (TAU * 219.8 * t + 0.9).sin()
            + 0.12 * (TAU * 329.5 * t + 0.8 * (t * 0.8 + 1.1).sin()).sin();
        let pan = 0.12 * (t * 0.9).sin();
        let l = ((kick + chord_l + noise * (0.9 - pan)) * section_gain).clamp(-0.98, 0.98) as f32;
        let r = ((kick + chord_r + noise * (0.9 + pan)) * section_gain).clamp(-0.98, 0.98) as f32;
        left.push(l);
        right.push(r);
    }
    (left, right)
}

fn synthesize_live_audio_chunk(count: usize, phase: &mut f64) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(count);
    let mut right = Vec::with_capacity(count);
    let dt = 1.0 / LIVE_AUDIO_SR;
    for _ in 0..count {
        let p = *phase;
        let burst = (0.5 + 0.5 * (p * 1.9).sin()).powf(1.8);
        let syllabic = 0.35 + 0.65 * (p * 8.4).sin().abs();
        let env = (0.14 + 0.78 * burst * syllabic).clamp(0.05, 0.95);
        let l = (env * (0.72 * (TAU * 185.0 * p).sin() + 0.28 * (TAU * 420.0 * p).sin())) as f32;
        let r_env = (env * (0.85 + 0.15 * (p * 3.1).cos())).clamp(0.05, 0.95);
        let r = (r_env * (0.70 * (TAU * 185.5 * p + 0.7).sin() + 0.30 * (TAU * 510.0 * p).sin())) as f32;
        left.push(l);
        right.push(r);
        *phase += dt;
    }
    (left, right)
}

fn synthesize_osc_chunk(count: usize, phase: &mut f64) -> (Vec<f32>, Vec<f32>) {
    let mut ch1 = Vec::with_capacity(count);
    let mut ch2 = Vec::with_capacity(count);
    let dt = 1.0 / OSC_SAMPLE_RATE;
    for _ in 0..count {
        let t = *phase;
        let am = 1.0 + 0.12 * (TAU * 3.2 * t).sin();
        let v1 = am * (2.05 * (TAU * 400.0 * t).sin() + 0.32 * (TAU * 1200.0 * t).sin());
        let cyc = (t * 400.0).fract();
        let v2 = 2.6 * (-cyc * 6.5).exp() * (TAU * 1600.0 * t).sin() - 0.85;
        ch1.push(v1.clamp(-3.9, 3.9) as f32);
        ch2.push(v2.clamp(-3.9, 3.9) as f32);
        *phase += dt;
    }
    (ch1, ch2)
}
