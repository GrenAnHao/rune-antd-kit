//! Pure-Rust GPU-accelerated Signal Plotting & Professional DSP Analysis suite (`antd-desktop::signal`).
//!
//! Includes:
//! - Upgraded [`PlotCanvas`] foundation re-exports (dual Y-axis, `Log10`, box-zoom, `C1`/`C2` slope cursors).
//! - Upgraded [`AudioWaveform`] re-exports (stereo Peak+RMS, Loop `[A, B]`, Cue Markers, Minimap, dB ruler).
//! - Pure-Rust DSP core ([`dsp`]): Radix-2 Cooley-Tukey FFT, 5 window functions, THD/SNR/harmonics,
//!   STFT spectrogram, and 5 scientific colormaps (`Viridis`/`Magma`/`Inferno`/`Plasma`/`Turbo`).
//! - [`Oscilloscope`]: Math channels (`CH1+CH2`/`CH1-CH2`/`CH1*CH2`), trigger engine & draggable `T` handle,
//!   auto-measurements (`Vpp`/`Vrms`/`Freq`/`Duty`), `XY` Lissajous mode, `Time/div`, `V/div`, `AC/DC/GND`.
//! - [`SpectrumAnalyzer`] / [`FftPlot`]: dBFS spectrum, Linear/Log10 frequency, Peak-Hold, Top-N & harmonics.
//! - [`Spectrogram`] / [`WaterfallPlot`]: 2D GPU heatmap (`Pixels`), 5 scientific colormaps, colorbar & crosshair.
//! - [`LogicAnalyzer`]: 8/16-channel stacked digital traces, Hex Bus, pure-Rust `SPI`/`I2C`/`UART` decoders,
//!   and edge-snapping `T1`/`T2` timing cursors.
//! - [`BodePlot`]: linked Magnitude (dB) + Phase (°) Log10 subplots with automatic `GM`/`PM` detection.
//! - [`EyeDiagram`] & [`ConstellationPlot`]: SerDes eye height/width & QPSK/16-QAM/64-QAM `EVM`/`SNR`.
//!
//! Zero `thread_local!` caches, `#![forbid(unsafe_code)]`, and strict **`0 FPS` idle by default**.

pub mod bode;
pub mod dsp;
pub mod logic_analyzer;
pub mod oscilloscope;
pub mod rf_comm;
pub mod spectrogram;
pub mod spectrum;

pub use antd_primitives::plot::{
    AxisConfig, AxisRange, AxisScale, AxisTick, AxisUnit, ChannelLane, CursorOverlayLayer,
    CursorsChangeFn, CurveInterpolation, GridLayer, GridStyle, HoverChangeFn, LayerChannel,
    MipmapSeries, MultiChannelRing, PlayheadChangeFn, PlotBounds, PlotCanvas, PlotController,
    PlotCursorPair, PlotDragMode, PlotInteraction, PlotLayer, PlotLayerEntry, PlotPaintCtx,
    PlotPart, PlotRegion, PlotTheme, PlotTransform, PlotViewport, PlotVisualPreset, RegionLayer,
    SampleBin, SelectionChangeFn, SignalRingBuffer, TraceLayer, TraceSource, TriggerChangeFn,
    TriggerConfig, TriggerEdge, TriggerMode, TriggerResult, ViewportChangeFn,
    WaveformEnvelopeLayer, WaveformSource, WaveformStyle, YAxisSide, decimate_lttb,
    decimate_minmax_slice, format_axis_value, format_timecode, generate_division_ticks,
    generate_linear_ticks, generate_log10_ticks, nice_step,
};
pub use crate::audio_waveform::{
    AudioCueAddFn, AudioCueMarker, AudioCueSelectFn, AudioLoopToggleFn, AudioPlayToggleFn,
    AudioSeekFn, AudioSelectionFn, AudioViewportFn, AudioWaveform, AudioWaveformChannelLayout,
    AudioWaveformMode, AudioWaveformPart, AudioWaveformRegion, AudioWaveformSource,
};
pub use bode::{
    BodeMargins, BodePlot, BodePlotPart, BodePoint, compute_bode_margins, pid_loop_bode,
    second_order_rlc_bode,
};
pub use dsp::{
    Complex, FftResult, HarmonicMarker, ScientificColormap, SpectrogramData, SpectrumPeak,
    WindowFunction, build_colorbar_pixels, compute_fft_spectrum, compute_stft,
    fft_radix2_in_place, sample_colormap_color, sample_colormap_rgb8, synthesize_am_signal,
    synthesize_chirp_signal, synthesize_formant_signal, synthesize_fsk_signal,
    synthesize_multitone_signal, synthesize_noisy_square_signal, window_coefficients,
    window_coherent_gain,
};
pub use logic_analyzer::{
    BubbleKind, DecodedBubble, LogicAnalyzer, LogicAnalyzerPart, LogicBusGroup, LogicChannel,
    LogicProtocol, decode_i2c, decode_spi, decode_uart, snap_to_nearest_edge,
    synthesize_i2c_capture, synthesize_spi_capture, synthesize_uart_capture,
};
pub use oscilloscope::{
    Oscilloscope, OscilloscopePart, ScopeCoupling, ScopeDisplayMode, ScopeMathOp,
    ScopeMeasurements, ScopeTriggerState, apply_coupling, compute_math_trace, measure_waveform,
};
pub use rf_comm::{
    ConstellationMetrics, ConstellationPart, ConstellationPlot, EyeDiagram, EyeDiagramPart,
    EyeMetrics, IqSample, ModulationScheme, compute_constellation_metrics, compute_eye_metrics,
    ideal_constellation_points, synthesize_constellation, synthesize_serdes_eye,
};
pub use spectrogram::{Spectrogram, SpectrogramPart, WaterfallPlot};
pub use spectrum::{FftPlot, SpectrumAnalyzer, SpectrumPart, SpectrumScale};

use antd_tokens::theme::AntTheme;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::{Color, Cursor, El, TxHandler, el, text};

/// Adjusts `fg` toward black or white until WCAG contrast against `bg` is at least `min_ratio`.
pub fn ensure_signal_aa_contrast(fg: Color, bg: Color, min_ratio: f64) -> Color {
    let min_r = min_ratio as f32;
    if contrast_ratio(fg, bg) >= min_r {
        return fg;
    }
    let to_white = contrast_ratio(Color::WHITE, bg) >= contrast_ratio(Color::BLACK, bg);
    let target = if to_white { Color::WHITE } else { Color::BLACK };
    for step in 1..=20 {
        let candidate = mix(fg, target, step as f32 / 20.0);
        if contrast_ratio(candidate, bg) >= min_r {
            return candidate;
        }
    }
    target
}

pub(crate) fn instrument_panel_bg(theme: &AntTheme, preset: PlotVisualPreset) -> Color {
    match preset {
        PlotVisualPreset::InstrumentDark => hex(0x0E151E),
        PlotVisualPreset::AntStandard => {
            if theme.dark {
                theme.color_bg_elevated
            } else {
                theme.color_bg_container
            }
        }
    }
}

pub(crate) fn instrument_border_color(theme: &AntTheme, preset: PlotVisualPreset) -> Color {
    match preset {
        PlotVisualPreset::InstrumentDark => hex(0x243445),
        PlotVisualPreset::AntStandard => theme.color_border_secondary,
    }
}

pub(crate) fn instrument_chip_bg(theme: &AntTheme, preset: PlotVisualPreset, active: bool) -> Color {
    match preset {
        PlotVisualPreset::InstrumentDark => {
            if active {
                hex(0x164C7E)
            } else {
                hex(0x162230)
            }
        }
        PlotVisualPreset::AntStandard => {
            if active {
                theme.primary.bg
            } else {
                theme.color_fill_tertiary
            }
        }
    }
}

pub(crate) fn instrument_chip_fg(theme: &AntTheme, preset: PlotVisualPreset, active: bool) -> Color {
    let bg = instrument_chip_bg(theme, preset, active);
    let raw = match preset {
        PlotVisualPreset::InstrumentDark => {
            if active {
                hex(0xE6F4FF)
            } else {
                hex(0xC7D6E5)
            }
        }
        PlotVisualPreset::AntStandard => {
            if active {
                theme.primary.text
            } else {
                theme.color_text_secondary
            }
        }
    };
    ensure_signal_aa_contrast(raw, bg, 4.5)
}

pub(crate) fn instrument_text_primary(theme: &AntTheme, preset: PlotVisualPreset) -> Color {
    let bg = instrument_panel_bg(theme, preset);
    let raw = match preset {
        PlotVisualPreset::InstrumentDark => hex(0xE6EEF5),
        PlotVisualPreset::AntStandard => theme.color_text,
    };
    ensure_signal_aa_contrast(raw, bg, 4.5)
}

pub(crate) fn instrument_text_muted(theme: &AntTheme, preset: PlotVisualPreset) -> Color {
    let bg = instrument_panel_bg(theme, preset);
    let raw = match preset {
        PlotVisualPreset::InstrumentDark => hex(0x9CB2C7),
        PlotVisualPreset::AntStandard => theme.color_text_secondary,
    };
    ensure_signal_aa_contrast(raw, bg, 4.5)
}

pub(crate) fn signal_chip_btn(
    key: String,
    label: impl Into<String>,
    active: bool,
    preset: PlotVisualPreset,
    theme: &AntTheme,
    on_press: impl Fn(rune::StateAccess<'_>, &mut rune::Tx) + 'static,
) -> El {
    let lbl = label.into();
    let bg = instrument_chip_bg(theme, preset, active);
    let fg = instrument_chip_fg(theme, preset, active);
    let bdr = match preset {
        PlotVisualPreset::InstrumentDark => {
            if active {
                hex(0x4096FF)
            } else {
                hex(0x2D4257)
            }
        }
        PlotVisualPreset::AntStandard => {
            if active {
                theme.primary.border
            } else {
                theme.color_border_secondary
            }
        }
    };
    let hover = match preset {
        PlotVisualPreset::InstrumentDark => {
            if active {
                hex(0x1D5E99)
            } else {
                hex(0x223346)
            }
        }
        PlotVisualPreset::AntStandard => {
            if active {
                theme.primary.bg_hover
            } else {
                theme.color_fill_secondary
            }
        }
    };
    let btn_h = (theme.control_height - 8.0).clamp(20.0, 26.0);
    el()
        .key(key)
        .role("button")
        .label(lbl.clone())
        .px(7.0)
        .h(btn_h)
        .shrink_by(0.0)
        .radius(4.0)
        .fill(bg)
        .border(1.0, bdr)
        .hover_fill(hover)
        .center()
        .focusable(true)
        .keyboard_focus_only()
        .cursor(Cursor::Pointer)
        .on_press(TxHandler::from_erased(on_press))
        .child(
            text(lbl)
                .font(theme.font_tabular((theme.font_size_sm - 1.5).max(9.5)))
                .color(fg),
        )
}

pub(crate) fn format_freq_compact(hz: f64) -> String {
    if !hz.is_finite() || hz < 0.0 {
        return "--".into();
    }
    if hz >= 1_000_000.0 {
        format!("{:.2} MHz", hz / 1_000_000.0)
    } else if hz >= 1_000.0 {
        format!("{:.2} kHz", hz / 1_000.0)
    } else {
        format!("{:.1} Hz", hz)
    }
}

pub(crate) fn format_time_compact(secs: f64) -> String {
    if !secs.is_finite() {
        return "--".into();
    }
    let a = secs.abs();
    if a < 1e-12 {
        "0".into()
    } else if a < 1e-6 {
        format!("{:.1} ns", secs * 1e9)
    } else if a < 1e-3 {
        format!("{:.2} µs", secs * 1e6)
    } else if a < 1.0 {
        format!("{:.2} ms", secs * 1e3)
    } else {
        format!("{:.3} s", secs)
    }
}
