//! Anti-aliased pure-GPU vector 7-segment display ([`SevenSegment`]) and engineering telemetry
//! readout panel ([`DigitalReadout`]) with negative sign, decimal point, colon, dim unlit ghost
//! segments, unit badge, and Hi-Hi / Hi / Lo / Lo-Lo alarm recoloring.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::{alpha_over, hex};
use rune::{Color, El, Shape, TextStyle, col, el, row, text};

use super::level_meter::{LevelThresholds, ThresholdZone};
use super::{
    bezel_surface, ensure_industrial_aa_contrast, format_eng_value, panel_surface,
};
use crate::locale::DesktopLocale;

/// Display mode of [`DigitalReadout`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReadoutDisplayMode {
    /// Classic chamfered GPU vector 7-segment LED/LCD digits inside an instrument bezel.
    #[default]
    SevenSegment,
    /// High-contrast tabular monospace engineering readout.
    Tabular,
}

/// Bitmask for segments `a(0), b(1), c(2), d(3), e(4), f(5), g(6)`.
fn char_segment_mask(ch: char) -> u8 {
    match ch {
        '0' | 'O' => 0b011_1111,
        '1' => 0b000_0110,
        '2' => 0b101_1011,
        '3' => 0b100_1111,
        '4' => 0b110_0110,
        '5' | 'S' => 0b110_1101,
        '6' => 0b111_1101,
        '7' => 0b000_0111,
        '8' => 0b111_1111,
        '9' => 0b110_1111,
        '-' => 0b100_0000,
        '_' => 0b000_1000,
        'A' | 'a' => 0b111_0111,
        'b' | 'B' => 0b111_1100,
        'C' => 0b011_1001,
        'c' => 0b101_1000,
        'd' | 'D' => 0b101_1110,
        'E' | 'e' => 0b111_1001,
        'F' | 'f' => 0b111_0001,
        'H' => 0b111_0110,
        'h' => 0b111_0100,
        'I' | 'i' => 0b000_0110,
        'L' => 0b011_1000,
        'n' | 'N' => 0b101_0100,
        'o' => 0b101_1100,
        'P' | 'p' => 0b111_0011,
        'r' | 'R' => 0b101_0000,
        't' | 'T' => 0b111_1000,
        'U' => 0b011_1110,
        'u' => 0b001_1100,
        'y' | 'Y' => 0b110_1110,
        _ => 0,
    }
}

#[derive(Clone, Debug)]
struct GlyphCell {
    mask: u8,
    dot: bool,
    colon: bool,
}

fn parse_display_cells(s: &str, min_digits: usize) -> Vec<GlyphCell> {
    let mut cells: Vec<GlyphCell> = Vec::new();
    for ch in s.chars() {
        match ch {
            '.' => {
                if let Some(last) = cells.last_mut()
                    && !last.colon
                    && !last.dot
                {
                    last.dot = true;
                } else {
                    cells.push(GlyphCell {
                        mask: 0,
                        dot: true,
                        colon: false,
                    });
                }
            }
            ':' => cells.push(GlyphCell {
                mask: 0,
                dot: false,
                colon: true,
            }),
            other => cells.push(GlyphCell {
                mask: char_segment_mask(other),
                dot: false,
                colon: false,
            }),
        }
    }
    let digit_slots = cells.iter().filter(|c| !c.colon).count();
    if digit_slots < min_digits {
        let pad = min_digits - digit_slots;
        let mut padded = Vec::with_capacity(cells.len() + pad);
        for _ in 0..pad {
            padded.push(GlyphCell {
                mask: 0,
                dot: false,
                colon: false,
            });
        }
        padded.extend(cells);
        cells = padded;
    }
    cells
}

/// Pure-GPU vector 7-segment display with chamfered hexagonal segments, decimal points, minus
/// sign, colon separators, italic skew, and optional dim ghost unlit segment outlines.
pub struct SevenSegment {
    key: String,
    value: String,
    digits: usize,
    digit_height: f32,
    skew_deg: f32,
    active_color: Option<Color>,
    ghost_color: Option<Color>,
    show_ghost_segments: bool,
    unit: Option<String>,
    show_bezel: bool,
}

impl SevenSegment {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            digits: 0,
            digit_height: 36.0,
            skew_deg: 6.0,
            active_color: None,
            ghost_color: None,
            show_ghost_segments: true,
            unit: None,
            show_bezel: false,
        }
    }

    /// Formats a numeric float with fixed decimal places.
    pub fn from_number(key: impl Into<String>, value: f64, decimals: usize) -> Self {
        Self::new(key, format_eng_value(value, decimals))
    }

    pub fn digits(mut self, count: usize) -> Self {
        self.digits = count.min(12);
        self
    }

    pub fn digit_height(mut self, height: f32) -> Self {
        self.digit_height = height.clamp(16.0, 96.0);
        self
    }

    pub fn skew_deg(mut self, deg: f32) -> Self {
        self.skew_deg = deg.clamp(-12.0, 14.0);
        self
    }

    pub fn active_color(mut self, color: Color) -> Self {
        self.active_color = Some(color);
        self
    }

    pub fn ghost_color(mut self, color: Color) -> Self {
        self.ghost_color = Some(color);
        self
    }

    pub fn show_ghost_segments(mut self, show: bool) -> Self {
        self.show_ghost_segments = show;
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn show_bezel(mut self, show: bool) -> Self {
        self.show_bezel = show;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let active = self.active_color.unwrap_or_else(|| hex(0x40F29A));
        let ghost = self.ghost_color.unwrap_or_else(|| active.alpha(0.11));

        let cells = parse_display_cells(&self.value, self.digits);
        let h = self.digit_height;
        let w = h * 0.56;
        let t = (h * 0.115).clamp(2.2, 10.0);
        let half_t = t * 0.5;
        let gap = (t * 0.24).max(0.8);
        let colon_w = h * 0.24;
        let cell_gap = h * 0.14;
        let dot_r = (t * 0.58).max(1.8);
        let skew_k = self.skew_deg.to_radians().tan();
        let skew_extra = (h * skew_k.abs()) + dot_r * 2.2;

        let mut total_w = 0.0_f32;
        for (i, c) in cells.iter().enumerate() {
            if i > 0 {
                total_w += cell_gap;
            }
            total_w += if c.colon { colon_w } else { w };
        }
        let vb_w = (total_w + skew_extra).max(12.0);
        let vb_h = h;

        let pt = |x0: f32, lx: f32, ly: f32| -> [f32; 2] {
            let slant = (h - ly) * skew_k;
            [x0 + lx + slant.max(0.0) + if skew_k < 0.0 { h * skew_k.abs() + slant } else { 0.0 }, ly]
        };

        let h_seg = |x0: f32, y_mid: f32| -> Vec<[f32; 2]> {
            let lx0 = half_t + gap;
            let lx1 = w - half_t - gap;
            vec![
                pt(x0, lx0, y_mid),
                pt(x0, lx0 + half_t, y_mid - half_t),
                pt(x0, lx1 - half_t, y_mid - half_t),
                pt(x0, lx1, y_mid),
                pt(x0, lx1 - half_t, y_mid + half_t),
                pt(x0, lx0 + half_t, y_mid + half_t),
            ]
        };
        let v_seg = |x0: f32, x_mid: f32, y0: f32, y1: f32| -> Vec<[f32; 2]> {
            let ly0 = y0 + gap;
            let ly1 = y1 - gap;
            vec![
                pt(x0, x_mid, ly0),
                pt(x0, x_mid + half_t, ly0 + half_t),
                pt(x0, x_mid + half_t, ly1 - half_t),
                pt(x0, x_mid, ly1),
                pt(x0, x_mid - half_t, ly1 - half_t),
                pt(x0, x_mid - half_t, ly0 + half_t),
            ]
        };

        let mut shape = Shape::with_capacity(cells.len() * 8 + 4).view_box(vb_w, vb_h);
        let mut x_cursor = 0.0_f32;
        let y_top = half_t;
        let y_mid = h * 0.5;
        let y_bot = h - half_t;
        let x_l = half_t;
        let x_r = w - half_t;

        for (i, cell) in cells.iter().enumerate() {
            if i > 0 {
                x_cursor += cell_gap;
            }
            if cell.colon {
                let cx_dot = x_cursor + colon_w * 0.5;
                for dy in [h * 0.30, h * 0.70] {
                    let p = pt(0.0, cx_dot, dy);
                    shape = shape.fill(
                        vec![
                            [p[0] - dot_r, p[1] - dot_r],
                            [p[0] + dot_r, p[1] - dot_r],
                            [p[0] + dot_r, p[1] + dot_r],
                            [p[0] - dot_r, p[1] + dot_r],
                        ],
                        active,
                    );
                }
                x_cursor += colon_w;
                continue;
            }

            let segs = [
                h_seg(x_cursor, y_top),             // a (bit 0)
                v_seg(x_cursor, x_r, y_top, y_mid), // b (bit 1)
                v_seg(x_cursor, x_r, y_mid, y_bot), // c (bit 2)
                h_seg(x_cursor, y_bot),             // d (bit 3)
                v_seg(x_cursor, x_l, y_mid, y_bot), // e (bit 4)
                v_seg(x_cursor, x_l, y_top, y_mid), // f (bit 5)
                h_seg(x_cursor, y_mid),             // g (bit 6)
            ];
            for (bit, poly) in segs.into_iter().enumerate() {
                let on = (cell.mask & (1 << bit)) != 0;
                if on {
                    shape = shape.fill(poly, active);
                } else if self.show_ghost_segments {
                    shape = shape.fill(poly, ghost);
                }
            }
            if cell.dot {
                let dp = pt(x_cursor, w + cell_gap * 0.42, y_bot);
                shape = shape.fill(
                    vec![
                        [dp[0] - dot_r, dp[1] - dot_r],
                        [dp[0] + dot_r, dp[1] - dot_r],
                        [dp[0] + dot_r, dp[1] + dot_r],
                        [dp[0] - dot_r, dp[1] + dot_r],
                    ],
                    active,
                );
            }
            x_cursor += w;
        }

        let display_el = el()
            .key(format!("{}/digits", self.key))
            .w(vb_w)
            .h(vb_h)
            .shrink_by(0.0)
            .inert()
            .shape(shape);

        let mut content = row()
            .gap(6.0)
            .items_end()
            .child(display_el);
        if let Some(u) = self.unit {
            let unit_fg = ensure_industrial_aa_contrast(active, bezel_surface(theme), true);
            content = content.child(
                text(u)
                    .font(theme.font_tabular((h * 0.34).clamp(10.5, 16.0)).lh(h * 0.4))
                    .color(unit_fg),
            );
        }

        if self.show_bezel {
            el().key(self.key)
                .role("status")
                .label(self.value)
                .px(12.0)
                .py(8.0)
                .radius(theme.border_radius)
                .fill(bezel_surface(theme))
                .border(1.0, hex(0x26323D))
                .child(content)
        } else {
            el().key(self.key)
                .role("status")
                .label(self.value)
                .child(content)
        }
    }
}

/// Semantic sub-parts exposed by [`DigitalReadout`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DigitalReadoutPart {
    Root,
    Header,
    Bezel,
    StatusBadge,
}

/// Industrial digital instrument readout panel supporting GPU 7-segment LCD/LED digits or
/// crisp tabular monospace numbers, with engineering unit, tag label, and alarm coloring.
pub struct DigitalReadout {
    key: String,
    value: f64,
    decimals: usize,
    digits: usize,
    label: Option<String>,
    tag: Option<String>,
    unit: Option<String>,
    mode: ReadoutDisplayMode,
    digit_height: f32,
    thresholds: LevelThresholds,
    accent_color: Option<Color>,
    parts: PartModifiers<DigitalReadoutPart>,
}

impl DigitalReadout {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            value,
            decimals: 1,
            digits: 5,
            label: None,
            tag: None,
            unit: None,
            mode: ReadoutDisplayMode::SevenSegment,
            digit_height: 30.0,
            thresholds: LevelThresholds::default(),
            accent_color: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
        self
    }

    pub fn digits(mut self, count: usize) -> Self {
        self.digits = count.min(10);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn mode(mut self, mode: ReadoutDisplayMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn digit_height(mut self, height: f32) -> Self {
        self.digit_height = height.clamp(18.0, 72.0);
        self
    }

    pub fn thresholds(mut self, thresholds: LevelThresholds) -> Self {
        self.thresholds = thresholds;
        self
    }

    pub fn accent_color(mut self, color: Color) -> Self {
        self.accent_color = Some(color);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DigitalReadoutPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let bg = panel_surface(theme);
        let bezel = bezel_surface(theme);
        let zone = self.thresholds.evaluate(self.value);

        let (raw_accent, status_lbl) = match zone {
            ThresholdZone::HiHi => (hex(0xFF4D4F), Some(loc.readout_hi_hi.as_str())),
            ThresholdZone::LoLo => (hex(0xFF4D4F), Some(loc.readout_lo_lo.as_str())),
            ThresholdZone::Hi => (hex(0xFAAD14), Some(loc.readout_hi.as_str())),
            ThresholdZone::Lo => (hex(0xFAAD14), Some(loc.readout_lo.as_str())),
            ThresholdZone::Normal => (
                self.accent_color.unwrap_or_else(|| hex(0x40F29A)),
                None,
            ),
        };
        let has_thresholds = self.thresholds.hi_hi.is_some()
            || self.thresholds.hi.is_some()
            || self.thresholds.lo.is_some()
            || self.thresholds.lo_lo.is_some();

        let badge_text = status_lbl.or_else(|| has_thresholds.then_some(loc.readout_ok.as_str()));
        let badge_col = match zone {
            ThresholdZone::HiHi | ThresholdZone::LoLo => theme.error.base,
            ThresholdZone::Hi | ThresholdZone::Lo => theme.warning.base,
            ThresholdZone::Normal => theme.success.base,
        };

        let mut hdr = row()
            .key(format!("{}/header", self.key))
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .gap(6.0);
        let mut title_grp = row().gap(6.0).center_y().min_w(0.0).grow(1.0);
        if let Some(tg) = self.tag {
            let tg_fg = ensure_industrial_aa_contrast(theme.primary.text, bg, theme.dark);
            title_grp = title_grp.child(
                text(tg)
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(tg_fg),
            );
        }
        if let Some(lbl) = self.label {
            title_grp = title_grp.child(
                text(lbl)
                    .font(TextStyle::new(12.0, 500.0).lh(16.0))
                    .color(ensure_industrial_aa_contrast(
                        theme.color_text_secondary,
                        bg,
                        theme.dark,
                    ))
                    .truncate(),
            );
        }
        hdr = hdr.child(title_grp);
        if let Some(bt) = badge_text {
            let badge_fill = badge_col.alpha(0.16);
            let badge_bg = alpha_over(badge_fill, bg);
            let b_fg = ensure_industrial_aa_contrast(badge_col, badge_bg, theme.dark);
            let badge = el()
                .px(5.0)
                .h(17.0)
                .radius(3.0)
                .fill(badge_fill)
                .center()
                .child(
                    text(bt)
                        .font(TextStyle::new(9.5, 700.0).lh(12.0))
                        .color(b_fg),
                );
            hdr = hdr.child(
                self.parts
                    .apply_part(DigitalReadoutPart::StatusBadge, badge, theme),
            );
        }
        let hdr = self.parts.apply_part(DigitalReadoutPart::Header, hdr, theme);

        let formatted = format_eng_value(self.value, self.decimals);
        let bezel_body = match self.mode {
            ReadoutDisplayMode::SevenSegment => {
                let mut seg = SevenSegment::new(format!("{}/seg", self.key), formatted)
                    .digits(self.digits)
                    .digit_height(self.digit_height)
                    .active_color(raw_accent);
                if let Some(u) = self.unit {
                    seg = seg.unit(u);
                }
                row()
                    .key(format!("{}/bezel", self.key))
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .radius(theme.border_radius)
                    .fill(bezel)
                    .border(
                        1.0,
                        match zone {
                            ThresholdZone::HiHi | ThresholdZone::LoLo => theme.error.base.alpha(0.65),
                            ThresholdZone::Hi | ThresholdZone::Lo => theme.warning.base.alpha(0.65),
                            ThresholdZone::Normal => hex(0x26323D),
                        },
                    )
                    .justify_end()
                    .items_end()
                    .child(seg.build(cx))
            }
            ReadoutDisplayMode::Tabular => {
                let fg = match zone {
                    ThresholdZone::Normal if self.accent_color.is_none() => theme.color_text,
                    _ => ensure_industrial_aa_contrast(raw_accent, bg, theme.dark),
                };
                row()
                    .key(format!("{}/bezel", self.key))
                    .w_full()
                    .justify_between()
                    .items_end()
                    .gap(6.0)
                    .child(
                        text(formatted)
                            .font(theme.font_tabular((self.digit_height * 0.85).clamp(18.0, 38.0)))
                            .color(fg),
                    )
                    .child(
                        text(self.unit.unwrap_or_default())
                            .font(TextStyle::new(12.0, 500.0).lh(18.0))
                            .color(ensure_industrial_aa_contrast(
                                theme.color_text_secondary,
                                bg,
                                theme.dark,
                            )),
                    )
            }
        };
        let bezel_body = self
            .parts
            .apply_part(DigitalReadoutPart::Bezel, bezel_body, theme);

        let root = col()
            .key(self.key.clone())
            .role("status")
            .min_w(128.0)
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(hdr)
            .child(bezel_body);

        self.parts.apply_root(root, theme)
    }
}
