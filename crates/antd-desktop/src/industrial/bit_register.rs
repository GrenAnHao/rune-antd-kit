//! PLC digital I/O & coil register matrix ([`BitRegister`]) supporting `8`, `16`, and `32`-bit
//! widths, byte-grouped spacing, per-bit tag labels & anti-aliased LED indicators, `ReadOnly` (DI)
//! or clickable `ReadWrite` (DO / coil) modes, lockouts, and synchronized `HEX` / `BIN` / `DEC`
//! tabular readouts.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{Color, Cursor, El, StateAccess, TextStyle, Tx, TxHandler, col, el, row, text};

use super::{ensure_industrial_aa_contrast, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Width of a PLC register word in bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BitWidth {
    Bits8 = 8,
    #[default]
    Bits16 = 16,
    Bits32 = 32,
}

impl BitWidth {
    pub const fn count(self) -> usize {
        self as usize
    }

    pub const fn mask(self) -> u32 {
        match self {
            Self::Bits8 => 0xFF,
            Self::Bits16 => 0xFFFF,
            Self::Bits32 => u32::MAX,
        }
    }

    pub const fn hex_digits(self) -> usize {
        match self {
            Self::Bits8 => 2,
            Self::Bits16 => 4,
            Self::Bits32 => 8,
        }
    }
}

/// Access mode controlling whether bit cells are clickable outputs or read-only inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BitAccess {
    #[default]
    ReadWrite,
    ReadOnly,
}

/// Display order of bits inside each byte group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BitOrder {
    /// Standard PLC order (`MSB` on left -> `LSB` on right).
    #[default]
    MsbFirst,
    /// `LSB` on left -> `MSB` on right.
    LsbFirst,
}

/// Semantic sub-parts exposed by [`BitRegister`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BitRegisterPart {
    Root,
    Header,
    Matrix,
    Footer,
}

#[derive(Clone, Copy, Debug, Default)]
struct BitRegisterUiState {
    value: Option<u32>,
}

pub type BitToggleFn = Rc<dyn Fn(StateAccess<'_>, usize, bool, u32, &mut Tx)>;

/// Formats `value` as byte-grouped binary string (e.g., `"00001010 11000011"`).
pub fn format_grouped_binary(value: u32, width: BitWidth) -> String {
    let masked = value & width.mask();
    let bytes = width.count() / 8;
    let mut parts = Vec::with_capacity(bytes);
    for b in (0..bytes).rev() {
        let byte = ((masked >> (b * 8)) & 0xFF) as u8;
        parts.push(format!("{byte:08b}"));
    }
    parts.join(" ")
}

/// Formats `value` as uppercase hex with exact register width (`0xA5`, `0x00A5`, `0x0000A53C`).
pub fn format_register_hex(value: u32, width: BitWidth) -> String {
    let masked = value & width.mask();
    let digits = width.hex_digits();
    format!("0x{masked:0digits$X}")
}

/// Interactive PLC digital I/O & coil register matrix (`8` / `16` / `32`-bit).
pub struct BitRegister {
    key: String,
    width: BitWidth,
    value: Option<u32>,
    default_value: u32,
    access: BitAccess,
    order: BitOrder,
    locked: bool,
    label: Option<String>,
    tag_prefix: String,
    bit_labels: Vec<String>,
    active_color: Option<Color>,
    on_toggle: Option<BitToggleFn>,
    parts: PartModifiers<BitRegisterPart>,
}

impl BitRegister {
    pub fn new(key: impl Into<String>, width: BitWidth) -> Self {
        Self {
            key: key.into(),
            width,
            value: None,
            default_value: 0,
            access: BitAccess::ReadWrite,
            order: BitOrder::MsbFirst,
            locked: false,
            label: None,
            tag_prefix: "Q".into(),
            bit_labels: Vec::new(),
            active_color: None,
            on_toggle: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn value(mut self, value: u32) -> Self {
        self.value = Some(value & self.width.mask());
        self
    }

    pub fn default_value(mut self, value: u32) -> Self {
        self.default_value = value & self.width.mask();
        self
    }

    pub fn access(mut self, access: BitAccess) -> Self {
        self.access = access;
        self
    }

    pub fn order(mut self, order: BitOrder) -> Self {
        self.order = order;
        self
    }

    /// Locks writes visually and functionally (e.g., when an E-Stop interlock is active).
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tag_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.tag_prefix = prefix.into();
        self
    }

    /// Optional per-bit tag names indexed from bit `0` (`LSB`).
    pub fn bit_labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.bit_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    pub fn active_color(mut self, color: Color) -> Self {
        self.active_color = Some(color);
        self
    }

    pub fn on_toggle<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, bool, u32, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(move |sa, bit, state, next_val, tx| {
            f(sa.downcast::<S>(), bit, state, next_val, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BitRegisterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<BitRegisterUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.value.is_some();
        let cur_val = self
            .value
            .unwrap_or_else(|| ui.value.unwrap_or(self.default_value))
            & self.width.mask();

        let bg = panel_surface(theme);
        let cell_bg = recessed_surface(theme);
        let lit_color = self.active_color.unwrap_or_else(|| hex(0x52C41A));
        let dim_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
        let writable = self.access == BitAccess::ReadWrite && !self.locked;

        let mode_badge_txt = if self.locked {
            loc.bit_locked.as_str()
        } else if self.access == BitAccess::ReadOnly {
            loc.bit_ro.as_str()
        } else {
            loc.bit_rw.as_str()
        };
        let mode_color = if self.locked {
            theme.error.base
        } else if self.access == BitAccess::ReadOnly {
            theme.info.base
        } else {
            theme.success.base
        };
        let mode_fill = mode_color.alpha(0.15);
        let mode_bg = alpha_over(mode_fill, bg);
        let mode_fg = ensure_industrial_aa_contrast(mode_color, mode_bg, theme.dark);

        let mut hdr = row()
            .key(format!("{}/header", self.key))
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(lbl) = self.label {
            hdr = hdr.child(text(lbl).font(theme.font_strong()).color(theme.color_text));
        }
        hdr = hdr.child(
            el().px(7.0)
                .h(19.0)
                .radius(4.0)
                .fill(mode_fill)
                .center()
                .child(
                    text(format!("{} · {}b", mode_badge_txt, self.width.count()))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(mode_fg),
                ),
        );
        let hdr = self.parts.apply_part(BitRegisterPart::Header, hdr, theme);

        // Byte-grouped matrix (`flex_wrap` so 16-bit and 32-bit wrap cleanly on narrow screens).
        let byte_count = self.width.count() / 8;
        let mut matrix = row()
            .key(format!("{}/matrix", self.key))
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(12.0);

        let byte_indices: Vec<usize> = match self.order {
            BitOrder::MsbFirst => (0..byte_count).rev().collect(),
            BitOrder::LsbFirst => (0..byte_count).collect(),
        };

        for byte_idx in byte_indices {
            let bit_hi = byte_idx * 8 + 7;
            let bit_lo = byte_idx * 8;
            let bit_order: Vec<usize> = match self.order {
                BitOrder::MsbFirst => (bit_lo..=bit_hi).rev().collect(),
                BitOrder::LsbFirst => (bit_lo..=bit_hi).collect(),
            };
            let mut bits_row = row().gap(4.0).flex_wrap();
            for bit in bit_order {
                let is_on = ((cur_val >> bit) & 1) != 0;
                let tag = self
                    .bit_labels
                    .get(bit)
                    .cloned()
                    .unwrap_or_else(|| format!("{}{bit}", self.tag_prefix));

                let led_outer = if theme.dark { hex(0x2B343D) } else { hex(0xCFD6DD) };
                let led = el()
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(led_outer)
                    .center()
                    .child(
                        el().size(8.5, 8.5)
                            .radius(4.25)
                            .fill(if is_on {
                                lit_color
                            } else if theme.dark {
                                hex(0x1B2228)
                            } else {
                                hex(0xA5B0BA)
                            }),
                    );

                let mut cell = col()
                    .key(format!("{}/bit-{bit}", self.key))
                    .role(if writable { "checkbox" } else { "status" })
                    .label(format!("{tag} ({})", if is_on { 1 } else { 0 }))
                    .checked(is_on)
                    .w(40.0)
                    .py(5.0)
                    .px(3.0)
                    .gap(3.0)
                    .items_center()
                    .radius(theme.border_radius_sm)
                    .fill(if is_on {
                        lit_color.alpha(if theme.dark { 0.16 } else { 0.12 })
                    } else {
                        cell_bg
                    })
                    .border(
                        1.0,
                        if is_on {
                            lit_color.alpha(0.75)
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .child(led)
                    .child(
                        text(tag)
                            .font(theme.font_tabular(9.5).lh(12.0))
                            .color(if is_on {
                                ensure_industrial_aa_contrast(lit_color, bg, theme.dark)
                            } else {
                                dim_fg
                            })
                            .truncate(),
                    );

                if writable {
                    let st_b = store.clone();
                    let sc_b = scope.clone();
                    let k_b = self.key.clone();
                    let cb_b = self.on_toggle.clone();
                    let next_bit = !is_on;
                    let next_val = (cur_val ^ (1 << bit)) & self.width.mask();
                    cell = cell
                        .cursor(Cursor::Pointer)
                        .hover_border(theme.primary.border_hover)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            if !is_ctrl {
                                st_b.update(&sc_b, &k_b, BitRegisterUiState::default, |u| {
                                    u.value = Some(next_val);
                                });
                            }
                            if let Some(f) = &cb_b {
                                f(sa, bit, next_bit, next_val, tx);
                            }
                        }));
                }

                bits_row = bits_row.child(cell);
            }
            let byte_grp = col()
                .gap(4.0)
                .child(
                    text(format!("B{byte_idx} [{bit_hi}..{bit_lo}]"))
                        .font(theme.font_tabular(10.0).lh(13.0))
                        .color(dim_fg),
                )
                .child(bits_row);
            matrix = matrix.child(byte_grp);
        }
        let matrix = self
            .parts
            .apply_part(BitRegisterPart::Matrix, matrix, theme);

        // Synchronized HEX / BIN / DEC readouts
        let readout_chip = |title: &str, val: String| {
            row()
                .px(8.0)
                .py(3.0)
                .gap(6.0)
                .radius(theme.border_radius_sm)
                .fill(cell_bg)
                .center_y()
                .child(
                    text(title)
                        .font(TextStyle::new(10.0, 700.0).lh(14.0))
                        .color(dim_fg),
                )
                .child(
                    text(val)
                        .font(theme.font_tabular(11.5).lh(15.0))
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(theme.primary.base.alpha(0.24)),
                )
        };
        let footer = row()
            .key(format!("{}/footer", self.key))
            .w_full()
            .min_w(0.0)
            .pt(6.0)
            .flex_wrap()
            .gap(8.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
            .child(readout_chip(&loc.bit_hex, format_register_hex(cur_val, self.width)))
            .child(readout_chip(&loc.bit_dec, cur_val.to_string()))
            .child(readout_chip(&loc.bit_bin, format_grouped_binary(cur_val, self.width)));
        let footer = self
            .parts
            .apply_part(BitRegisterPart::Footer, footer, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(hdr)
            .child(matrix)
            .child(footer);

        self.parts.apply_root(root, theme)
    }
}
