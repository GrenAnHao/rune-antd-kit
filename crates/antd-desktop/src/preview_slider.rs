//! Hover-tracking preview slider (`PreviewSlider`) that continuously resolves `PreviewPosition`
//! under pointer hover and anchors a custom preview popup without mutating the committed slider value.

use std::rc::Rc;

use rune::{
    Anim, BoolHandler, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, PointerEvent,
    PointerHandler, StateAccess, Tx, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{
    ConcentricRing, DragOutcome, DragSession, PartModifiers, PopupFrame,
};
use antd_tokens::theme::AntTheme;
use antd_tokens::types::Placement;

use crate::locale::DesktopLocale;

/// Semantic sub-parts exposed by [`PreviewSlider`] for [`PartModifiers<PreviewSliderPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewSliderPart {
    Root,
    Track,
    Fill,
    Thumb,
    HoverIndicator,
    PreviewPopup,
}

pub type PreviewValueChangeFn = Rc<dyn Fn(StateAccess<'_>, f64, &mut Tx)>;
pub type PreviewHoverChangeFn = Rc<dyn Fn(StateAccess<'_>, Option<f64>, &mut Tx)>;
pub type PreviewSlotFn = Rc<dyn Fn(f64, &UiCtx) -> El>;

#[derive(Clone, Copy, Debug, Default)]
struct PreviewHoverState {
    active: bool,
    dragging: bool,
    preview_value: f64,
    norm: f32,
}

fn value_store_key(key: &str) -> String {
    format!("{key}::value")
}

fn hover_store_key(key: &str) -> String {
    format!("{key}::hover")
}

fn snap_to_step(raw: f64, min: f64, max: f64, step: f64) -> f64 {
    let clamped = if raw.is_finite() { raw.clamp(min, max) } else { min };
    if step > 0.0 && step.is_finite() {
        let steps = ((clamped - min) / step).round();
        (min + steps * step).clamp(min, max)
    } else {
        clamped
    }
}

fn format_preview_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Interactive slider supporting live hover preview popups prior to pointer commit.
#[derive(Clone)]
pub struct PreviewSlider {
    key: String,
    min: f64,
    max: f64,
    step: f64,
    value: Option<f64>,
    default_value: f64,
    width: Option<f32>,
    preview_placement: Placement,
    disabled: bool,
    preview_slot: Option<PreviewSlotFn>,
    on_change: Option<PreviewValueChangeFn>,
    on_preview_change: Option<PreviewHoverChangeFn>,
    parts: PartModifiers<PreviewSliderPart>,
}

impl PreviewSlider {
    /// Creates a [`PreviewSlider`] scoped by `key` with default range `0.0..=100.0`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value: None,
            default_value: 0.0,
            width: None,
            preview_placement: Placement::Top,
            disabled: false,
            preview_slot: None,
            on_change: None,
            on_preview_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        let lo = if min.is_finite() { min } else { 0.0 };
        let hi = if max.is_finite() { max } else { lo + 100.0 };
        self.min = lo.min(hi);
        self.max = lo.max(hi).max(self.min + 1e-6);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = if step.is_finite() && step >= 0.0 { step } else { 1.0 };
        self
    }

    pub fn value(mut self, value: f64) -> Self { self.value = Some(value); self }
    pub fn default_value(mut self, value: f64) -> Self { self.default_value = value; self }
    pub fn width(mut self, width: f32) -> Self { self.width = Some(width.max(48.0)); self }
    pub fn preview_placement(mut self, placement: Placement) -> Self { self.preview_placement = placement; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }

    pub fn preview_slot(mut self, f: impl Fn(f64, &UiCtx) -> El + 'static) -> Self {
        self.preview_slot = Some(Rc::new(f));
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f64, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |sa, v, tx| {
            if let Some(s) = sa.cast::<S>() { f(s, v, tx); }
        }));
        self
    }

    pub fn on_preview_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<f64>, &mut Tx) + 'static,
    ) -> Self {
        self.on_preview_change = Some(Rc::new(move |sa, v, tx| {
            if let Some(s) = sa.cast::<S>() { f(s, v, tx); }
        }));
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }

    pub fn map_part(
        mut self,
        part: PreviewSliderPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<PreviewSliderPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Reads the latest active hover preview value from [`WidgetStore`].
    pub fn preview_position(cx: &UiCtx, key: &str) -> Option<f64> {
        cx.store()
            .get::<PreviewHoverState>(cx.scope(), &hover_store_key(key))
            .filter(|h| h.active)
            .map(|h| h.preview_value)
    }

    /// Builds the [`PreviewSlider`] UI element under `&UiCtx`.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let dl = cx.locale_ext::<DesktopLocale>();
        let cl = &dl.compare_slider;
        let scope = cx.scope().to_owned();
        let store = cx.store().clone();
        let controlled = self.value.is_some();

        let committed_raw = store.resolve_state(
            &scope,
            &value_store_key(&self.key),
            self.value.as_ref(),
            || self.default_value,
        );
        let committed = snap_to_step(committed_raw, self.min, self.max, self.step);
        let span = (self.max - self.min).max(1e-6);
        let norm_committed = ((committed - self.min) / span).clamp(0.0, 1.0) as f32;

        let hover = store
            .get::<PreviewHoverState>(&scope, &hover_store_key(&self.key))
            .unwrap_or_default();

        let fill_el = el()
            .key(format!("{}/fill", self.key))
            .grow(norm_committed)
            .flex_basis(0.0)
            .min_w(0.0)
            .h(4.0)
            .radius(2.0)
            .fill(if self.disabled { theme.color_text_disabled } else { theme.primary.base })
            .frame_motion(Anim::INSTANT);
        let fill_el = self.parts.apply_part(PreviewSliderPart::Fill, fill_el, theme);

        let rail = row()
            .key(format!("{}/rail", self.key))
            .w_full()
            .h(4.0)
            .radius(2.0)
            .fill(theme.color_fill_secondary)
            .inert()
            .child(fill_el)
            .child(
                el().grow((1.0 - norm_committed).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h(4.0),
            );

        let thumb_ring = ConcentricRing::new(
            14.0,
            2.0,
            if self.disabled { theme.color_text_disabled } else { theme.primary.base },
            theme.color_bg_elevated,
        )
        .key(format!("{}/thumb-ring", self.key))
        .build();
        let thumb_raw = el()
            .key(format!("{}/thumb", self.key))
            .size(14.0, 14.0)
            .center()
            .inert()
            .frame_motion(Anim::INSTANT)
            .child(thumb_ring);
        let thumb_el = self
            .parts
            .apply_part(PreviewSliderPart::Thumb, thumb_raw, theme)
            .pin(Some(-7.0), Some(5.0), None, None);
        let thumb_layer = row()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(el().grow(norm_committed).flex_basis(0.0).min_w(0.0).h_full())
            .child(el().w(0.0).h_full().frame_motion(Anim::INSTANT).child(thumb_el))
            .child(
                el().grow((1.0 - norm_committed).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full(),
            );

        let anchor_key = format!("{}/hover-anchor", self.key);
        let mut track = el()
            .key(format!("{}/track", self.key))
            .role("slider")
            .label(cl.preview_aria.clone())
            .h(24.0)
            .center_y()
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .cursor(if self.disabled { Cursor::NotAllowed } else { Cursor::Pointer })
            .child(rail);

        if hover.active && !self.disabled {
            let ind = el()
                .key(format!("{}/hover-ind", self.key))
                .w(2.0)
                .h(12.0)
                .radius(1.0)
                .fill(theme.primary.hover)
                .inert()
                .frame_motion(Anim::INSTANT);
            let ind = self
                .parts
                .apply_part(PreviewSliderPart::HoverIndicator, ind, theme)
                .pin(Some(-1.0), Some(6.0), None, None);
            let anchor_pin = el()
                .key(anchor_key.clone())
                .pin(Some(-1.0), Some(0.0), None, Some(0.0))
                .w(2.0)
                .inert()
                .frame_motion(Anim::INSTANT);
            let hover_layer = row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(el().grow(hover.norm).flex_basis(0.0).min_w(0.0).h_full())
                .child(
                    el().w(0.0)
                        .h_full()
                        .frame_motion(Anim::INSTANT)
                        .child(anchor_pin)
                        .child(ind),
                )
                .child(
                    el().grow((1.0 - hover.norm).max(0.0))
                        .flex_basis(0.0)
                        .min_w(0.0)
                        .h_full(),
                );
            track = track.child(hover_layer);
        }
        track = track.child(thumb_layer);

        if !self.disabled {
            let (min_v, max_v, step_v) = (self.min, self.max, self.step);
            let (st_m, sc_m, hk_m, op_m) = (
                store.clone(),
                scope.clone(),
                hover_store_key(&self.key),
                self.on_preview_change.clone(),
            );
            track = track.on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let inside_bounds = ev.w > 0.0
                        && ev.h > 0.0
                        && ev.x >= 0.0
                        && ev.x <= ev.w
                        && ev.y >= 0.0
                        && ev.y <= ev.h;
                    let prev = st_m.get::<PreviewHoverState>(&sc_m, &hk_m).unwrap_or_default();
                    if !inside_bounds && !prev.dragging {
                        if prev.active {
                            st_m.update(&sc_m, &hk_m, PreviewHoverState::default, |h| {
                                h.active = false;
                            });
                            if let Some(f) = &op_m {
                                f(sa, None, tx);
                            }
                        } else {
                            tx.live_only();
                        }
                        return;
                    }
                    let w = ev.w.max(1.0);
                    let norm = (ev.x / w).clamp(0.0, 1.0);
                    let raw = min_v + f64::from(norm) * (max_v - min_v);
                    let p_val = snap_to_step(raw, min_v, max_v, step_v);
                    let p_norm = ((p_val - min_v) / (max_v - min_v).max(1e-6)).clamp(0.0, 1.0) as f32;
                    let changed = !prev.active
                        || (prev.preview_value - p_val).abs() > 1e-6
                        || (prev.norm - p_norm).abs() > 1e-4;
                    if changed {
                        st_m.update(&sc_m, &hk_m, PreviewHoverState::default, |h| {
                            h.active = true;
                            h.preview_value = p_val;
                            h.norm = p_norm;
                        });
                        tx.instant();
                        if (!prev.active || (prev.preview_value - p_val).abs() > 1e-6)
                            && let Some(f) = &op_m
                        {
                            f(sa, Some(p_val), tx);
                        }
                    } else {
                        tx.live_only();
                    }
                },
            ));

            let (st_h, sc_h, hk_h, op_h) = (
                store.clone(),
                scope.clone(),
                hover_store_key(&self.key),
                self.on_preview_change.clone(),
            );
            track = track.on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let prev = st_h.get::<PreviewHoverState>(&sc_h, &hk_h).unwrap_or_default();
                    if prev.active && !prev.dragging {
                        st_h.update(&sc_h, &hk_h, PreviewHoverState::default, |h| h.active = false);
                        if let Some(f) = &op_h {
                            f(sa, None, tx);
                        }
                    } else {
                        tx.live_only();
                    }
                } else {
                    tx.live_only();
                }
            }));

            let session = DragSession::horizontal().range(self.min as f32, self.max as f32);
            let (st_d, sc_d, vk_d, hk_d, cb_d, op_d, ctrl_v, def_v) = (
                store.clone(),
                scope.clone(),
                value_store_key(&self.key),
                hover_store_key(&self.key),
                self.on_change.clone(),
                self.on_preview_change.clone(),
                self.value,
                self.default_value,
            );
            track = track.on_drag_handler(DragHandler::from_erased(
                move |mut sa, d: &mut Drag, tx: &mut Tx| {
                    let start_v = if d.phase == Phase::Down {
                        ctrl_v.unwrap_or_else(|| st_d.get::<f64>(&sc_d, &vk_d).unwrap_or(def_v)) as f32
                    } else {
                        d.data
                    };
                    let inside_on_event = d.w > 0.0
                        && d.h > 0.0
                        && d.x >= 0.0
                        && d.x <= d.w
                        && d.y >= 0.0
                        && d.y <= d.h;
                    match session.step_absolute(d, start_v) {
                        DragOutcome::Start(v) | DragOutcome::Move(v) => {
                            let snapped = snap_to_step(f64::from(v), min_v, max_v, step_v);
                            let p_norm = ((snapped - min_v) / (max_v - min_v).max(1e-6))
                                .clamp(0.0, 1.0) as f32;
                            let prev_h = st_d.get::<PreviewHoverState>(&sc_d, &hk_d).unwrap_or_default();
                            st_d.set(
                                &sc_d,
                                &hk_d,
                                PreviewHoverState {
                                    active: true,
                                    dragging: true,
                                    preview_value: snapped,
                                    norm: p_norm,
                                },
                            );
                            if !controlled {
                                st_d.set(&sc_d, &vk_d, snapped);
                            }
                            tx.instant();
                            if (!prev_h.active || (prev_h.preview_value - snapped).abs() > 1e-6)
                                && let Some(op) = &op_d
                            {
                                op(sa.reborrow(), Some(snapped), tx);
                            }
                            if let Some(f) = &cb_d {
                                f(sa, snapped, tx);
                            }
                        }
                        DragOutcome::Commit(v) => {
                            let snapped = snap_to_step(f64::from(v), min_v, max_v, step_v);
                            let p_norm = ((snapped - min_v) / (max_v - min_v).max(1e-6))
                                .clamp(0.0, 1.0) as f32;
                            let prev_h = st_d.get::<PreviewHoverState>(&sc_d, &hk_d).unwrap_or_default();
                            st_d.set(
                                &sc_d,
                                &hk_d,
                                PreviewHoverState {
                                    active: inside_on_event,
                                    dragging: false,
                                    preview_value: snapped,
                                    norm: p_norm,
                                },
                            );
                            if !controlled {
                                st_d.set(&sc_d, &vk_d, snapped);
                            }
                            tx.instant();
                            if !inside_on_event {
                                if prev_h.active
                                    && let Some(op) = &op_d
                                {
                                    op(sa.reborrow(), None, tx);
                                }
                            } else if (!prev_h.active || (prev_h.preview_value - snapped).abs() > 1e-6)
                                && let Some(op) = &op_d
                            {
                                op(sa.reborrow(), Some(snapped), tx);
                            }
                            if let Some(f) = &cb_d {
                                f(sa, snapped, tx);
                            }
                        }
                        DragOutcome::Cancelled(saved) => {
                            let snapped = snap_to_step(f64::from(saved), min_v, max_v, step_v);
                            let prev_h = st_d.get::<PreviewHoverState>(&sc_d, &hk_d).unwrap_or_default();
                            if inside_on_event {
                                let ptr_norm = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
                                let ptr_val = snap_to_step(
                                    min_v + f64::from(ptr_norm) * (max_v - min_v),
                                    min_v,
                                    max_v,
                                    step_v,
                                );
                                let p_norm = ((ptr_val - min_v) / (max_v - min_v).max(1e-6))
                                    .clamp(0.0, 1.0) as f32;
                                st_d.set(
                                    &sc_d,
                                    &hk_d,
                                    PreviewHoverState {
                                        active: true,
                                        dragging: false,
                                        preview_value: ptr_val,
                                        norm: p_norm,
                                    },
                                );
                                if (!prev_h.active || (prev_h.preview_value - ptr_val).abs() > 1e-6)
                                    && let Some(op) = &op_d
                                {
                                    op(sa.reborrow(), Some(ptr_val), tx);
                                }
                            } else {
                                st_d.set(
                                    &sc_d,
                                    &hk_d,
                                    PreviewHoverState {
                                        active: false,
                                        dragging: false,
                                        ..prev_h
                                    },
                                );
                                if prev_h.active
                                    && let Some(op) = &op_d
                                {
                                    op(sa.reborrow(), None, tx);
                                }
                            }
                            if !controlled {
                                st_d.set(&sc_d, &vk_d, snapped);
                            }
                            tx.instant();
                            if let Some(f) = &cb_d {
                                f(sa, snapped, tx);
                            }
                        }
                    }
                },
            ));

            let (st_k, sc_k, vk_k, cb_k) = (
                store.clone(),
                scope.clone(),
                value_store_key(&self.key),
                self.on_change.clone(),
            );
            track = track.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                let cur = self
                    .value
                    .unwrap_or_else(|| st_k.get::<f64>(&sc_k, &vk_k).unwrap_or(self.default_value));
                let delta = if step_v > 0.0 { step_v } else { (max_v - min_v) * 0.05 };
                let next = match ev.key {
                    Key::Left | Key::Down => Some(snap_to_step(cur - delta, min_v, max_v, step_v)),
                    Key::Right | Key::Up => Some(snap_to_step(cur + delta, min_v, max_v, step_v)),
                    Key::Home => Some(min_v),
                    Key::End => Some(max_v),
                    _ => None,
                };
                let Some(val) = next else { return false };
                if !controlled {
                    st_k.set(&sc_k, &vk_k, val);
                }
                if let Some(f) = &cb_k {
                    f(sa, val, tx);
                }
                true
            }));
        }

        track = if let Some(w) = self.width { track.w(w) } else { track.w_full() };
        let track = self.parts.apply_part(PreviewSliderPart::Track, track, theme);

        if hover.active && !self.disabled {
            let content = if let Some(slot_fn) = &self.preview_slot {
                slot_fn(hover.preview_value, cx)
            } else {
                let num_txt = format_preview_num(hover.preview_value);
                text(cl.format_preview_value(&num_txt))
                    .font(theme.font_tabular(theme.font_size_sm))
                    .color(theme.color_text)
            };
            let pop = PopupFrame::new(format!("{}/preview-popup", self.key), anchor_key)
                .placement(self.preview_placement)
                .gap(8.0)
                .arrow(true)
                .no_focus_return()
                .motion(false)
                .child(content)
                .build(cx)
                .px(10.0)
                .py(6.0)
                .inert()
                .a11y_hidden()
                .frame_motion(Anim::INSTANT);
            cx.push_popup(self.parts.apply_part(PreviewSliderPart::PreviewPopup, pop, theme));
        }

        let root = col().key(self.key).child(track);
        let root = self.parts.apply_part(PreviewSliderPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{col, text};

    use antd_primitives::testing::RuneTestHarness;
    use antd_primitives::testing::drivers::key_center;

    use super::PreviewSlider;

    #[test]
    fn preview_slider_hover_tracks_preview_position_without_mutating_committed_value() {
        #[derive(Clone)]
        struct State {
            committed: f64,
            previews: Rc<RefCell<Vec<Option<f64>>>>,
        }
        let previews = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::new(
            State {
                committed: 200.0,
                previews: Rc::clone(&previews),
            },
            |st, cx| {
                col().padding(40.0).child(
                    PreviewSlider::new("ps")
                        .range(0.0, 1000.0)
                        .step(10.0)
                        .value(st.committed)
                        .width(400.0)
                        .preview_slot(|val, scx| {
                            text(format!("Frame @ {val:.0}"))
                                .key("ps-custom-preview")
                                .font(scx.theme().font_tabular(12.0))
                                .color(scx.theme().primary.base)
                        })
                        .on_change::<State>(|s, v, _| s.committed = v)
                        .on_preview_change::<State>(|s, pv, _| s.previews.borrow_mut().push(pv))
                        .build(cx),
                )
            },
            (520.0, 220.0),
        );
        h.pump_frames(2, 0.016);
        h.assert_no_duplicate_keys();
        assert!(h.find("ps/preview-popup").is_none());

        let track_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ps/track")).unwrap().rect;
        let hover_x = track_r[0] + track_r[2] * 0.75;
        let hover_y = track_r[1] + track_r[3] * 0.5;
        h.runtime_mut().pointer_move(hover_x, hover_y);
        h.pump_frames(2, 0.016);

        assert_eq!(h.state().committed, 200.0, "hover must NEVER mutate committed value");
        assert!(h.find("ps/preview-popup").is_some(), "hover must show preview popup");
        let pop_texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(
            pop_texts.iter().any(|t| t == "Frame @ 750"),
            "expected preview value 750 at 75% hover, got {pop_texts:?}"
        );
        let pop_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ps/preview-popup")).unwrap().rect;
        assert!((pop_r[0] + pop_r[2] * 0.5 - hover_x).abs() < 40.0, "popup must anchor near hover_x");

        // Leaving track hides preview popup and returns to 0-FPS idle.
        h.runtime_mut().pointer_move(5.0, 5.0);
        h.pump_frames(2, 0.016);
        assert!(h.find("ps/preview-popup").is_none());
        assert_eq!(h.state().committed, 200.0);
        assert!(!h.animating());
        assert!(h.next_wake().is_none());

        // Clicking at 50% commits ~500.
        let (tx, ty) = key_center(h.runtime(), "ps/track");
        h.click_at(tx, ty);
        h.pump_frames(2, 0.016);
        assert!((h.state().committed - 500.0).abs() <= 15.0, "click must commit ~500, got {}", h.state().committed);
        h.assert_no_sticky_mouse_focus();
    }

    #[test]
    fn preview_slider_tall_popup_never_overlaps_track_follows_drag_and_closes_on_outside_release() {
        #[derive(Clone)]
        struct State {
            committed: f64,
            hover: Option<f64>,
        }
        let mut h = RuneTestHarness::new(
            State {
                committed: 30.0,
                hover: None,
            },
            |st, cx| {
                col().pt(140.0).px(40.0).child(
                    PreviewSlider::new("ps-tall")
                        .range(0.0, 120.0)
                        .step(1.0)
                        .value(st.committed)
                        .width(400.0)
                        .preview_slot(|val, scx| {
                            col()
                                .key("ps-tall-card")
                                .w(128.0)
                                .h(76.0)
                                .child(text(format!("Scrub {val:.0}s")).font(scx.theme().font_sm()))
                        })
                        .on_change::<State>(|s, v, _| s.committed = v)
                        .on_preview_change::<State>(|s, pv, _| s.hover = pv)
                        .build(cx),
                )
            },
            (520.0, 320.0),
        );
        h.pump_frames(2, 0.016);

        let track_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ps-tall/track")).unwrap().rect;
        let start_x = track_r[0] + track_r[2] * 0.25;
        let mid_y = track_r[1] + track_r[3] * 0.5;

        // Hover at 25% (30s): tall popup must stay strictly above track without overlapping.
        h.runtime_mut().pointer_move(start_x, mid_y);
        h.pump_frames(2, 0.016);
        let pop_r = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ps-tall/preview-popup")).unwrap().rect;
        assert!(
            pop_r[1] + pop_r[3] <= track_r[1] - 2.0,
            "tall preview popup ({pop_r:?}) must not overlap slider track ({track_r:?})"
        );

        // Press at 25% and drag right to 75% (90s) while drifting 60px below track:
        // preview must track 90s live during drag, then close immediately upon releasing outside track.
        let drag_x = track_r[0] + track_r[2] * 0.75;
        let outside_y = track_r[1] + track_r[3] + 60.0;
        h.runtime_mut().pointer_down(start_x, mid_y);
        h.pump_frames(1, 0.016);
        h.runtime_mut().pointer_move(drag_x, outside_y);
        h.pump_frames(2, 0.016);
        assert!((h.state().committed - 90.0).abs() <= 2.0, "expected ~90s during drag, got {}", h.state().committed);
        assert_eq!(h.state().hover, Some(h.state().committed), "preview hover value must follow live drag");
        assert!(h.find("ps-tall/preview-popup").is_some(), "popup stays live while actively scrubbing");

        // Release outside track -> popup must immediately close and reset hover to None!
        h.runtime_mut().pointer_up(drag_x, outside_y);
        h.pump_frames(2, 0.016);
        assert!(h.find("ps-tall/preview-popup").is_none(), "popup must not stay stuck after releasing outside track");
        assert_eq!(h.state().hover, None);
        h.assert_no_sticky_mouse_focus();
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }
}
