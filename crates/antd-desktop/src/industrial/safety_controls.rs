//! Guarded industrial safety interlock switch ([`SafetySwitch`]) and classic mushroom-head
//! emergency stop button ([`EStopButton`]) with continuous physical travel, mechanical detent
//! latches, spring-return snapback, Escape rollback, and full keyboard/a11y fallbacks.

use std::f32::consts::TAU;
use std::rc::Rc;

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, Shape, StateAccess, TextStyle,
    Tx, TxHandler, col, el, row, text,
};

use super::{ensure_industrial_aa_contrast, is_activate_key, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Two-step guarded interlock state for [`SafetySwitch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SafetySwitchState {
    /// Protective flip cover closed; accidental actuation blocked.
    #[default]
    Locked,
    /// Protective cover lifted open; ready for deliberate engagement.
    Armed,
    /// Interlock energized / engaged.
    Engaged,
}

fn state_code(s: SafetySwitchState) -> f32 {
    match s {
        SafetySwitchState::Locked => 0.0,
        SafetySwitchState::Armed => 1.0,
        SafetySwitchState::Engaged => 2.0,
    }
}

fn state_from_code(c: f32) -> SafetySwitchState {
    if c >= 1.5 {
        SafetySwitchState::Engaged
    } else if c >= 0.5 {
        SafetySwitchState::Armed
    } else {
        SafetySwitchState::Locked
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SafetySwitchUiState {
    state: Option<SafetySwitchState>,
    cover_travel: f32,
    rocker_travel: f32,
    dragging_cover: bool,
    dragging_rocker: bool,
    interlock_hint: bool,
}

/// Semantic sub-parts exposed by [`SafetySwitch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SafetySwitchPart {
    Root,
    Cover,
    Actuator,
    Status,
}

pub type SafetySwitchChangeFn = Rc<dyn Fn(StateAccess<'_>, SafetySwitchState, &mut Tx)>;
pub type SafetySwitchTravelFn = Rc<dyn Fn(StateAccess<'_>, f32, f32, &mut Tx)>;

const SAFETY_COVER_LATCH: f32 = 0.65;
const SAFETY_COVER_TRAVEL_PX: f32 = 72.0;
const SAFETY_ROCKER_TRAVEL_PX: f32 = 44.0;

/// Dual-step guarded safety interlock switch preventing accidental activation:
/// 1. Drag guard cover continuously upward (`0%..100%`) past `65%` to detent-latch open (`Armed`);
///    releasing below `65%` snaps it closed (`Locked`). Single-click / keyboard remain supported.
/// 2. Once open, drag the internal rocker continuously (`0%..100%`) across `50%` to toggle
///    `Armed <-> Engaged`. Attempting to actuate while `Locked` blocks and displays a hint.
pub struct SafetySwitch {
    key: String,
    state: Option<SafetySwitchState>,
    default_state: SafetySwitchState,
    label: Option<String>,
    disabled: bool,
    show_telemetry: bool,
    on_change: Option<SafetySwitchChangeFn>,
    on_travel: Option<SafetySwitchTravelFn>,
    parts: PartModifiers<SafetySwitchPart>,
}

impl SafetySwitch {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            state: None,
            default_state: SafetySwitchState::Locked,
            label: None,
            disabled: false,
            show_telemetry: false,
            on_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn state(mut self, state: SafetySwitchState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn default_state(mut self, state: SafetySwitchState) -> Self {
        self.default_state = state;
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
        f: impl Fn(&mut S, SafetySwitchState, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, st, tx| f(sa.downcast::<S>(), st, tx)));
        self
    }

    /// Receives live `(cover_travel_0_to_1, rocker_travel_0_to_1)` updates during physical drags.
    pub fn on_travel<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_travel = Some(Rc::new(move |sa, ct, rt, tx| {
            f(sa.downcast::<S>(), ct, rt, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SafetySwitchPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<SafetySwitchUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.state.is_some();
        let cur = self
            .state
            .unwrap_or_else(|| ui.state.unwrap_or(self.default_state));
        let cover_t = if ui.dragging_cover {
            ui.cover_travel.clamp(0.0, 1.0)
        } else if cur == SafetySwitchState::Locked {
            0.0
        } else {
            1.0
        };
        let rocker_t = if ui.dragging_rocker {
            ui.rocker_travel.clamp(0.0, 1.0)
        } else if cur == SafetySwitchState::Engaged {
            1.0
        } else {
            0.0
        };
        let bg = panel_surface(theme);

        let (badge_txt, accent) = match cur {
            SafetySwitchState::Locked => (loc.safety_locked.as_str(), theme.color_text_tertiary),
            SafetySwitchState::Armed => (loc.safety_armed.as_str(), theme.warning.base),
            SafetySwitchState::Engaged => (loc.safety_engaged.as_str(), theme.success.base),
        };

        let emit_change = |next: SafetySwitchState, c_t: f32, r_t: f32| {
            let st_u = store.clone();
            let sc_u = scope.clone();
            let k_u = self.key.clone();
            let cb = self.on_change.clone();
            let cb_t = self.on_travel.clone();
            TxHandler::from_erased(move |mut sa, tx| {
                st_u.update(&sc_u, &k_u, SafetySwitchUiState::default, |u| {
                    if !is_ctrl {
                        u.state = Some(next);
                    }
                    u.cover_travel = c_t;
                    u.rocker_travel = r_t;
                    u.dragging_cover = false;
                    u.dragging_rocker = false;
                    u.interlock_hint = false;
                });
                if let Some(f) = &cb {
                    f(sa.reborrow(), next, tx);
                }
                if let Some(f) = &cb_t {
                    f(sa, c_t, r_t, tx);
                }
            })
        };

        // Visual switch cavity + hinged hazard flip cover.
        let cavity_w = 76.0_f32;
        let cavity_h = 88.0_f32;
        let mut cavity = el()
            .w(cavity_w)
            .h(cavity_h)
            .radius(8.0)
            .fill(recessed_surface(theme))
            .border(1.5, theme.color_border);

        // Inner toggle rocker actuator with continuous physical travel `0.0..=1.0`.
        let actuator_col = if rocker_t >= 0.5 || cur == SafetySwitchState::Engaged {
            hex(0x389E0D)
        } else if cover_t >= SAFETY_COVER_LATCH || cur == SafetySwitchState::Armed {
            hex(0xD46B08)
        } else {
            hex(0x596573)
        };
        let knob_y = 38.0 - rocker_t * 28.0;
        let mut rocker = el()
            .key(format!("{}/actuator", self.key))
            .role("switch")
            .label(match cur {
                SafetySwitchState::Locked => loc.safety_lift_cover.clone(),
                SafetySwitchState::Armed => loc.safety_engage.clone(),
                SafetySwitchState::Engaged => loc.safety_disengage.clone(),
            })
            .checked(cur == SafetySwitchState::Engaged)
            .pin(Some((cavity_w - 44.0) * 0.5), Some(15.0), None, None)
            .w(44.0)
            .h(58.0)
            .radius(6.0)
            .fill(if theme.dark { hex(0x1E262E) } else { hex(0xD9E1E8) })
            .border(1.0, theme.color_border)
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .cursor(
                if self.disabled
                    || (cur == SafetySwitchState::Locked && cover_t < SAFETY_COVER_LATCH)
                {
                    Cursor::NotAllowed
                } else {
                    Cursor::ResizeNs
                },
            )
            .child(
                el().pin(Some(4.0), Some(knob_y), Some(4.0), None)
                    .h(16.0)
                    .radius(4.0)
                    .linear_gradient(
                        180.0,
                        [
                            (0.0, Color::WHITE.alpha(0.24)),
                            (0.35, actuator_col),
                            (1.0, actuator_col),
                        ],
                    )
                    .fill(actuator_col)
                    .child(
                        el().pin(Some(8.0), Some(6.0), Some(8.0), None)
                            .h(2.0)
                            .radius(1.0)
                            .fill(Color::WHITE.alpha(0.65)),
                    ),
            );
        if !self.disabled {
            let st_r = store.clone();
            let sc_r = scope.clone();
            let k_r = self.key.clone();
            let cb_r = self.on_change.clone();
            let cb_rt = self.on_travel.clone();
            rocker = rocker.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_r
                        .get::<SafetySwitchUiState>(&sc_r, &k_r)
                        .unwrap_or_default();
                    let live_state = if is_ctrl {
                        cur
                    } else {
                        cur_ui.state.unwrap_or(cur)
                    };
                    let live_cover = if cur_ui.dragging_cover {
                        cur_ui.cover_travel
                    } else if live_state == SafetySwitchState::Locked {
                        0.0
                    } else {
                        1.0
                    };
                    match d.phase {
                        Phase::Down => {
                            if live_state == SafetySwitchState::Locked
                                && live_cover < SAFETY_COVER_LATCH
                            {
                                d.set_data_rect([-1.0, 0.0, 0.0, 0.0]);
                                st_r.update(&sc_r, &k_r, SafetySwitchUiState::default, |u| {
                                    u.interlock_hint = true;
                                });
                                return;
                            }
                            let start_rt = if live_state == SafetySwitchState::Engaged {
                                1.0
                            } else {
                                0.0
                            };
                            d.set_data_rect([start_rt, state_code(live_state), live_cover, 0.0]);
                            st_r.update(&sc_r, &k_r, SafetySwitchUiState::default, |u| {
                                u.dragging_rocker = true;
                                u.rocker_travel = start_rt;
                                u.interlock_hint = false;
                            });
                        }
                        Phase::Move => {
                            let [start_rt, _, scov, _] = d.data_rect();
                            if start_rt < 0.0 {
                                return;
                            }
                            let next_rt =
                                (start_rt - d.dy / SAFETY_ROCKER_TRAVEL_PX).clamp(0.0, 1.0);
                            st_r.update(&sc_r, &k_r, SafetySwitchUiState::default, |u| {
                                u.dragging_rocker = true;
                                u.rocker_travel = next_rt;
                            });
                            if let Some(f) = &cb_rt {
                                f(sa, scov, next_rt, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_rt, start_sc, scov, _] = d.data_rect();
                            if start_rt < 0.0 {
                                return;
                            }
                            let start_st = state_from_code(start_sc);
                            if d.cancelled() {
                                st_r.update(&sc_r, &k_r, SafetySwitchUiState::default, |u| {
                                    u.dragging_rocker = false;
                                    u.rocker_travel = start_rt;
                                    if !is_ctrl {
                                        u.state = Some(start_st);
                                    }
                                });
                                if let Some(f) = &cb_rt {
                                    f(sa, scov, start_rt, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let next_st = if is_click {
                                match start_st {
                                    SafetySwitchState::Locked => SafetySwitchState::Locked,
                                    SafetySwitchState::Armed => SafetySwitchState::Engaged,
                                    SafetySwitchState::Engaged => SafetySwitchState::Armed,
                                }
                            } else {
                                let final_rt =
                                    (start_rt - d.dy / SAFETY_ROCKER_TRAVEL_PX).clamp(0.0, 1.0);
                                if final_rt >= 0.5 {
                                    SafetySwitchState::Engaged
                                } else {
                                    SafetySwitchState::Armed
                                }
                            };
                            let final_rt = if next_st == SafetySwitchState::Engaged {
                                1.0
                            } else {
                                0.0
                            };
                            st_r.update(&sc_r, &k_r, SafetySwitchUiState::default, |u| {
                                u.dragging_rocker = false;
                                u.rocker_travel = final_rt;
                                if !is_ctrl {
                                    u.state = Some(next_st);
                                }
                            });
                            if next_st != start_st
                                && let Some(f) = &cb_r
                            {
                                f(sa.reborrow(), next_st, tx);
                            }
                            if let Some(f) = &cb_rt {
                                f(sa, scov, final_rt, tx);
                            }
                        }
                    }
                },
            ));

            let st_rk = store.clone();
            let sc_rk = scope.clone();
            let k_rk = self.key.clone();
            let cb_rk = self.on_change.clone();
            let cb_rkt = self.on_travel.clone();
            rocker = rocker.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_state = if is_ctrl {
                    cur
                } else {
                    st_rk
                        .get::<SafetySwitchUiState>(&sc_rk, &k_rk)
                        .and_then(|u| u.state)
                        .unwrap_or(cur)
                };
                if live_state == SafetySwitchState::Locked {
                    if is_activate_key(&ev.key) || matches!(ev.key, Key::Up | Key::Down) {
                        st_rk.update(&sc_rk, &k_rk, SafetySwitchUiState::default, |u| {
                            u.interlock_hint = true;
                        });
                        return true;
                    }
                    return false;
                }
                let next_st = if ev.key == Key::Up {
                    SafetySwitchState::Engaged
                } else if ev.key == Key::Down {
                    SafetySwitchState::Armed
                } else if is_activate_key(&ev.key) {
                    match live_state {
                        SafetySwitchState::Armed => SafetySwitchState::Engaged,
                        SafetySwitchState::Engaged => SafetySwitchState::Armed,
                        SafetySwitchState::Locked => SafetySwitchState::Locked,
                    }
                } else {
                    return false;
                };
                let rt = if next_st == SafetySwitchState::Engaged {
                    1.0
                } else {
                    0.0
                };
                st_rk.update(&sc_rk, &k_rk, SafetySwitchUiState::default, |u| {
                    if !is_ctrl {
                        u.state = Some(next_st);
                    }
                    u.rocker_travel = rt;
                    u.interlock_hint = false;
                });
                if next_st != live_state
                    && let Some(f) = &cb_rk
                {
                    f(sa.reborrow(), next_st, tx);
                }
                if let Some(f) = &cb_rkt {
                    f(sa, 1.0, rt, tx);
                }
                true
            }));
        }
        cavity = cavity.child(
            self.parts
                .apply_part(SafetySwitchPart::Actuator, rocker, theme),
        );

        // Fixed-topology protective flip cover with continuous hinge foreshortening (`0.0..=1.0`).
        let cover_open_resting = cover_t >= SAFETY_COVER_LATCH && !ui.dragging_cover;
        let cover_h = if cover_open_resting {
            14.0
        } else {
            (cavity_h * (1.0 - cover_t * 0.84)).max(14.0)
        };
        let cover_top = -6.0 * cover_t;
        let taper = cover_t * 7.0;
        let mut shield_shape = Shape::with_capacity(8).view_box(cavity_w, cover_h);
        shield_shape = shield_shape.fill(
            vec![
                [0.0, 0.0],
                [cavity_w, 0.0],
                [cavity_w - taper, cover_h],
                [taper, cover_h],
            ],
            hex(0xFAAD14).alpha(if cover_open_resting { 0.96 } else { 0.86 }),
        );
        shield_shape = shield_shape.stroke_with(
            vec![
                [0.75, 0.75],
                [cavity_w - 0.75, 0.75],
                [cavity_w - taper - 0.75, cover_h - 0.75],
                [taper + 0.75, cover_h - 0.75],
            ],
            true,
            1.5,
            rune::LineCap::Round,
            hex(0xD48806),
        );
        if cover_h >= 24.0 {
            let stripes = ((cover_h / 16.0).ceil() as usize).clamp(1, 6);
            for i in 0..stripes {
                let y = 10.0 + i as f32 * 16.0;
                if y - 10.0 > cover_h {
                    break;
                }
                let y_r = (y - 9.0).clamp(1.0, cover_h - 1.0);
                let y_l = y.clamp(1.0, cover_h - 1.0);
                let y_l2 = (y + 6.0).clamp(1.0, cover_h - 1.0);
                let y_r2 = (y - 3.0).clamp(1.0, cover_h - 1.0);
                shield_shape = shield_shape.fill(
                    vec![
                        [taper + 1.0, y_l],
                        [cavity_w - taper - 1.0, y_r],
                        [cavity_w - taper - 1.0, y_r2],
                        [taper + 1.0, y_l2],
                    ],
                    Color::BLACK.alpha(0.16),
                );
            }
        }
        // Top hinge pins bar
        shield_shape = shield_shape.fill(
            vec![[6.0, 0.0], [cavity_w - 6.0, 0.0], [cavity_w - 6.0, 5.0], [6.0, 5.0]],
            hex(0x8C6D1F),
        );

        let mut cover = el()
            .key(format!("{}/cover", self.key))
            .role("button")
            .label(if cover_open_resting {
                loc.safety_close_cover.clone()
            } else {
                loc.safety_lift_cover.clone()
            })
            .pin(Some(0.0), Some(cover_top), Some(0.0), None)
            .h(cover_h)
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeNs
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .center()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shield_shape),
            );

        if cover_h >= 34.0 {
            cover = cover.child(
                el().size(28.0, 28.0)
                    .radius(14.0)
                    .fill(Color::BLACK.alpha(0.68))
                    .center()
                    .child(
                        AntIcon::new(&core_icons::LOCK)
                            .size(14.0)
                            .color(hex(0xFFE58F))
                            .build(cx),
                    ),
            );
        }

        if !self.disabled {
            let st_c = store.clone();
            let sc_c = scope.clone();
            let k_c = self.key.clone();
            let cb_c = self.on_change.clone();
            let cb_ct = self.on_travel.clone();
            cover = cover.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_c
                        .get::<SafetySwitchUiState>(&sc_c, &k_c)
                        .unwrap_or_default();
                    let live_state = if is_ctrl {
                        cur
                    } else {
                        cur_ui.state.unwrap_or(cur)
                    };
                    match d.phase {
                        Phase::Down => {
                            let scov = if live_state == SafetySwitchState::Locked {
                                0.0
                            } else {
                                1.0
                            };
                            let srock = if live_state == SafetySwitchState::Engaged {
                                1.0
                            } else {
                                0.0
                            };
                            d.set_data_rect([scov, state_code(live_state), srock, 0.0]);
                            st_c.update(&sc_c, &k_c, SafetySwitchUiState::default, |u| {
                                u.dragging_cover = true;
                                u.cover_travel = scov;
                                u.interlock_hint = false;
                            });
                        }
                        Phase::Move => {
                            let [scov, _, srock, _] = d.data_rect();
                            let next_cov = (scov - d.dy / SAFETY_COVER_TRAVEL_PX).clamp(0.0, 1.0);
                            st_c.update(&sc_c, &k_c, SafetySwitchUiState::default, |u| {
                                u.dragging_cover = true;
                                u.cover_travel = next_cov;
                            });
                            if let Some(f) = &cb_ct {
                                f(sa, next_cov, srock, tx);
                            }
                        }
                        Phase::Up => {
                            let [scov, start_sc, srock, _] = d.data_rect();
                            let start_st = state_from_code(start_sc);
                            if d.cancelled() {
                                st_c.update(&sc_c, &k_c, SafetySwitchUiState::default, |u| {
                                    u.dragging_cover = false;
                                    u.cover_travel = scov;
                                    u.rocker_travel = srock;
                                    if !is_ctrl {
                                        u.state = Some(start_st);
                                    }
                                });
                                if let Some(f) = &cb_ct {
                                    f(sa, scov, srock, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let (next_st, final_cov, final_rock) = if is_click {
                                if start_st == SafetySwitchState::Locked {
                                    (SafetySwitchState::Armed, 1.0, 0.0)
                                } else {
                                    (SafetySwitchState::Locked, 0.0, 0.0)
                                }
                            } else {
                                let raw_cov =
                                    (scov - d.dy / SAFETY_COVER_TRAVEL_PX).clamp(0.0, 1.0);
                                if raw_cov >= SAFETY_COVER_LATCH {
                                    let ns = if start_st == SafetySwitchState::Engaged {
                                        SafetySwitchState::Engaged
                                    } else {
                                        SafetySwitchState::Armed
                                    };
                                    let nr = if ns == SafetySwitchState::Engaged {
                                        1.0
                                    } else {
                                        0.0
                                    };
                                    (ns, 1.0, nr)
                                } else {
                                    (SafetySwitchState::Locked, 0.0, 0.0)
                                }
                            };
                            st_c.update(&sc_c, &k_c, SafetySwitchUiState::default, |u| {
                                u.dragging_cover = false;
                                u.cover_travel = final_cov;
                                u.rocker_travel = final_rock;
                                if !is_ctrl {
                                    u.state = Some(next_st);
                                }
                            });
                            if next_st != start_st
                                && let Some(f) = &cb_c
                            {
                                f(sa.reborrow(), next_st, tx);
                            }
                            if let Some(f) = &cb_ct {
                                f(sa, final_cov, final_rock, tx);
                            }
                        }
                    }
                },
            ));

            let st_ck = store.clone();
            let sc_ck = scope.clone();
            let k_ck = self.key.clone();
            let cb_ck = self.on_change.clone();
            let cb_ckt = self.on_travel.clone();
            cover = cover.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_state = if is_ctrl {
                    cur
                } else {
                    st_ck
                        .get::<SafetySwitchUiState>(&sc_ck, &k_ck)
                        .and_then(|u| u.state)
                        .unwrap_or(cur)
                };
                let (next_st, ct, rt) = if ev.key == Key::Up {
                    (SafetySwitchState::Armed, 1.0, 0.0)
                } else if ev.key == Key::Down {
                    (SafetySwitchState::Locked, 0.0, 0.0)
                } else if is_activate_key(&ev.key) {
                    if live_state == SafetySwitchState::Locked {
                        (SafetySwitchState::Armed, 1.0, 0.0)
                    } else {
                        (SafetySwitchState::Locked, 0.0, 0.0)
                    }
                } else {
                    return false;
                };
                st_ck.update(&sc_ck, &k_ck, SafetySwitchUiState::default, |u| {
                    if !is_ctrl {
                        u.state = Some(next_st);
                    }
                    u.cover_travel = ct;
                    u.rocker_travel = rt;
                    u.interlock_hint = false;
                });
                if next_st != live_state
                    && let Some(f) = &cb_ck
                {
                    f(sa.reborrow(), next_st, tx);
                }
                if let Some(f) = &cb_ckt {
                    f(sa, ct, rt, tx);
                }
                true
            }));
        }
        cavity = cavity.child(self.parts.apply_part(SafetySwitchPart::Cover, cover, theme));

        // Action row (explicit accessible step controls)
        let (primary_lbl, primary_next, pc, pr) = match cur {
            SafetySwitchState::Locked => {
                (loc.safety_lift_cover.clone(), SafetySwitchState::Armed, 1.0, 0.0)
            }
            SafetySwitchState::Armed => {
                (loc.safety_engage.clone(), SafetySwitchState::Engaged, 1.0, 1.0)
            }
            SafetySwitchState::Engaged => {
                (loc.safety_disengage.clone(), SafetySwitchState::Locked, 0.0, 0.0)
            }
        };
        let mut action_btn = el()
            .key(format!("{}/step-btn", self.key))
            .role("button")
            .label(primary_lbl.clone())
            .px(10.0)
            .h(26.0)
            .radius(theme.border_radius_sm)
            .fill(if cur == SafetySwitchState::Engaged {
                alpha_over(theme.success.base.alpha(0.18), bg)
            } else if cur == SafetySwitchState::Armed {
                alpha_over(theme.warning.base.alpha(0.20), bg)
            } else {
                recessed_surface(theme)
            })
            .border(
                1.0,
                if cur == SafetySwitchState::Locked {
                    theme.color_border
                } else {
                    accent
                },
            )
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .child(
                text(primary_lbl)
                    .font(TextStyle::new(11.5, 600.0).lh(15.0))
                    .color(theme.color_text),
            );
        if !self.disabled {
            action_btn = action_btn.on_press(emit_change(primary_next, pc, pr));
        }

        let mut btn_row = row().gap(6.0).center_y().child(action_btn);
        if cur == SafetySwitchState::Armed && !self.disabled {
            btn_row = btn_row.child(
                el().key(format!("{}/relock-btn", self.key))
                    .role("button")
                    .label(loc.safety_close_cover.clone())
                    .px(8.0)
                    .h(26.0)
                    .radius(theme.border_radius_sm)
                    .fill(recessed_surface(theme))
                    .border(1.0, theme.color_border)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(emit_change(SafetySwitchState::Locked, 0.0, 0.0))
                    .child(
                        AntIcon::new(&core_icons::LOCK)
                            .size(12.0)
                            .color(theme.color_text_secondary)
                            .build(cx),
                    ),
            );
        }

        let status_fill = accent.alpha(0.16);
        let status_bg = alpha_over(status_fill, bg);
        let badge_fg = ensure_industrial_aa_contrast(accent, status_bg, theme.dark);
        let status_chip = el()
            .key(format!("{}/status", self.key))
            .px(7.0)
            .h(19.0)
            .radius(9.5)
            .fill(status_bg)
            .center()
            .child(
                text(badge_txt)
                    .font(TextStyle::new(10.0, 700.0).lh(12.0))
                    .color(badge_fg),
            );
        let status_chip = self
            .parts
            .apply_part(SafetySwitchPart::Status, status_chip, theme);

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
            .child(el().key(format!("{}/cavity-wrap", self.key)).pt(8.0).child(cavity))
            .child(status_chip);
        if self.show_telemetry {
            let tele_bg = recessed_surface(theme);
            let tele_fg = ensure_industrial_aa_contrast(theme.color_text_secondary, tele_bg, theme.dark);
            root = root.child(
                el().key(format!("{}/telemetry", self.key))
                    .px(7.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(tele_bg)
                    .center()
                    .child(
                        text(format!("{:.0}% / {:.0}%", cover_t * 100.0, rocker_t * 100.0))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(tele_fg),
                    ),
            );
        }
        if ui.interlock_hint && cur == SafetySwitchState::Locked {
            let hint_fg = ensure_industrial_aa_contrast(theme.warning.base, bg, theme.dark);
            root = root.child(
                text(loc.safety_interlock_hint.clone())
                    .key(format!("{}/hint", self.key))
                    .font(TextStyle::new(10.5, 600.0).lh(13.0))
                    .color(hint_fg),
            );
        }
        root = root.child(btn_row.key(format!("{}/btn-row", self.key)));

        self.parts.apply_root(root, theme)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct EStopUiState {
    latched: Option<bool>,
    press_travel: f32,
    twist_deg: f32,
    pressing: bool,
}

/// Semantic sub-parts exposed by [`EStopButton`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EStopPart {
    Root,
    Collar,
    Mushroom,
    ResetButton,
    Status,
}

pub type EStopChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type EStopTravelFn = Rc<dyn Fn(StateAccess<'_>, f32, f32, &mut Tx)>;

const TWIST_RESET_THRESHOLD_DEG: f32 = 55.0;
const TWIST_MAX_DEG: f32 = 60.0;

fn normalize_cw_deg(mut delta_rad: f32) -> f32 {
    while delta_rad < 0.0 {
        delta_rad += TAU;
    }
    while delta_rad >= TAU {
        delta_rad -= TAU;
    }
    let deg = delta_rad.to_degrees();
    if deg > 270.0 {
        0.0
    } else {
        deg
    }
}

/// Classic industrial mushroom-head emergency stop button (`red cap` on `safety yellow collar`).
/// Supports continuous physical sink travel on press (`0.0..=1.0`, latching on bottom-out) and
/// continuous twist-to-reset rotation (`0°..=60°`): releasing below `55°` springs back to `0°`,
/// while twisting `>= 55°` crisply pops the cap back up to ready.
pub struct EStopButton {
    key: String,
    latched: Option<bool>,
    default_latched: bool,
    size: f32,
    label: Option<String>,
    show_telemetry: bool,
    on_trip: Option<EStopChangeFn>,
    on_reset: Option<EStopChangeFn>,
    on_change: Option<EStopChangeFn>,
    on_travel: Option<EStopTravelFn>,
    parts: PartModifiers<EStopPart>,
}

impl EStopButton {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            latched: None,
            default_latched: false,
            size: 112.0,
            label: None,
            show_telemetry: false,
            on_trip: None,
            on_reset: None,
            on_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn latched(mut self, latched: bool) -> Self {
        self.latched = Some(latched);
        self
    }

    pub fn default_latched(mut self, latched: bool) -> Self {
        self.default_latched = latched;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(76.0, 180.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn show_telemetry(mut self, show: bool) -> Self {
        self.show_telemetry = show;
        self
    }

    pub fn on_trip<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_trip = Some(Rc::new(move |sa, _, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn on_reset<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_reset = Some(Rc::new(move |sa, _, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |sa, latched, tx| {
            f(sa.downcast::<S>(), latched, tx);
        }));
        self
    }

    /// Receives live `(press_travel_0_to_1, twist_deg_0_to_60)` updates during physical interaction.
    pub fn on_travel<S: 'static>(
        mut self,
        f: impl Fn(&mut S, f32, f32, &mut Tx) + 'static,
    ) -> Self {
        self.on_travel = Some(Rc::new(move |sa, pt, deg, tx| {
            f(sa.downcast::<S>(), pt, deg, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<EStopPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<EStopUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.latched.is_some();
        let is_latched = self
            .latched
            .unwrap_or_else(|| ui.latched.unwrap_or(self.default_latched));
        let press_t = if is_latched {
            1.0
        } else if ui.pressing {
            ui.press_travel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let twist_deg = if is_latched {
            ui.twist_deg.clamp(0.0, TWIST_MAX_DEG)
        } else {
            0.0
        };
        let bg = panel_surface(theme);

        let sz = self.size;
        let cap_scale = 0.68 - press_t * 0.06;
        let cap_sz = (sz * cap_scale).max(46.0);
        let cap_off = (sz - cap_sz) * 0.5;
        let shadow_sz = cap_sz + 14.0 - press_t * 6.0;
        let yellow_outer = hex(0xFADB14);
        let yellow_rim = hex(0xD4B106);
        let red_top = if is_latched { hex(0xA8071A) } else { hex(0xE03131) };
        let red_bevel = if is_latched { hex(0x5C0011) } else { hex(0x9E1019) };

        // Classic circular yellow collar using even-parity concentric disks.
        let collar = el()
            .key(format!("{}/collar", self.key))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(yellow_rim)
            .center()
            .child(
                el().size(sz - 4.0, sz - 4.0)
                    .radius((sz - 4.0) * 0.5)
                    .fill(yellow_outer)
                    .center()
                    .child(
                        el().size(shadow_sz, shadow_sz)
                            .radius(shadow_sz * 0.5)
                            .fill(if is_latched || press_t > 0.5 {
                                hex(0x1F1F1F).alpha(0.38)
                            } else {
                                Color::BLACK.alpha(0.24)
                            }),
                    ),
            );
        let collar = self.parts.apply_part(EStopPart::Collar, collar, theme);

        // Curved twist-arrow glyph etched on top of the mushroom cap.
        let mut arrow_shape = Shape::with_capacity(6).view_box(cap_sz, cap_sz);
        let c = cap_sz * 0.5;
        let r_ar = cap_sz * 0.30;
        let rot = twist_deg.to_radians();
        for start_deg in [20.0_f32, 140.0, 260.0] {
            let mut pts = Vec::with_capacity(8);
            for step in 0..=6 {
                let a = (start_deg + step as f32 * 11.0).to_radians() + rot;
                pts.push([c + a.cos() * r_ar, c + a.sin() * r_ar]);
            }
            let alpha = if is_latched { 0.94 } else { 0.48 };
            arrow_shape = arrow_shape.stroke(pts.clone(), 2.0, Color::WHITE.alpha(alpha));
            if let Some(&end_pt) = pts.last() {
                let a_end = (start_deg + 66.0).to_radians() + rot;
                let tx_v = -a_end.sin();
                let ty_v = a_end.cos();
                let nx_v = a_end.cos();
                let ny_v = a_end.sin();
                arrow_shape = arrow_shape.fill(
                    vec![
                        [end_pt[0] + tx_v * 4.5, end_pt[1] + ty_v * 4.5],
                        [
                            end_pt[0] - tx_v * 2.0 + nx_v * 3.5,
                            end_pt[1] - ty_v * 2.0 + ny_v * 3.5,
                        ],
                        [
                            end_pt[0] - tx_v * 2.0 - nx_v * 3.5,
                            end_pt[1] - ty_v * 2.0 - ny_v * 3.5,
                        ],
                    ],
                    Color::WHITE.alpha(alpha),
                );
            }
        }

        let st_drag = store.clone();
        let sc_drag = scope.clone();
        let k_drag = self.key.clone();
        let cb_trip = self.on_trip.clone();
        let cb_reset = self.on_reset.clone();
        let cb_chg = self.on_change.clone();
        let cb_trv = self.on_travel.clone();

        let cap_drag = DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| {
            let live_latched = if is_ctrl {
                is_latched
            } else {
                st_drag
                    .get::<EStopUiState>(&sc_drag, &k_drag)
                    .and_then(|u| u.latched)
                    .unwrap_or(is_latched)
            };
            match d.phase {
                Phase::Down => {
                    if !live_latched {
                        d.set_data_rect([0.0, 0.0, 0.0, 0.0]);
                        st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                            u.pressing = true;
                            u.press_travel = 0.72;
                        });
                        if let Some(f) = &cb_trv {
                            f(sa, 0.72, 0.0, tx);
                        }
                    } else {
                        let dx = d.x - d.w * 0.5;
                        let dy = d.y - d.h * 0.5;
                        let start_ang = dy.atan2(dx);
                        let start_r = (dx * dx + dy * dy).sqrt();
                        d.set_data_rect([1.0, start_ang, start_r, 0.0]);
                    }
                }
                Phase::Move => {
                    let [mode, start_ang, start_r, _] = d.data_rect();
                    if mode < 0.5 {
                        let pt = (0.72 + (d.dy / 18.0).clamp(-0.72, 0.28)).clamp(0.0, 1.0);
                        st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                            u.pressing = true;
                            u.press_travel = pt;
                        });
                        if let Some(f) = &cb_trv {
                            f(sa, pt, 0.0, tx);
                        }
                    } else {
                        let deg = compute_estop_twist(d, start_ang, start_r, cap_sz);
                        st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                            u.twist_deg = deg;
                        });
                        if let Some(f) = &cb_trv {
                            f(sa, 1.0, deg, tx);
                        }
                    }
                }
                Phase::Up => {
                    let [mode, start_ang, start_r, _] = d.data_rect();
                    if mode < 0.5 {
                        if d.cancelled() {
                            st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                                u.pressing = false;
                                u.press_travel = 0.0;
                            });
                            if let Some(f) = &cb_trv {
                                f(sa, 0.0, 0.0, tx);
                            }
                            return;
                        }
                        st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                            u.pressing = false;
                            u.press_travel = 1.0;
                            u.twist_deg = 0.0;
                            if !is_ctrl {
                                u.latched = Some(true);
                            }
                        });
                        if let Some(f) = &cb_trip {
                            f(sa.reborrow(), true, tx);
                        }
                        if let Some(f) = &cb_chg {
                            f(sa.reborrow(), true, tx);
                        }
                        if let Some(f) = &cb_trv {
                            f(sa, 1.0, 0.0, tx);
                        }
                    } else {
                        let deg = if d.cancelled() {
                            0.0
                        } else {
                            compute_estop_twist(d, start_ang, start_r, cap_sz)
                        };
                        if !d.cancelled() && deg >= TWIST_RESET_THRESHOLD_DEG {
                            st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                                u.pressing = false;
                                u.press_travel = 0.0;
                                u.twist_deg = 0.0;
                                if !is_ctrl {
                                    u.latched = Some(false);
                                }
                            });
                            if let Some(f) = &cb_reset {
                                f(sa.reborrow(), false, tx);
                            }
                            if let Some(f) = &cb_chg {
                                f(sa.reborrow(), false, tx);
                            }
                            if let Some(f) = &cb_trv {
                                f(sa, 0.0, 0.0, tx);
                            }
                        } else {
                            st_drag.update(&sc_drag, &k_drag, EStopUiState::default, |u| {
                                u.twist_deg = 0.0;
                            });
                            if let Some(f) = &cb_trv {
                                f(sa, 1.0, 0.0, tx);
                            }
                        }
                    }
                }
            }
        });

        let st_cap_k = store.clone();
        let sc_cap_k = scope.clone();
        let k_cap_k = self.key.clone();
        let cb_ktrip = self.on_trip.clone();
        let cb_kreset = self.on_reset.clone();
        let cb_kchg = self.on_change.clone();
        let cb_ktrv = self.on_travel.clone();
        let cap_key = KeyHandler::from_erased(move |mut sa, ev, tx| {
            let cur_ui = st_cap_k
                .get::<EStopUiState>(&sc_cap_k, &k_cap_k)
                .unwrap_or_default();
            let live_latched = if is_ctrl {
                is_latched
            } else {
                cur_ui.latched.unwrap_or(is_latched)
            };
            if !live_latched {
                if is_activate_key(&ev.key) {
                    st_cap_k.update(&sc_cap_k, &k_cap_k, EStopUiState::default, |u| {
                        u.pressing = false;
                        u.press_travel = 1.0;
                        u.twist_deg = 0.0;
                        if !is_ctrl {
                            u.latched = Some(true);
                        }
                    });
                    if let Some(f) = &cb_ktrip {
                        f(sa.reborrow(), true, tx);
                    }
                    if let Some(f) = &cb_kchg {
                        f(sa.reborrow(), true, tx);
                    }
                    if let Some(f) = &cb_ktrv {
                        f(sa, 1.0, 0.0, tx);
                    }
                    return true;
                }
                return false;
            }
            match ev.key {
                Key::Right => {
                    let next_deg = (cur_ui.twist_deg + 15.0).clamp(0.0, TWIST_MAX_DEG);
                    if next_deg >= TWIST_RESET_THRESHOLD_DEG {
                        st_cap_k.update(&sc_cap_k, &k_cap_k, EStopUiState::default, |u| {
                            u.twist_deg = 0.0;
                            u.press_travel = 0.0;
                            if !is_ctrl {
                                u.latched = Some(false);
                            }
                        });
                        if let Some(f) = &cb_kreset {
                            f(sa.reborrow(), false, tx);
                        }
                        if let Some(f) = &cb_kchg {
                            f(sa.reborrow(), false, tx);
                        }
                        if let Some(f) = &cb_ktrv {
                            f(sa, 0.0, 0.0, tx);
                        }
                    } else {
                        st_cap_k.update(&sc_cap_k, &k_cap_k, EStopUiState::default, |u| {
                            u.twist_deg = next_deg;
                        });
                        if let Some(f) = &cb_ktrv {
                            f(sa, 1.0, next_deg, tx);
                        }
                    }
                    true
                }
                Key::Left => {
                    let next_deg = (cur_ui.twist_deg - 15.0).clamp(0.0, TWIST_MAX_DEG);
                    st_cap_k.update(&sc_cap_k, &k_cap_k, EStopUiState::default, |u| {
                        u.twist_deg = next_deg;
                    });
                    if let Some(f) = &cb_ktrv {
                        f(sa, 1.0, next_deg, tx);
                    }
                    true
                }
                Key::Escape => {
                    st_cap_k.update(&sc_cap_k, &k_cap_k, EStopUiState::default, |u| {
                        u.twist_deg = 0.0;
                    });
                    true
                }
                _ => false,
            }
        });

        let mushroom = el()
            .key(format!("{}/cap", self.key))
            .role("button")
            .label(if is_latched {
                loc.estop_twist_reset.clone()
            } else {
                loc.estop_label.clone()
            })
            .checked(is_latched)
            .pin(
                Some(cap_off),
                Some(cap_off + (-1.5 + press_t * 3.5)),
                None,
                None,
            )
            .size(cap_sz, cap_sz)
            .radius(cap_sz * 0.5)
            .fill(red_bevel)
            .center()
            .cursor(if is_latched {
                Cursor::Grab
            } else {
                Cursor::Pointer
            })
            .focusable(true)
            .keyboard_focus_only()
            .on_drag_handler(cap_drag)
            .on_key_handler(cap_key)
            .child(
                el().size(cap_sz - 6.0, cap_sz - 6.0)
                    .radius((cap_sz - 6.0) * 0.5)
                    .fill(red_top)
                    .center()
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .inert()
                            .shape(arrow_shape),
                    )
                    .child(
                        text(if is_latched {
                            loc.estop_latched_cap.as_str()
                        } else {
                            loc.estop_label.as_str()
                        })
                        .font(TextStyle::new((cap_sz * 0.16).clamp(9.5, 13.0), 800.0).lh(14.0))
                        .color(Color::WHITE),
                    ),
            );
        let mushroom = self
            .parts
            .apply_part(EStopPart::Mushroom, mushroom, theme);

        let mut housing = el()
            .key(format!("{}/housing", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .child(collar);

        if is_latched && (twist_deg > 0.5 || self.show_telemetry) {
            let arc_sz = sz + 12.0;
            let arc = build_circular_arc_ctx(
                cx,
                CircularArcSpec {
                    size: arc_sz,
                    stroke_width: 4.5,
                    start_rad: -90.0_f32.to_radians(),
                    sweep_rad: 220.0_f32.to_radians(),
                    frac: (twist_deg / TWIST_MAX_DEG).clamp(0.0, 1.0),
                    success_frac: None,
                    cap: ArcCap::Round,
                    steps: None,
                    trail_color: if theme.dark {
                        Color::WHITE.alpha(0.14)
                    } else {
                        Color::BLACK.alpha(0.10)
                    },
                    active_color: if twist_deg >= TWIST_RESET_THRESHOLD_DEG {
                        theme.success.base
                    } else {
                        theme.warning.base
                    },
                    success_color: theme.success.base,
                    gradient_stops: None,
                },
            );
            housing = housing.child(arc.pin(Some(-6.0), Some(-6.0), None, None));
        }
        housing = housing.child(mushroom);

        let status_c = if is_latched {
            theme.error.base
        } else {
            theme.success.base
        };
        let status_fill = status_c.alpha(0.16);
        let status_bg = alpha_over(status_fill, bg);
        let status_fg = ensure_industrial_aa_contrast(status_c, status_bg, theme.dark);
        let status_chip = el()
            .key(format!("{}/status", self.key))
            .px(8.0)
            .h(20.0)
            .radius(10.0)
            .fill(status_bg)
            .center()
            .child(
                text(if is_latched {
                    loc.estop_latched.clone()
                } else {
                    loc.estop_ready.clone()
                })
                .font(TextStyle::new(10.0, 700.0).lh(12.0))
                .color(status_fg),
            );
        let status_chip = self
            .parts
            .apply_part(EStopPart::Status, status_chip, theme);

        let mut root = col()
            .key(self.key.clone())
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(
                1.0,
                if is_latched {
                    theme.error.base
                } else {
                    theme.color_border_secondary
                },
            );
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root.child(housing).child(status_chip);
        if self.show_telemetry {
            let tele_bg = recessed_surface(theme);
            let tele_fg =
                ensure_industrial_aa_contrast(theme.color_text_secondary, tele_bg, theme.dark);
            let readout = if is_latched {
                format!("{twist_deg:.0}° / 60°")
            } else {
                format!("{:.0}%", press_t * 100.0)
            };
            root = root.child(
                el().key(format!("{}/telemetry", self.key))
                    .px(7.0)
                    .h(18.0)
                    .radius(4.0)
                    .fill(tele_bg)
                    .center()
                    .child(
                        text(readout)
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(tele_fg),
                    ),
            );
        }

        if is_latched {
            let st_r = store;
            let sc_r = scope;
            let k_r = self.key.clone();
            let cb_r_reset = self.on_reset;
            let cb_r_chg = self.on_change;
            let cb_r_trv = self.on_travel;
            let reset_btn = el()
                .key(format!("{}/reset", self.key))
                .role("button")
                .label(loc.estop_twist_reset.clone())
                .px(10.0)
                .h(26.0)
                .radius(theme.border_radius_sm)
                .fill(alpha_over(theme.warning.base.alpha(0.22), bg))
                .border(1.0, theme.warning.base)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(TxHandler::from_erased(move |mut sa, tx| {
                    st_r.update(&sc_r, &k_r, EStopUiState::default, |u| {
                        u.pressing = false;
                        u.press_travel = 0.0;
                        u.twist_deg = 0.0;
                        if !is_ctrl {
                            u.latched = Some(false);
                        }
                    });
                    if let Some(f) = &cb_r_reset {
                        f(sa.reborrow(), false, tx);
                    }
                    if let Some(f) = &cb_r_chg {
                        f(sa.reborrow(), false, tx);
                    }
                    if let Some(f) = &cb_r_trv {
                        f(sa, 0.0, 0.0, tx);
                    }
                }))
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            AntIcon::new(&core_icons::RELOAD)
                                .size(12.0)
                                .color(theme.color_text)
                                .build(cx),
                        )
                        .child(
                            text(loc.estop_twist_reset.clone())
                                .font(TextStyle::new(11.5, 600.0).lh(15.0))
                                .color(theme.color_text),
                        ),
                );
            root = root.child(
                self.parts
                    .apply_part(EStopPart::ResetButton, reset_btn, theme),
            );
        } else {
            let hint_fg = ensure_industrial_aa_contrast(theme.color_text_tertiary, bg, theme.dark);
            root = root.child(
                text(loc.estop_press_hint.clone())
                    .key(format!("{}/hint", self.key))
                    .font(TextStyle::new(11.0, 400.0).lh(14.0))
                    .color(hint_fg),
            );
        }

        self.parts.apply_root(root, theme)
    }
}

fn compute_estop_twist(d: &Drag, start_ang: f32, start_r: f32, cap_sz: f32) -> f32 {
    let horiz = (d.dx * 1.05).clamp(0.0, TWIST_MAX_DEG);
    if start_r < cap_sz * 0.18 {
        return horiz;
    }
    let dx = d.x - d.w * 0.5;
    let dy = d.y - d.h * 0.5;
    let cw = normalize_cw_deg(dy.atan2(dx) - start_ang).clamp(0.0, TWIST_MAX_DEG);
    if cw <= 0.1 && d.dx > 2.0 { horiz } else { cw }
}
