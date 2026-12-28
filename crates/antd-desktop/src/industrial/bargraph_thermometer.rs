//! Segmented LED bargraph meter with peak-hold ([`BargraphMeter`]) and glass-bulb dual-scale
//! thermometer gauge ([`ThermometerGauge`]), both strictly `0 FPS` idle.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, El, Shape, TextStyle, TxHandler, col, el, row, text,
};

use super::{ensure_industrial_aa_contrast, format_eng_value, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Orientation of [`BargraphMeter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BargraphOrientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, Default)]
struct BargraphUiState {
    peak: Option<f64>,
}

/// Semantic sub-parts exposed by [`BargraphMeter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BargraphMeterPart {
    Root,
    Meter,
    Scale,
    Readout,
}

/// Segmented LED bargraph meter supporting vertical/horizontal layouts, green/amber/red zone
/// thresholds, Peak-Hold marker bar with optional reset control, and tabular unit readouts.
pub struct BargraphMeter {
    key: String,
    value: f64,
    min: f64,
    max: f64,
    orientation: BargraphOrientation,
    segments: usize,
    peak_hold: Option<f64>,
    auto_peak_hold: bool,
    warn_at: Option<f64>,
    alarm_at: Option<f64>,
    thickness: f32,
    length: f32,
    label: Option<String>,
    unit: String,
    decimals: usize,
    parts: PartModifiers<BargraphMeterPart>,
}

impl BargraphMeter {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value,
            min: 0.0,
            max: 100.0,
            orientation: BargraphOrientation::Vertical,
            segments: 20,
            peak_hold: None,
            auto_peak_hold: true,
            warn_at: None,
            alarm_at: None,
            thickness: 34.0,
            length: 184.0,
            label: None,
            unit: "%".into(),
            decimals: 1,
            parts: PartModifiers::new(),
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = min.max(max).max(self.min + 1e-6);
        self
    }

    pub fn orientation(mut self, orientation: BargraphOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn segments(mut self, count: usize) -> Self {
        self.segments = count.clamp(8, 40);
        self
    }

    pub fn peak_hold(mut self, peak: f64) -> Self {
        self.peak_hold = Some(peak);
        self
    }

    pub fn auto_peak_hold(mut self, enabled: bool) -> Self {
        self.auto_peak_hold = enabled;
        self
    }

    pub fn warn_at(mut self, value: f64) -> Self {
        self.warn_at = Some(value);
        self
    }

    pub fn alarm_at(mut self, value: f64) -> Self {
        self.alarm_at = Some(value);
        self
    }

    pub fn size(mut self, thickness: f32, length: f32) -> Self {
        self.thickness = thickness.clamp(22.0, 96.0);
        self.length = length.clamp(96.0, 360.0);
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

    pub fn parts(mut self, parts: PartModifiers<BargraphMeterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let bg = panel_surface(theme);
        let bezel_bg = if theme.dark { hex(0x0D131A) } else { hex(0x161E26) };

        let span = (self.max - self.min).max(1e-6);
        let clamped = if self.value.is_finite() {
            self.value.clamp(self.min, self.max)
        } else {
            self.min
        };
        let warn_v = self.warn_at.unwrap_or(self.min + span * 0.68);
        let alarm_v = self.alarm_at.unwrap_or(self.min + span * 0.86);

        let is_ctrl_peak = self.peak_hold.is_some();
        let peak_v = if let Some(p) = self.peak_hold {
            p.clamp(self.min, self.max)
        } else if self.auto_peak_hold {
            let stored = store
                .get::<BargraphUiState>(&scope, &self.key)
                .and_then(|u| u.peak);
            let next_peak = stored.map_or(clamped, |p| p.max(clamped)).clamp(self.min, self.max);
            if stored != Some(next_peak) {
                store.update(&scope, &self.key, BargraphUiState::default, |u| {
                    u.peak = Some(next_peak);
                });
            }
            next_peak
        } else {
            clamped
        };

        let frac = ((clamped - self.min) / span).clamp(0.0, 1.0) as f32;
        let peak_frac = ((peak_v - self.min) / span).clamp(0.0, 1.0) as f32;
        let lit_n = (frac * self.segments as f32).round() as usize;
        let peak_idx = if peak_frac > 0.005 {
            Some(((peak_frac * self.segments as f32).ceil() as usize).clamp(1, self.segments) - 1)
        } else {
            None
        };

        let seg_color = |idx: usize| {
            let seg_v = self.min + ((idx as f64 + 0.5) / self.segments as f64) * span;
            if seg_v >= alarm_v {
                theme.error.base
            } else if seg_v >= warn_v {
                theme.warning.base
            } else {
                theme.success.base
            }
        };

        let meter_body = match self.orientation {
            BargraphOrientation::Vertical => {
                let gap = 2.5_f32;
                let inner_h = (self.length - 10.0).max(20.0);
                let seg_h =
                    ((inner_h - gap * (self.segments as f32 - 1.0)) / self.segments as f32).max(2.0);
                let mut stack = col()
                    .w(self.thickness)
                    .h(self.length)
                    .padding(5.0)
                    .gap(gap)
                    .justify_end()
                    .radius(6.0)
                    .fill(bezel_bg)
                    .border(1.5, theme.color_border);
                for idx in (0..self.segments).rev() {
                    let lit = idx < lit_n;
                    let is_peak = peak_idx == Some(idx);
                    let col_c = seg_color(idx);
                    stack = stack.child(
                        el().w_full()
                            .h(seg_h)
                            .radius(1.5)
                            .fill(if is_peak {
                                hex(0xFFFBE6)
                            } else if lit {
                                col_c
                            } else {
                                col_c.alpha(0.16)
                            }),
                    );
                }
                let meter = self.parts.apply_part(BargraphMeterPart::Meter, stack, theme);

                let dim_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
                let mut ruler = el().w(34.0).h(self.length).shrink_by(0.0);
                for i in 0..=4 {
                    let t = i as f32 / 4.0;
                    let val = self.min + f64::from(t) * span;
                    let y = (self.length * (1.0 - t) - 6.0).clamp(0.0, self.length - 12.0);
                    ruler = ruler.child(
                        row()
                            .pin(Some(0.0), Some(y), None, None)
                            .gap(3.0)
                            .center_y()
                            .child(el().w(6.0).h(1.0).fill(theme.color_text_tertiary))
                            .child(
                                text(format!("{val:.0}"))
                                    .font(theme.font_tabular(9.5).lh(11.0))
                                    .color(dim_fg),
                            ),
                    );
                }
                let scale = self.parts.apply_part(BargraphMeterPart::Scale, ruler, theme);
                row().gap(6.0).items_center().child(meter).child(scale)
            }
            BargraphOrientation::Horizontal => {
                let mut strip = row()
                    .w(self.length)
                    .h(self.thickness)
                    .padding(5.0)
                    .gap(2.5)
                    .radius(6.0)
                    .fill(bezel_bg)
                    .border(1.5, theme.color_border);
                for idx in 0..self.segments {
                    let lit = idx < lit_n;
                    let is_peak = peak_idx == Some(idx);
                    let col_c = seg_color(idx);
                    strip = strip.child(
                        el().grow(1.0)
                            .h_full()
                            .radius(1.5)
                            .fill(if is_peak {
                                hex(0xFFFBE6)
                            } else if lit {
                                col_c
                            } else {
                                col_c.alpha(0.16)
                            }),
                    );
                }
                let meter = self.parts.apply_part(BargraphMeterPart::Meter, strip, theme);
                let dim_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
                let mut scale = row().w(self.length).justify_between();
                for i in 0..=4 {
                    let t = i as f32 / 4.0;
                    let val = self.min + f64::from(t) * span;
                    scale = scale.child(
                        text(format!("{val:.0}"))
                            .font(theme.font_tabular(9.5).lh(11.0))
                            .color(dim_fg),
                    );
                }
                col()
                    .gap(4.0)
                    .items_center()
                    .child(meter)
                    .child(self.parts.apply_part(BargraphMeterPart::Scale, scale, theme))
            }
        };

        let val_col = if clamped >= alarm_v {
            theme.error.base
        } else if clamped >= warn_v {
            theme.warning.base
        } else {
            theme.success.base
        };
        let val_fg = ensure_industrial_aa_contrast(val_col, bg, theme.dark);
        let peak_fg = ensure_industrial_aa_contrast(theme.warning.base, bg, theme.dark);
        let mut readout = row().gap(8.0).center_y().flex_wrap().child(
            text(format!("{} {}", format_eng_value(clamped, self.decimals), self.unit))
                .font(theme.font_tabular(13.5).lh(18.0))
                .color(val_fg),
        ).child(
            text(format!("{} {}", loc.bargraph_peak, format_eng_value(peak_v, self.decimals)))
                .font(theme.font_tabular(10.5).lh(14.0))
                .color(peak_fg),
        );
        if self.auto_peak_hold && !is_ctrl_peak {
            let st_r = store;
            let sc_r = scope;
            let k_r = self.key.clone();
            readout = readout.child(
                el().key(format!("{}/reset-peak", self.key))
                    .role("button")
                    .label(loc.bargraph_reset_peak.clone())
                    .px(5.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(recessed_surface(theme))
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st_r.update(&sc_r, &k_r, BargraphUiState::default, |u| {
                            u.peak = Some(clamped);
                        });
                    }))
                    .child(
                        text("CLR")
                            .font(TextStyle::new(9.0, 600.0).lh(10.0))
                            .color(theme.color_text_secondary),
                    ),
            );
        }

        let mut root = col()
            .key(self.key.clone())
            .role("meter")
            .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(meter_body)
            .child(self.parts.apply_part(BargraphMeterPart::Readout, readout, theme));

        self.parts.apply_root(root, theme)
    }
}

/// Semantic sub-parts exposed by [`ThermometerGauge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThermometerPart {
    Root,
    Tube,
    Bulb,
    Scale,
    Readout,
}

/// Classic glass-bulb liquid thermometer gauge featuring dual `°C / °F` scales, curved meniscus
/// highlight, high/low alarm triangular flags, and tabular numeric readout.
pub struct ThermometerGauge {
    key: String,
    value_c: f64,
    min_c: f64,
    max_c: f64,
    height: f32,
    alarm_low_c: Option<f64>,
    alarm_high_c: Option<f64>,
    liquid_color: Option<Color>,
    label: Option<String>,
    decimals: usize,
    parts: PartModifiers<ThermometerPart>,
}

impl ThermometerGauge {
    pub fn new(key: impl Into<String>, value_celsius: f64) -> Self {
        Self {
            key: key.into(),
            value_c: value_celsius,
            min_c: -20.0,
            max_c: 120.0,
            height: 196.0,
            alarm_low_c: None,
            alarm_high_c: None,
            liquid_color: None,
            label: None,
            decimals: 1,
            parts: PartModifiers::new(),
        }
    }

    pub fn range_celsius(mut self, min_c: f64, max_c: f64) -> Self {
        self.min_c = min_c.min(max_c);
        self.max_c = min_c.max(max_c).max(self.min_c + 1.0);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h.clamp(120.0, 320.0);
        self
    }

    pub fn alarm_low(mut self, c: f64) -> Self {
        self.alarm_low_c = Some(c);
        self
    }

    pub fn alarm_high(mut self, c: f64) -> Self {
        self.alarm_high_c = Some(c);
        self
    }

    pub fn liquid_color(mut self, color: Color) -> Self {
        self.liquid_color = Some(color);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ThermometerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let bg = panel_surface(theme);
        let span_c = (self.max_c - self.min_c).max(1e-6);
        let clamped_c = if self.value_c.is_finite() {
            self.value_c.clamp(self.min_c, self.max_c)
        } else {
            self.min_c
        };
        let frac = ((clamped_c - self.min_c) / span_c).clamp(0.0, 1.0) as f32;
        let value_f = clamped_c * 1.8 + 32.0;

        let is_hi = self.alarm_high_c.is_some_and(|t| clamped_c >= t);
        let is_lo = self.alarm_low_c.is_some_and(|t| clamped_c <= t);
        let liq_col = self.liquid_color.unwrap_or(if is_hi {
            hex(0xE03131)
        } else if is_lo {
            hex(0x1677FF)
        } else {
            hex(0xF5222D)
        });
        let liq_hi = Color::WHITE.alpha(0.32);

        let tube_h = self.height - 46.0;
        let tube_w = 20.0_f32;
        let bulb_sz = 42.0_f32;
        let col_h = (tube_h * frac).max(8.0);
        let glass_bg = if theme.dark { hex(0x1B242E) } else { hex(0xEEF2F6) };

        let mut tube = el()
            .w(tube_w)
            .h(tube_h)
            .radius(tube_w * 0.5)
            .fill(glass_bg)
            .border(1.5, theme.color_border)
            .clip_rounded(tube_w * 0.5)
            .child(
                el().pin(Some(4.0), None, Some(4.0), Some(0.0))
                    .h(col_h)
                    .radius(6.0)
                    .fill(liq_col)
                    .child(
                        el().pin(Some(1.0), Some(0.0), Some(1.0), None)
                            .h(3.0)
                            .radius(1.5)
                            .fill(liq_hi),
                    ),
            )
            // Specular glass sheen
            .child(
                el().pin(Some(3.0), Some(8.0), None, Some(8.0))
                    .w(3.0)
                    .radius(1.5)
                    .fill(Color::WHITE.alpha(if theme.dark { 0.14 } else { 0.45 })),
            );

        // Alarm flag markers painted beside tube (strictly inside `bulb_sz` width).
        let flag_x0 = (bulb_sz + tube_w) * 0.5 + 2.0;
        let mut flags = Shape::with_capacity(4).view_box(bulb_sz, tube_h);
        if let Some(hi) = self.alarm_high_c {
            let hf = ((hi - self.min_c) / span_c).clamp(0.0, 1.0) as f32;
            let hy = tube_h * (1.0 - hf);
            flags = flags.fill(
                vec![[flag_x0, hy], [flag_x0 + 8.0, hy - 4.0], [flag_x0 + 8.0, hy + 4.0]],
                theme.error.base,
            );
        }
        if let Some(lo) = self.alarm_low_c {
            let lf = ((lo - self.min_c) / span_c).clamp(0.0, 1.0) as f32;
            let ly = tube_h * (1.0 - lf);
            flags = flags.fill(
                vec![[flag_x0, ly], [flag_x0 + 8.0, ly - 4.0], [flag_x0 + 8.0, ly + 4.0]],
                theme.info.base,
            );
        }
        tube = self.parts.apply_part(ThermometerPart::Tube, tube, theme);

        let bulb = el()
            .size(bulb_sz, bulb_sz)
            .radius(bulb_sz * 0.5)
            .fill(theme.color_border)
            .center()
            .child(
                el().size(bulb_sz - 4.0, bulb_sz - 4.0)
                    .radius((bulb_sz - 4.0) * 0.5)
                    .fill(glass_bg)
                    .center()
                    .child(
                        el().size(bulb_sz - 12.0, bulb_sz - 12.0)
                            .radius((bulb_sz - 12.0) * 0.5)
                            .fill(liq_col)
                            .child(
                                el().pin(Some(6.0), Some(5.0), None, None)
                                    .size(7.0, 7.0)
                                    .radius(3.5)
                                    .fill(Color::WHITE.alpha(0.45)),
                            ),
                    ),
            );
        let bulb = self.parts.apply_part(ThermometerPart::Bulb, bulb, theme);

        let dim_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
        let mut left_c = el().w(34.0).h(tube_h).shrink_by(0.0);
        let mut right_f = el().w(38.0).h(tube_h).shrink_by(0.0);
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let vc = self.min_c + f64::from(t) * span_c;
            let vf = vc * 1.8 + 32.0;
            let y = (tube_h * (1.0 - t) - 6.0).clamp(0.0, tube_h - 12.0);
            left_c = left_c.child(
                row()
                    .pin(None, Some(y), Some(0.0), None)
                    .gap(3.0)
                    .center_y()
                    .child(text(format!("{vc:.0}")).font(theme.font_tabular(9.5).lh(11.0)).color(dim_fg))
                    .child(el().w(6.0).h(1.0).fill(theme.color_text_tertiary)),
            );
            right_f = right_f.child(
                row()
                    .pin(Some(0.0), Some(y), None, None)
                    .gap(3.0)
                    .center_y()
                    .child(el().w(6.0).h(1.0).fill(theme.color_text_tertiary))
                    .child(text(format!("{vf:.0}")).font(theme.font_tabular(9.5).lh(11.0)).color(dim_fg)),
            );
        }

        let unit_hdr = row()
            .w(116.0)
            .justify_between()
            .child(text("°C").font(TextStyle::new(10.0, 700.0).lh(12.0)).color(dim_fg))
            .child(text("°F").font(TextStyle::new(10.0, 700.0).lh(12.0)).color(dim_fg));

        let tube_stack = el()
            .w(bulb_sz)
            .h(tube_h)
            .child(tube.pin(Some((bulb_sz - tube_w) * 0.5), Some(0.0), None, None))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(flags),
            );

        let assembly = col()
            .items_center()
            .gap(2.0)
            .child(unit_hdr)
            .child(
                row()
                    .gap(4.0)
                    .items_start()
                    .child(left_c)
                    .child(
                        col()
                            .items_center()
                            .child(tube_stack)
                            .child(el().mt(-8.0).child(bulb)),
                    )
                    .child(right_f),
            );
        let assembly = self.parts.apply_part(ThermometerPart::Scale, assembly, theme);

        let accent_fg = ensure_industrial_aa_contrast(liq_col, bg, theme.dark);
        let readout = row()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("{} °C", format_eng_value(clamped_c, self.decimals)))
                    .font(theme.font_tabular(13.5).lh(18.0))
                    .color(accent_fg),
            )
            .child(
                text(format!("{} °F", format_eng_value(value_f, self.decimals)))
                    .font(theme.font_tabular(11.0).lh(14.0))
                    .color(dim_fg),
            );

        let mut root = col()
            .key(self.key.clone())
            .role("meter")
            .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary);
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(assembly)
            .child(self.parts.apply_part(ThermometerPart::Readout, readout, theme));

        self.parts.apply_root(root, theme)
    }
}
