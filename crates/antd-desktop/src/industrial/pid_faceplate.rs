//! ISA-101 PID control loop faceplate ([`PIDFaceplate`]) displaying synchronized `PV / SP / MV`
//! bars, `AUTO / MAN / CAS` mode switching, draggable `SP` and `MV` faders, editable `Kp / Ki / Kd`
//! tuning gains, and an opt-in closed-loop step simulator (strictly `0 FPS` when paused).

use std::rc::Rc;
use std::time::Duration;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, StateAccess, TextStyle, Tx,
    TxHandler, col, el, row, text,
};

use super::{ensure_industrial_aa_contrast, format_eng_value, panel_surface, recessed_surface};
use crate::locale::DesktopLocale;

/// Operating mode of an ISA-101 PID loop controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PidMode {
    #[default]
    Auto,
    Manual,
    Cascade,
}

/// Complete dynamic state of a PID control loop.
#[derive(Clone, Debug, PartialEq)]
pub struct PidState {
    pub pv: f64,
    pub sp: f64,
    pub mv: f64,
    pub mode: PidMode,
    pub kp: f64,
    pub ki: f64,
    pub kd: f64,
    pub integral: f64,
    pub prev_error: f64,
    pub running: bool,
}

impl Default for PidState {
    fn default() -> Self {
        Self::new(62.0, 75.0, 52.0)
    }
}

impl PidState {
    pub fn new(pv: f64, sp: f64, mv: f64) -> Self {
        Self {
            pv,
            sp,
            mv,
            mode: PidMode::Auto,
            kp: 1.4,
            ki: 0.35,
            kd: 0.08,
            integral: 0.0,
            prev_error: sp - pv,
            running: false, // Strictly 0 FPS paused by default!
        }
    }

    /// Advances the PID controller + first-order plant process model by `dt_s` seconds.
    pub fn step(&mut self, dt_s: f64, min: f64, max: f64) {
        let dt = dt_s.clamp(0.01, 2.0);
        let span = (max - min).max(1e-6);
        match self.mode {
            PidMode::Auto | PidMode::Cascade => {
                let err = self.sp - self.pv;
                self.integral = (self.integral + err * dt).clamp(-50.0, 50.0);
                let deriv = (err - self.prev_error) / dt;
                self.mv = (self.kp * err + self.ki * self.integral + self.kd * deriv)
                    .clamp(0.0, 100.0);
                self.prev_error = err;
            }
            PidMode::Manual => {
                // Bumpless tracking while operator commands MV directly.
                let err = self.sp - self.pv;
                if self.ki.abs() > 1e-6 {
                    self.integral = ((self.mv - self.kp * err) / self.ki).clamp(-50.0, 50.0);
                }
                self.prev_error = err;
            }
        }
        let target_pv = min + (self.mv / 100.0) * span;
        let alpha = (dt / 2.2).clamp(0.0, 1.0);
        self.pv += (target_pv - self.pv) * alpha;
        self.pv = self.pv.clamp(min, max);
    }
}

#[derive(Clone, Debug, Default)]
struct PidUiEntry {
    state: Option<PidState>,
    min: f64,
    max: f64,
    last_tick: Option<f64>,
}

#[derive(Clone, Debug, Default)]
struct PidActiveRegistry {
    entries: Vec<(String, String)>,
}

const PID_REGISTRY_SCOPE: &str = "__pid_active__";
const PID_REGISTRY_KEY: &str = "__registry__";

fn register_pid_running(store: &WidgetStore, scope: &str, key: &str, running: bool) {
    store.update(
        PID_REGISTRY_SCOPE,
        PID_REGISTRY_KEY,
        PidActiveRegistry::default,
        |reg| {
            let exists = reg.entries.iter().any(|(s, k)| s == scope && k == key);
            if running && !exists {
                reg.entries.push((scope.to_owned(), key.to_owned()));
            } else if !running && exists {
                reg.entries.retain(|(s, k)| !(s == scope && k == key));
            }
        },
    );
}

/// Semantic sub-parts exposed by [`PIDFaceplate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PIDFaceplatePart {
    Root,
    Header,
    Bars,
    Modes,
    Tuning,
}

pub type PidChangeFn = Rc<dyn Fn(StateAccess<'_>, PidState, &mut Tx)>;

/// ISA-101 PID control loop faceplate with synchronized `PV / SP / MV` vertical bargraphs,
/// `AUTO / MAN / CAS` mode buttons, draggable `SP` / `MV` faders, `Kp / Ki / Kd` tuning steppers,
/// and opt-in closed-loop simulation (`0 FPS` when paused).
pub struct PIDFaceplate {
    key: String,
    tag: String,
    label: Option<String>,
    unit: String,
    min: f64,
    max: f64,
    state: Option<PidState>,
    default_state: PidState,
    on_change: Option<PidChangeFn>,
    parts: PartModifiers<PIDFaceplatePart>,
}

impl PIDFaceplate {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            tag: "TIC-101".into(),
            label: None,
            unit: "°C".into(),
            min: 0.0,
            max: 150.0,
            state: None,
            default_state: PidState::default(),
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = tag.into();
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

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = min.max(max).max(self.min + 1.0);
        self
    }

    pub fn state(mut self, state: PidState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn default_state(mut self, state: PidState) -> Self {
        self.default_state = state;
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, PidState, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, st, tx| f(sa.downcast::<S>(), st, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PIDFaceplatePart>) -> Self {
        self.parts = parts;
        self
    }

    /// Advances all uncontrolled running `PIDFaceplate` instances stored in `store`.
    /// Returns `false` with zero wakes when no faceplate is running (strict `0 FPS` idle).
    pub fn tick(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
        let active = store
            .get::<PidActiveRegistry>(PID_REGISTRY_SCOPE, PID_REGISTRY_KEY)
            .map(|r| r.entries)
            .unwrap_or_default();
        if active.is_empty() {
            return false;
        }
        let mut any_running = false;
        let mut changed = false;
        let mut stale = Vec::new();
        for (sc, k) in active {
            let Some(mut entry) = store.get::<PidUiEntry>(&sc, &k) else {
                stale.push((sc, k));
                continue;
            };
            let Some(st) = entry.state.as_mut() else {
                stale.push((sc, k));
                continue;
            };
            if !st.running {
                stale.push((sc, k));
                continue;
            }
            any_running = true;
            let dt = entry.last_tick.map_or(0.12, |prev| (now - prev).max(0.0));
            if entry.last_tick.is_none() || dt >= 0.11 {
                st.step(if entry.last_tick.is_none() { 0.12 } else { dt }, entry.min, entry.max);
                entry.last_tick = Some(now);
                store.update(&sc, &k, PidUiEntry::default, |u| {
                    *u = entry;
                });
                changed = true;
            }
        }
        for (sc, k) in stale {
            register_pid_running(store, &sc, &k, false);
        }
        if any_running {
            tx.wake_after(Duration::from_millis(120));
        }
        changed
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().industrial;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let bg = panel_surface(theme);
        let rec = recessed_surface(theme);

        let is_ctrl = self.state.is_some();
        let ui = store
            .get::<PidUiEntry>(&scope, &self.key)
            .unwrap_or_default();
        let cur = self
            .state
            .unwrap_or_else(|| ui.state.clone().unwrap_or_else(|| self.default_state.clone()));
        let min = self.min;
        let max = self.max;
        let span = (max - min).max(1e-6);

        if !is_ctrl {
            if ui.state.is_none() || (ui.min - min).abs() > 1e-6 || (ui.max - max).abs() > 1e-6 {
                let seed = cur.clone();
                store.update(&scope, &self.key, PidUiEntry::default, |u| {
                    if u.state.is_none() {
                        u.state = Some(seed);
                    }
                    u.min = min;
                    u.max = max;
                });
            }
            register_pid_running(&store, &scope, &self.key, cur.running);
        }

        let commit = |st_c: WidgetStore,
                      sc_c: String,
                      k_c: String,
                      cb: Option<PidChangeFn>,
                      updater: Rc<dyn Fn(&mut PidState)>| {
            let cur_snap = cur.clone();
            let reg_snap = !is_ctrl;
            move |sa: StateAccess<'_>, tx: &mut Tx| {
                let mut next = if is_ctrl {
                    cur_snap.clone()
                } else {
                    st_c.get::<PidUiEntry>(&sc_c, &k_c)
                        .and_then(|e| e.state)
                        .unwrap_or_else(|| cur_snap.clone())
                };
                updater(&mut next);
                if reg_snap {
                    let next_run = next.running;
                    st_c.update(&sc_c, &k_c, PidUiEntry::default, |e| {
                        e.state = Some(next.clone());
                        e.min = min;
                        e.max = max;
                        if !next_run {
                            e.last_tick = None;
                        }
                    });
                    register_pid_running(&st_c, &sc_c, &k_c, next_run);
                }
                if next.running {
                    tx.wake_after(Duration::from_millis(120));
                }
                if let Some(f) = &cb {
                    f(sa, next, tx);
                }
            }
        };

        // Header: Tag + Title + SIM/PAUSED chip
        let run_accent = if cur.running {
            theme.success.base
        } else {
            theme.color_text_tertiary
        };
        let run_bg = alpha_over(run_accent.alpha(0.16), bg);
        let run_fg = ensure_industrial_aa_contrast(run_accent, run_bg, theme.dark);
        let header = row()
            .w_full()
            .justify_between()
            .center_y()
            .gap(8.0)
            .child(
                col()
                    .gap(1.0)
                    .min_w(0.0)
                    .child(
                        text(self.tag.clone())
                            .font(theme.font_tabular(11.0).lh(13.0))
                            .color(ensure_industrial_aa_contrast(theme.primary.base, bg, theme.dark)),
                    )
                    .child(
                        text(self.label.clone().unwrap_or_else(|| self.tag.clone()))
                            .font(theme.font_strong())
                            .color(theme.color_text)
                            .truncate(),
                    ),
            )
            .child(
                el().px(7.0)
                    .h(19.0)
                    .radius(9.5)
                    .fill(run_bg)
                    .center()
                    .child(
                        text(if cur.running {
                            loc.pid_running.clone()
                        } else {
                            loc.pid_paused.clone()
                        })
                        .font(TextStyle::new(9.5, 700.0).lh(11.0))
                        .color(run_fg),
                    ),
            );
        let header = self
            .parts
            .apply_part(PIDFaceplatePart::Header, header, theme);

        // Bars: PV (read-only), SP (draggable), MV (draggable in Manual)
        let pv_frac = ((cur.pv - min) / span).clamp(0.0, 1.0) as f32;
        let sp_frac = ((cur.sp - min) / span).clamp(0.0, 1.0) as f32;
        let mv_frac = (cur.mv / 100.0).clamp(0.0, 1.0) as f32;
        let bar_h = 128.0_f32;
        let bar_w = 40.0_f32;

        let make_readonly_bar = |lbl: &str, frac: f32, val_txt: String, col_c: Color| {
            let fg = ensure_industrial_aa_contrast(col_c, bg, theme.dark);
            col()
                .items_center()
                .gap(4.0)
                .child(
                    text(lbl.to_owned())
                        .font(TextStyle::new(10.0, 700.0).lh(12.0))
                        .color(fg),
                )
                .child(
                    el().w(bar_w)
                        .h(bar_h)
                        .radius(5.0)
                        .fill(rec)
                        .border(1.0, theme.color_border)
                        .clip_rounded(5.0)
                        .child(
                            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                                .h((bar_h * frac).max(2.0))
                                .fill(col_c),
                        ),
                )
                .child(
                    text(val_txt)
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(theme.color_text),
                )
        };

        let make_drag_bar = |sub_key: &str,
                             lbl: &str,
                             frac: f32,
                             val_txt: String,
                             col_c: Color,
                             enabled: bool,
                             is_sp: bool| {
            let fg = ensure_industrial_aa_contrast(col_c, bg, theme.dark);
            let mut track = el()
                .key(format!("{}/{sub_key}", self.key))
                .role("slider")
                .label(format!("{} {lbl}", self.tag))
                .w(bar_w)
                .h(bar_h)
                .radius(5.0)
                .fill(rec)
                .border(1.0, if enabled { col_c } else { theme.color_border })
                .clip_rounded(5.0)
                .cursor(if enabled {
                    Cursor::ResizeNs
                } else {
                    Cursor::NotAllowed
                })
                .focusable(enabled)
                .keyboard_focus_only()
                .child(
                    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                        .h((bar_h * frac).max(2.0))
                        .fill(col_c.alpha(if enabled { 0.92 } else { 0.45 }))
                        .inert(),
                )
                .child(
                    el().pin(Some(0.0), Some((bar_h * (1.0 - frac) - 2.0).clamp(0.0, bar_h - 4.0)), Some(0.0), None)
                        .h(4.0)
                        .fill(Color::WHITE.alpha(0.9))
                        .inert(),
                );
            if enabled {
                let st_d = store.clone();
                let sc_d = scope.clone();
                let k_d = self.key.clone();
                let cb_d = self.on_change.clone();
                let base_cur = cur.clone();
                track = track.on_drag_handler(DragHandler::from_erased(
                    move |sa, d: &mut Drag, tx: &mut Tx| {
                        let start_val = if d.phase == Phase::Down {
                            let s = if is_ctrl {
                                base_cur.clone()
                            } else {
                                st_d.get::<PidUiEntry>(&sc_d, &k_d)
                                    .and_then(|e| e.state)
                                    .unwrap_or_else(|| base_cur.clone())
                            };
                            let v = if is_sp { s.sp } else { s.mv };
                            d.set_data_rect([v as f32, 0.0, 0.0, 0.0]);
                            v
                        } else {
                            f64::from(d.data_rect()[0])
                        };
                        let next_v = if d.phase == Phase::Up && d.cancelled() {
                            start_val
                        } else {
                            let t = (1.0 - d.y / bar_h).clamp(0.0, 1.0);
                            if is_sp {
                                min + f64::from(t) * span
                            } else {
                                f64::from(t) * 100.0
                            }
                        };
                        let mut next = if is_ctrl {
                            base_cur.clone()
                        } else {
                            st_d.get::<PidUiEntry>(&sc_d, &k_d)
                                .and_then(|e| e.state)
                                .unwrap_or_else(|| base_cur.clone())
                        };
                        if is_sp {
                            next.sp = next_v;
                        } else {
                            next.mv = next_v;
                        }
                        if !is_ctrl {
                            st_d.update(&sc_d, &k_d, PidUiEntry::default, |e| {
                                e.state = Some(next.clone());
                                e.min = min;
                                e.max = max;
                            });
                        }
                        if let Some(f) = &cb_d {
                            f(sa, next, tx);
                        }
                    },
                ));

                let st_k = store.clone();
                let sc_k = scope.clone();
                let k_k = self.key.clone();
                let cb_k = self.on_change.clone();
                let base_k = cur.clone();
                track = track.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                    let delta = match ev.key {
                        Key::Up | Key::Right => 2.0,
                        Key::Down | Key::Left => -2.0,
                        _ => return false,
                    };
                    let mut next = if is_ctrl {
                        base_k.clone()
                    } else {
                        st_k.get::<PidUiEntry>(&sc_k, &k_k)
                            .and_then(|e| e.state)
                            .unwrap_or_else(|| base_k.clone())
                    };
                    if is_sp {
                        next.sp = (next.sp + delta).clamp(min, max);
                    } else {
                        next.mv = (next.mv + delta).clamp(0.0, 100.0);
                    }
                    if !is_ctrl {
                        st_k.update(&sc_k, &k_k, PidUiEntry::default, |e| {
                            e.state = Some(next.clone());
                            e.min = min;
                            e.max = max;
                        });
                    }
                    if let Some(f) = &cb_k {
                        f(sa, next, tx);
                    }
                    true
                }));
            }
            col()
                .items_center()
                .gap(4.0)
                .child(
                    text(lbl.to_owned())
                        .font(TextStyle::new(10.0, 700.0).lh(12.0))
                        .color(fg),
                )
                .child(track)
                .child(
                    text(val_txt)
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(theme.color_text),
                )
        };

        let bars = row()
            .w_full()
            .justify_between()
            .gap(10.0)
            .child(make_readonly_bar(
                "PV",
                pv_frac,
                format!("{} {}", format_eng_value(cur.pv, 1), self.unit),
                theme.success.base,
            ))
            .child(make_drag_bar(
                "sp-track",
                "SP",
                sp_frac,
                format!("{} {}", format_eng_value(cur.sp, 1), self.unit),
                theme.primary.base,
                cur.mode != PidMode::Cascade,
                true,
            ))
            .child(make_drag_bar(
                "mv-track",
                "MV",
                mv_frac,
                format!("{}%", format_eng_value(cur.mv, 0)),
                hex(0xFA8C16),
                cur.mode == PidMode::Manual,
                false,
            ));
        let bars = self.parts.apply_part(PIDFaceplatePart::Bars, bars, theme);

        // Mode switcher: AUTO / MAN / CAS
        let mut mode_row = row().w_full().gap(4.0);
        for (m, m_key, m_lbl) in [
            (PidMode::Auto, "mode-auto", loc.pid_mode_auto.as_str()),
            (PidMode::Manual, "mode-man", loc.pid_mode_man.as_str()),
            (PidMode::Cascade, "mode-cas", loc.pid_mode_cas.as_str()),
        ] {
            let active = cur.mode == m;
            let m_bg = if active {
                alpha_over(theme.primary.base.alpha(0.20), bg)
            } else {
                rec
            };
            let m_fg = if active {
                ensure_industrial_aa_contrast(theme.primary.base, m_bg, theme.dark)
            } else {
                theme.color_text_secondary
            };
            let cb_m = commit(
                store.clone(),
                scope.clone(),
                self.key.clone(),
                self.on_change.clone(),
                Rc::new(move |st| st.mode = m),
            );
            mode_row = mode_row.child(
                el().key(format!("{}/{m_key}", self.key))
                    .role("button")
                    .label(m_lbl.to_owned())
                    .grow(1.0)
                    .h(24.0)
                    .radius(4.0)
                    .fill(m_bg)
                    .border(
                        1.0,
                        if active {
                            theme.primary.base
                        } else {
                            theme.color_border_secondary
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(cb_m))
                    .child(
                        text(m_lbl.to_owned())
                            .font(TextStyle::new(10.0, if active { 700.0 } else { 500.0 }).lh(12.0))
                            .color(m_fg),
                    ),
            );
        }
        let mode_row = self
            .parts
            .apply_part(PIDFaceplatePart::Modes, mode_row, theme);

        // Compact Kp / Ki / Kd gain steppers
        let make_gain = |id: &str, name: &str, val: f64, step_v: f64| {
            let id_d = id.to_owned();
            let id_i = id.to_owned();
            let dec_cb = commit(
                store.clone(),
                scope.clone(),
                self.key.clone(),
                self.on_change.clone(),
                Rc::new(move |st| match id_d.as_str() {
                    "kp" => st.kp = (st.kp - step_v).max(0.0),
                    "ki" => st.ki = (st.ki - step_v).max(0.0),
                    _ => st.kd = (st.kd - step_v).max(0.0),
                }),
            );
            let inc_cb = commit(
                store.clone(),
                scope.clone(),
                self.key.clone(),
                self.on_change.clone(),
                Rc::new(move |st| match id_i.as_str() {
                    "kp" => st.kp = (st.kp + step_v).min(20.0),
                    "ki" => st.ki = (st.ki + step_v).min(10.0),
                    _ => st.kd = (st.kd + step_v).min(5.0),
                }),
            );
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(4.0)
                .child(
                    text(name.to_owned())
                        .font(TextStyle::new(10.0, 600.0).lh(12.0))
                        .color(theme.color_text_secondary),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            el().key(format!("{}/{id}-dec", self.key))
                                .role("button")
                                .label(format!("{name} -"))
                                .size(18.0, 18.0)
                                .radius(3.0)
                                .fill(rec)
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .center()
                                .on_press(TxHandler::from_erased(dec_cb))
                                .child(text("−").font(TextStyle::new(11.0, 600.0).lh(11.0)).color(theme.color_text)),
                        )
                        .child(
                            text(format!("{val:.2}"))
                                .w(38.0)
                                .font(theme.font_tabular(10.5).lh(13.0))
                                .color(theme.color_text),
                        )
                        .child(
                            el().key(format!("{}/{id}-inc", self.key))
                                .role("button")
                                .label(format!("{name} +"))
                                .size(18.0, 18.0)
                                .radius(3.0)
                                .fill(rec)
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .center()
                                .on_press(TxHandler::from_erased(inc_cb))
                                .child(text("+").font(TextStyle::new(11.0, 600.0).lh(11.0)).color(theme.color_text)),
                        ),
                )
        };
        let tuning = col()
            .w_full()
            .gap(4.0)
            .pt(6.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
            .child(make_gain("kp", "Kp", cur.kp, 0.1))
            .child(make_gain("ki", "Ki", cur.ki, 0.05))
            .child(make_gain("kd", "Kd", cur.kd, 0.02));
        let tuning = self
            .parts
            .apply_part(PIDFaceplatePart::Tuning, tuning, theme);

        // Explicit simulation transport (strict 0 FPS paused by default)
        let toggle_cb = commit(
            store.clone(),
            scope.clone(),
            self.key.clone(),
            self.on_change.clone(),
            Rc::new(|st| st.running = !st.running),
        );
        let step_cb = commit(
            store.clone(),
            scope.clone(),
            self.key.clone(),
            self.on_change.clone(),
            Rc::new(move |st| st.step(0.35, min, max)),
        );
        let reset_seed = self.default_state.clone();
        let reset_cb = commit(
            store,
            scope,
            self.key.clone(),
            self.on_change,
            Rc::new(move |st| *st = reset_seed.clone()),
        );

        let sim_btn_lbl = if cur.running {
            loc.pid_sim_pause.clone()
        } else {
            loc.pid_sim_start.clone()
        };
        let sim_btn_bg = if cur.running {
            alpha_over(theme.warning.base.alpha(0.20), bg)
        } else {
            alpha_over(theme.primary.base.alpha(0.16), bg)
        };
        let sim_row = row()
            .w_full()
            .gap(4.0)
            .child(
                el().key(format!("{}/sim-toggle", self.key))
                    .role("button")
                    .label(sim_btn_lbl.clone())
                    .grow(1.0)
                    .h(24.0)
                    .radius(4.0)
                    .fill(sim_btn_bg)
                    .border(
                        1.0,
                        if cur.running {
                            theme.warning.base
                        } else {
                            theme.primary.base
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(toggle_cb))
                    .child(
                        text(sim_btn_lbl)
                            .font(TextStyle::new(10.0, 600.0).lh(12.0))
                            .color(theme.color_text),
                    ),
            )
            .child(
                el().key(format!("{}/sim-step", self.key))
                    .role("button")
                    .label(loc.pid_sim_step.clone())
                    .px(7.0)
                    .h(24.0)
                    .radius(4.0)
                    .fill(rec)
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(step_cb))
                    .child(
                        text(loc.pid_sim_step.clone())
                            .font(TextStyle::new(10.0, 500.0).lh(12.0))
                            .color(theme.color_text),
                    ),
            )
            .child(
                el().key(format!("{}/sim-reset", self.key))
                    .role("button")
                    .label(loc.pid_sim_reset.clone())
                    .px(7.0)
                    .h(24.0)
                    .radius(4.0)
                    .fill(rec)
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(reset_cb))
                    .child(
                        text(loc.pid_sim_reset.clone())
                            .font(TextStyle::new(10.0, 500.0).lh(12.0))
                            .color(theme.color_text),
                    ),
            );

        let root = col()
            .key(self.key)
            .w(224.0)
            .padding(12.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(bars)
            .child(mode_row)
            .child(tuning)
            .child(sim_row);

        self.parts.apply_root(root, theme)
    }
}
