//! Vertical & horizontal liquid level meters and tank vessel gauges ([`LevelMeter`] /
//! [`TankGauge`]) with gradient or segmented fills, Hi-Hi / Hi / Lo / Lo-Lo four-level alarm
//! lines, graduated scale rulers, and tabular percentage + engineering readouts.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;
use rune::{Color, El, TextStyle, col, el, row, text};

use super::{
    ensure_industrial_aa_contrast, format_eng_value, panel_surface, recessed_surface,
};
use crate::locale::DesktopLocale;

/// Orientation of [`LevelMeter`] / [`TankGauge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LevelOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// Fill style for liquid inside the meter column/tank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LevelFillStyle {
    #[default]
    Gradient,
    Solid,
    Segmented,
}

/// Four-tier industrial alarm thresholds (`Lo-Lo <= Lo <= Hi <= Hi-Hi`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelThresholds {
    pub lo_lo: Option<f64>,
    pub lo: Option<f64>,
    pub hi: Option<f64>,
    pub hi_hi: Option<f64>,
}

impl LevelThresholds {
    pub fn new(lo_lo: f64, lo: f64, hi: f64, hi_hi: f64) -> Self {
        Self {
            lo_lo: Some(lo_lo),
            lo: Some(lo),
            hi: Some(hi),
            hi_hi: Some(hi_hi),
        }
    }

    pub fn evaluate(&self, value: f64) -> ThresholdZone {
        if self.hi_hi.is_some_and(|t| value >= t) {
            ThresholdZone::HiHi
        } else if self.lo_lo.is_some_and(|t| value <= t) {
            ThresholdZone::LoLo
        } else if self.hi.is_some_and(|t| value >= t) {
            ThresholdZone::Hi
        } else if self.lo.is_some_and(|t| value <= t) {
            ThresholdZone::Lo
        } else {
            ThresholdZone::Normal
        }
    }
}

/// Active alarm zone classified by [`LevelThresholds::evaluate`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThresholdZone {
    #[default]
    Normal,
    Hi,
    HiHi,
    Lo,
    LoLo,
}

/// Semantic sub-parts exposed by [`LevelMeter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LevelMeterPart {
    Root,
    Vessel,
    Scale,
    Readout,
}

/// Industrial liquid level meter / storage tank gauge.
pub struct LevelMeter {
    key: String,
    value: f64,
    min: f64,
    max: f64,
    orientation: LevelOrientation,
    fill_style: LevelFillStyle,
    tank_silhouette: bool,
    width: f32,
    length: f32,
    label: Option<String>,
    unit: String,
    decimals: usize,
    thresholds: LevelThresholds,
    liquid_color: Option<Color>,
    ticks: usize,
    segments: usize,
    parts: PartModifiers<LevelMeterPart>,
}

impl LevelMeter {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value,
            min: 0.0,
            max: 100.0,
            orientation: LevelOrientation::Vertical,
            fill_style: LevelFillStyle::Gradient,
            tank_silhouette: false,
            width: 56.0,
            length: 180.0,
            label: None,
            unit: "%".into(),
            decimals: 1,
            thresholds: LevelThresholds::default(),
            liquid_color: None,
            ticks: 5,
            segments: 16,
            parts: PartModifiers::new(),
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = min.max(max).max(self.min + 1e-6);
        self
    }

    pub fn orientation(mut self, orientation: LevelOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn fill_style(mut self, style: LevelFillStyle) -> Self {
        self.fill_style = style;
        self
    }

    pub fn tank_silhouette(mut self, enabled: bool) -> Self {
        self.tank_silhouette = enabled;
        self
    }

    pub fn size(mut self, thickness: f32, length: f32) -> Self {
        self.width = thickness.clamp(22.0, 140.0);
        self.length = length.clamp(96.0, 380.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
        self
    }

    pub fn thresholds(mut self, thresholds: LevelThresholds) -> Self {
        self.thresholds = thresholds;
        self
    }

    pub fn liquid_color(mut self, color: Color) -> Self {
        self.liquid_color = Some(color);
        self
    }

    pub fn ticks(mut self, intervals: usize) -> Self {
        self.ticks = intervals.clamp(2, 10);
        self
    }

    pub fn segments(mut self, count: usize) -> Self {
        self.segments = count.clamp(6, 32);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LevelMeterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let track_bg = recessed_surface(theme);

        let span = (self.max - self.min).max(1e-6);
        let clamped = if self.value.is_finite() {
            self.value.clamp(self.min, self.max)
        } else {
            self.min
        };
        let frac = ((clamped - self.min) / span).clamp(0.0, 1.0) as f32;
        let pct = frac * 100.0;
        let zone = self.thresholds.evaluate(clamped);

        let (base_fill, zone_tag, zone_color) = match zone {
            ThresholdZone::HiHi => (theme.error.base, loc.readout_hi_hi.clone(), theme.error.text),
            ThresholdZone::LoLo => (theme.error.base, loc.readout_lo_lo.clone(), theme.error.text),
            ThresholdZone::Hi => (theme.warning.base, loc.readout_hi.clone(), theme.warning.text),
            ThresholdZone::Lo => (theme.warning.base, loc.readout_lo.clone(), theme.warning.text),
            ThresholdZone::Normal => (
                self.liquid_color.unwrap_or(theme.primary.base),
                loc.readout_ok.clone(),
                theme.success.text,
            ),
        };
        let zone_fg = ensure_industrial_aa_contrast(zone_color, bg, theme.dark);
        let dim_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);

        let vessel_radius = if self.tank_silhouette {
            self.width * 0.34
        } else {
            6.0
        };

        let fill_light = match zone {
            ThresholdZone::Normal if self.liquid_color.is_none() => hex(0x69B1FF),
            ThresholdZone::Hi | ThresholdZone::Lo => hex(0xFFD666),
            ThresholdZone::HiHi | ThresholdZone::LoLo => hex(0xFF7875),
            _ => base_fill,
        };

        let mut threshold_marks = Vec::new();
        for (val_opt, col, tag) in [
            (self.thresholds.hi_hi, theme.error.base, "HH"),
            (self.thresholds.hi, theme.warning.base, "H"),
            (self.thresholds.lo, theme.warning.base, "L"),
            (self.thresholds.lo_lo, theme.error.base, "LL"),
        ] {
            if let Some(tv) = val_opt {
                let tf = ((tv - self.min) / span).clamp(0.0, 1.0) as f32;
                threshold_marks.push((tf, col, tag));
            }
        }

        let vessel_body = match self.orientation {
            LevelOrientation::Vertical => {
                let fill_h = (self.length * frac).max(if frac > 0.005 { 3.0 } else { 0.0 });
                let mut v = el()
                    .key(format!("{}/vessel", self.key))
                    .w(self.width)
                    .h(self.length)
                    .radius(vessel_radius)
                    .fill(track_bg)
                    .border(1.5, theme.color_border)
                    .clip_rounded(vessel_radius);

                match self.fill_style {
                    LevelFillStyle::Segmented => {
                        let gap = 3.0_f32;
                        let inner_h = (self.length - 8.0).max(16.0);
                        let seg_h =
                            ((inner_h - gap * (self.segments as f32 - 1.0)) / self.segments as f32)
                                .max(2.0);
                        let filled_n = (frac * self.segments as f32).round() as usize;
                        let mut segs = col()
                            .pin(Some(4.0), Some(4.0), Some(4.0), Some(4.0))
                            .gap(gap)
                            .justify_end();
                        for idx in (0..self.segments).rev() {
                            let lit = idx < filled_n;
                            let seg_f = (idx as f32 + 0.5) / self.segments as f32;
                            let seg_val = self.min + f64::from(seg_f) * span;
                            let seg_col = match self.thresholds.evaluate(seg_val) {
                                ThresholdZone::HiHi | ThresholdZone::LoLo => theme.error.base,
                                ThresholdZone::Hi | ThresholdZone::Lo => theme.warning.base,
                                ThresholdZone::Normal => {
                                    self.liquid_color.unwrap_or(theme.success.base)
                                }
                            };
                            segs = segs.child(
                                el().w_full()
                                    .h(seg_h)
                                    .radius(2.0)
                                    .fill(if lit {
                                        seg_col
                                    } else {
                                        theme.color_fill_secondary.alpha(0.35)
                                    }),
                            );
                        }
                        v = v.child(segs);
                    }
                    LevelFillStyle::Gradient => {
                        if fill_h > 0.5 {
                            v = v.child(
                                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                                    .h(fill_h)
                                    .linear_gradient(180.0, [(0.0, fill_light), (1.0, base_fill)]),
                            );
                            // Crisp meniscus highlight line on liquid top
                            if frac < 0.985 {
                                v = v.child(
                                    el().pin(Some(0.0), None, Some(0.0), Some(fill_h - 1.5))
                                        .h(2.0)
                                        .fill(Color::WHITE.alpha(0.55)),
                                );
                            }
                        }
                    }
                    LevelFillStyle::Solid => {
                        if fill_h > 0.5 {
                            v = v.child(
                                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                                    .h(fill_h)
                                    .fill(base_fill),
                            );
                        }
                    }
                }

                // Threshold alarm lines across vessel width
                for &(tf, col, _) in &threshold_marks {
                    let top = (self.length * (1.0 - tf)).clamp(1.0, self.length - 2.0);
                    v = v.child(
                        el().pin(Some(0.0), Some(top), Some(0.0), None)
                            .h(1.5)
                            .fill(col.alpha(0.95)),
                    );
                }

                // Subtle vertical glass sheen highlight on tank silhouette
                if self.tank_silhouette {
                    v = v.child(
                        el().pin(Some(self.width * 0.16), Some(8.0), None, Some(8.0))
                            .w((self.width * 0.10).clamp(3.0, 7.0))
                            .radius(4.0)
                            .fill(Color::WHITE.alpha(if theme.dark { 0.08 } else { 0.24 })),
                    );
                }

                let vessel = self.parts.apply_part(LevelMeterPart::Vessel, v, theme);

                // Right-side graduated scale ruler + alarm line tags
                let mut ruler = el().w(44.0).h(self.length).shrink_by(0.0);
                for i in 0..=self.ticks {
                    let t = i as f32 / self.ticks as f32;
                    let val = self.min + f64::from(t) * span;
                    let y = (self.length * (1.0 - t) - 6.0).clamp(0.0, self.length - 12.0);
                    ruler = ruler.child(
                        row()
                            .pin(Some(0.0), Some(y), None, None)
                            .gap(4.0)
                            .center_y()
                            .child(el().w(7.0).h(1.0).fill(theme.color_text_tertiary))
                            .child(
                                text(format!("{val:.0}"))
                                    .font(theme.font_tabular(10.0).lh(12.0))
                                    .color(dim_fg),
                            ),
                    );
                }
                let mut alarm_col = el().w(24.0).h(self.length).shrink_by(0.0);
                for &(tf, col, tag) in &threshold_marks {
                    let y = (self.length * (1.0 - tf) - 6.5).clamp(0.0, self.length - 13.0);
                    let fg = ensure_industrial_aa_contrast(col, bg, theme.dark);
                    alarm_col = alarm_col.child(
                        el().pin(Some(0.0), Some(y), None, None)
                            .px(3.0)
                            .h(13.0)
                            .radius(2.0)
                            .fill(col.alpha(0.18))
                            .center()
                            .child(
                                text(tag)
                                    .font(TextStyle::new(8.5, 700.0).lh(10.0))
                                    .color(fg),
                            ),
                    );
                }
                let scale = self.parts.apply_part(
                    LevelMeterPart::Scale,
                    row().gap(2.0).child(ruler).child(alarm_col),
                    theme,
                );

                row()
                    .gap(6.0)
                    .items_center()
                    .child(vessel)
                    .child(scale)
            }
            LevelOrientation::Horizontal => {
                let mut v = el()
                    .key(format!("{}/vessel", self.key))
                    .w_full()
                    .min_w(120.0)
                    .h(self.width.min(48.0))
                    .radius(if self.tank_silhouette {
                        self.width.min(48.0) * 0.4
                    } else {
                        6.0
                    })
                    .fill(track_bg)
                    .border(1.5, theme.color_border)
                    .clip_rounded(if self.tank_silhouette {
                        self.width.min(48.0) * 0.4
                    } else {
                        6.0
                    });
                let bar_w_pct = frac.clamp(0.0, 1.0);
                match self.fill_style {
                    LevelFillStyle::Segmented => {
                        let filled_n = (bar_w_pct * self.segments as f32).round() as usize;
                        let mut segs = row()
                            .pin(Some(4.0), Some(4.0), Some(4.0), Some(4.0))
                            .gap(3.0);
                        for idx in 0..self.segments {
                            let lit = idx < filled_n;
                            let seg_f = (idx as f32 + 0.5) / self.segments as f32;
                            let seg_val = self.min + f64::from(seg_f) * span;
                            let seg_col = match self.thresholds.evaluate(seg_val) {
                                ThresholdZone::HiHi | ThresholdZone::LoLo => theme.error.base,
                                ThresholdZone::Hi | ThresholdZone::Lo => theme.warning.base,
                                ThresholdZone::Normal => {
                                    self.liquid_color.unwrap_or(theme.success.base)
                                }
                            };
                            segs = segs.child(
                                el().grow(1.0)
                                    .h_full()
                                    .radius(2.0)
                                    .fill(if lit {
                                        seg_col
                                    } else {
                                        theme.color_fill_secondary.alpha(0.35)
                                    }),
                            );
                        }
                        v = v.child(segs);
                    }
                    LevelFillStyle::Gradient | LevelFillStyle::Solid => {
                        // Use flex ratio inside row so horizontal bar scales cleanly at any container width!
                        let fill_bar = if self.fill_style == LevelFillStyle::Gradient {
                            el().grow(bar_w_pct.max(0.0001))
                                .h_full()
                                .linear_gradient(90.0, [(0.0, base_fill), (1.0, fill_light)])
                        } else {
                            el().grow(bar_w_pct.max(0.0001)).h_full().fill(base_fill)
                        };
                        let empty_bar = el().grow((1.0 - bar_w_pct).max(0.0001)).h_full();
                        v = v.child(
                            row()
                                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .child(if bar_w_pct > 0.002 { fill_bar } else { el().w(0.0) })
                                .child(empty_bar),
                        );
                    }
                }
                let vessel = self.parts.apply_part(LevelMeterPart::Vessel, v, theme);

                let mut scale = row().w_full().justify_between();
                for i in 0..=self.ticks {
                    let t = i as f32 / self.ticks as f32;
                    let val = self.min + f64::from(t) * span;
                    scale = scale.child(
                        text(format!("{val:.0}"))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(dim_fg),
                    );
                }
                let mut threshold_legend = row().gap(8.0).flex_wrap();
                for &(_, col, tag) in &threshold_marks {
                    let fg = ensure_industrial_aa_contrast(col, bg, theme.dark);
                    threshold_legend = threshold_legend.child(
                        row()
                            .gap(3.0)
                            .center_y()
                            .child(el().size(6.0, 6.0).radius(3.0).fill(col))
                            .child(text(tag).font(TextStyle::new(10.0, 600.0).lh(12.0)).color(fg)),
                    );
                }
                col()
                    .w_full()
                    .min_w(0.0)
                    .gap(4.0)
                    .child(vessel)
                    .child(self.parts.apply_part(LevelMeterPart::Scale, scale, theme))
                    .child(threshold_legend)
            }
        };

        let val_str = format_eng_value(self.value, self.decimals);
        let readout = row()
            .gap(6.0)
            .center_y()
            .flex_wrap()
            .child(
                text(format!("{val_str} {}", self.unit))
                    .font(theme.font_tabular(15.0).lh(20.0))
                    .color(theme.color_text),
            )
            .child(
                text(format!("({pct:.0}%)"))
                    .font(theme.font_tabular(11.5).lh(16.0))
                    .color(dim_fg),
            )
            .child(
                el().px(5.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(base_fill.alpha(0.16))
                    .center()
                    .child(
                        text(zone_tag)
                            .font(TextStyle::new(10.0, 600.0).lh(12.0))
                            .color(zone_fg),
                    ),
            );
        let readout = self
            .parts
            .apply_part(LevelMeterPart::Readout, readout, theme);

        let mut root = col()
            .key(self.key.clone())
            .role("meter")
            .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
            .padding(12.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if self.orientation == LevelOrientation::Horizontal {
            root = root.w_full().min_w(0.0);
        } else {
            root = root.items_center();
        }
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root.child(vessel_body).child(readout);

        self.parts.apply_root(root, theme)
    }
}

/// Storage tank silhouette preset wrapping [`LevelMeter::tank_silhouette(true)`].
pub struct TankGauge;

impl TankGauge {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, value: f64) -> LevelMeter {
        LevelMeter::new(key, value).tank_silhouette(true)
    }
}
