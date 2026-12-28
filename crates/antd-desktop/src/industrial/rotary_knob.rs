//! Precision rotary potentiometer / industrial control knob ([`RotaryKnob`]) supporting
//! zero-drift vertical or angular [`DragSession`] dragging with `Escape` rollback, mouse wheel
//! stepping, double-click reset to default, keyboard arrow tuning, outer 4× RGSS WGSL arc
//! indicator, radial detent ticks, `min`/`max`/`step` clamping, and tabular numeric readout.

use std::f32::consts::PI;
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{DragOutcome, DragSession, PartModifiers};
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, LineCap, Phase, Shape, StateAccess,
    TextStyle, Tx, WheelEvent, WheelHandler, col, el, text,
};

use super::{ensure_industrial_aa_contrast, format_eng_value, panel_surface, recessed_surface};

/// Pointer drag geometry for [`RotaryKnob`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KnobDragMode {
    /// Drag up/down vertically (high precision, default industry standard).
    #[default]
    Vertical,
    /// Track pointer angle around the knob center.
    Angular,
}

/// Semantic sub-parts exposed by [`RotaryKnob`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RotaryKnobPart {
    Root,
    Dial,
    Label,
    Readout,
}

#[derive(Clone, Copy, Debug, Default)]
struct RotaryKnobUiState {
    value: Option<f64>,
}

pub type KnobChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;

fn quantize_and_clamp(raw: f64, min: f64, max: f64, step: f64) -> f64 {
    let lo = min.min(max);
    let hi = min.max(max).max(lo + 1e-9);
    let v = if raw.is_finite() { raw } else { lo }.clamp(lo, hi);
    if step.is_finite() && step > 1e-9 {
        let snapped = lo + ((v - lo) / step).round() * step;
        snapped.clamp(lo, hi)
    } else {
        v
    }
}

/// Precision industrial rotary potentiometer knob.
pub struct RotaryKnob {
    key: String,
    value: Option<f64>,
    default_value: f64,
    min: f64,
    max: f64,
    step: f64,
    size: f32,
    start_deg: f32,
    sweep_deg: f32,
    detent_ticks: usize,
    drag_mode: KnobDragMode,
    sensitivity_px: f32,
    label: Option<String>,
    unit: Option<String>,
    decimals: usize,
    active_color: Option<Color>,
    disabled: bool,
    on_change: Option<KnobChangeFn>,
    parts: PartModifiers<RotaryKnobPart>,
}

impl RotaryKnob {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: None,
            default_value: 50.0,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            size: 84.0,
            start_deg: 135.0,
            sweep_deg: 270.0,
            detent_ticks: 11,
            drag_mode: KnobDragMode::Vertical,
            sensitivity_px: 140.0,
            label: None,
            unit: None,
            decimals: 1,
            active_color: None,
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

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(56.0, 160.0);
        self
    }

    pub fn detent_ticks(mut self, count: usize) -> Self {
        self.detent_ticks = count.clamp(0, 25);
        self
    }

    pub fn drag_mode(mut self, mode: KnobDragMode) -> Self {
        self.drag_mode = mode;
        self
    }

    pub fn sensitivity_px(mut self, px: f32) -> Self {
        if px.is_finite() && px >= 40.0 {
            self.sensitivity_px = px;
        }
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

    pub fn active_color(mut self, color: Color) -> Self {
        self.active_color = Some(color);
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

    pub fn parts(mut self, parts: PartModifiers<RotaryKnobPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<RotaryKnobUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.value.is_some();
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let span = (max - min).max(1e-6);
        let reset_val = quantize_and_clamp(self.default_value, min, max, step);
        let cur = quantize_and_clamp(
            self.value
                .unwrap_or_else(|| ui.value.unwrap_or(self.default_value)),
            min,
            max,
            step,
        );
        let frac = ((cur - min) / span).clamp(0.0, 1.0) as f32;

        let bg = panel_surface(theme);
        let accent = self.active_color.unwrap_or(theme.primary.base);
        let accent_fg = ensure_industrial_aa_contrast(accent, bg, theme.dark);
        let trail_c = if theme.dark {
            Color::WHITE.alpha(0.11)
        } else {
            Color::BLACK.alpha(0.09)
        };

        let sz = self.size;
        let arc_sw = (sz * 0.075).clamp(4.0, 8.0);
        let start_rad = self.start_deg.to_radians();
        let sweep_rad = self.sweep_deg.to_radians();

        let outer_arc = build_circular_arc_ctx(cx, CircularArcSpec {
            size: sz,
            stroke_width: arc_sw,
            start_rad,
            sweep_rad,
            frac,
            success_frac: None,
            cap: ArcCap::Round,
            steps: None,
            trail_color: trail_c,
            active_color: if self.disabled {
                theme.color_text_quaternary
            } else {
                accent
            },
            success_color: accent,
            gradient_stops: None,
        });

        // Radial detent ticks around the outer track
        let cx_pt = sz * 0.5;
        let cy_pt = sz * 0.5;
        let tick_r_out = (sz * 0.5 - arc_sw - 2.5).max(12.0);
        let mut tick_shape = Shape::with_capacity(self.detent_ticks + 4).view_box(sz, sz);
        if self.detent_ticks >= 2 {
            for i in 0..self.detent_ticks {
                let t = i as f32 / (self.detent_ticks - 1) as f32;
                let a = start_rad + t * sweep_rad;
                let (sa, ca) = a.sin_cos();
                let active_tick = t <= frac + 0.005 && !self.disabled;
                tick_shape = tick_shape.segment(
                    [cx_pt + ca * (tick_r_out - 4.0), cy_pt + sa * (tick_r_out - 4.0)],
                    [cx_pt + ca * tick_r_out, cy_pt + sa * tick_r_out],
                    1.3,
                    LineCap::Round,
                    if active_tick {
                        accent
                    } else {
                        theme.color_text_quaternary
                    },
                );
            }
        }

        // Physical rotating knob cap (borderless concentric disks + angled pointer notch).
        let cap_sz = (sz * 0.58).max(32.0);
        let cap_off = (sz - cap_sz) * 0.5;
        let ptr_ang = start_rad + frac * sweep_rad;
        let (psa, pca) = ptr_ang.sin_cos();
        let p_in = cap_sz * 0.14;
        let p_out = cap_sz * 0.42;
        let mut cap_shape = Shape::with_capacity(2).view_box(cap_sz, cap_sz);
        cap_shape = cap_shape.segment(
            [cap_sz * 0.5 + pca * p_in, cap_sz * 0.5 + psa * p_in],
            [cap_sz * 0.5 + pca * p_out, cap_sz * 0.5 + psa * p_out],
            (cap_sz * 0.07).clamp(2.2, 4.0),
            LineCap::Round,
            if self.disabled {
                theme.color_text_quaternary
            } else {
                accent
            },
        );

        let cap_bevel = if theme.dark { hex(0x36414C) } else { hex(0xC2CBD4) };
        let cap_face = if theme.dark { hex(0x212932) } else { hex(0xF3F6F9) };
        let cap_el = el()
            .pin(Some(cap_off), Some(cap_off), None, None)
            .size(cap_sz, cap_sz)
            .radius(cap_sz * 0.5)
            .fill(cap_bevel)
            .center()
            .child(
                el().size(cap_sz - 4.0, cap_sz - 4.0)
                    .radius((cap_sz - 4.0) * 0.5)
                    .fill(cap_face)
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .inert()
                            .shape(cap_shape),
                    ),
            );

        let mut dial = el()
            .key(format!("{}/dial", self.key))
            .role("slider")
            .label(self.label.clone().unwrap_or_else(|| self.key.clone()))
            .size(sz, sz)
            .shrink_by(0.0)
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeNs
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .child(outer_arc.pin(Some(0.0), Some(0.0), None, None))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(tick_shape),
            )
            .child(cap_el);

        if !self.disabled {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_d = self.on_change.clone();
            let drag_mode = self.drag_mode;
            let sens = self.sensitivity_px;
            let session = DragSession::vertical()
                .reversed(true)
                .range(min as f32, max as f32);
            let cur_fallback = cur;
            dial = dial.on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    if d.phase == Phase::Down && d.clicks == 2 {
                        d.data = reset_val as f32;
                        d.set_data_rect([reset_val as f32, -1.0, 0.0, 0.0]);
                        if !is_ctrl {
                            st_d.update(&sc_d, &k_d, RotaryKnobUiState::default, |u| {
                                u.value = Some(reset_val);
                            });
                        }
                        if let Some(f) = &cb_d {
                            f(sa, reset_val, tx);
                        }
                        return;
                    }
                    if d.phase != Phase::Down && d.data_rect()[1] < 0.0 {
                        return;
                    }
                    let start = if d.phase == Phase::Down {
                        let v = if is_ctrl {
                            cur_fallback
                        } else {
                            st_d.get::<RotaryKnobUiState>(&sc_d, &k_d)
                                .and_then(|u| u.value)
                                .unwrap_or(cur_fallback)
                        };
                        d.data = v as f32;
                        v as f32
                    } else {
                        d.data
                    };

                    let next_raw = match drag_mode {
                        KnobDragMode::Vertical => {
                            let outcome = session.step_delta_domain(d, start, sens);
                            f64::from(outcome.value())
                        }
                        KnobDragMode::Angular => {
                            if d.phase == Phase::Up && d.cancelled() {
                                f64::from(start)
                            } else {
                                let dx = d.x - d.w * 0.5;
                                let dy = d.y - d.h * 0.5;
                                let mut rel_deg = dy.atan2(dx).to_degrees() - 135.0;
                                if rel_deg < 0.0 {
                                    rel_deg += 360.0;
                                }
                                let t = if rel_deg > 270.0 {
                                    if 360.0 - rel_deg < rel_deg - 270.0 {
                                        0.0
                                    } else {
                                        1.0
                                    }
                                } else {
                                    rel_deg / 270.0
                                };
                                min + f64::from(t.clamp(0.0, 1.0)) * span
                            }
                        }
                    };
                    let next_v = quantize_and_clamp(next_raw, min, max, step);
                    let _ = DragOutcome::Commit(0.0_f32);
                    if !is_ctrl {
                        st_d.update(&sc_d, &k_d, RotaryKnobUiState::default, |u| {
                            u.value = Some(next_v);
                        });
                    }
                    if let Some(f) = &cb_d {
                        f(sa, next_v, tx);
                    }
                },
            ));

            // Wheel adjustment
            let st_w = store.clone();
            let sc_w = scope.clone();
            let k_w = self.key.clone();
            let cb_w = self.on_change.clone();
            let cur_w = cur;
            dial = dial.on_wheel_handler(WheelHandler::from_erased(
                move |sa, ev: WheelEvent, tx: &mut Tx| {
                    if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                        return false;
                    }
                    // Rune/winit wheel convention: positive `ev.dy` = wheel up (increase value).
                    let dir = if ev.dy > 0.0 { 1.0 } else { -1.0 };
                    let mult = if ev.mods.shift { 0.25 } else { 1.0 };
                    let base = if is_ctrl {
                        cur_w
                    } else {
                        st_w.get::<RotaryKnobUiState>(&sc_w, &k_w)
                            .and_then(|u| u.value)
                            .unwrap_or(cur_w)
                    };
                    let next_v = quantize_and_clamp(base + dir * step * mult, min, max, step * mult);
                    if !is_ctrl {
                        st_w.update(&sc_w, &k_w, RotaryKnobUiState::default, |u| {
                            u.value = Some(next_v);
                        });
                    }
                    if let Some(f) = &cb_w {
                        f(sa, next_v, tx);
                    }
                    true
                },
            ));

            // Keyboard arrow / Page / Home / End fine tuning
            let st_k = store;
            let sc_k = scope;
            let k_k = self.key.clone();
            let cb_k = self.on_change;
            let cur_k = cur;
            dial = dial.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                let delta = match ev.key {
                    Key::Up | Key::Right => step,
                    Key::Down | Key::Left => -step,
                    Key::PageUp => step * 10.0,
                    Key::PageDown => -step * 10.0,
                    Key::Home => return {
                        if !is_ctrl {
                            st_k.update(&sc_k, &k_k, RotaryKnobUiState::default, |u| {
                                u.value = Some(min);
                            });
                        }
                        if let Some(f) = &cb_k {
                            f(sa, min, tx);
                        }
                        true
                    },
                    Key::End => return {
                        if !is_ctrl {
                            st_k.update(&sc_k, &k_k, RotaryKnobUiState::default, |u| {
                                u.value = Some(max);
                            });
                        }
                        if let Some(f) = &cb_k {
                            f(sa, max, tx);
                        }
                        true
                    },
                    _ => return false,
                };
                let base = if is_ctrl {
                    cur_k
                } else {
                    st_k.get::<RotaryKnobUiState>(&sc_k, &k_k)
                        .and_then(|u| u.value)
                        .unwrap_or(cur_k)
                };
                let next_v = quantize_and_clamp(base + delta, min, max, step);
                if !is_ctrl {
                    st_k.update(&sc_k, &k_k, RotaryKnobUiState::default, |u| {
                        u.value = Some(next_v);
                    });
                }
                if let Some(f) = &cb_k {
                    f(sa, next_v, tx);
                }
                true
            }));
        }

        let dial = self.parts.apply_part(RotaryKnobPart::Dial, dial, theme);

        let val_str = format_eng_value(cur, self.decimals);
        let readout_txt = match &self.unit {
            Some(u) if !u.is_empty() => format!("{val_str} {u}"),
            _ => val_str,
        };
        let readout = el()
            .px(8.0)
            .h(21.0)
            .radius(theme.border_radius_sm)
            .fill(recessed_surface(theme))
            .center()
            .child(
                text(readout_txt)
                    .font(theme.font_tabular(11.5).lh(14.0))
                    .color(if self.disabled {
                        theme.color_text_disabled
                    } else {
                        accent_fg
                    }),
            );
        let readout = self
            .parts
            .apply_part(RotaryKnobPart::Readout, readout, theme);

        let mut root = col()
            .key(self.key.clone())
            .padding(10.0)
            .gap(6.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .shrink_by(0.0);
        if let Some(lbl) = self.label {
            let lbl_el = text(lbl)
                .font(TextStyle::new(12.0, 500.0).lh(16.0))
                .color(theme.color_text)
                .truncate();
            root = root.child(self.parts.apply_part(RotaryKnobPart::Label, lbl_el, theme));
        }
        root = root.child(dial).child(readout);

        let _ = PI;
        self.parts.apply_root(root, theme)
    }
}
