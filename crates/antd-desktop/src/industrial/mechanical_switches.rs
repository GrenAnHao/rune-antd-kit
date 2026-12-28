//! Mechanical physical-travel switches:
//! - [`CircuitBreaker`] / [`KnifeSwitch`] (`OFF 0.0 / TRIP 0.5 / ON 1.0`, `TRIP -> OFF -> ON`
//!   reset interlock, energized copper busbars, and optional LOTO padlock lockout)
//! - [`ToggleSwitch`] (2-position / 3-position brushed-metal bat lever sweeping `-35° / 0° / +35°`)
//! - [`SelectorSwitch`] (multi-position rotary cam switch with discrete angular detents)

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
    TextStyle, Tx, TxHandler, col, el, row, text,
};

use super::{ensure_industrial_aa_contrast, is_activate_key, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Three-state vertical travel position of [`CircuitBreaker`] / [`KnifeSwitch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BreakerState {
    #[default]
    Off,
    /// Fault-tripped mid-travel latch; operator MUST pull down to `Off` before re-closing to `On`.
    Trip,
    On,
}

impl BreakerState {
    /// Returns canonical normalized lever travel (`0.0 = Off`, `0.5 = Trip`, `1.0 = On`).
    pub const fn travel(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Trip => 0.5,
            Self::On => 1.0,
        }
    }

    const fn code(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Trip => 1.0,
            Self::On => 2.0,
        }
    }

    fn from_code(code: f32) -> Self {
        if code >= 1.5 {
            Self::On
        } else if code >= 0.5 {
            Self::Trip
        } else {
            Self::Off
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BreakerUiState {
    state: Option<BreakerState>,
    loto: Option<bool>,
    travel: f32,
    dragging: bool,
    trip_hint: bool,
}

/// Semantic sub-parts exposed by [`CircuitBreaker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CircuitBreakerPart {
    Root,
    Track,
    Handle,
    Busbar,
    Loto,
    Status,
}

pub type BreakerChangeFn = Rc<dyn Fn(StateAccess<'_>, BreakerState, &mut Tx)>;
pub type BreakerLotoFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type TravelChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;

const BREAKER_TRAVEL_PX: f32 = 84.0;

/// Heavy-duty industrial circuit breaker / knife switch with continuous vertical lever travel,
/// `OFF -> ON` detent latch, mandatory `TRIP -> OFF -> ON` mechanical reset interlock, energized
/// copper busbars, and optional LOTO (Lockout / Tagout) padlock.
pub struct CircuitBreaker {
    key: String,
    state: Option<BreakerState>,
    default_state: BreakerState,
    loto_locked: Option<bool>,
    default_loto_locked: bool,
    show_loto_toggle: bool,
    show_trip_test: bool,
    knife_style: bool,
    rated_amps: u32,
    label: Option<String>,
    disabled: bool,
    show_telemetry: bool,
    on_change: Option<BreakerChangeFn>,
    on_loto_change: Option<BreakerLotoFn>,
    on_travel: Option<TravelChangeFn>,
    parts: PartModifiers<CircuitBreakerPart>,
}

impl CircuitBreaker {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            state: None,
            default_state: BreakerState::Off,
            loto_locked: None,
            default_loto_locked: false,
            show_loto_toggle: true,
            show_trip_test: true,
            knife_style: false,
            rated_amps: 250,
            label: None,
            disabled: false,
            show_telemetry: false,
            on_change: None,
            on_loto_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn state(mut self, state: BreakerState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn default_state(mut self, state: BreakerState) -> Self {
        self.default_state = state;
        self
    }

    pub fn loto_locked(mut self, locked: bool) -> Self {
        self.loto_locked = Some(locked);
        self
    }

    pub fn default_loto_locked(mut self, locked: bool) -> Self {
        self.default_loto_locked = locked;
        self
    }

    pub fn show_loto_toggle(mut self, show: bool) -> Self {
        self.show_loto_toggle = show;
        self
    }

    pub fn show_trip_test(mut self, show: bool) -> Self {
        self.show_trip_test = show;
        self
    }

    pub fn knife_style(mut self, knife: bool) -> Self {
        self.knife_style = knife;
        self
    }

    pub fn rated_amps(mut self, amps: u32) -> Self {
        self.rated_amps = amps.max(1);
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
        f: impl Fn(&mut S, BreakerState, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, st, tx| f(sa.downcast::<S>(), st, tx)));
        self
    }

    pub fn on_loto_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_loto_change = Some(Rc::new(move |sa, l, tx| f(sa.downcast::<S>(), l, tx)));
        self
    }

    pub fn on_travel<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_travel = Some(Rc::new(move |sa, t, tx| f(sa.downcast::<S>(), t, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<CircuitBreakerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<BreakerUiState>(&scope, &self.key)
            .unwrap_or_default();

        let is_ctrl_state = self.state.is_some();
        let is_ctrl_loto = self.loto_locked.is_some();
        let cur = self
            .state
            .unwrap_or_else(|| ui.state.unwrap_or(self.default_state));
        let loto = self
            .loto_locked
            .unwrap_or_else(|| ui.loto.unwrap_or(self.default_loto_locked));
        let travel = if ui.dragging {
            ui.travel.clamp(0.0, 1.0)
        } else {
            cur.travel()
        };
        let blocked = self.disabled || loto;
        let bg = panel_surface(theme);

        let (state_lbl, state_accent) = match cur {
            BreakerState::Off => (loc.breaker_off.as_str(), theme.color_text_tertiary),
            BreakerState::Trip => (loc.breaker_trip.as_str(), theme.warning.base),
            BreakerState::On => (loc.breaker_on.as_str(), theme.success.base),
        };
        let energized = cur == BreakerState::On;
        let copper_hi = if energized { hex(0xFFA940) } else { hex(0xB87333) };
        let copper_lo = if energized { hex(0xD46B08) } else { hex(0x8A5222) };

        // Upper and lower copper busbars + central slot cavity.
        let bay_w = 104.0_f32;
        let bay_h = 136.0_f32;
        let slot_h = 84.0_f32;
        let slot_top = 26.0_f32;
        let handle_h = if self.knife_style { 18.0 } else { 22.0 };
        let travel_y = slot_top + (1.0 - travel) * (slot_h - handle_h);

        let make_busbar = |top: f32| {
            let mut bar = el()
                .pin(Some(14.0), Some(top), Some(14.0), None)
                .h(12.0)
                .radius(2.5)
                .linear_gradient(90.0, [(0.0, copper_lo), (0.5, copper_hi), (1.0, copper_lo)])
                .fill(copper_lo);
            if energized {
                bar = bar.border(1.0, hex(0xFFD666).alpha(0.85));
            }
            self.parts
                .apply_part(CircuitBreakerPart::Busbar, bar, theme)
        };

        let mut bay = el()
            .key(format!("{}/bay", self.key))
            .w(bay_w)
            .h(bay_h)
            .radius(8.0)
            .fill(if theme.dark { hex(0x161D24) } else { hex(0xE8EEF3) })
            .border(1.5, theme.color_border)
            .child(make_busbar(9.0))
            .child(make_busbar(bay_h - 21.0));

        // Optional dual knife blades bridging busbars as travel approaches ON.
        if self.knife_style {
            let mut blades = Shape::with_capacity(4).view_box(bay_w, bay_h);
            let tip_y = 21.0 + (1.0 - travel) * (bay_h - 46.0);
            for bx in [32.0_f32, bay_w - 32.0] {
                blades = blades.segment(
                    [bx, bay_h - 21.0],
                    [bx, tip_y],
                    4.5,
                    LineCap::Round,
                    if energized { hex(0xFFD666) } else { hex(0xC08245) },
                );
            }
            bay = bay.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(blades),
            );
        }

        // Trip flag window inside recessed body
        let flag_bg = if cur == BreakerState::Trip {
            hex(0xFAAD14)
        } else {
            recessed_surface(theme)
        };
        let flag_fg = if cur == BreakerState::Trip {
            hex(0x261A00)
        } else {
            ensure_industrial_aa_contrast(theme.color_text_quaternary, flag_bg, theme.dark)
        };
        bay = bay.child(
            el().pin(Some(6.0), Some(slot_top + slot_h * 0.5 - 9.0), None, None)
                .w(24.0)
                .h(18.0)
                .radius(3.0)
                .fill(flag_bg)
                .border(1.0, if cur == BreakerState::Trip { hex(0xD46B08) } else { theme.color_border })
                .center()
                .child(
                    text("T")
                        .font(TextStyle::new(9.5, 800.0).lh(11.0))
                        .color(flag_fg),
                ),
        );

        // Side ON / TRIP / OFF position ticks
        for (lbl, y_pos, col_c) in [
            ("I", slot_top + 4.0, theme.success.base),
            ("O", slot_top + slot_h - 16.0, theme.color_text_secondary),
        ] {
            let tick_fg = ensure_industrial_aa_contrast(col_c, if theme.dark { hex(0x161D24) } else { hex(0xE8EEF3) }, theme.dark);
            bay = bay.child(
                el().pin(None, Some(y_pos), Some(8.0), None)
                    .w(14.0)
                    .h(12.0)
                    .center()
                    .child(text(lbl).font(TextStyle::new(9.5, 700.0).lh(11.0)).color(tick_fg)),
            );
        }

        // Recessed slot track + draggable handle
        let track_el = el()
            .pin(Some(36.0), Some(slot_top), None, None)
            .w(32.0)
            .h(slot_h)
            .radius(5.0)
            .fill(if theme.dark { hex(0x0B1015) } else { hex(0xBAC5D0) })
            .border(1.0, theme.color_border);
        bay = bay.child(
            self.parts
                .apply_part(CircuitBreakerPart::Track, track_el, theme),
        );

        let handle_col = match cur {
            BreakerState::On => hex(0xCF1322),
            BreakerState::Trip => hex(0xD48806),
            BreakerState::Off => hex(0x2B343D),
        };
        let mut handle = el()
            .key(format!("{}/handle", self.key))
            .role("slider")
            .label(format!(
                "{} {}",
                self.label.as_deref().unwrap_or(&self.key),
                state_lbl
            ))
            .pin(Some(24.0), Some(travel_y), None, None)
            .w(56.0)
            .h(handle_h)
            .radius(4.0)
            .linear_gradient(
                180.0,
                [
                    (0.0, Color::WHITE.alpha(0.20)),
                    (0.45, handle_col),
                    (1.0, handle_col),
                ],
            )
            .fill(handle_col)
            .border(1.0, Color::BLACK.alpha(0.35))
            .focusable(!blocked)
            .keyboard_focus_only()
            .cursor(if blocked {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeNs
            })
            .center()
            .child(
                el().w(30.0)
                    .h(2.5)
                    .radius(1.25)
                    .fill(Color::WHITE.alpha(0.75)),
            );

        if !blocked {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_chg = self.on_change.clone();
            let cb_trv = self.on_travel.clone();
            handle = handle.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_d
                        .get::<BreakerUiState>(&sc_d, &k_d)
                        .unwrap_or_default();
                    let live_st = if is_ctrl_state {
                        cur
                    } else {
                        cur_ui.state.unwrap_or(cur)
                    };
                    match d.phase {
                        Phase::Down => {
                            d.set_data_rect([live_st.travel(), live_st.code(), 0.0, 0.0]);
                            st_d.update(&sc_d, &k_d, BreakerUiState::default, |u| {
                                u.dragging = true;
                                u.travel = live_st.travel();
                                u.trip_hint = false;
                            });
                        }
                        Phase::Move => {
                            let [start_t, start_c, _, _] = d.data_rect();
                            let start_st = BreakerState::from_code(start_c);
                            let raw = start_t - d.dy / BREAKER_TRAVEL_PX;
                            let next_t = if start_st == BreakerState::Trip {
                                // Hard mechanical stop: cannot push TRIP straight up to ON.
                                raw.clamp(0.0, 0.54)
                            } else {
                                raw.clamp(0.0, 1.0)
                            };
                            let pushed_up_from_trip =
                                start_st == BreakerState::Trip && d.dy < -6.0;
                            st_d.update(&sc_d, &k_d, BreakerUiState::default, |u| {
                                u.dragging = true;
                                u.travel = next_t;
                                u.trip_hint = pushed_up_from_trip;
                            });
                            if let Some(f) = &cb_trv {
                                f(sa, next_t, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_t, start_c, _, _] = d.data_rect();
                            let start_st = BreakerState::from_code(start_c);
                            if d.cancelled() {
                                st_d.update(&sc_d, &k_d, BreakerUiState::default, |u| {
                                    u.dragging = false;
                                    u.travel = start_t;
                                    u.trip_hint = false;
                                    if !is_ctrl_state {
                                        u.state = Some(start_st);
                                    }
                                });
                                if let Some(f) = &cb_trv {
                                    f(sa, start_t, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let next_st = if is_click {
                                match start_st {
                                    BreakerState::Off => BreakerState::On,
                                    BreakerState::On => BreakerState::Off,
                                    BreakerState::Trip => BreakerState::Off,
                                }
                            } else {
                                let raw = start_t - d.dy / BREAKER_TRAVEL_PX;
                                match start_st {
                                    BreakerState::Trip => {
                                        if raw <= 0.22 {
                                            BreakerState::Off
                                        } else {
                                            BreakerState::Trip
                                        }
                                    }
                                    BreakerState::Off => {
                                        if raw >= 0.65 {
                                            BreakerState::On
                                        } else {
                                            BreakerState::Off
                                        }
                                    }
                                    BreakerState::On => {
                                        if raw <= 0.35 {
                                            BreakerState::Off
                                        } else {
                                            BreakerState::On
                                        }
                                    }
                                }
                            };
                            let final_t = next_st.travel();
                            let show_hint =
                                start_st == BreakerState::Trip && next_st == BreakerState::Trip;
                            st_d.update(&sc_d, &k_d, BreakerUiState::default, |u| {
                                u.dragging = false;
                                u.travel = final_t;
                                u.trip_hint = show_hint;
                                if !is_ctrl_state {
                                    u.state = Some(next_st);
                                }
                            });
                            if next_st != start_st
                                && let Some(f) = &cb_chg
                            {
                                f(sa.reborrow(), next_st, tx);
                            }
                            if let Some(f) = &cb_trv {
                                f(sa, final_t, tx);
                            }
                        }
                    }
                },
            ));

            let st_k = store.clone();
            let sc_k = scope.clone();
            let k_k = self.key.clone();
            let cb_kchg = self.on_change.clone();
            let cb_ktrv = self.on_travel.clone();
            handle = handle.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_st = if is_ctrl_state {
                    cur
                } else {
                    st_k.get::<BreakerUiState>(&sc_k, &k_k)
                        .and_then(|u| u.state)
                        .unwrap_or(cur)
                };
                let (next_st, hint) = if live_st == BreakerState::Trip && ev.key == Key::Up {
                    (BreakerState::Trip, true)
                } else if live_st == BreakerState::Trip
                    && (ev.key == Key::Down || is_activate_key(&ev.key))
                {
                    (BreakerState::Off, false)
                } else if live_st == BreakerState::Off
                    && (ev.key == Key::Up || is_activate_key(&ev.key))
                {
                    (BreakerState::On, false)
                } else if live_st == BreakerState::On
                    && (ev.key == Key::Down || is_activate_key(&ev.key))
                {
                    (BreakerState::Off, false)
                } else {
                    return false;
                };
                let final_t = next_st.travel();
                st_k.update(&sc_k, &k_k, BreakerUiState::default, |u| {
                    u.travel = final_t;
                    u.trip_hint = hint;
                    if !is_ctrl_state {
                        u.state = Some(next_st);
                    }
                });
                if next_st != live_st
                    && let Some(f) = &cb_kchg
                {
                    f(sa.reborrow(), next_st, tx);
                }
                if let Some(f) = &cb_ktrv {
                    f(sa, final_t, tx);
                }
                true
            }));
        }
        bay = bay.child(
            self.parts
                .apply_part(CircuitBreakerPart::Handle, handle, theme),
        );

        // LOTO padlock visual clasp mounted over the breaker slot when locked.
        if loto {
            let loto_el = el()
                .pin(Some(28.0), Some(42.0), None, None)
                .w(48.0)
                .h(52.0)
                .radius(6.0)
                .fill(hex(0xCF1322).alpha(0.92))
                .border(1.5, hex(0xFFCCC7))
                .center()
                .inert()
                .child(
                    col().items_center().gap(2.0).child(
                        AntIcon::new(&core_icons::LOCK)
                            .size(18.0)
                            .color(Color::WHITE)
                            .build(cx),
                    )
                    .child(
                        text("LOTO")
                            .font(TextStyle::new(9.0, 800.0).lh(10.0))
                            .color(Color::WHITE),
                    ),
                );
            bay = bay.child(
                self.parts
                    .apply_part(CircuitBreakerPart::Loto, loto_el, theme),
            );
        }

        let status_bg = alpha_over(state_accent.alpha(0.16), bg);
        let status_fg = ensure_industrial_aa_contrast(state_accent, status_bg, theme.dark);
        let status_chip = el()
            .key(format!("{}/status", self.key))
            .px(8.0)
            .h(20.0)
            .radius(10.0)
            .fill(status_bg)
            .center()
            .child(
                text(format!("{state_lbl} · {}A", self.rated_amps))
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(status_fg),
            );
        let status_chip = self
            .parts
            .apply_part(CircuitBreakerPart::Status, status_chip, theme);

        let mut action_row = row().gap(6.0).center_y().flex_wrap().justify_center();
        if self.show_loto_toggle {
            let st_l = store.clone();
            let sc_l = scope.clone();
            let k_l = self.key.clone();
            let cb_l = self.on_loto_change.clone();
            let loto_lbl = if loto {
                loc.breaker_loto_locked.clone()
            } else {
                loc.breaker_loto_unlocked.clone()
            };
            let loto_bg = if loto {
                alpha_over(theme.error.base.alpha(0.20), bg)
            } else {
                recessed_surface(theme)
            };
            action_row = action_row.child(
                el().key(format!("{}/loto-btn", self.key))
                    .role("button")
                    .label(loto_lbl.clone())
                    .px(7.0)
                    .h(22.0)
                    .radius(theme.border_radius_sm)
                    .fill(loto_bg)
                    .border(1.0, if loto { theme.error.base } else { theme.color_border })
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let next = !loto;
                        if !is_ctrl_loto {
                            st_l.update(&sc_l, &k_l, BreakerUiState::default, |u| {
                                u.loto = Some(next);
                            });
                        }
                        if let Some(f) = &cb_l {
                            f(sa, next, tx);
                        }
                    }))
                    .child(
                        text(loto_lbl)
                            .font(TextStyle::new(10.0, 600.0).lh(12.0))
                            .color(if loto {
                                ensure_industrial_aa_contrast(theme.error.base, loto_bg, theme.dark)
                            } else {
                                theme.color_text_secondary
                            }),
                    ),
            );
        }
        if self.show_trip_test && cur == BreakerState::On && !blocked {
            let st_t = store;
            let sc_t = scope;
            let k_t = self.key.clone();
            let cb_t = self.on_change;
            let cb_tt = self.on_travel;
            action_row = action_row.child(
                el().key(format!("{}/trip-btn", self.key))
                    .role("button")
                    .label(loc.breaker_fault_trip.clone())
                    .px(7.0)
                    .h(22.0)
                    .radius(theme.border_radius_sm)
                    .fill(alpha_over(theme.warning.base.alpha(0.18), bg))
                    .border(1.0, theme.warning.base)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |mut sa, tx| {
                        st_t.update(&sc_t, &k_t, BreakerUiState::default, |u| {
                            if !is_ctrl_state {
                                u.state = Some(BreakerState::Trip);
                            }
                            u.travel = 0.5;
                            u.trip_hint = true;
                        });
                        if let Some(f) = &cb_t {
                            f(sa.reborrow(), BreakerState::Trip, tx);
                        }
                        if let Some(f) = &cb_tt {
                            f(sa, 0.5, tx);
                        }
                    }))
                    .child(
                        text(loc.breaker_fault_trip.clone())
                            .font(TextStyle::new(10.0, 600.0).lh(12.0))
                            .color(theme.color_text),
                    ),
            );
        }

        let mut root = col()
            .key(self.key.clone())
            .padding(12.0)
            .gap(8.0)
            .items_center()
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(
                1.0,
                if cur == BreakerState::Trip {
                    theme.warning.base
                } else if loto {
                    theme.error.base
                } else {
                    theme.color_border_secondary
                },
            )
            .opacity(if self.disabled { 0.55 } else { 1.0 });
        if let Some(lbl) = self.label {
            root = root.child(
                text(lbl)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        root = root.child(bay).child(status_chip);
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
                        text(format!("{:.0}%", travel * 100.0))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(tele_fg),
                    ),
            );
        }
        if cur == BreakerState::Trip && ui.trip_hint {
            let hint_fg = ensure_industrial_aa_contrast(theme.warning.base, bg, theme.dark);
            root = root.child(
                text(loc.breaker_trip_hint.clone())
                    .key(format!("{}/trip-hint", self.key))
                    .font(TextStyle::new(10.0, 600.0).lh(13.0))
                    .color(hint_fg),
            );
        }
        root = root.child(action_row.key(format!("{}/actions", self.key)));

        self.parts.apply_root(root, theme)
    }
}

/// Companion constructor rendering an exposed twin-blade copper knife switch.
pub struct KnifeSwitch;

impl KnifeSwitch {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>) -> CircuitBreaker {
        CircuitBreaker::new(key).knife_style(true)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ToggleSwitch (2-position / 3-position metal bat lever: -35° / 0° / +35°)
// ─────────────────────────────────────────────────────────────────────────────

/// Detent count for [`ToggleSwitch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleMode {
    TwoPosition,
    #[default]
    ThreePosition,
}

/// Mechanical position of [`ToggleSwitch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TogglePosition {
    /// Bottom throw (`-35°`, e.g. `OFF` or `HAND`).
    Down,
    /// Neutral center (`0°`, only in [`ToggleMode::ThreePosition`]).
    #[default]
    Center,
    /// Top throw (`+35°`, e.g. `ON` or `AUTO`).
    Up,
}

impl TogglePosition {
    pub const fn angle_deg(self) -> f32 {
        match self {
            Self::Down => -35.0,
            Self::Center => 0.0,
            Self::Up => 35.0,
        }
    }

    const fn code(self) -> f32 {
        match self {
            Self::Down => 0.0,
            Self::Center => 1.0,
            Self::Up => 2.0,
        }
    }

    fn from_code(c: f32) -> Self {
        if c >= 1.5 {
            Self::Up
        } else if c >= 0.5 {
            Self::Center
        } else {
            Self::Down
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ToggleUiState {
    pos: Option<TogglePosition>,
    angle_deg: f32,
    dragging: bool,
}

/// Semantic sub-parts exposed by [`ToggleSwitch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToggleSwitchPart {
    Root,
    Lever,
    Nameplate,
    Status,
}

pub type ToggleChangeFn = Rc<dyn Fn(StateAccess<'_>, TogglePosition, &mut Tx)>;

/// Brushed-metal bat lever toggle switch supporting continuous drag across `-35° / 0° / +35°`
/// with crisp mechanical detent snapping, Escape rollback, and keyboard stepping.
pub struct ToggleSwitch {
    key: String,
    mode: ToggleMode,
    position: Option<TogglePosition>,
    default_position: TogglePosition,
    labels: Option<[String; 3]>,
    label: Option<String>,
    disabled: bool,
    show_telemetry: bool,
    on_change: Option<ToggleChangeFn>,
    on_travel: Option<TravelChangeFn>,
    parts: PartModifiers<ToggleSwitchPart>,
}

impl ToggleSwitch {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            mode: ToggleMode::ThreePosition,
            position: None,
            default_position: TogglePosition::Center,
            labels: None,
            label: None,
            disabled: false,
            show_telemetry: false,
            on_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn mode(mut self, mode: ToggleMode) -> Self {
        self.mode = mode;
        if mode == ToggleMode::TwoPosition && self.default_position == TogglePosition::Center {
            self.default_position = TogglePosition::Down;
        }
        self
    }

    pub fn position(mut self, pos: TogglePosition) -> Self {
        self.position = Some(pos);
        self
    }

    pub fn default_position(mut self, pos: TogglePosition) -> Self {
        self.default_position = pos;
        self
    }

    pub fn position_labels(
        mut self,
        down: impl Into<String>,
        center: impl Into<String>,
        up: impl Into<String>,
    ) -> Self {
        self.labels = Some([down.into(), center.into(), up.into()]);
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
        f: impl Fn(&mut S, TogglePosition, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, p, tx| f(sa.downcast::<S>(), p, tx)));
        self
    }

    pub fn on_travel<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_travel = Some(Rc::new(move |sa, deg, tx| f(sa.downcast::<S>(), deg, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ToggleSwitchPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<ToggleUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.position.is_some();
        let raw_cur = self
            .position
            .unwrap_or_else(|| ui.pos.unwrap_or(self.default_position));
        let cur = if self.mode == ToggleMode::TwoPosition && raw_cur == TogglePosition::Center {
            TogglePosition::Down
        } else {
            raw_cur
        };
        let angle_deg = if ui.dragging {
            ui.angle_deg.clamp(-35.0, 35.0)
        } else {
            cur.angle_deg()
        };
        let bg = panel_surface(theme);
        let [lbl_down, lbl_center, lbl_up] = self.labels.unwrap_or_else(|| match self.mode {
            ToggleMode::TwoPosition => [loc.toggle_off.clone(), String::new(), loc.toggle_on.clone()],
            ToggleMode::ThreePosition => [
                loc.toggle_hand.clone(),
                loc.toggle_off.clone(),
                loc.toggle_auto.clone(),
            ],
        });
        let cur_lbl = match cur {
            TogglePosition::Down => lbl_down.as_str(),
            TogglePosition::Center => lbl_center.as_str(),
            TogglePosition::Up => lbl_up.as_str(),
        };

        // Brushed-metal bat lever housing drawn with vector bevel highlights.
        let housing_w = 108.0_f32;
        let housing_h = 112.0_f32;
        let cx_pt = housing_w * 0.5;
        let cy_pt = housing_h * 0.5;
        let mut lever_shape = Shape::with_capacity(8).view_box(housing_w, housing_h);

        // Engraved plate detent notches
        for a in [-35.0_f32, 0.0, 35.0] {
            if self.mode == ToggleMode::TwoPosition && a.abs() < 1.0 {
                continue;
            }
            let r_in = 22.0;
            let r_out = 28.0;
            let y_off = -(a / 35.0) * 26.0;
            lever_shape = lever_shape.segment(
                [cx_pt - r_out, cy_pt + y_off],
                [cx_pt - r_in, cy_pt + y_off],
                1.5,
                LineCap::Round,
                theme.color_text_tertiary,
            );
            lever_shape = lever_shape.segment(
                [cx_pt + r_in, cy_pt + y_off],
                [cx_pt + r_out, cy_pt + y_off],
                1.5,
                LineCap::Round,
                theme.color_text_tertiary,
            );
        }

        // Hexagonal bushing nut around pivot
        let mut hex_pts = Vec::with_capacity(6);
        for i in 0..6 {
            let a = (i as f32 * 60.0 + 30.0).to_radians();
            hex_pts.push([cx_pt + a.cos() * 16.0, cy_pt + a.sin() * 16.0]);
        }
        lever_shape = lever_shape.fill(hex_pts, if theme.dark { hex(0x525F6C) } else { hex(0x9BA7B4) });

        // Continuous foreshortened bat lever extending vertically per `angle_deg` (`+35°` up, `-35°` down).
        let tilt_frac = angle_deg / 35.0;
        let tip_y = cy_pt - tilt_frac * 26.0;
        let tip_r = 7.5 + tilt_frac.abs() * 1.5;
        let shadow_y = cy_pt - tilt_frac * 23.0 + 4.0;
        lever_shape = lever_shape.segment(
            [cx_pt + 2.0, cy_pt + 3.0],
            [cx_pt + 2.0, shadow_y],
            9.0,
            LineCap::Round,
            Color::BLACK.alpha(0.28),
        );
        lever_shape = lever_shape.segment(
            [cx_pt, cy_pt],
            [cx_pt, tip_y],
            10.0,
            LineCap::Round,
            if theme.dark { hex(0x8C9AA8) } else { hex(0x7B8794) },
        );
        lever_shape = lever_shape.segment(
            [cx_pt - 1.8, cy_pt],
            [cx_pt - 1.8, tip_y],
            3.2,
            LineCap::Round,
            hex(0xE8EEF5),
        );
        let tip_col = if cur == TogglePosition::Up {
            theme.success.base
        } else if cur == TogglePosition::Down {
            hex(0xC0CBD6)
        } else {
            theme.primary.base
        };
        let _ = tip_r;

        let mode = self.mode;
        let mut lever = el()
            .key(format!("{}/lever", self.key))
            .role("slider")
            .label(format!(
                "{} {}",
                self.label.as_deref().unwrap_or(&self.key),
                cur_lbl
            ))
            .w(housing_w)
            .h(housing_h)
            .radius(8.0)
            .fill(if theme.dark { hex(0x192028) } else { hex(0xEDF2F7) })
            .border(1.5, theme.color_border)
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeNs
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .child(
                el().pin(Some(cx_pt - 10.0), Some(cy_pt - 10.0), None, None)
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(hex(0x1F2730))
                    .inert(),
            )
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(lever_shape),
            )
            .child(
                el().pin(Some(cx_pt - 7.0), Some(tip_y - 7.0), None, None)
                    .size(14.0, 14.0)
                    .radius(7.0)
                    .fill(hex(0xD9E2EC))
                    .center()
                    .inert()
                    .child(
                        el().size(9.0, 9.0)
                            .radius(4.5)
                            .fill(tip_col),
                    ),
            );

        // Engraved position labels positioned clearly outside the lever ball arc.
        let plate_bg = if theme.dark { hex(0x192028) } else { hex(0xEDF2F7) };
        if !lbl_up.is_empty() {
            let active = cur == TogglePosition::Up;
            let fg = if active {
                ensure_industrial_aa_contrast(theme.primary.base, plate_bg, theme.dark)
            } else {
                ensure_industrial_aa_contrast(theme.color_text_tertiary, plate_bg, theme.dark)
            };
            lever = lever.child(
                el().pin(Some(0.0), Some(5.0), Some(0.0), None)
                    .h(12.0)
                    .center()
                    .inert()
                    .child(
                        text(lbl_up.clone())
                            .font(TextStyle::new(9.5, if active { 700.0 } else { 500.0 }).lh(11.0))
                            .color(fg),
                    ),
            );
        }
        if mode == ToggleMode::ThreePosition && !lbl_center.is_empty() {
            let active = cur == TogglePosition::Center;
            let fg = if active {
                ensure_industrial_aa_contrast(theme.primary.base, plate_bg, theme.dark)
            } else {
                ensure_industrial_aa_contrast(theme.color_text_tertiary, plate_bg, theme.dark)
            };
            lever = lever.child(
                el().pin(None, Some(cy_pt - 6.0), Some(3.0), None)
                    .h(12.0)
                    .center()
                    .inert()
                    .child(
                        text(lbl_center.clone())
                            .font(TextStyle::new(8.5, if active { 700.0 } else { 500.0 }).lh(10.0))
                            .color(fg),
                    ),
            );
        }
        if !lbl_down.is_empty() {
            let active = cur == TogglePosition::Down;
            let fg = if active {
                ensure_industrial_aa_contrast(theme.primary.base, plate_bg, theme.dark)
            } else {
                ensure_industrial_aa_contrast(theme.color_text_tertiary, plate_bg, theme.dark)
            };
            lever = lever.child(
                el().pin(Some(0.0), Some(housing_h - 17.0), Some(0.0), None)
                    .h(12.0)
                    .center()
                    .inert()
                    .child(
                        text(lbl_down.clone())
                            .font(TextStyle::new(9.5, if active { 700.0 } else { 500.0 }).lh(11.0))
                            .color(fg),
                    ),
            );
        }

        if !self.disabled {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_c = self.on_change.clone();
            let cb_t = self.on_travel.clone();
            lever = lever.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_d
                        .get::<ToggleUiState>(&sc_d, &k_d)
                        .unwrap_or_default();
                    let live_pos = if is_ctrl {
                        cur
                    } else {
                        cur_ui.pos.unwrap_or(cur)
                    };
                    match d.phase {
                        Phase::Down => {
                            d.set_data_rect([live_pos.angle_deg(), live_pos.code(), 0.0, 0.0]);
                            st_d.update(&sc_d, &k_d, ToggleUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = live_pos.angle_deg();
                            });
                        }
                        Phase::Move => {
                            let [start_ang, _, _, _] = d.data_rect();
                            let next_ang = (start_ang - d.dy * 0.95).clamp(-35.0, 35.0);
                            st_d.update(&sc_d, &k_d, ToggleUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = next_ang;
                            });
                            if let Some(f) = &cb_t {
                                f(sa, next_ang, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_ang, start_c, _, _] = d.data_rect();
                            let start_p = TogglePosition::from_code(start_c);
                            if d.cancelled() {
                                st_d.update(&sc_d, &k_d, ToggleUiState::default, |u| {
                                    u.dragging = false;
                                    u.angle_deg = start_ang;
                                    if !is_ctrl {
                                        u.pos = Some(start_p);
                                    }
                                });
                                if let Some(f) = &cb_t {
                                    f(sa, start_ang, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let next_p = if is_click {
                                match (mode, start_p) {
                                    (ToggleMode::TwoPosition, TogglePosition::Down) => {
                                        TogglePosition::Up
                                    }
                                    (ToggleMode::TwoPosition, _) => TogglePosition::Down,
                                    (ToggleMode::ThreePosition, TogglePosition::Down) => {
                                        TogglePosition::Center
                                    }
                                    (ToggleMode::ThreePosition, TogglePosition::Center) => {
                                        TogglePosition::Up
                                    }
                                    (ToggleMode::ThreePosition, TogglePosition::Up) => {
                                        TogglePosition::Down
                                    }
                                }
                            } else {
                                let final_ang = (start_ang - d.dy * 0.95).clamp(-35.0, 35.0);
                                match mode {
                                    ToggleMode::TwoPosition => {
                                        if final_ang >= 0.0 {
                                            TogglePosition::Up
                                        } else {
                                            TogglePosition::Down
                                        }
                                    }
                                    ToggleMode::ThreePosition => {
                                        if final_ang >= 17.5 {
                                            TogglePosition::Up
                                        } else if final_ang <= -17.5 {
                                            TogglePosition::Down
                                        } else {
                                            TogglePosition::Center
                                        }
                                    }
                                }
                            };
                            let final_ang = next_p.angle_deg();
                            st_d.update(&sc_d, &k_d, ToggleUiState::default, |u| {
                                u.dragging = false;
                                u.angle_deg = final_ang;
                                if !is_ctrl {
                                    u.pos = Some(next_p);
                                }
                            });
                            if next_p != start_p
                                && let Some(f) = &cb_c
                            {
                                f(sa.reborrow(), next_p, tx);
                            }
                            if let Some(f) = &cb_t {
                                f(sa, final_ang, tx);
                            }
                        }
                    }
                },
            ));

            let st_k = store;
            let sc_k = scope;
            let k_k = self.key.clone();
            let cb_kc = self.on_change;
            let cb_kt = self.on_travel;
            lever = lever.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_p = if is_ctrl {
                    cur
                } else {
                    st_k.get::<ToggleUiState>(&sc_k, &k_k)
                        .and_then(|u| u.pos)
                        .unwrap_or(cur)
                };
                let next_p = if is_activate_key(&ev.key) {
                    match (mode, live_p) {
                        (ToggleMode::TwoPosition, TogglePosition::Down) => TogglePosition::Up,
                        (ToggleMode::TwoPosition, _) => TogglePosition::Down,
                        (ToggleMode::ThreePosition, TogglePosition::Down) => TogglePosition::Center,
                        (ToggleMode::ThreePosition, TogglePosition::Center) => TogglePosition::Up,
                        (ToggleMode::ThreePosition, TogglePosition::Up) => TogglePosition::Down,
                    }
                } else {
                    match (mode, live_p, &ev.key) {
                        (ToggleMode::TwoPosition, _, Key::Up) => TogglePosition::Up,
                        (ToggleMode::TwoPosition, _, Key::Down) => TogglePosition::Down,
                        (ToggleMode::ThreePosition, TogglePosition::Down, Key::Up) => {
                            TogglePosition::Center
                        }
                        (ToggleMode::ThreePosition, _, Key::Up) => TogglePosition::Up,
                        (ToggleMode::ThreePosition, TogglePosition::Up, Key::Down) => {
                            TogglePosition::Center
                        }
                        (ToggleMode::ThreePosition, _, Key::Down) => TogglePosition::Down,
                        _ => return false,
                    }
                };
                let ang = next_p.angle_deg();
                st_k.update(&sc_k, &k_k, ToggleUiState::default, |u| {
                    u.angle_deg = ang;
                    if !is_ctrl {
                        u.pos = Some(next_p);
                    }
                });
                if next_p != live_p
                    && let Some(f) = &cb_kc
                {
                    f(sa.reborrow(), next_p, tx);
                }
                if let Some(f) = &cb_kt {
                    f(sa, ang, tx);
                }
                true
            }));
        }

        let status_c = match cur {
            TogglePosition::Up => theme.success.base,
            TogglePosition::Center => theme.primary.base,
            TogglePosition::Down => theme.color_text_tertiary,
        };
        let status_bg = alpha_over(status_c.alpha(0.16), bg);
        let status_fg = ensure_industrial_aa_contrast(status_c, status_bg, theme.dark);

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
                self.parts.apply_part(
                    ToggleSwitchPart::Nameplate,
                    text(lbl)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                    theme,
                ),
            );
        }
        root = root
            .child(self.parts.apply_part(ToggleSwitchPart::Lever, lever, theme))
            .child(
                self.parts.apply_part(
                    ToggleSwitchPart::Status,
                    el().px(8.0)
                        .h(20.0)
                        .radius(10.0)
                        .fill(status_bg)
                        .center()
                        .child(
                            text(cur_lbl)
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
                        text(format!("{angle_deg:+.0}°"))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(tele_fg),
                    ),
            );
        }
        self.parts.apply_root(root, theme)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// SelectorSwitch (Multi-position rotary cam selector)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default)]
struct SelectorUiState {
    selected: Option<usize>,
    angle_deg: f32,
    dragging: bool,
}

/// Semantic sub-parts exposed by [`SelectorSwitch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectorSwitchPart {
    Root,
    Dial,
    Cam,
    Status,
}

pub type SelectorChangeFn = Rc<dyn Fn(StateAccess<'_>, usize, &mut Tx)>;

fn selector_angle_span(count: usize) -> f32 {
    if count <= 2 {
        90.0
    } else if count <= 4 {
        120.0
    } else {
        210.0
    }
}

fn selector_detent_angle(idx: usize, count: usize) -> f32 {
    if count <= 1 {
        return 0.0;
    }
    let span = selector_angle_span(count);
    let t = idx as f32 / (count - 1) as f32;
    -span * 0.5 + t * span
}

fn nearest_detent_index(angle_deg: f32, count: usize) -> usize {
    let mut best = 0;
    let mut best_d = f32::MAX;
    for i in 0..count {
        let d = (angle_deg - selector_detent_angle(i, count)).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Industrial multi-position rotary cam selector switch (default `OFF / MAN / AUTO / TEST`).
/// Drag continuously around the dial center to sweep across detents, click any detent badge, or
/// use Left/Right/Space keys.
pub struct SelectorSwitch {
    key: String,
    positions: Vec<String>,
    selected: Option<usize>,
    default_selected: usize,
    size: f32,
    label: Option<String>,
    disabled: bool,
    show_telemetry: bool,
    on_change: Option<SelectorChangeFn>,
    on_travel: Option<TravelChangeFn>,
    parts: PartModifiers<SelectorSwitchPart>,
}

impl SelectorSwitch {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            positions: Vec::new(),
            selected: None,
            default_selected: 0,
            size: 128.0,
            label: None,
            disabled: false,
            show_telemetry: false,
            on_change: None,
            on_travel: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn positions(mut self, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.positions = items.into_iter().map(Into::into).collect();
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

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(92.0, 200.0);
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

    pub fn on_travel<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_travel = Some(Rc::new(move |sa, a, tx| f(sa.downcast::<S>(), a, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SelectorSwitchPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let labels: Vec<String> = if self.positions.is_empty() {
            vec![
                loc.selector_off.clone(),
                loc.selector_man.clone(),
                loc.selector_auto.clone(),
                loc.selector_test.clone(),
            ]
        } else {
            self.positions
        };
        let n = labels.len().max(2);
        let ui = store
            .get::<SelectorUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.selected.is_some();
        let cur = self
            .selected
            .unwrap_or_else(|| ui.selected.unwrap_or(self.default_selected))
            .min(n - 1);
        let span = selector_angle_span(n);
        let half_span = span * 0.5;
        let angle_deg = if ui.dragging {
            ui.angle_deg.clamp(-half_span, half_span)
        } else {
            selector_detent_angle(cur, n)
        };
        let bg = panel_surface(theme);
        let sz = self.size;
        let cx_pt = sz * 0.5;
        let cy_pt = sz * 0.52;

        // Outer sweep indicator arc using prewarmed 4x RGSS WGSL shader with CPU fallback.
        let frac = ((angle_deg + half_span) / span.max(1.0)).clamp(0.0, 1.0);
        let arc = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz - 12.0,
                stroke_width: 4.5,
                start_rad: (-90.0 - half_span).to_radians(),
                sweep_rad: span.to_radians(),
                frac,
                success_frac: None,
                cap: ArcCap::Round,
                steps: None,
                trail_color: if theme.dark {
                    Color::WHITE.alpha(0.14)
                } else {
                    Color::BLACK.alpha(0.10)
                },
                active_color: theme.primary.base,
                success_color: theme.primary.base,
                gradient_stops: None,
            },
        );

        // Detent tick marks + cam bar shape
        let mut cam_shape = Shape::with_capacity(n + 6).view_box(sz, sz);
        let r_tick = sz * 0.36;
        for i in 0..n {
            let a = (selector_detent_angle(i, n) - 90.0).to_radians();
            let (sa, ca) = a.sin_cos();
            cam_shape = cam_shape.segment(
                [cx_pt + ca * (r_tick - 5.0), cy_pt + sa * (r_tick - 5.0)],
                [cx_pt + ca * (r_tick + 2.0), cy_pt + sa * (r_tick + 2.0)],
                if i == cur { 2.5 } else { 1.4 },
                LineCap::Round,
                if i == cur {
                    theme.primary.base
                } else {
                    theme.color_text_tertiary
                },
            );
        }

        // Machined cam rotary pointer wing bar
        let ptr_rad = (angle_deg - 90.0).to_radians();
        let (psa, pca) = ptr_rad.sin_cos();
        let (nx, ny) = (-psa, pca);
        let tip_r = sz * 0.30;
        let tail_r = sz * 0.16;
        let bar_hw = 6.5_f32;
        cam_shape = cam_shape.fill(
            vec![
                [cx_pt + pca * tip_r + nx * (bar_hw * 0.72), cy_pt + psa * tip_r + ny * (bar_hw * 0.72)],
                [cx_pt + pca * tip_r - nx * (bar_hw * 0.72), cy_pt + psa * tip_r - ny * (bar_hw * 0.72)],
                [cx_pt - pca * tail_r - nx * bar_hw, cy_pt - psa * tail_r - ny * bar_hw],
                [cx_pt - pca * tail_r + nx * bar_hw, cy_pt - psa * tail_r + ny * bar_hw],
            ],
            if theme.dark { hex(0x2B3642) } else { hex(0x26313D) },
        );
        // White high-contrast directional notch pointing at selected detent
        cam_shape = cam_shape.segment(
            [cx_pt + pca * 6.0, cy_pt + psa * 6.0],
            [cx_pt + pca * (tip_r - 3.0), cy_pt + psa * (tip_r - 3.0)],
            2.6,
            LineCap::Round,
            Color::WHITE.alpha(0.92),
        );

        let mut dial = el()
            .key(format!("{}/cam", self.key))
            .role("slider")
            .label(format!(
                "{} {}",
                self.label.as_deref().unwrap_or(&self.key),
                labels[cur]
            ))
            .size(sz, sz)
            .radius(sz * 0.5)
            .fill(recessed_surface(theme))
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Grab
            })
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .child(arc.pin(Some(6.0), Some(6.0), None, None))
            .child(
                el().pin(Some(cx_pt - sz * 0.28), Some(cy_pt - sz * 0.28), None, None)
                    .size(sz * 0.56, sz * 0.56)
                    .radius(sz * 0.28)
                    .fill(if theme.dark { hex(0x36414C) } else { hex(0xCFD7E0) })
                    .center()
                    .inert()
                    .child(
                        el().size(sz * 0.48, sz * 0.48)
                            .radius(sz * 0.24)
                            .fill(if theme.dark { hex(0x1D252E) } else { hex(0xF5F7FA) }),
                    ),
            )
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(cam_shape),
            );

        if !self.disabled {
            let st_d = store.clone();
            let sc_d = scope.clone();
            let k_d = self.key.clone();
            let cb_c = self.on_change.clone();
            let cb_t = self.on_travel.clone();
            dial = dial.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let cur_ui = st_d
                        .get::<SelectorUiState>(&sc_d, &k_d)
                        .unwrap_or_default();
                    let live_idx = if is_ctrl {
                        cur
                    } else {
                        cur_ui.selected.unwrap_or(cur).min(n - 1)
                    };
                    match d.phase {
                        Phase::Down => {
                            let start_a = selector_detent_angle(live_idx, n);
                            let dx = d.x - d.w * 0.5;
                            let dy = d.y - d.h * 0.52;
                            let r = (dx * dx + dy * dy).sqrt();
                            d.set_data_rect([start_a, live_idx as f32, r, 0.0]);
                            st_d.update(&sc_d, &k_d, SelectorUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = start_a;
                            });
                        }
                        Phase::Move => {
                            let [start_a, _, start_r, _] = d.data_rect();
                            let next_a = pointer_angle_or_drag(d, start_a, start_r, half_span);
                            st_d.update(&sc_d, &k_d, SelectorUiState::default, |u| {
                                u.dragging = true;
                                u.angle_deg = next_a;
                            });
                            if let Some(f) = &cb_t {
                                f(sa, next_a, tx);
                            }
                        }
                        Phase::Up => {
                            let [start_a, start_i_f, start_r, _] = d.data_rect();
                            let start_i = (start_i_f.round() as usize).min(n - 1);
                            if d.cancelled() {
                                st_d.update(&sc_d, &k_d, SelectorUiState::default, |u| {
                                    u.dragging = false;
                                    u.angle_deg = start_a;
                                    if !is_ctrl {
                                        u.selected = Some(start_i);
                                    }
                                });
                                if let Some(f) = &cb_t {
                                    f(sa, start_a, tx);
                                }
                                return;
                            }
                            let is_click = d.dx.abs() < 4.0 && d.dy.abs() < 4.0;
                            let next_i = if is_click {
                                (start_i + 1) % n
                            } else {
                                let final_a = pointer_angle_or_drag(d, start_a, start_r, half_span);
                                nearest_detent_index(final_a, n)
                            };
                            let final_a = selector_detent_angle(next_i, n);
                            st_d.update(&sc_d, &k_d, SelectorUiState::default, |u| {
                                u.dragging = false;
                                u.angle_deg = final_a;
                                if !is_ctrl {
                                    u.selected = Some(next_i);
                                }
                            });
                            if next_i != start_i
                                && let Some(f) = &cb_c
                            {
                                f(sa.reborrow(), next_i, tx);
                            }
                            if let Some(f) = &cb_t {
                                f(sa, final_a, tx);
                            }
                        }
                    }
                },
            ));

            let st_k = store.clone();
            let sc_k = scope.clone();
            let k_k = self.key.clone();
            let cb_kc = self.on_change.clone();
            let cb_kt = self.on_travel.clone();
            dial = dial.on_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                let live_i = if is_ctrl {
                    cur
                } else {
                    st_k.get::<SelectorUiState>(&sc_k, &k_k)
                        .and_then(|u| u.selected)
                        .unwrap_or(cur)
                        .min(n - 1)
                };
                let next_i = if matches!(ev.key, Key::Right | Key::Up) {
                    (live_i + 1).min(n - 1)
                } else if matches!(ev.key, Key::Left | Key::Down) {
                    live_i.saturating_sub(1)
                } else if is_activate_key(&ev.key) {
                    (live_i + 1) % n
                } else {
                    return false;
                };
                let a = selector_detent_angle(next_i, n);
                st_k.update(&sc_k, &k_k, SelectorUiState::default, |u| {
                    u.angle_deg = a;
                    if !is_ctrl {
                        u.selected = Some(next_i);
                    }
                });
                if next_i != live_i
                    && let Some(f) = &cb_kc
                {
                    f(sa.reborrow(), next_i, tx);
                }
                if let Some(f) = &cb_kt {
                    f(sa, a, tx);
                }
                true
            }));
        }

        // Selectable detent pill buttons below dial
        let mut pills = row().gap(4.0).flex_wrap().justify_center();
        for (i, pos_lbl) in labels.iter().enumerate() {
            let active = i == cur;
            let p_bg = if active {
                alpha_over(theme.primary.base.alpha(0.18), bg)
            } else {
                recessed_surface(theme)
            };
            let p_fg = if active {
                ensure_industrial_aa_contrast(theme.primary.base, p_bg, theme.dark)
            } else {
                ensure_industrial_aa_contrast(theme.color_text_secondary, p_bg, theme.dark)
            };
            let mut btn = el()
                .key(format!("{}/pos-{i}", self.key))
                .role("button")
                .label(pos_lbl.clone())
                .px(6.0)
                .h(20.0)
                .radius(4.0)
                .fill(p_bg)
                .border(
                    1.0,
                    if active {
                        theme.primary.base
                    } else {
                        theme.color_border_secondary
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
                    text(pos_lbl.clone())
                        .font(TextStyle::new(10.0, if active { 700.0 } else { 500.0 }).lh(12.0))
                        .color(p_fg),
                );
            if !self.disabled {
                let st_p = store.clone();
                let sc_p = scope.clone();
                let k_p = self.key.clone();
                let cb_pc = self.on_change.clone();
                let cb_pt = self.on_travel.clone();
                btn = btn.on_press(TxHandler::from_erased(move |mut sa, tx| {
                    let a = selector_detent_angle(i, n);
                    st_p.update(&sc_p, &k_p, SelectorUiState::default, |u| {
                        u.angle_deg = a;
                        if !is_ctrl {
                            u.selected = Some(i);
                        }
                    });
                    if let Some(f) = &cb_pc {
                        f(sa.reborrow(), i, tx);
                    }
                    if let Some(f) = &cb_pt {
                        f(sa, a, tx);
                    }
                }));
            }
            pills = pills.child(btn);
        }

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
            .child(self.parts.apply_part(SelectorSwitchPart::Dial, dial, theme))
            .child(self.parts.apply_part(SelectorSwitchPart::Status, pills, theme));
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
                        text(format!("{angle_deg:+.0}°"))
                            .font(theme.font_tabular(10.0).lh(12.0))
                            .color(tele_fg),
                    ),
            );
        }
        self.parts.apply_root(root, theme)
    }
}

fn pointer_angle_or_drag(d: &Drag, start_a: f32, start_r: f32, half_span: f32) -> f32 {
    if start_r < 12.0 || d.dy.abs() < 2.0 && d.dx.abs() > 4.0 {
        return (start_a + d.dx * 1.4).clamp(-half_span, half_span);
    }
    let dx = d.x - d.w * 0.5;
    let dy = d.y - d.h * 0.52;
    let mut from_top = dy.atan2(dx).to_degrees() + 90.0;
    while from_top > 180.0 {
        from_top -= 360.0;
    }
    while from_top < -180.0 {
        from_top += 360.0;
    }
    from_top.clamp(-half_span, half_span)
}
