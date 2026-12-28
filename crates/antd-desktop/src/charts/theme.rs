//! Chart visual theme tokens: 10-color & 20-color categorical palettes (Light/Dark
//! calibrated), Sequential & Diverging color scales, WCAG AA contrast helpers, nice-axis bounds,
//! and numeric formatting.

use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{contrast_ratio, hex, mix};
use rune::Color;

/// 10-color categorical palette (independently tuned for Light & Dark surfaces).
pub fn chart_palette_10(theme: &AntTheme) -> [Color; 10] {
    if theme.dark {
        [
            hex(0x6FA3FF),
            hex(0x5CE0AF),
            hex(0x8FA3C4),
            hex(0xFFD04A),
            hex(0xFF7A5C),
            hex(0x74D2F5),
            hex(0xAE8CE6),
            hex(0xFFB169),
            hex(0x36BDBD),
            hex(0xFFADCF),
        ]
    } else {
        [
            hex(0x5B8FF9),
            hex(0x5AD8A6),
            hex(0x5D7092),
            hex(0xF6BD16),
            hex(0xE8684A),
            hex(0x6DC8EC),
            hex(0x9270CA),
            hex(0xFF9D4D),
            hex(0x269A99),
            hex(0xFF99C3),
        ]
    }
}

/// 20-color categorical palette (Light & Dark calibrated).
pub fn chart_palette_20(theme: &AntTheme) -> [Color; 20] {
    if theme.dark {
        [
            hex(0x6FA3FF),
            hex(0xD3E2FF),
            hex(0x5CE0AF),
            hex(0xB8F5DD),
            hex(0x8FA3C4),
            hex(0xCED8E8),
            hex(0xFFD04A),
            hex(0xFFE9A8),
            hex(0xFF7A5C),
            hex(0xFFC2B3),
            hex(0x74D2F5),
            hex(0xC2ECFC),
            hex(0xAE8CE6),
            hex(0xDDD0F5),
            hex(0xFFB169),
            hex(0xFFD9B8),
            hex(0x36BDBD),
            hex(0xA4E3E3),
            hex(0xFFADCF),
            hex(0xFFD9EA),
        ]
    } else {
        [
            hex(0x5B8FF9),
            hex(0xCDDDFD),
            hex(0x5AD8A6),
            hex(0xCDF3E4),
            hex(0x5D7092),
            hex(0xCED4DE),
            hex(0xF6BD16),
            hex(0xFCEBB9),
            hex(0xE8684A),
            hex(0xF8D0C6),
            hex(0x6DC8EC),
            hex(0xD3EEF9),
            hex(0x9270CA),
            hex(0xDECFEA),
            hex(0xFF9D4D),
            hex(0xFFE0C7),
            hex(0x269A99),
            hex(0xBBDEDE),
            hex(0xFF99C3),
            hex(0xFFE0ED),
        ]
    }
}

/// Backward-compatible 8-color categorical palette derived from the 10-color palette.
pub fn chart_palette(theme: &AntTheme) -> [Color; 8] {
    if theme.dark {
        [
            hex(0x6FA3FF),
            hex(0x5CE0AF),
            hex(0xFFD04A),
            hex(0xFF7A5C),
            hex(0x36BDBD),
            hex(0xAE8CE6),
            hex(0xFFB169),
            hex(0xFFADCF),
        ]
    } else {
        [
            hex(0x1677FF),
            hex(0x52C41A),
            hex(0xFAAD14),
            hex(0xFF4D4F),
            hex(0x13C2C2),
            hex(0x722ED1),
            hex(0xFA8C16),
            hex(0xEB2F96),
        ]
    }
}

/// Semantic Sequential & Diverging color scales for chart heatmaps and maps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChartColorScale {
    #[default]
    SequentialBlue,
    SequentialGreen,
    SequentialHeat,
    SequentialPurple,
    DivergingBlueRed,
    DivergingGreenRed,
}

impl ChartColorScale {
    /// Maps normalized value `t` in `0.0..=1.0` to a smooth 5-stop calibrated Light/Dark sRGB ramp.
    pub fn sample(self, t_raw: f32, dark: bool) -> Color {
        let t = t_raw.clamp(0.0, 1.0);
        match (self, dark) {
            (Self::SequentialBlue, false) => ramp5(
                t,
                [
                    hex(0xEBF5FF),
                    hex(0xBAE0FF),
                    hex(0x69B1FF),
                    hex(0x1677FF),
                    hex(0x003EB3),
                ],
            ),
            (Self::SequentialBlue, true) => ramp5(
                t,
                [
                    hex(0x14263D),
                    hex(0x16447D),
                    hex(0x1D68C4),
                    hex(0x4096FF),
                    hex(0x91CAFF),
                ],
            ),
            (Self::SequentialGreen, false) => ramp5(
                t,
                [
                    hex(0xF6FFED),
                    hex(0xB7EB8F),
                    hex(0x73D13D),
                    hex(0x389E0D),
                    hex(0x135200),
                ],
            ),
            (Self::SequentialGreen, true) => ramp5(
                t,
                [
                    hex(0x162312),
                    hex(0x204714),
                    hex(0x389E0D),
                    hex(0x73D13D),
                    hex(0xB7EB8F),
                ],
            ),
            (Self::SequentialHeat, false) => ramp5(
                t,
                [
                    hex(0xFFFBE6),
                    hex(0xFFE58F),
                    hex(0xFAAD14),
                    hex(0xFA541C),
                    hex(0xA8071A),
                ],
            ),
            (Self::SequentialHeat, true) => ramp5(
                t,
                [
                    hex(0x2B2111),
                    hex(0x613400),
                    hex(0xD46B08),
                    hex(0xFF7A45),
                    hex(0xFFA39E),
                ],
            ),
            (Self::SequentialPurple, false) => ramp5(
                t,
                [
                    hex(0xF9F0FF),
                    hex(0xEFDBFF),
                    hex(0xB37FEB),
                    hex(0x722ED1),
                    hex(0x391085),
                ],
            ),
            (Self::SequentialPurple, true) => ramp5(
                t,
                [
                    hex(0x221633),
                    hex(0x391085),
                    hex(0x722ED1),
                    hex(0xB37FEB),
                    hex(0xEFDBFF),
                ],
            ),
            (Self::DivergingBlueRed, false) => ramp5(
                t,
                [
                    hex(0x0958D9),
                    hex(0x69B1FF),
                    hex(0xF5F5F5),
                    hex(0xFF7875),
                    hex(0xCF1322),
                ],
            ),
            (Self::DivergingBlueRed, true) => ramp5(
                t,
                [
                    hex(0x69B1FF),
                    hex(0x1D5BA6),
                    hex(0x262B36),
                    hex(0xA61D24),
                    hex(0xFF7875),
                ],
            ),
            (Self::DivergingGreenRed, false) => ramp5(
                t,
                [
                    hex(0x237804),
                    hex(0x95DE64),
                    hex(0xF5F5F5),
                    hex(0xFF7875),
                    hex(0xCF1322),
                ],
            ),
            (Self::DivergingGreenRed, true) => ramp5(
                t,
                [
                    hex(0x95DE64),
                    hex(0x389E0D),
                    hex(0x262B36),
                    hex(0xA61D24),
                    hex(0xFF7875),
                ],
            ),
        }
    }
}

#[inline]
fn ramp5(t: f32, stops: [Color; 5]) -> Color {
    let seg = (t.clamp(0.0, 1.0) * 4.0).min(3.9999);
    let idx = seg.floor() as usize;
    let local_t = seg - idx as f32;
    mix(stops[idx + 1], stops[idx], local_t)
}

/// Consolidated chart visual token bundle resolved from the active [`AntTheme`].
#[derive(Clone, Debug)]
pub struct ChartTheme {
    pub dark: bool,
    pub surface: Color,
    pub recessed: Color,
    pub tooltip_bg: Color,
    pub grid_line: Color,
    pub axis_line: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub crosshair: Color,
    pub palette10: [Color; 10],
    pub palette20: [Color; 20],
}

impl ChartTheme {
    pub fn from_theme(theme: &AntTheme) -> Self {
        let surface = chart_surface(theme);
        let recessed = chart_recessed(theme);
        let tooltip_bg = chart_tooltip_surface(theme);
        let text_secondary = ensure_chart_aa_contrast(theme.color_text_secondary, surface, theme.dark);
        Self {
            dark: theme.dark,
            surface,
            recessed,
            tooltip_bg,
            grid_line: theme.color_split,
            axis_line: theme.color_border,
            text_primary: theme.color_text,
            text_secondary,
            crosshair: theme.color_text_tertiary.alpha(0.72),
            palette10: chart_palette_10(theme),
            palette20: chart_palette_20(theme),
        }
    }

    pub fn color_at(&self, index: usize) -> Color {
        self.palette10[index % self.palette10.len()]
    }

    pub fn color_at_20(&self, index: usize) -> Color {
        self.palette20[index % self.palette20.len()]
    }
}

/// Returns an opaque card surface color matching the active Light/Dark theme.
pub(crate) fn chart_surface(theme: &AntTheme) -> Color {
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

/// Returns an opaque recessed surface color for legend pills, readouts, and tracks.
pub(crate) fn chart_recessed(theme: &AntTheme) -> Color {
    let base = chart_surface(theme);
    Color {
        a: 1.0,
        ..alpha_over(theme.color_fill_tertiary, base)
    }
}

/// Returns an opaque elevated tooltip background color guaranteed not to bleed through.
pub(crate) fn chart_tooltip_surface(theme: &AntTheme) -> Color {
    let base = if theme.dark {
        hex(0x1F2630)
    } else {
        Color::WHITE
    };
    Color { a: 1.0, ..base }
}

/// Guarantees foreground `fg` meets WCAG AA (`>= 4.5:1`) contrast against opaque `bg`.
pub fn ensure_chart_aa_contrast(fg: Color, bg: Color, dark: bool) -> Color {
    if contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let target = if dark { Color::WHITE } else { hex(0x141414) };
    for step in 1..=16 {
        let candidate = mix(target, fg, step as f32 * 0.06);
        if contrast_ratio(candidate, bg) >= 4.6 {
            return candidate;
        }
    }
    target
}

/// Chooses white or near-black/black ink yielding guaranteed WCAG AA (`>= 4.5:1`) contrast
/// against any opaque background.
pub fn best_contrast_ink(bg: Color) -> Color {
    let dark_ink = hex(0x141414);
    let r_white = contrast_ratio(Color::WHITE, bg);
    let r_black = contrast_ratio(Color::BLACK, bg);
    if r_white >= r_black {
        Color::WHITE
    } else if contrast_ratio(dark_ink, bg) >= 4.5 {
        dark_ink
    } else {
        Color::BLACK
    }
}

/// Formats numeric chart values cleanly with `-0.0` normalization and compact `k`/`M` suffixes.
pub fn format_chart_number(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    let prec = decimals.min(4);
    let rounded = if prec == 0 {
        value.round()
    } else {
        let s = 10_f64.powi(prec as i32);
        (value * s).round() / s
    };
    let v = if rounded.abs() < 1e-9 { 0.0 } else { rounded };
    if v.abs() >= 1_000_000.0 && prec == 0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if v.abs() >= 10_000.0 && prec == 0 {
        format!("{:.1}k", v / 1_000.0)
    } else {
        format!("{v:.prec$}")
    }
}

/// Computes clean rounded axis bounds `(min, max, step)` covering `[data_min, data_max]`.
pub fn compute_nice_bounds(
    data_min: f64,
    data_max: f64,
    include_zero: bool,
    ticks: usize,
) -> (f64, f64, f64) {
    let mut lo = if data_min.is_finite() { data_min } else { 0.0 };
    let mut hi = if data_max.is_finite() { data_max } else { 1.0 };
    if include_zero {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    if (hi - lo).abs() < 1e-9 {
        if lo == 0.0 {
            return (0.0, 10.0, 2.5);
        }
        let pad = lo.abs() * 0.25;
        lo -= pad;
        hi += pad;
    }
    let n = ticks.max(2) as f64;
    let raw_step = (hi - lo) / n;
    let mag = 10_f64.powf(raw_step.log10().floor());
    let norm = raw_step / mag;
    let nice_norm = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = nice_norm * mag;
    let nice_lo = (lo / step).floor() * step;
    let nice_hi = (hi / step).ceil() * step;
    (nice_lo, nice_hi.max(nice_lo + step), step)
}
