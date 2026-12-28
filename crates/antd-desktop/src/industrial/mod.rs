//! Production-grade **Industrial Control / SCADA / Telemetry Component Suite**
//! (`antd_desktop::industrial`).
//!
//! Built strictly on `antd-tokens` and `antd-primitives` (reusing `plot::PlotCanvas`,
//! `SignalRingBuffer`, `MipmapSeries`, `CurveInterpolation`, `circular_arc`, `ConcentricRing`,
//! `DragSession`, `UiCtx`, and `WidgetStore`) with zero `thread_local!` caches and strict
//! `0-FPS` idle in static / frozen / paused modes.
//!
//! 1. [`RealtimeTrend`] — multi-channel real-time process trend chart
//! 2. [`DialGauge`] / [`RadialGauge`] — analog needle & arc dashboard gauges
//! 3. [`LevelMeter`] / [`TankGauge`] — vertical/horizontal liquid level & tank vessel gauges
//! 4. [`StatusLamp`] / [`LedIndicator`] & [`AlarmBanner`] — status beacons & alarm strip
//! 5. [`SevenSegment`] & [`DigitalReadout`] — GPU vector 7-segment & engineering readouts
//! 6. [`RotaryKnob`] — precision vertical/angular drag + wheel + keyboard knob
//! 7. [`SafetySwitch`] & [`EStopButton`] — continuous-travel guarded interlock & twist-to-reset E-Stop
//! 8. [`BitRegister`] — 8 / 16 / 32-bit PLC DI/DO coil register matrix
//! 9. [`CircuitBreaker`] / [`KnifeSwitch`], [`ToggleSwitch`], [`SelectorSwitch`],
//!    [`LinearFader`] / [`ThrottleLever`], [`KeySwitch`] — physical-travel mechanical switches
//! 10. [`BargraphMeter`] & [`ThermometerGauge`] — segmented LED bargraph & dual-scale thermometer
//! 11. [`PIDFaceplate`] — ISA-101 PID loop controller (`0 FPS` paused by default)
//! 12. [`ValveActuator`], [`PumpMotor`], [`PipeFlow`] — static-by-default P&ID process mimics
//! 13. [`CompassHeading`], [`AttitudeIndicator`], [`Synchroscope`], [`AnalogMultimeter`]

pub mod bargraph_thermometer;
pub mod bit_register;
pub mod dial_gauge;
pub mod digital_readout;
pub mod fader_key_switches;
pub mod level_meter;
pub mod mechanical_switches;
pub mod nav_power_meters;
pub mod pid_faceplate;
pub mod pid_mimics;
pub mod realtime_trend;
pub mod rotary_knob;
pub mod safety_controls;
pub mod status_alarm;

#[cfg(test)]
mod tests;

use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::Color;

pub use bargraph_thermometer::{
    BargraphMeter, BargraphMeterPart, BargraphOrientation, ThermometerGauge, ThermometerPart,
};
pub use bit_register::{BitAccess, BitOrder, BitRegister, BitRegisterPart, BitToggleFn, BitWidth};
pub use dial_gauge::{
    DialGauge, DialGaugePart, DialGaugeStyle, GaugeBand, RadialGauge,
};
pub use digital_readout::{
    DigitalReadout, DigitalReadoutPart, ReadoutDisplayMode, SevenSegment,
};
pub use fader_key_switches::{
    FaderChangeFn, FaderOrientation, KeyInsertedFn, KeyPosition, KeySwitch, KeySwitchChangeFn,
    KeySwitchPart, LinearFader, LinearFaderPart, ThrottleLever,
};
pub use level_meter::{
    LevelFillStyle, LevelMeter, LevelMeterPart, LevelOrientation, LevelThresholds, TankGauge,
    ThresholdZone,
};
pub use mechanical_switches::{
    BreakerChangeFn, BreakerLotoFn, BreakerState, CircuitBreaker, CircuitBreakerPart, KnifeSwitch,
    SelectorChangeFn, SelectorSwitch, SelectorSwitchPart, ToggleChangeFn, ToggleMode,
    TogglePosition, ToggleSwitch, ToggleSwitchPart, TravelChangeFn,
};
pub use nav_power_meters::{
    AnalogMultimeter, AnalogMultimeterPart, AttitudeIndicator, AttitudeIndicatorPart,
    CompassHeading, CompassHeadingPart, HeadingBugChangeFn, MultimeterRange, MultimeterRangeFn,
    Synchroscope, SynchroscopePart,
};
pub use pid_faceplate::{PIDFaceplate, PIDFaceplatePart, PidChangeFn, PidMode, PidState};
pub use pid_mimics::{
    FlowDirection, PipeFlow, PipeFlowPart, PipeGeometry, PumpMotor, PumpMotorPart, PumpState,
    PumpToggleFn, ValveActuator, ValveActuatorPart, ValveChangeFn, ValveKind, ValveState,
};
pub use realtime_trend::{
    RealtimeTrend, RealtimeTrendPart, TrendAlarmBand, TrendChannel, TrendChannelSource,
    TrendFreezeFn, TrendToggleFn, TrendWindow, TrendWindowFn,
};
pub use rotary_knob::{KnobChangeFn, KnobDragMode, RotaryKnob, RotaryKnobPart};
pub use safety_controls::{
    EStopButton, EStopChangeFn, EStopPart, EStopTravelFn, SafetySwitch, SafetySwitchChangeFn,
    SafetySwitchPart, SafetySwitchState, SafetySwitchTravelFn,
};
pub use status_alarm::{
    AlarmAckFn, AlarmBanner, AlarmBannerPart, AlarmClearFn, AlarmEntry, AlarmSeverity,
    AlarmSilenceFn, LampMotion, LampShape, LampState, LedIndicator, StatusLamp, StatusLampPart,
};

/// Returns an opaque surface color composited safely for Light or Dark industrial panels.
pub(crate) fn panel_surface(theme: &AntTheme) -> Color {
    let base = if theme.dark {
        theme.color_bg_elevated
    } else {
        theme.color_bg_container
    };
    if base.a >= 0.999 {
        base
    } else {
        Color {
            a: 1.0,
            ..alpha_over(base, if theme.dark { hex(0x141414) } else { Color::WHITE })
        }
    }
}

/// Returns a recessed bezel surface color for dark instrument readouts (LCD / LED / tank glass).
pub(crate) fn bezel_surface(theme: &AntTheme) -> Color {
    if theme.dark {
        hex(0x0D131A)
    } else {
        hex(0x141C24)
    }
}

/// Returns a subtle opaque recessed track/fill color matching the enclosing theme.
pub(crate) fn recessed_surface(theme: &AntTheme) -> Color {
    let base = panel_surface(theme);
    Color {
        a: 1.0,
        ..alpha_over(theme.color_fill_tertiary, base)
    }
}

/// Guarantees foreground `fg` meets WCAG AA (`>= 4.5:1`) contrast against opaque `bg`.
pub fn ensure_industrial_aa_contrast(fg: Color, bg: Color, dark: bool) -> Color {
    if contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let target = if dark { Color::WHITE } else { Color::BLACK };
    for step in 1..=14 {
        let candidate = mix(fg, target, step as f32 * 0.06);
        if contrast_ratio(candidate, bg) >= 4.6 {
            return candidate;
        }
    }
    target
}

/// Formats an engineering float with fixed precision and clean `-0.0` normalization.
pub fn format_eng_value(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "---".into();
    }
    let prec = decimals.min(6);
    let rounded = if prec == 0 {
        value.round()
    } else {
        let scale = 10_f64.powi(prec as i32);
        (value * scale).round() / scale
    };
    let normalized = if rounded.abs() < 1e-9 { 0.0 } else { rounded };
    format!("{normalized:.prec$}")
}

/// Returns `true` when `key` represents keyboard activation (`Enter` or `Space`).
#[inline]
pub(crate) fn is_activate_key(key: &rune::Key) -> bool {
    matches!(key, rune::Key::Enter) || matches!(key, rune::Key::Text(t) if t == " ")
}
