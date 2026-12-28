//! Anti-aliased analog dial / radial dashboard gauge ([`DialGauge`] / [`RadialGauge`])
//! combining the 4× RGSS WGSL [`circular_arc`](antd_primitives::circular_arc::build_circular_arc)
//! shader, crisp vector scale ticks, normal/warning/danger zone bands, smooth tapered needle,
//! concentric pivot hub, and tabular engineering readout.

use std::f32::consts::PI;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{ConcentricRing, PartModifiers};
use rune::{Color, El, LineCap, Shape, TextStyle, col, el, text};

use super::{ensure_industrial_aa_contrast, format_eng_value, panel_surface};

/// Visual mode of [`DialGauge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialGaugeStyle {
    /// Classic analog pointer needle sweeping inside colored zone arcs.
    #[default]
    Needle,
    /// Modern dashboard progress arc fill (alias: [`RadialGauge`]).
    Arc,
    /// Both colored progress arc and crisp pointer needle.
    NeedleAndArc,
}

/// Semantic range segment rendered along the outer dial perimeter.
#[derive(Clone, Debug, PartialEq)]
pub struct GaugeBand {
    pub from: f64,
    pub to: f64,
    pub color: Color,
}

impl GaugeBand {
    pub fn new(from: f64, to: f64, color: Color) -> Self {
        Self {
            from: from.min(to),
            to: from.max(to),
            color,
        }
    }
}

/// Semantic sub-parts exposed by [`DialGauge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialGaugePart {
    Root,
    Dial,
    Readout,
    Label,
}

/// Precision anti-aliased `270°` / `180°` industrial dial gauge (needle, arc, or combined).
pub struct DialGauge {
    key: String,
    value: f64,
    min: f64,
    max: f64,
    size: f32,
    start_deg: f32,
    sweep_deg: f32,
    major_ticks: usize,
    minor_per_major: usize,
    show_tick_labels: bool,
    style: DialGaugeStyle,
    stroke_width: f32,
    decimals: usize,
    label: Option<String>,
    unit: Option<String>,
    bands: Vec<GaugeBand>,
    active_color: Option<Color>,
    show_frame: bool,
    parts: PartModifiers<DialGaugePart>,
}

impl DialGauge {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value,
            min: 0.0,
            max: 100.0,
            size: 168.0,
            start_deg: 135.0,
            sweep_deg: 270.0,
            major_ticks: 5,
            minor_per_major: 4,
            show_tick_labels: true,
            style: DialGaugeStyle::Needle,
            stroke_width: 10.0,
            decimals: 1,
            label: None,
            unit: None,
            bands: Vec::new(),
            active_color: None,
            show_frame: true,
            parts: PartModifiers::new(),
        }
    }

    /// Configures a `270°` sweep dial (`135° -> 405°`).
    pub fn sweep_270(mut self) -> Self {
        self.start_deg = 135.0;
        self.sweep_deg = 270.0;
        self
    }

    /// Configures a `180°` semi-circular dial (`180° -> 360°`).
    pub fn sweep_180(mut self) -> Self {
        self.start_deg = 180.0;
        self.sweep_deg = 180.0;
        self
    }

    /// Configures arbitrary start angle and sweep angle in degrees (clockwise, 0° = East).
    pub fn arc_degrees(mut self, start_deg: f32, sweep_deg: f32) -> Self {
        self.start_deg = start_deg;
        self.sweep_deg = sweep_deg.clamp(45.0, 355.0);
        self
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = min.max(max).max(self.min + 1e-6);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(96.0, 420.0);
        self
    }

    pub fn style(mut self, style: DialGaugeStyle) -> Self {
        self.style = style;
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.clamp(4.0, 28.0);
        self
    }

    pub fn major_ticks(mut self, intervals: usize) -> Self {
        self.major_ticks = intervals.clamp(2, 12);
        self
    }

    pub fn minor_ticks(mut self, per_major: usize) -> Self {
        self.minor_per_major = per_major.min(10);
        self
    }

    pub fn show_tick_labels(mut self, show: bool) -> Self {
        self.show_tick_labels = show;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn bands(mut self, bands: impl IntoIterator<Item = GaugeBand>) -> Self {
        self.bands = bands.into_iter().collect();
        self
    }

    pub fn active_color(mut self, color: Color) -> Self {
        self.active_color = Some(color);
        self
    }

    pub fn show_frame(mut self, show: bool) -> Self {
        self.show_frame = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DialGaugePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let bg = panel_surface(theme);
        let sz = self.size;
        let is_semi = self.sweep_deg <= 190.0;
        let span = (self.max - self.min).max(1e-6);
        let clamped = if self.value.is_finite() {
            self.value.clamp(self.min, self.max)
        } else {
            self.min
        };
        let frac = ((clamped - self.min) / span) as f32;

        let default_bands = if self.bands.is_empty() {
            vec![
                GaugeBand::new(self.min, self.min + span * 0.65, theme.success.base),
                GaugeBand::new(self.min + span * 0.65, self.min + span * 0.85, theme.warning.base),
                GaugeBand::new(self.min + span * 0.85, self.max, theme.error.base),
            ]
        } else {
            self.bands
        };

        let active_c = self.active_color.unwrap_or_else(|| {
            default_bands
                .iter()
                .rev()
                .find(|b| clamped >= b.from && clamped <= b.to + 1e-6)
                .map_or(theme.primary.base, |b| b.color)
        });
        let text_accent = ensure_industrial_aa_contrast(active_c, bg, theme.dark);
        let tick_major_c = theme.color_text_secondary;
        let tick_minor_c = theme.color_text_quaternary;
        let trail_c = if theme.dark {
            Color::WHITE.alpha(0.18)
        } else {
            Color::BLACK.alpha(0.13)
        };

        let sw = self.stroke_width.min(sz * 0.14);
        let cx_pt = sz * 0.5;
        let cy_pt = sz * 0.5;
        let margin = if sz >= 28.0 { 1.0 } else { 0.75 };
        let start_rad = self.start_deg.to_radians();
        let sweep_rad = self.sweep_deg.to_radians();

        let mut dial = el()
            .key(format!("{}/dial", self.key))
            .w(sz)
            .h(sz)
            .shrink_by(0.0)
            .inert();

        // 1. Base track + colored zone bands / progress arc via 4x RGSS WGSL `build_circular_arc`.
        // In Arc / NeedleAndArc modes, separate the outer semantic zone ring from the inner
        // value progress arc with a crisp 2px concentric gap so both layers read distinctly.
        let show_arc_fill = matches!(self.style, DialGaugeStyle::Arc | DialGaugeStyle::NeedleAndArc);
        let band_sw = if show_arc_fill {
            (sw * 0.36).max(3.5)
        } else {
            sw
        };
        let band_size = sz;
        let (base_size, base_sw, base_off) = if show_arc_fill {
            let gap = 2.0;
            let s = (sz - (band_sw + gap) * 2.0).max(24.0);
            let w = (sw * 0.85).max(5.5).min(s * 0.22);
            (s, w, (sz - s) * 0.5)
        } else {
            (sz, sw, 0.0)
        };
        let track_frac = if show_arc_fill { frac } else { 0.0 };
        let base_arc = build_circular_arc_ctx(cx, CircularArcSpec {
            size: base_size,
            stroke_width: base_sw,
            start_rad,
            sweep_rad,
            frac: track_frac,
            success_frac: None,
            cap: if show_arc_fill {
                ArcCap::Round
            } else {
                ArcCap::Butt
            },
            steps: None,
            trail_color: trail_c,
            active_color: active_c,
            success_color: theme.success.base,
            gradient_stops: None,
        });
        dial = dial.child(base_arc.pin(Some(base_off), Some(base_off), None, None));

        // Zone band arcs along the outer perimeter at high contrast for both Light and Dark themes.
        for band in &default_bands {
            let f0 = ((band.from - self.min) / span).clamp(0.0, 1.0) as f32;
            let f1 = ((band.to - self.min) / span).clamp(0.0, 1.0) as f32;
            if f1 - f0 <= 0.004 {
                continue;
            }
            let b_start = start_rad + f0 * sweep_rad;
            let b_sweep = (f1 - f0) * sweep_rad;
            let band_arc = build_circular_arc_ctx(cx, CircularArcSpec {
                size: band_size,
                stroke_width: band_sw,
                start_rad: b_start,
                sweep_rad: b_sweep,
                frac: 1.0,
                success_frac: None,
                cap: ArcCap::Butt,
                steps: None,
                trail_color: Color::TRANSPARENT,
                active_color: band.color.alpha(if show_arc_fill { 0.96 } else { 0.94 }),
                success_color: Color::TRANSPARENT,
                gradient_stops: None,
            });
            dial = dial.child(band_arc.pin(Some(0.0), Some(0.0), None, None));
        }

        // 2. Vector ticks + tapered anti-aliased needle positioned cleanly inside the inner arc.
        let inner_arc_r = (base_size * 0.5 - base_sw * 0.5 - margin).max(12.0);
        let tick_outer = (inner_arc_r - base_sw * 0.5 - 3.5).max(10.0);
        let major_len = (sz * 0.068).clamp(6.0, 12.0);
        let minor_len = major_len * 0.55;
        let total_sub = self.major_ticks * self.minor_per_major.max(1);
        let mut shape = Shape::with_capacity(total_sub + 8).view_box(sz, sz);

        for i in 0..=total_sub {
            let is_major = self.minor_per_major == 0 || i % self.minor_per_major.max(1) == 0;
            if !is_major && self.minor_per_major == 0 {
                continue;
            }
            let t = i as f32 / total_sub.max(1) as f32;
            let ang = start_rad + t * sweep_rad;
            let (sa, ca) = ang.sin_cos();
            let r_out = tick_outer;
            let r_in = (r_out - if is_major { major_len } else { minor_len }).max(6.0);
            shape = shape.segment(
                [cx_pt + ca * r_in, cy_pt + sa * r_in],
                [cx_pt + ca * r_out, cy_pt + sa * r_out],
                if is_major { 1.6 } else { 0.9 },
                LineCap::Round,
                if is_major { tick_major_c } else { tick_minor_c },
            );
        }

        if matches!(
            self.style,
            DialGaugeStyle::Needle | DialGaugeStyle::NeedleAndArc
        ) {
            let needle_ang = start_rad + frac * sweep_rad;
            let (sa, ca) = needle_ang.sin_cos();
            let tip_r = (tick_outer - 2.0).max(16.0);
            let tail_r = (sz * 0.095).clamp(8.0, 18.0);
            let half_w = (sz * 0.022).clamp(2.2, 4.2);
            let px = -sa;
            let py = ca;
            let poly = vec![
                [cx_pt + ca * tip_r, cy_pt + sa * tip_r],
                [cx_pt + px * half_w, cy_pt + py * half_w],
                [cx_pt - ca * tail_r, cy_pt - sa * tail_r],
                [cx_pt - px * half_w, cy_pt - py * half_w],
            ];
            let needle_col = if theme.dark {
                Color::srgb(0xF5F7FA)
            } else {
                Color::srgb(0x1F2933)
            };
            shape = shape.fill(poly, needle_col);
            // Tiny high-contrast accent tip cap for instant glance readability
            let tip_poly = vec![
                [cx_pt + ca * tip_r, cy_pt + sa * tip_r],
                [cx_pt + ca * (tip_r - 12.0) + px * (half_w * 0.45), cy_pt + sa * (tip_r - 12.0) + py * (half_w * 0.45)],
                [cx_pt + ca * (tip_r - 12.0) - px * (half_w * 0.45), cy_pt + sa * (tip_r - 12.0) - py * (half_w * 0.45)],
            ];
            shape = shape.fill(tip_poly, active_c);
        }

        dial = dial.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .shape(shape),
        );

        // 3. Major tick numeric labels.
        if self.show_tick_labels && sz >= 118.0 {
            let lbl_r = (tick_outer - major_len - (sz * 0.088).max(11.0)).max(14.0);
            let lbl_font = theme.font_tabular((sz * 0.062).clamp(9.0, 11.5)).lh(12.0);
            let lbl_col = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
            for i in 0..=self.major_ticks {
                let t = i as f32 / self.major_ticks.max(1) as f32;
                let ang = start_rad + t * sweep_rad;
                let val = self.min + f64::from(t) * span;
                let lx = cx_pt + ang.cos() * lbl_r;
                let ly = cy_pt + ang.sin() * lbl_r;
                let txt = if span >= 10.0 {
                    format!("{val:.0}")
                } else {
                    format!("{val:.1}")
                };
                dial = dial.child(
                    el().pin(Some(lx - 18.0), Some(ly - 7.0), None, None)
                        .w(36.0)
                        .h(14.0)
                        .center()
                        .child(text(txt).font(lbl_font).color(lbl_col)),
                );
            }
        }

        // 4. Concentric anti-aliased pivot hub (even-parity disks, zero `.border` circle).
        if matches!(
            self.style,
            DialGaugeStyle::Needle | DialGaugeStyle::NeedleAndArc
        ) {
            let hub_sz = (sz * 0.095).clamp(11.0, 19.0);
            let hub = ConcentricRing::new(hub_sz, hub_sz * 0.28, active_c, bg).build();
            dial = dial.child(hub.pin(Some(cx_pt - hub_sz * 0.5), Some(cy_pt - hub_sz * 0.5), None, None));
        }

        // 5. Digital readout positioned cleanly below hub (or centered in Arc-only mode).
        let formatted = format_eng_value(self.value, self.decimals);
        let val_font_sz = (sz * (if self.style == DialGaugeStyle::Arc { 0.175 } else { 0.138 })).clamp(14.0, 30.0);
        let mut readout = col().items_center().gap(1.0).child(
            text(formatted)
                .font(theme.font_tabular(val_font_sz).lh(val_font_sz * 1.15))
                .color(text_accent),
        );
        if let Some(u) = &self.unit {
            readout = readout.child(
                text(u.clone())
                    .font(TextStyle::new((sz * 0.068).clamp(10.0, 12.5), 500.0).lh(14.0))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );
        }
        let readout = self
            .parts
            .apply_part(DialGaugePart::Readout, readout, theme);

        let readout_top = match self.style {
            DialGaugeStyle::Arc => {
                if is_semi {
                    cy_pt - val_font_sz * 0.95
                } else {
                    cy_pt - val_font_sz * 0.72
                }
            }
            _ => {
                if is_semi {
                    cy_pt + sz * 0.10
                } else {
                    cy_pt + sz * 0.16
                }
            }
        };
        dial = dial.child(
            el().pin(Some(0.0), Some(readout_top), Some(0.0), None)
                .center()
                .child(readout),
        );

        let dial_el = self.parts.apply_part(DialGaugePart::Dial, dial, theme);

        let crop_h = if is_semi { sz * 0.79 } else { sz };
        let clipped_dial = el().w(sz).h(crop_h).clip_x().clip_y().child(dial_el);

        let mut root = col()
            .key(self.key.clone())
            .role("meter")
            .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
            .items_center()
            .gap(6.0)
            .shrink_by(0.0);
        if self.show_frame {
            root = root
                .padding(12.0)
                .radius(theme.border_radius_lg)
                .fill(bg)
                .border(1.0, theme.color_border_secondary);
        }
        root = root.child(clipped_dial);
        if let Some(lbl) = self.label {
            let lbl_el = text(lbl)
                .font(theme.font_strong())
                .color(theme.color_text)
                .truncate();
            root = root.child(self.parts.apply_part(DialGaugePart::Label, lbl_el, theme));
        }

        let _ = PI;
        self.parts.apply_root(root, theme)
    }
}

/// Companion constructor defaulting to arc-fill mode (`DialGaugeStyle::Arc`).
pub struct RadialGauge;

impl RadialGauge {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, value: f64) -> DialGauge {
        DialGauge::new(key, value).style(DialGaugeStyle::Arc)
    }
}
