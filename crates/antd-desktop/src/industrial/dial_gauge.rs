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
        let tick_outer = (inner_arc_r - base_sw * 0.5 - 2.5).max(10.0);
        let major_len = (sz * 0.056).clamp(5.0, 10.0);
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

        // 3. Major tick numeric labels with tight boxes pushed radially outward near tick tips.
        let mut tick_rects: Vec<[f32; 4]> = Vec::new();
        if self.show_tick_labels && sz >= 118.0 {
            let lbl_fs = (sz * 0.060).clamp(8.5, 11.0);
            let lbl_h = (lbl_fs * 1.32).clamp(11.5, 14.0);
            let lbl_font = theme.font_tabular(lbl_fs).lh(lbl_h);
            let lbl_col = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
            for i in 0..=self.major_ticks {
                let t = i as f32 / self.major_ticks.max(1) as f32;
                let ang = start_rad + t * sweep_rad;
                let (sa, ca) = ang.sin_cos();
                let val = self.min + f64::from(t) * span;
                let txt = if span >= 10.0 {
                    format!("{val:.0}")
                } else {
                    format!("{val:.1}")
                };
                let txt_w = (txt.chars().count() as f32 * lbl_fs * 0.62 + 4.0).clamp(12.0, 38.0);
                let radial_half = 0.5 * (ca.abs() * txt_w + sa.abs() * lbl_h);
                let lbl_r = (tick_outer - major_len - 2.5 - radial_half).max(14.0);
                let lx = cx_pt + ca * lbl_r;
                let ly = cy_pt + sa * lbl_r;
                let x0 = lx - txt_w * 0.5;
                let y0 = ly - lbl_h * 0.5;
                tick_rects.push([x0, y0, x0 + txt_w, y0 + lbl_h]);
                dial = dial.child(
                    el().key(format!("{}/tick-lbl-{i}", self.key))
                        .pin(Some(x0), Some(y0), None, None)
                        .w(txt_w)
                        .h(lbl_h)
                        .center()
                        .child(text(txt).font(lbl_font).color(lbl_col)),
                );
            }
        }

        // 4. Concentric anti-aliased pivot hub (even-parity disks, zero `.border` circle).
        let has_needle = matches!(
            self.style,
            DialGaugeStyle::Needle | DialGaugeStyle::NeedleAndArc
        );
        let hub_sz = (sz * 0.095).clamp(11.0, 19.0);
        if has_needle {
            let hub = ConcentricRing::new(hub_sz, hub_sz * 0.28, active_c, bg).build();
            dial = dial.child(hub.pin(Some(cx_pt - hub_sz * 0.5), Some(cy_pt - hub_sz * 0.5), None, None));
        }

        // 5. Digital readout sized and placed to maintain >= 8.5px clearance from every tick label.
        let formatted = format_eng_value(self.value, self.decimals);
        let char_count = formatted.chars().count().max(1);
        let unit_fs = (sz * 0.068).clamp(9.5, 12.0);
        let unit_lh = (unit_fs * 1.25).clamp(12.0, 14.0);
        let unit_h = if self.unit.is_some() { 1.0 + unit_lh } else { 0.0 };
        let unit_w = self
            .unit
            .as_deref()
            .map_or(0.0, |u| u.chars().count() as f32 * unit_fs * 0.68 + 4.0);
        let hub_bottom = if has_needle {
            cy_pt + hub_sz * 0.5
        } else {
            cy_pt
        };
        const MIN_TICK_GAP: f32 = 8.5;
        let readout_clears_ticks = |top: f32, val_w: f32, total_h: f32| -> bool {
            let x0 = cx_pt - val_w * 0.5 - MIN_TICK_GAP;
            let y0 = top - MIN_TICK_GAP;
            let x1 = cx_pt + val_w * 0.5 + MIN_TICK_GAP;
            let y1 = top + total_h + MIN_TICK_GAP;
            tick_rects
                .iter()
                .all(|&[tx0, ty0, tx1, ty1]| x1 <= tx0 || tx1 <= x0 || y1 <= ty0 || ty1 <= y0)
        };

        let (val_font_sz, readout_top, total_h) = if is_semi {
            let max_tick_bottom = tick_rects.iter().map(|r| r[3]).fold(cy_pt, f32::max);
            let top = max_tick_bottom.max(hub_bottom) + 9.0;
            let avail_w = (sz * 0.78).max(52.0);
            let base_fs = sz
                * if self.style == DialGaugeStyle::Arc {
                    0.148
                } else {
                    0.132
                };
            let w_fit_fs = avail_w / (char_count.max(3) as f32 * 0.64);
            let h_fit_fs = ((sz - top - unit_h - 4.0) / 1.15).max(12.0);
            let fs = base_fs.min(w_fit_fs).min(h_fit_fs).clamp(12.0, 28.0);
            (fs, top, fs * 1.15 + unit_h)
        } else if !has_needle {
            let base_fs = (sz * 0.168).clamp(14.0, 28.0);
            let mut chosen: Option<(f32, f32, f32)> = None;
            let mut fs = base_fs;
            while fs >= 12.0 {
                let h = fs * 1.15 + unit_h;
                let w = (char_count as f32 * fs * 0.64).max(unit_w);
                let top = cy_pt - h * 0.5;
                if readout_clears_ticks(top, w, h) {
                    chosen = Some((fs, top, h));
                    break;
                }
                fs -= 1.0;
            }
            if let Some(c) = chosen {
                c
            } else {
                let max_tick_bottom = tick_rects.iter().map(|r| r[3]).fold(cy_pt, f32::max);
                let top = max_tick_bottom + MIN_TICK_GAP;
                let h_fit_fs = ((sz - top - unit_h - 3.0) / 1.12).max(12.0);
                let fs_out = base_fs.min(h_fit_fs).clamp(12.0, 26.0);
                (fs_out, top, fs_out * 1.12 + unit_h)
            }
        } else {
            let base_fs = (sz * 0.134).clamp(13.0, 26.0);
            let candidate_top = hub_bottom + 8.0;
            let base_h = base_fs * 1.15 + unit_h;
            let base_w = (char_count as f32 * base_fs * 0.64).max(unit_w);
            if readout_clears_ticks(candidate_top, base_w, base_h) {
                (base_fs, candidate_top, base_h)
            } else {
                let colliding_bottom = tick_rects
                    .iter()
                    .filter(|r| r[3] > candidate_top - MIN_TICK_GAP)
                    .map(|r| r[3])
                    .fold(candidate_top, f32::max);
                let top = colliding_bottom + MIN_TICK_GAP;
                let h_fit_fs = ((sz - top - unit_h - 3.0) / 1.12).max(12.0);
                let fs = base_fs.min(h_fit_fs).clamp(12.0, 26.0);
                (fs, top, fs * 1.12 + unit_h)
            }
        };

        let val_lh = val_font_sz * if !is_semi && readout_top > cy_pt + sz * 0.16 {
            1.12
        } else {
            1.15
        };
        let mut readout = col()
            .key(format!("{}/readout", self.key))
            .items_center()
            .gap(1.0)
            .child(
                text(formatted)
                    .font(theme.font_tabular(val_font_sz).lh(val_lh))
                    .color(text_accent),
            );
        if let Some(u) = &self.unit {
            readout = readout.child(
                text(u.clone())
                    .font(TextStyle::new(unit_fs, 500.0).lh(unit_lh))
                    .color(ensure_industrial_aa_contrast(theme.color_text_secondary, bg, theme.dark)),
            );
        }
        let readout = self
            .parts
            .apply_part(DialGaugePart::Readout, readout, theme);

        dial = dial.child(
            el().pin(Some(0.0), Some(readout_top), Some(0.0), None)
                .center()
                .child(readout),
        );

        let dial_el = self.parts.apply_part(DialGaugePart::Dial, dial, theme);

        let crop_h = if is_semi {
            (readout_top + total_h + 5.0).max(sz * 0.78).min(sz)
        } else {
            sz.max(readout_top + total_h + 2.0)
        };
        let clipped_dial = el().w(sz).h(crop_h).clip_rounded(0.0).child(dial_el);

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
