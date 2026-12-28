//! Axis unit formatting and 1-2-5 / oscilloscope division tick generators.

use std::sync::Arc;

use super::viewport::AxisRange;

/// Semantic formatting unit for plot axes and live hover/delta readouts.
#[derive(Clone, Default)]
pub enum AxisUnit {
    #[default]
    Plain,
    /// SI-scaled seconds (`ns`, `µs`, `ms`, `s`).
    Seconds,
    /// Audio/video timecode (`MM:SS.mmm` or `MM:SS`).
    Timecode,
    /// SI-scaled frequency (`Hz`, `kHz`, `MHz`).
    FrequencyHz,
    /// SI-scaled voltage (`mV`, `V`).
    Voltage,
    /// Decibels (`dB`).
    Decibels,
    /// Percentage (`%`).
    Percent,
    /// Custom user formatter `(value, span) -> String`.
    Custom(Arc<dyn Fn(f64, f64) -> String + Send + Sync>),
}

impl std::fmt::Debug for AxisUnit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Plain => f.write_str("Plain"),
            Self::Seconds => f.write_str("Seconds"),
            Self::Timecode => f.write_str("Timecode"),
            Self::FrequencyHz => f.write_str("FrequencyHz"),
            Self::Voltage => f.write_str("Voltage"),
            Self::Decibels => f.write_str("Decibels"),
            Self::Percent => f.write_str("Percent"),
            Self::Custom(_) => f.write_str("Custom(..)"),
        }
    }
}

/// Generated tick mark along a plot axis.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisTick {
    pub value: f64,
    pub norm: f32,
    pub label: String,
    pub major: bool,
}

/// Formats `value` according to `unit` and active axis `span`.
pub fn format_axis_value(value: f64, span: f64, unit: &AxisUnit) -> String {
    if !value.is_finite() {
        return "--".into();
    }
    let clean = if value.abs() < span.abs().max(1.0) * 1e-11 {
        0.0
    } else {
        value
    };
    let s = span.abs().max(1e-12);
    match unit {
        AxisUnit::Plain => format_scaled(clean, s, ""),
        AxisUnit::Seconds => {
            let abs_s = s.max(clean.abs() * 0.1);
            if abs_s < 1e-6 {
                format!("{:.1} ns", clean * 1e9)
            } else if abs_s < 1e-3 {
                format!("{:.2} µs", clean * 1e6)
            } else if abs_s < 1.0 {
                let dec = if s <= 0.01 { 2 } else if s < 0.1 { 1 } else { 0 };
                format!("{:.*} ms", dec, clean * 1e3)
            } else {
                let dec = if s < 5.0 { 2 } else if s < 30.0 { 1 } else { 0 };
                format!("{:.*} s", dec, clean)
            }
        }
        AxisUnit::Timecode => format_timecode(clean, s < 120.0),
        AxisUnit::FrequencyHz => {
            let mag = clean.abs().max(s);
            if mag >= 1_000_000.0 {
                format!("{:.2} MHz", clean / 1_000_000.0)
            } else if mag >= 1_000.0 {
                format!("{:.2} kHz", clean / 1_000.0)
            } else {
                format!("{:.1} Hz", clean)
            }
        }
        AxisUnit::Voltage => {
            if s < 0.5 && clean.abs() < 1.0 {
                let dec = if s < 0.05 { 1 } else { 0 };
                format!("{:.*} mV", dec, clean * 1_000.0)
            } else {
                let dec = if s < 4.0 { 2 } else { 1 };
                format!("{:.*} V", dec, clean)
            }
        }
        AxisUnit::Decibels => {
            let dec = if s < 10.0 { 1 } else { 0 };
            format!("{:.*} dB", dec, clean)
        }
        AxisUnit::Percent => {
            let dec = if s < 5.0 { 1 } else { 0 };
            format!("{:.*}%", dec, clean)
        }
        AxisUnit::Custom(f) => f(clean, s),
    }
}

/// Formats seconds as `MM:SS` or `MM:SS.mmm` (handles negative values gracefully).
pub fn format_timecode(secs: f64, show_millis: bool) -> String {
    if !secs.is_finite() {
        return if show_millis { "00:00.000".into() } else { "00:00".into() };
    }
    let sign = if secs < 0.0 { "-" } else { "" };
    let total_ms = (secs.abs() * 1000.0).round() as u64;
    let total_s = total_ms / 1000;
    let ms = total_ms % 1000;
    let mins = total_s / 60;
    let s = total_s % 60;
    if show_millis {
        format!("{sign}{mins:02}:{s:02}.{ms:03}")
    } else {
        format!("{sign}{mins:02}:{s:02}")
    }
}

fn format_scaled(value: f64, span: f64, suffix: &str) -> String {
    let dec = if span < 0.1 {
        3
    } else if span < 2.0 {
        2
    } else if span < 20.0 {
        1
    } else {
        0
    };
    format!("{:.*}{suffix}", dec, value)
}

/// Computes a human-friendly 1-2-5 step size for approximately `target_ticks` intervals.
pub fn nice_step(span: f64, target_ticks: usize) -> f64 {
    let n = target_ticks.max(1) as f64;
    let raw = (span.abs() / n).max(1e-12);
    let exp = raw.log10().floor();
    let mag = 10.0_f64.powf(exp);
    let frac = raw / mag;
    let nice = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Generates major and minor ticks over `range` using 1-2-5 nice-number stepping.
pub fn generate_linear_ticks(range: AxisRange, max_major: usize, unit: &AxisUnit) -> Vec<AxisTick> {
    let span = range.span();
    let step = nice_step(span, max_major.max(2));
    let minor_step = step * 0.25;
    let first = (range.min / minor_step).floor() * minor_step;
    let mut ticks = Vec::new();
    let mut guard = 0usize;
    let mut v = first;
    while v <= range.max + minor_step * 0.01 && guard < 200 {
        guard += 1;
        if v >= range.min - minor_step * 1e-4 && v <= range.max + minor_step * 1e-4 {
            let norm = ((v - range.min) / span).clamp(0.0, 1.0) as f32;
            let k = (v / step).round();
            let major = (v - k * step).abs() <= step * 1e-3;
            let label = if major {
                format_axis_value(v, span, unit)
            } else {
                String::new()
            };
            ticks.push(AxisTick {
                value: v,
                norm,
                label,
                major,
            });
        }
        v += minor_step;
    }
    ticks
}

/// Generates evenly spaced oscilloscope-style graticule ticks over `divisions` major divisions.
pub fn generate_division_ticks(
    range: AxisRange,
    divisions: usize,
    sub_divisions: usize,
    unit: &AxisUnit,
) -> Vec<AxisTick> {
    let divs = divisions.max(1);
    let subs = sub_divisions.max(1);
    let total = divs * subs;
    let span = range.span();
    let mut ticks = Vec::with_capacity(total + 1);
    for i in 0..=total {
        let norm = i as f32 / total as f32;
        let value = range.min + (i as f64 / total as f64) * span;
        let major = i % subs == 0;
        let label = if major {
            format_axis_value(value, span, unit)
        } else {
            String::new()
        };
        ticks.push(AxisTick {
            value,
            norm,
            label,
            major,
        });
    }
    ticks
}

/// Generates base-10 logarithmic decade major ticks (`10^d`, plus `2×`/`5×` labels when
/// the span is narrow) and logarithmic minor ticks (`2..=9`) over `range`.
pub fn generate_log10_ticks(range: AxisRange, unit: &AxisUnit) -> Vec<AxisTick> {
    let lo_val = range.min.max(1e-12);
    let hi_val = range.max.max(lo_val * 1.001);
    let lo_log = lo_val.log10();
    let hi_log = hi_val.log10();
    let log_span = (hi_log - lo_log).max(1e-9);
    let d_start = lo_log.floor() as i32;
    let d_end = hi_log.ceil() as i32;
    let show_sub_labels = log_span < 1.35;
    let mut ticks = Vec::new();
    for d in d_start..=d_end {
        if !(-12..=12).contains(&d) {
            continue;
        }
        let base = 10.0_f64.powi(d);
        for m in 1..=9 {
            let v = base * m as f64;
            if v < lo_val * 0.999 || v > hi_val * 1.001 {
                continue;
            }
            let norm = ((v.log10() - lo_log) / log_span).clamp(0.0, 1.0) as f32;
            let major = m == 1 || (show_sub_labels && (m == 2 || m == 5));
            let label = if major {
                format_axis_value(v, hi_val - lo_val, unit)
            } else {
                String::new()
            };
            ticks.push(AxisTick {
                value: v,
                norm,
                label,
                major,
            });
        }
    }
    ticks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_si_units_and_timecode() {
        assert_eq!(format_axis_value(0.0025, 0.01, &AxisUnit::Seconds), "2.50 ms");
        assert_eq!(format_axis_value(1250.0, 5000.0, &AxisUnit::FrequencyHz), "1.25 kHz");
        assert_eq!(format_axis_value(0.25, 0.4, &AxisUnit::Voltage), "250 mV");
        assert_eq!(format_timecode(65.432, true), "01:05.432");
        assert_eq!(format_timecode(125.0, false), "02:05");
    }

    #[test]
    fn nice_step_follows_one_two_five_sequence() {
        assert!((nice_step(10.0, 5) - 2.0).abs() < 1e-9);
        assert!((nice_step(23.0, 5) - 5.0).abs() < 1e-9);
        assert!((nice_step(0.08, 4) - 0.02).abs() < 1e-9);
    }

    #[test]
    fn division_ticks_span_zero_to_one() {
        let ticks = generate_division_ticks(AxisRange::new(-2.0, 2.0), 4, 2, &AxisUnit::Voltage);
        assert_eq!(ticks.len(), 9);
        assert!(ticks[0].major);
        assert!(!ticks[1].major);
        assert_eq!(ticks[4].norm, 0.5);
        assert!(ticks[8].major);
    }
}
