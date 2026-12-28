//! Precision linear faders, throttle levers, and cylinder key switches:
//! - [`LinearFader`] / [`ThrottleLever`] (vertical & horizontal T-handle lever with scale ruler,
//!   setpoint cursor, green/yellow/red alarm strip, and `Shift` fine-tune dragging)
//! - [`KeySwitch`] (rotary cylinder lock with removable key interlock and optional momentary
//!   spring-return on the last detent)

use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, LineCap, Phase, Shape, StateAccess,
    TextStyle, Tx, TxHandler, WheelEvent, WheelHandler, col, el, row, text,
};

use super::mechanical_switches::TravelChangeFn;
use super::{
    ensure_industrial_aa_contrast, format_eng_value, is_activate_key, panel_surface,
    recessed_surface,
};
use crate::locale::DesktopLocale;

/// Layout orientation of [`LinearFader`] / [`ThrottleLever`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaderOrientation {
    #[default]
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, Default)]
struct FaderUiState {
    value: Option<f64>,
    fine_active: bool,
}

/// Semantic sub-parts exposed by [`LinearFader`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinearFaderPart {
    Root,
    Track,
    Scale,
    Handle,
    Readout,
}

pub type FaderChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;

fn quantize(raw: f64, min: f64, max: f64, step: f64) -> f64 {
    let lo = min.min(max);
    let hi = min.max(max).max(lo + 1e-9);
    let v = if raw.is_finite() { raw } else { lo }.clamp(lo, hi);
    if step.is_finite() && step > 1e-9 {
        (lo + ((v - lo) / step).round() * step).clamp(lo, hi)
    } else {
        v
    }
}

/// Industrial linear fader / throttle lever with machined T-bar grip, graduated ruler, triangular
/// setpoint cursor, green/yellow/red alarm zone strip, `Shift` fine-tune dragging (`0.15×`),
/// Escape rollback, mouse wheel, and keyboard arrows.
pub struct LinearFader {
    key: String,
    value: Option<f64>,
    default_value: f64,
    min: f64,
    max: f64,
    step: f64,
    fine_step: f64,
    setpoint: Option<f64>,
    warn_pct: f32,
    alarm_pct: f32,
    orientation: FaderOrientation,
    length: f32,
    throttle_style: bool,
    label: Option<String>,
    unit: Option<String>,
    decimals: usize,
    disabled: bool,
    on_change: Option<FaderChangeFn>,
    parts: PartModifiers<LinearFaderPart>,
}

impl LinearFader {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: None,
            default_value: 45.0,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            fine_step: 0.2,
            setpoint: None,
            warn_pct: 0.70,
            alarm_pct: 0.88,
            orientation: FaderOrientation::Vertical,
            length: 176.0,
            throttle_style: false,
            label: None,
            unit: None,
            decimals: 1,
            disabled: false,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = Some(value);
        self
    }

    pub fn default_value(mut self, value: f64) -> Self {
        self.default_value = value;
        self
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = min.max(max).max(self.min + 1e-6);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
        }
        self
    }

    pub fn fine_step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.fine_step = step;
        }
        self
    }

    pub fn setpoint(mut self, sp: f64) -> Self {
        self.setpoint = Some(sp);
        self
    }

    pub fn alarm_zones(mut self, warn_pct: f32, alarm_pct: f32) -> Self {
        self.warn_pct = warn_pct.clamp(0.1, 0.95);
        self.alarm_pct = alarm_pct.clamp(self.warn_pct + 0.02, 0.99);
        self
    }

    pub fn orientation(mut self, orientation: FaderOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn length(mut self, len: f32) -> Self {
        self.length = len.clamp(112.0, 320.0);
        self
    }

    pub fn throttle_style(mut self, throttle: bool) -> Self {
        self.throttle_style = throttle;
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

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, v, tx| f(sa.downcast::<S>(), v, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LinearFaderPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<FaderUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.value.is_some();
        let min = self.min;
        let max = self.max;
        let span = (max - min).max(1e-6);
        let step = self.step;
        let fine_step = self.fine_step.min(step);
        let cur = quantize(
            self.value
                .unwrap_or_else(|| ui.value.unwrap_or(self.default_value)),
            min,
            max,
            fine_step,
        );
        let frac = ((cur - min) / span).clamp(0.0, 1.0) as f32;
        let bg = panel_surface(theme);
        let warn_pct = self.warn_pct;
        let alarm_pct = self.alarm_pct;
        let accent = if frac >= alarm_pct {
            theme.error.base
        } else if frac >= warn_pct {
            theme.warning.base
        } else {
            theme.success.base
        };
        let accent_fg = ensure_industrial_aa_contrast(accent, recessed_surface(theme), theme.dark);

        let is_vert = self.orientation == FaderOrientation::Vertical;
        let len = self.length;
        let handle_t = if self.throttle_style { 22.0 } else { 18.0 };
        let usable = (len - handle_t).max(32.0);
        let sp_frac = self
            .setpoint
            .map(|sp| ((sp - min) / span).clamp(0.0, 1.0) as f32);

        let track_el = if is_vert {
            let track_w = 56.0_f32;
            let hy = (1.0 - frac) * usable;
            let mut trk = el()
                .key(format!("{}/track", self.key))
                .role("slider")
                .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
                .w(track_w)
                .h(len)
                .radius(6.0)
                .fill(recessed_surface(theme))
                .border(1.0, theme.color_border_secondary)
                .cursor(if self.disabled {
                    Cursor::NotAllowed
                } else {
                    Cursor::ResizeNs
                })
                .focusable(!self.disabled)
                .keyboard_focus_only();

            // Side green/yellow/red alarm band strip
            let z_red_h = len * (1.0 - alarm_pct);
            let z_yel_h = len * (alarm_pct - warn_pct);
            let z_grn_h = len * warn_pct;
            trk = trk.child(
                col()
                    .pin(Some(5.0), Some(0.0), None, Some(0.0))
                    .w(4.0)
                    .clip_rounded(2.0)
                    .inert()
                    .child(el().w_full().h(z_red_h).fill(theme.error.base))
                    .child(el().w_full().h(z_yel_h).fill(theme.warning.base))
                    .child(el().w_full().h(z_grn_h).fill(theme.success.base)),
            );
            // Center recessed slot
            trk = trk.child(
                el().pin(Some(track_w * 0.5 - 3.0), Some(handle_t * 0.5), None, Some(handle_t * 0.5))
                    .w(6.0)
                    .radius(3.0)
                    .fill(if theme.dark { hex(0x0B1015) } else { hex(0x9BA6B2) })
                    .inert(),
            );
            // Precision tick ruler + optional SP triangle cursor
            let mut ruler_shape = Shape::with_capacity(14).view_box(track_w, len);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let y = handle_t * 0.5 + (1.0 - t) * usable;
                let major = i % 2 == 0;
                ruler_shape = ruler_shape.segment(
                    [track_w - if major { 13.0 } else { 9.0 }, y],
                    [track_w - 3.0, y],
                    if major { 1.4 } else { 0.9 },
                    LineCap::Round,
                    theme.color_text_tertiary,
                );
            }
            if let Some(spf) = sp_frac {
                let spy = handle_t * 0.5 + (1.0 - spf) * usable;
                ruler_shape = ruler_shape.fill(
                    vec![
                        [11.0, spy],
                        [19.0, spy - 5.0],
                        [19.0, spy + 5.0],
                    ],
                    theme.primary.base,
                );
            }
            trk = trk.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(ruler_shape),
            );
            // Machined T-bar handle
            let handle = el()
                .pin(Some(7.0), Some(hy), Some(7.0), None)
                .h(handle_t)
                .radius(4.0)
                .linear_gradient(
                    180.0,
                    if theme.dark {
                        [(0.0, hex(0x8C9AA8)), (0.5, hex(0x495663)), (1.0, hex(0x2B343D))]
                    } else {
                        [(0.0, hex(0xF5F7FA)), (0.5, hex(0xCBD5E0)), (1.0, hex(0x8C9AA8))]
                    },
                )
                .fill(if theme.dark { hex(0x495663) } else { hex(0xCBD5E0) })
                .border(1.0, Color::BLACK.alpha(0.35))
                .center()
                .inert()
                .child(el().w_full().h(2.0).fill(accent));
            trk.child(self.parts.apply_part(LinearFaderPart::Handle, handle, theme))
        } else {
            let track_h = 48.0_f32;
            let hx = frac * usable;
            let mut trk = el()
                .key(format!("{}/track", self.key))
                .role("slider")
                .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
                .w(len)
                .h(track_h)
                .radius(6.0)
                .fill(recessed_surface(theme))
                .border(1.0, theme.color_border_secondary)
                .cursor(if self.disabled {
                    Cursor::NotAllowed
                } else {
                    Cursor::ResizeEw
                })
                .focusable(!self.disabled)
                .keyboard_focus_only();

            let z_grn_w = len * warn_pct;
            let z_yel_w = len * (alarm_pct - warn_pct);
            let z_red_w = len * (1.0 - alarm_pct);
            trk = trk.child(
                row()
                    .pin(Some(0.0), Some(5.0), Some(0.0), None)
                    .h(4.0)
                    .clip_rounded(2.0)
                    .inert()
                    .child(el().w(z_grn_w).h_full().fill(theme.success.base))
                    .child(el().w(z_yel_w).h_full().fill(theme.warning.base))
                    .child(el().w(z_red_w).h_full().fill(theme.error.base)),
            );
            trk = trk.child(
                el().pin(Some(handle_t * 0.5), Some(track_h * 0.5 - 3.0), Some(handle_t * 0.5), None)
                    .h(6.0)
                    .radius(3.0)
                    .fill(if theme.dark { hex(0x0B1015) } else { hex(0x9BA6B2) })
                    .inert(),
            );
            let mut ruler_shape = Shape::with_capacity(14).view_box(len, track_h);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let x = handle_t * 0.5 + t * usable;
                let major = i % 2 == 0;
                ruler_shape = ruler_shape.segment(
                    [x, track_h - if major { 13.0 } else { 9.0 }],
                    [x, track_h - 3.0],
                    if major { 1.4 } else { 0.9 },
                    LineCap::Round,
                    theme.color_text_tertiary,
                );
            }
            if let Some(spf) = sp_frac {
                let spx = handle_t * 0.5 + spf * usable;
                ruler_shape = ruler_shape.fill(
                    vec![[spx, 11.0], [spx - 5.0, 19.0], [spx + 5.0, 19.0]],
                    theme.primary.base,
                );
            }
            trk = trk.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(ruler_shape),
            );
            let handle = el()
                .pin(Some(hx), Some(8.0), None, Some(8.0))
                .w(handle_t)
                .radius(4.0)
                .linear_gradient(
                    90.0,
                    if theme.dark {
                        [(0.0, hex(0x8C9AA8)), (0.5, hex(0x495663)), (1.0, hex(0x2B343D))]
                    } else {
                        [(0.0, hex(0xF5F7FA)), (0.5, hex(0xCBD5E0)), (1.0, hex(0x8C9AA8))]
                    },
                )
                .fill(if theme.dark { hex(0x495663) } else { hex(0xCBD5E0) })
                .border(1.0, Color::BLACK.alpha(0.35))
                .center()
                .inert()
                .child(el().w(2.0).h_full().fill(accent));
            trk.child(self.parts.apply_part(LinearFaderPart::Handle, handle, theme))
        };

        let mut interactive_track = track_el;
        if !self.disabled {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_d = self.on_change.clone();
            interactive_track = interactive_track.on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    match d.phase {
                        Phase::Down => {
                            let start_v = if is_ctrl {
                                cur
                            } else {
                                st_d.get::<FaderUiState>(&sc_d, &k_d)
                                    .and_then(|u| u.value)
                                    .unwrap_or(cur)
                            };
                            let start_n = ((start_v - min) / span).clamp(0.0, 1.0) as f32;
                            let fine = d.press_mods.shift;
                            d.set_data_rect([
                                start_v as f32,
                                start_n,
                                if fine { 1.0 } else { 0.0 },
                                0.0,
                            ]);
                            st_d.update(&sc_d, &k_d, FaderUiState::default, |u| {
                                u.fine_active = fine;
                            });
                            if !fine {
                                let raw_n = if is_vert {
                                    1.0 - ((d.y - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                                } else {
                                    ((d.x - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                                };
                                let v = quantize(min + f64::from(raw_n) * span, min, max, step);
                                if !is_ctrl {
                                    st_d.update(&sc_d, &k_d, FaderUiState::default, |u| {
                                        u.value = Some(v);
                                    });
                                }
                                if let Some(f) = &cb_d {
                                    f(sa, v, tx);
                                }
                            }
                        }
                        Phase::Move => {
                            let [_, start_n, fine_f, _] = d.data_rect();
                            let fine = fine_f > 0.5;
                            let next_n = if fine {
                                let delta_px = if is_vert { -d.dy } else { d.dx };
                                (start_n + (delta_px / usable) * 0.15).clamp(0.0, 1.0)
                            } else if is_vert {
                                1.0 - ((d.y - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                            } else {
                                ((d.x - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                            };
                            let q_step = if fine { fine_step } else { step };
                            let v = quantize(min + f64::from(next_n) * span, min, max, q_step);
                            if !is_ctrl {
                                st_d.update(&sc_d, &k_d, FaderUiState::default, |u| {
                                    u.value = Some(v);
                                    u.fine_active = fine;
                                });
                            }
                            if let Some(f) = &cb_d {
                                f(sa, v, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_v, start_n, fine_f, _] = d.data_rect();
                            let fine = fine_f > 0.5;
                            let final_v = if d.cancelled() {
                                f64::from(start_v)
                            } else {
                                let next_n = if fine {
                                    let delta_px = if is_vert { -d.dy } else { d.dx };
                                    (start_n + (delta_px / usable) * 0.15).clamp(0.0, 1.0)
                                } else if is_vert {
                                    1.0 - ((d.y - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                                } else {
                                    ((d.x - handle_t * 0.5) / usable).clamp(0.0, 1.0)
                                };
                                let q_step = if fine { fine_step } else { step };
                                quantize(min + f64::from(next_n) * span, min, max, q_step)
                            };
                            st_d.update(&sc_d, &k_d, FaderUiState::default, |u| {
                                u.fine_active = false;
                                if !is_ctrl {
                                    u.value = Some(final_v);
                                }
                            });
                            if let Some(f) = &cb_d {
                                f(sa, final_v, tx);
                            }
                        }
                    }
                },
            ));

            let st_w = store.clone();
            let sc_w = scope.clone();
            let k_w = self.key.clone();
            let cb_w = self.on_change.clone();
            interactive_track = interactive_track.on_wheel_handler(WheelHandler::from_erased(
                move |sa, ev: WheelEvent, tx: &mut Tx| {
                    if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                        return false;
                    }
                    let base = if is_ctrl {
                        cur
                    } else {
                        st_w.get::<FaderUiState>(&sc_w, &k_w)
                            .and_then(|u| u.value)
                            .unwrap_or(cur)
                    };
                    let s = if ev.mods.shift { fine_step } else { step };
                    let next_v = quantize(base + if ev.dy > 0.0 { s } else { -s }, min, max, s);
                    if !is_ctrl {
                        st_w.update(&sc_w, &k_w, FaderUiState::default, |u| {
                            u.value = Some(next_v);
                        });
                    }
                    if let Some(f) = &cb_w {
                        f(sa, next_v, tx);
                    }
                    true
                },
            ));

            let st_k = store;
            let sc_k = scope;
            let k_k = self.key.clone();
            let cb_k = self.on_change;
            interactive_track = interactive_track.on_key_handler(KeyHandler::from_erased(
                move |sa, ev, tx| {
                    let s = if ev.mods.shift { fine_step } else { step };
                    let base = if is_ctrl {
                        cur
                    } else {
                        st_k.get::<FaderUiState>(&sc_k, &k_k)
                            .and_then(|u| u.value)
                            .unwrap_or(cur)
                    };
                    let next_v = match ev.key {
                        Key::Up | Key::Right => quantize(base + s, min, max, s),
                        Key::Down | Key::Left => quantize(base - s, min, max, s),
                        Key::PageUp => quantize(base + step * 10.0, min, max, step),
                        Key::PageDown => quantize(base - step * 10.0, min, max, step),
                        Key::Home => min,
                        Key::End => max,
                        _ => return false,
                    };
                    if !is_ctrl {
                        st_k.update(&sc_k, &k_k, FaderUiState::default, |u| {
                            u.value = Some(next_v);
                        });
                    }
                    if let Some(f) = &cb_k {
                        f(sa, next_v, tx);
                    }
                    true
                },
            ));
        }

        let val_str = format_eng_value(cur, self.decimals);
        let txt_val = match &self.unit {
            Some(u) if !u.is_empty() => format!("{val_str} {u}"),
            _ => val_str,
        };
        let mut readout_row = row().key(format!("{}/readout", self.key)).gap(4.0).center_y().child(
            el().px(7.0)
                .h(20.0)
                .radius(4.0)
                .fill(recessed_surface(theme))
                .center()
                .child(
                    text(txt_val)
                        .font(theme.font_tabular(11.0).lh(14.0))
                        .color(accent_fg),
                ),
        );
        if ui.fine_active {
            let fine_bg = alpha_over(theme.primary.base.alpha(0.20), bg);
            readout_row = readout_row.child(
                el().px(5.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(fine_bg)
                    .center()
                    .child(
                        text(loc.fader_fine.clone())
                            .font(TextStyle::new(9.5, 700.0).lh(11.0))
                            .color(ensure_industrial_aa_contrast(theme.primary.base, fine_bg, theme.dark)),
                    ),
            );
        }

        let mut root = col()
            .key(self.key.clone())
            .padding(10.0)
            .gap(6.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .opacity(if self.disabled { 0.55 } else { 1.0 });
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(LinearFaderPart::Track, interactive_track, theme))
            .child(self.parts.apply_part(LinearFaderPart::Readout, readout_row, theme));

        self.parts.apply_root(root, theme)
    }
}

/// Companion constructor rendering a wider heavy-duty industrial throttle lever.
pub struct ThrottleLever;

impl ThrottleLever {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>) -> LinearFader {
        LinearFader::new(key).throttle_style(true)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// KeySwitch (Cylinder key switch: 0° OFF -> 45° RUN -> 90° MAINT + momentary)
// ─────────────────────────────────────────────────────────────────────────────

/// One detent slot on [`KeySwitch`].
#[derive(Clone, Debug, PartialEq)]
pub struct KeyPosition {
    pub label: String,
    pub angle_deg: f32,
    pub momentary: bool,
}

impl KeyPosition {
    pub fn new(label: impl Into<String>, angle_deg: f32, momentary: bool) -> Self {
        Self {
            label: label.into(),
            angle_deg,
            momentary,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct KeySwitchUiState {
    selected: Option<usize>,
    inserted: Option<bool>,
    angle_deg: f32,
    dragging: bool,
    last_emitted_mom: bool,
    removed_hint: bool,
}

/// Semantic sub-parts exposed by [`KeySwitch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeySwitchPart {
    Root,
    Cylinder,
    KeyBlade,
    Status,
}

pub type KeySwitchChangeFn = Rc<dyn Fn(StateAccess<'_>, usize, &mut Tx)>;
pub type KeyInsertedFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

fn nearest_key_pos(angle: f32, positions: &[KeyPosition]) -> usize {
    let mut best = 0;
    let mut best_d = f32::MAX;
    for (i, p) in positions.iter().enumerate() {
        let d = (angle - p.angle_deg).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Cylindrical industrial key switch (`0° OFF -> 45° RUN -> 90° MAINT` default) featuring a
/// removable key interlock (cannot turn when removed) and optional momentary spring-return on the
/// final detent.
pub struct KeySwitch {
    key: String,
    positions: Vec<KeyPosition>,
    momentary_last: bool,
    selected: Option<usize>,
    default_selected: usize,
    key_inserted: Option<bool>,
    default_key_inserted: bool,
    show_insert_toggle: bool,
    label: Option<String>,
    disabled: bool,
    show_telemetry: bool,
    on_change: Option<KeySwitchChangeFn>,
    on_key_inserted_change: Option<KeyInsertedFn>,
    on_travel: Option<TravelChangeFn>,
    parts: PartModifiers<KeySwitchPart>,
}

impl KeySwitch {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            positions: Vec::new(),
            momentary_last: false,
            selected: None,
            default_selected: 0,
            key_inserted: None,
            default_key_inserted: true,
            show_insert_toggle: true,
            label: None,
            disabled: false,
            show_telemetry: false,
            on_change: None,
            on_key_inserted_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn positions(mut self, positions: Vec<KeyPosition>) -> Self {
        self.positions = positions;
        self
    }

    pub fn momentary_last(mut self, momentary: bool) -> Self {
        self.momentary_last = momentary;
        self
    }

    pub fn selected(mut self, idx: usize) -> Self {
        self.selected = Some(idx);
        self
    }

    pub fn default_selected(mut self, idx: usize) -> Self {
        self.default_selected = idx;
        self
    }

    pub fn key_inserted(mut self, inserted: bool) -> Self {
        self.key_inserted = Some(inserted);
        self
    }

    pub fn default_key_inserted(mut self, inserted: bool) -> Self {
        self.default_key_inserted = inserted;
        self
    }

    pub fn show_insert_toggle(mut self, show: bool) -> Self {
        self.show_insert_toggle = show;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show_telemetry(mut self, show: bool) -> Self {
        self.show_telemetry = show;
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, i, tx| f(sa.downcast::<S>(), i, tx)));
        self
    }

    pub fn on_key_inserted_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_key_inserted_change =
            Some(Rc::new(move |sa, ins, tx| f(sa.downcast::<S>(), ins, tx)));
        self
    }

    pub fn on_travel<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_travel = Some(Rc::new(move |sa, a, tx| f(sa.downcast::<S>(), a, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<KeySwitchPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let mut positions = if self.positions.is_empty() {
            vec![
                KeyPosition::new(loc.selector_off.clone(), 0.0, false),
                KeyPosition::new("RUN", 45.0, false),
                KeyPosition::new("MAINT", 90.0, self.momentary_last),
            ]
        } else {
            self.positions
        };
        if self.momentary_last
            && let Some(last) = positions.last_mut()
        {
            last.momentary = true;
        }
        let n = positions.len().max(2);
        let max_angle = positions.last().map_or(90.0, |p| p.angle_deg.max(15.0));

        let ui = store
            .get::<KeySwitchUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl_sel = self.selected.is_some();
        let is_ctrl_ins = self.key_inserted.is_some();
        let cur = self
            .selected
            .unwrap_or_else(|| ui.selected.unwrap_or(self.default_selected))
            .min(n - 1);
        let inserted = self
            .key_inserted
            .unwrap_or_else(|| ui.inserted.unwrap_or(self.default_key_inserted));
        let angle_deg = if ui.dragging && inserted {
            ui.angle_deg.clamp(0.0, max_angle)
        } else {
            positions[cur].angle_deg
        };
        let bg = panel_surface(theme);
        let sz = 112.0_f32;
        let cx_pt = sz * 0.5;
        let cy_pt = sz * 0.52;

        let arc = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz - 10.0,
                stroke_width: 4.0,
                start_rad: -90.0_f32.to_radians(),
                sweep_rad: max_angle.to_radians(),
                frac: (angle_deg / max_angle).clamp(0.0, 1.0),
                success_frac: None,
                cap: ArcCap::Round,
                steps: None,
                trail_color: if theme.dark {
                    Color::WHITE.alpha(0.14)
                } else {
                    Color::BLACK.alpha(0.10)
                },
                active_color: if positions[cur].momentary {
                    theme.warning.base
                } else {
                    theme.primary.base
                },
                success_color: theme.success.base,
                gradient_stops: None,
            },
        );

        let mut cyl_shape = Shape::with_capacity(10).view_box(sz, sz);
        for (i, pos) in positions.iter().enumerate() {
            let a = (pos.angle_deg - 90.0).to_radians();
            let (sa, ca) = a.sin_cos();
            let tick_c = if pos.momentary {
                theme.warning.base
            } else if i == cur {
                theme.primary.base
            } else {
                theme.color_text_tertiary
            };
            cyl_shape = cyl_shape.segment(
                [cx_pt + ca * 31.0, cy_pt + sa * 31.0],
                [cx_pt + ca * 39.0, cy_pt + sa * 39.0],
                if i == cur { 2.4 } else { 1.4 },
                LineCap::Round,
                tick_c,
            );
        }

        // Keyway slot rotates with cylinder
        let rot = (angle_deg - 90.0).to_radians();
        let (rsa, rca) = rot.sin_cos();
        let (nx, ny) = (-rsa, rca);
        cyl_shape = cyl_shape.segment(
            [cx_pt - rca * 14.0, cy_pt - rsa * 14.0],
            [cx_pt + rca * 14.0, cy_pt + rsa * 14.0],
            4.0,
            LineCap::Round,
            hex(0x0A0E14),
        );

        if inserted {
            // Protruding brass/steel key bow silhouette
            cyl_shape = cyl_shape.fill(
                vec![
                    [cx_pt + rca * 6.0 + nx * 6.5, cy_pt + rsa * 6.0 + ny * 6.5],
                    [cx_pt + rca * 32.0 + nx * 10.5, cy_pt + rsa * 32.0 + ny * 10.5],
                    [cx_pt + rca * 36.0 + nx * 5.0, cy_pt + rsa * 36.0 + ny * 5.0],
                    [cx_pt + rca * 36.0 - nx * 5.0, cy_pt + rsa * 36.0 - ny * 5.0],
                    [cx_pt + rca * 32.0 - nx * 10.5, cy_pt + rsa * 32.0 - ny * 10.5],
                    [cx_pt + rca * 6.0 - nx * 6.5, cy_pt + rsa * 6.0 - ny * 6.5],
                ],
                if theme.dark { hex(0xD9C27B) } else { hex(0xC9AD5C) },
            );
            cyl_shape = cyl_shape.segment(
                [cx_pt - rca * 14.0, cy_pt - rsa * 14.0],
                [cx_pt + rca * 26.0, cy_pt + rsa * 26.0],
                2.5,
                LineCap::Round,
                hex(0xFFF1B8),
            );
        }

        let mut cylinder = el()
            .key(format!("{}/cylinder", self.key))
            .role("slider")
            .label(format!(
                "{} {}",
                self.label.as_deref().unwrap_or(&self.key),
                positions[cur].label
            ))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(recessed_surface(theme))
            .cursor(if self.disabled || !inserted {
                Cursor::NotAllowed
            } else {
                Cursor::Grab
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .child(arc.pin(Some(5.0), Some(5.0), None, None))
            .child(
                el().pin(Some(cx_pt - 26.0), Some(cy_pt - 26.0), None, None)
                    .size(52.0, 52.0)
                    .radius(26.0)
                    .fill(if theme.dark { hex(0x46515D) } else { hex(0xB8C3CE) })
                    .center()
                    .inert()
                    .child(
                        el().size(42.0, 42.0)
                            .radius(21.0)
                            .fill(if theme.dark { hex(0x27303A) } else { hex(0xE8EEF3) }),
                    ),
            )
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(cyl_shape),
            );

        if !self.disabled {
            let pos_d = positions.clone();
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_c = self.on_change.clone();
            let cb_t = self.on_travel.clone();
            cylinder = cylinder.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_d
                        .get::<KeySwitchUiState>(&sc_d, &k_d)
                        .unwrap_or_default();
                    let live_ins = if is_ctrl_ins {
                        inserted
                    } else {
                        cur_ui.inserted.unwrap_or(inserted)
                    };
                    let live_idx = if is_ctrl_sel {
                        cur
                    } else {
                        cur_ui.selected.unwrap_or(cur).min(n - 1)
                    };
                    match d.phase {
                        Phase::Down => {
                            if !live_ins {
                                d.set_data_rect([-1.0, 0.0, 0.0, 0.0]);
                                st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                    u.removed_hint = true;
                                });
                                return;
                            }
                            let start_a = pos_d[live_idx].angle_deg;
                            d.set_data_rect([start_a, live_idx as f32, 0.0, 0.0]);
                            st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = start_a;
                                u.last_emitted_mom = false;
                                u.removed_hint = false;
                            });
                        }
                        Phase::Move => {
                            let [start_a, _, _, _] = d.data_rect();
                            if start_a < 0.0 {
                                return;
                            }
                            let next_a = (start_a + d.dx * 1.2).clamp(0.0, max_angle);
                            let live_detent = nearest_key_pos(next_a, &pos_d);
                            let entering_mom = pos_d[live_detent].momentary
                                && !st_d
                                    .get::<KeySwitchUiState>(&sc_d, &k_d)
                                    .is_some_and(|u| u.last_emitted_mom);
                            st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = next_a;
                                if entering_mom {
                                    u.last_emitted_mom = true;
                                }
                            });
                            if entering_mom
                                && let Some(f) = &cb_c
                            {
                                f(sa.reborrow(), live_detent, tx);
                            }
                            if let Some(f) = &cb_t {
                                f(sa, next_a, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_a, start_if, _, _] = d.data_rect();
                            if start_a < 0.0 {
                                return;
                            }
                            let start_i = (start_if.round() as usize).min(n - 1);
                            if d.cancelled() {
                                st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                    u.dragging = false;
                                    u.angle_deg = start_a;
                                    u.last_emitted_mom = false;
                                    if !is_ctrl_sel {
                                        u.selected = Some(start_i);
                                    }
                                });
                                if let Some(f) = &cb_t {
                                    f(sa, start_a, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let target_i = if is_click {
                                (start_i + 1) % n
                            } else {
                                let final_a = (start_a + d.dx * 1.2).clamp(0.0, max_angle);
                                nearest_key_pos(final_a, &pos_d)
                            };
                            let was_mom_emitted = st_d
                                .get::<KeySwitchUiState>(&sc_d, &k_d)
                                .is_some_and(|u| u.last_emitted_mom);
                            if pos_d[target_i].momentary {
                                // Emit momentary pulse if not already fired during drag, then spring back.
                                if !was_mom_emitted
                                    && let Some(f) = &cb_c
                                {
                                    f(sa.reborrow(), target_i, tx);
                                }
                                let spring_i = target_i.saturating_sub(1);
                                let spring_a = pos_d[spring_i].angle_deg;
                                st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                    u.dragging = false;
                                    u.angle_deg = spring_a;
                                    u.last_emitted_mom = false;
                                    if !is_ctrl_sel {
                                        u.selected = Some(spring_i);
                                    }
                                });
                                if let Some(f) = &cb_c {
                                    f(sa.reborrow(), spring_i, tx);
                                }
                                if let Some(f) = &cb_t {
                                    f(sa, spring_a, tx);
                                }
                            } else {
                                let final_a = pos_d[target_i].angle_deg;
                                st_d.update(&sc_d, &k_d, KeySwitchUiState::default, |u| {
                                    u.dragging = false;
                                    u.angle_deg = final_a;
                                    u.last_emitted_mom = false;
                                    if !is_ctrl_sel {
                                        u.selected = Some(target_i);
                                    }
                                });
                                if target_i != start_i
                                    && let Some(f) = &cb_c
                                {
                                    f(sa.reborrow(), target_i, tx);
                                }
                                if let Some(f) = &cb_t {
                                    f(sa, final_a, tx);
                                }
                            }
                        }
                    }
                },
            ));

            let pos_k = positions.clone();
            let st_k = store.clone();
            let sc_k = scope.clone();
            let k_k = self.key.clone();
            let cb_kc = self.on_change.clone();
            let cb_kt = self.on_travel.clone();
            cylinder = cylinder.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_ins = if is_ctrl_ins {
                    inserted
                } else {
                    st_k.get::<KeySwitchUiState>(&sc_k, &k_k)
                        .and_then(|u| u.inserted)
                        .unwrap_or(inserted)
                };
                if !live_ins {
                    if matches!(ev.key, Key::Right | Key::Left) || is_activate_key(&ev.key) {
                        st_k.update(&sc_k, &k_k, KeySwitchUiState::default, |u| {
                            u.removed_hint = true;
                        });
                        return true;
                    }
                    return false;
                }
                let live_i = if is_ctrl_sel {
                    cur
                } else {
                    st_k.get::<KeySwitchUiState>(&sc_k, &k_k)
                        .and_then(|u| u.selected)
                        .unwrap_or(cur)
                        .min(n - 1)
                };
                let target_i = if matches!(ev.key, Key::Right | Key::Up) {
                    (live_i + 1).min(n - 1)
                } else if matches!(ev.key, Key::Left | Key::Down) {
                    live_i.saturating_sub(1)
                } else if is_activate_key(&ev.key) {
                    (live_i + 1) % n
                } else {
                    return false;
                };
                let final_i = if pos_k[target_i].momentary {
                    if let Some(f) = &cb_kc {
                        f(sa.reborrow(), target_i, tx);
                    }
                    target_i.saturating_sub(1)
                } else {
                    target_i
                };
                let a = pos_k[final_i].angle_deg;
                st_k.update(&sc_k, &k_k, KeySwitchUiState::default, |u| {
                    u.angle_deg = a;
                    u.removed_hint = false;
                    if !is_ctrl_sel {
                        u.selected = Some(final_i);
                    }
                });
                if (final_i != live_i || pos_k[target_i].momentary)
                    && let Some(f) = &cb_kc
                {
                    f(sa.reborrow(), final_i, tx);
                }
                if let Some(f) = &cb_kt {
                    f(sa, a, tx);
                }
                true
            }));
        }

        let pos_accent = if !inserted {
            theme.color_text_tertiary
        } else if cur == 0 {
            theme.color_text_secondary
        } else if positions[cur].momentary {
            theme.warning.base
        } else {
            theme.success.base
        };
        let status_bg = alpha_over(pos_accent.alpha(0.16), bg);
        let status_fg = ensure_industrial_aa_contrast(pos_accent, status_bg, theme.dark);

        let mut root = col()
            .key(self.key.clone())
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .opacity(if self.disabled { 0.55 } else { 1.0 });
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root
            .child(self.parts.apply_part(KeySwitchPart::Cylinder, cylinder, theme))
            .child(
                self.parts.apply_part(
                    KeySwitchPart::Status,
                    el().px(8.0)
                        .h(20.0)
                        .radius(10.0)
                        .fill(status_bg)
                        .center()
                        .child(
                            text(format!(
                                "{} · {}",
                                positions[cur].label,
                                if inserted {
                                    &loc.key_inserted
                                } else {
                                    &loc.key_removed
                                }
                            ))
                            .font(TextStyle::new(10.0, 700.0).lh(12.0))
                            .color(status_fg),
                        ),
                    theme,
                ),
            );
        if self.show_telemetry {
            let tele_bg = recessed_surface(theme);
            let tele_fg =
                ensure_industrial_aa_contrast(theme.color_text_secondary, tele_bg, theme.dark);
            root = root.child(
                el().key(format!("{}/telemetry", self.key))
                    .px(7.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(tele_bg)
                    .center()
                    .child(
                        text(if positions.iter().any(|p| p.momentary) {
                            format!("{angle_deg:.0}° · {}", loc.key_momentary)
                        } else {
                            format!("{angle_deg:.0}°")
                        })
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(tele_fg),
                    ),
            );
        }
        if !inserted && ui.removed_hint {
            let hint_fg = ensure_industrial_aa_contrast(theme.warning.base, bg, theme.dark);
            root = root.child(
                text(loc.key_removed_hint.clone())
                    .key(format!("{}/hint", self.key))
                    .font(TextStyle::new(10.0, 600.0).lh(13.0))
                    .color(hint_fg),
            );
        }
        if self.show_insert_toggle {
            let st_i = store;
            let sc_i = scope;
            let k_i = self.key.clone();
            let cb_i = self.on_key_inserted_change;
            let btn_lbl = if inserted {
                loc.key_remove_action.clone()
            } else {
                loc.key_insert_action.clone()
            };
            root = root.child(
                el().key(format!("{}/key-toggle", self.key))
                    .role("button")
                    .label(btn_lbl.clone())
                    .px(8.0)
                    .h(22.0)
                    .radius(theme.border_radius_sm)
                    .fill(recessed_surface(theme))
                    .border(1.0, theme.color_border)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let next = !inserted;
                        st_i.update(&sc_i, &k_i, KeySwitchUiState::default, |u| {
                            if !is_ctrl_ins {
                                u.inserted = Some(next);
                            }
                            if next {
                                u.removed_hint = false;
                            }
                        });
                        if let Some(f) = &cb_i {
                            f(sa, next, tx);
                        }
                    }))
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                AntIcon::new(if inserted {
                                    &core_icons::UNLOCK
                                } else {
                                    &core_icons::LOCK
                                })
                                    .size(11.0)
                                    .color(theme.color_text_secondary)
                                    .build(cx),
                            )
                            .child(
                                text(btn_lbl)
                                    .font(TextStyle::new(10.0, 600.0).lh(12.0))
                                    .color(theme.color_text),
                            ),
                    ),
            );
        }

        self.parts.apply_root(root, theme)
    }
}
