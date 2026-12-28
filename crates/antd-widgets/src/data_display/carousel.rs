//! Ant Design v6 `Carousel` (`Scrollx` horizontal & vertical / `Fade`, `arrows`, `infinite`,
//! 4 dot placements, `dotDuration` live linear progress with pause-on-hover + `0-FPS` idle,
//! 1:1 `draggable` swipe with `Escape` rollback, `PartModifiers<CarouselPart>`, and `WidgetStore`
//! fallback).

#[path = "carousel_parts.rs"]
mod carousel_parts;

pub use carousel_parts::{CarouselPart, DotPosition};

use std::rc::Rc;

use rune::{Anim, Color, Drag, DragHandler, El, LoopSpec, Phase, Transition, Tx, el, row, text};

use crate::context::UiCtx;
use crate::primitives::PartModifiers;
use crate::types::rgba;
use carousel_parts::{
    ArrowsCfg, CarouselUiState, ChangeEmitFn, DEFAULT_CAROUSEL_SPEED_MS, DotsCfg, advance_slots,
    build_carousel_arrows, build_carousel_dots, cancel_carousel_wake, carousel_anim,
    carousel_wake_key, initial_slots, sync_dot_tween, tick_carousel,
};

/// Slide `Carousel` aligned with Ant Design v6 (`Scrollx` / `Fade`, `vertical`, `arrows`,
/// `infinite`, `draggable`, `speed`, `dot_position`, `autoplay`, `autoplay_speed`, `dot_duration`,
/// `pause_on_hover`, and `PartModifiers`).
pub struct Carousel {
    key: String,
    active: usize,
    slides: Vec<El>,
    height: f32,
    speed: f32,
    arrows: bool,
    infinite: bool,
    dots: bool,
    dot_position: DotPosition,
    vertical: Option<bool>,
    draggable: bool,
    wait_for_animate: bool,
    autoplay: bool,
    autoplay_speed: f32,
    autoplay_badge: bool,
    dot_duration: bool,
    pause_on_hover: bool,
    fade: bool,
    parts: PartModifiers<CarouselPart>,
    on_change: Option<CarouselChangeFn>,
}

type CarouselChangeFn = Rc<dyn Fn(rune::StateAccess<'_>, usize, &mut Tx)>;

impl Carousel {
    pub fn new(key: impl Into<String>, active: usize, slides: Vec<El>) -> Self {
        Self {
            key: key.into(),
            active,
            slides,
            height: 160.0,
            speed: DEFAULT_CAROUSEL_SPEED_MS,
            arrows: true,
            infinite: true,
            dots: true,
            dot_position: DotPosition::Bottom,
            vertical: None,
            draggable: false,
            wait_for_animate: false,
            autoplay: false,
            autoplay_speed: 3000.0,
            autoplay_badge: true,
            dot_duration: false,
            pause_on_hover: true,
            fade: false,
            parts: PartModifiers::default(),
            on_change: None,
        }
    }

    /// Advances an uncontrolled `Carousel` from `AppSpec::poll` when `autoplay` is enabled and not hovered.
    ///
    /// Returns `Some(next_index)` when a transition occurs, calls `tx.animated()` so slide/fade
    /// and `dotDuration` transitions play smoothly, and schedules `tx.wake_at(...)` for the next
    /// interval. Returns `None` without waking when unmounted, hovered/paused, dragging, or stopped
    /// at the end of a non-infinite carousel.
    pub fn tick(
        cx: &UiCtx,
        key: impl AsRef<str>,
        slide_count: usize,
        autoplay_speed_ms: f32,
        now: f64,
        tx: &mut Tx,
    ) -> Option<usize> {
        tick_carousel(cx, key.as_ref(), slide_count, autoplay_speed_ms, now, tx)
    }

    pub fn cancel_autoplay_wake(cx: &UiCtx, key: impl AsRef<str>, tx: &mut Tx) {
        cancel_carousel_wake(cx, key.as_ref(), tx);
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }

    /// Slide/fade transition duration in milliseconds (default `500.0`, matching Ant Design).
    pub fn speed(mut self, ms: f32) -> Self {
        self.speed = ms.max(0.0);
        self
    }

    pub fn arrows(mut self, arrows: bool) -> Self {
        self.arrows = arrows;
        self
    }

    /// Enables or disables looping past the first/last slide (`infinite`, default `true`).
    pub fn infinite(mut self, infinite: bool) -> Self {
        self.infinite = infinite;
        self
    }

    pub fn dots(mut self, dots: bool) -> Self {
        self.dots = dots;
        self
    }

    pub fn dot_position(mut self, pos: DotPosition) -> Self {
        self.dot_position = pos;
        self
    }

    /// Explicitly overrides vertical sliding axis (`None` infers `true` for `DotPosition::Left | Right`).
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = Some(vertical);
        self
    }

    /// Enables 1:1 pointer swipe/drag slide transitions with `Escape` rollback (default `false`).
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// Controls whether consecutive transition triggers wait for the current animation (`waitForAnimate`, default `false`).
    pub fn wait_for_animate(mut self, wait: bool) -> Self {
        self.wait_for_animate = wait;
        self
    }

    pub fn autoplay(mut self, autoplay: bool) -> Self {
        self.autoplay = autoplay;
        self
    }

    /// Autoplay slide interval in milliseconds (default `3000.0`).
    pub fn autoplay_speed(mut self, ms: f32) -> Self {
        self.autoplay_speed = ms.max(100.0);
        self
    }

    /// Controls visibility of the top-right `Auto` / `Paused` status badge when `autoplay` is enabled.
    pub fn autoplay_badge(mut self, show: bool) -> Self {
        self.autoplay_badge = show;
        self
    }

    /// Displays an animated progress fill inside the active dot over `autoplay_speed`.
    pub fn dot_duration(mut self, dot_duration: bool) -> Self {
        self.dot_duration = dot_duration;
        self
    }

    /// Pauses autoplay and `dot_duration` progress when hovered (default `true`).
    pub fn pause_on_hover(mut self, pause: bool) -> Self {
        self.pause_on_hover = pause;
        self
    }

    pub fn fade(mut self, fade: bool) -> Self {
        self.fade = fade;
        self
    }

    /// Attaches semantic part style/attribute overrides via [`PartModifiers<CarouselPart>`].
    pub fn parts(mut self, parts: PartModifiers<CarouselPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |s: rune::StateAccess<'_>, idx, tx| {
            f(s.downcast::<S>(), idx, tx);
        }));
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let _ = self.wait_for_animate;
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let len = self.slides.len().max(1);
        let vertical = self
            .vertical
            .unwrap_or(matches!(self.dot_position, DotPosition::Left | DotPosition::Right));
        let layout_sig = (len, vertical, self.fade, self.infinite);
        let controlled = self.on_change.is_some();

        let existing = store.get::<CarouselUiState>(scope, &self.key);
        let had_store = existing.is_some();
        let mut ui = existing.unwrap_or_else(|| CarouselUiState {
            active: self.active % len,
            layout_sig,
            slide_count: len,
            infinite: self.infinite,
            ..CarouselUiState::default()
        });
        let effective_active = if controlled { self.active } else { ui.active };
        let cur = effective_active % len;

        let mut store_dirty = false;
        if ui.slide_count != len || ui.infinite != self.infinite {
            ui.slide_count = len;
            ui.infinite = self.infinite;
            store_dirty = true;
        }
        if controlled && ui.active != cur {
            ui.active = cur;
            store_dirty = true;
        }

        let mut snap_all = false;
        let mut snap_mask = vec![false; len];
        if ui.layout_sig != layout_sig {
            ui.layout_sig = layout_sig;
            ui.slots = initial_slots(cur, len, self.infinite);
            ui.slots_for = Some(cur);
            ui.snap_mask.clear();
            ui.wrap2_enter = None;
            ui.drag_px = 0.0;
            ui.dragging = false;
            ui.transition_gen = ui.transition_gen.saturating_add(1);
            ui.last_applied_gen = ui.transition_gen;
            snap_all = true;
            store_dirty = true;
        } else {
            match ui.slots_for {
                Some(prev) if prev == cur && ui.slots.len() == len => {
                    if ui.transition_gen != ui.last_applied_gen {
                        for (i, flag) in snap_mask.iter_mut().enumerate() {
                            *flag = ui.snap_mask.get(i).copied().unwrap_or(false);
                        }
                        ui.last_applied_gen = ui.transition_gen;
                        ui.snap_mask.clear();
                        store_dirty = true;
                    }
                }
                Some(prev) => {
                    let (new_slots, next_snap, wrap2_dir) =
                        advance_slots(&ui.slots, prev, cur, None, len, self.infinite);
                    ui.slots = new_slots;
                    ui.slots_for = Some(cur);
                    ui.snap_mask.clear();
                    ui.transition_gen = ui.transition_gen.saturating_add(1);
                    ui.last_applied_gen = ui.transition_gen;
                    ui.wrap2_enter = wrap2_dir.map(|d| (cur, d, ui.transition_gen));
                    ui.last_slide = Some(cur);
                    ui.last_advance_at = None;
                    ui.paused_elapsed_secs = None;
                    ui.dot_tween = None;
                    ui.run_gen = ui.run_gen.saturating_add(1);
                    snap_mask = next_snap;
                    store_dirty = true;
                }
                None => {
                    ui.slots = initial_slots(cur, len, self.infinite);
                    if had_store || self.autoplay {
                        ui.slots_for = Some(cur);
                        ui.last_slide = Some(cur);
                        if ui.run_gen == 0 {
                            ui.run_gen = 1;
                        }
                        snap_all = true;
                        store_dirty = true;
                    }
                }
            }
        }

        if (self.autoplay && self.dot_duration || ui.last_slide.is_some())
            && ui.last_slide != Some(cur)
        {
            ui.last_slide = Some(cur);
            ui.last_advance_at = None;
            ui.paused_elapsed_secs = None;
            ui.dot_tween = None;
            ui.run_gen = ui.run_gen.saturating_add(1);
            store_dirty = true;
        }

        let width_resized = ui.width_resized;
        if ui.width_resized {
            ui.width_resized = false;
            store_dirty = true;
        }

        let is_paused = self.pause_on_hover && ui.paused;
        if (had_store || self.autoplay)
            && sync_dot_tween(
                &mut ui,
                cur,
                self.autoplay,
                self.dot_duration,
                is_paused,
                theme.motion,
                self.autoplay_speed,
            )
        {
            store_dirty = true;
        }

        if store_dirty && (had_store || self.autoplay) {
            store.set(scope, &self.key, ui.clone());
        }

        let run_gen = ui.run_gen;
        let known_w = ui.width.filter(|w| *w > 1.0);
        let drag_px = if self.draggable && ui.dragging { ui.drag_px } else { 0.0 };
        let dragging = self.draggable && ui.dragging;
        let active_tween = ui.dot_tween.as_ref().map(|t| t.3.clone());
        let slide_anim = carousel_anim(theme, self.speed);
        let paused_elapsed_secs = ui.paused_elapsed_secs;
        let wrap2_enter = ui.wrap2_enter;
        let motion_enabled = theme.motion;

        let st_chg = store.clone();
        let sc_chg = scope.to_owned();
        let k_chg = self.key.clone();
        let user_chg = self.on_change.clone();
        let inf_flag = self.infinite;
        let auto_flag = self.autoplay;
        let auto_secs = f64::from((self.autoplay_speed / 1000.0).max(0.2));
        let wk = carousel_wake_key(&sc_chg, &k_chg);
        let emit_change: ChangeEmitFn = Rc::new(move |s, idx, step_hint, tx| {
            let target = idx % len;
            let mut is_paused_now = false;
            st_chg.update(
                &sc_chg,
                &k_chg,
                || CarouselUiState {
                    active: cur,
                    slots: initial_slots(cur, len, inf_flag),
                    slots_for: Some(cur),
                    layout_sig,
                    slide_count: len,
                    infinite: inf_flag,
                    last_slide: Some(cur),
                    ..CarouselUiState::default()
                },
                |st| {
                    let from = st.active % len;
                    let old_slots = if st.slots.len() == len && st.slots[from] == 0 {
                        st.slots.clone()
                    } else {
                        initial_slots(from, len, inf_flag)
                    };
                    let (new_slots, next_snap, wrap2_dir) =
                        advance_slots(&old_slots, from, target, step_hint, len, inf_flag);
                    st.active = target;
                    st.slots = new_slots;
                    st.slots_for = Some(target);
                    st.snap_mask = next_snap;
                    st.transition_gen = st.transition_gen.saturating_add(1);
                    st.wrap2_enter = wrap2_dir.map(|d| (target, d, st.transition_gen));
                    st.layout_sig = layout_sig;
                    st.slide_count = len;
                    st.infinite = inf_flag;
                    st.last_slide = Some(target);
                    is_paused_now = st.paused;
                    st.last_advance_at = if auto_flag && !st.paused {
                        Some(tx.clock())
                    } else {
                        None
                    };
                    st.paused_elapsed_secs = None;
                    st.dot_tween = None;
                    st.drag_px = 0.0;
                    st.dragging = false;
                    st.run_gen = st.run_gen.saturating_add(1);
                },
            );
            if auto_flag && !is_paused_now {
                tx.wake_at_key(wk, tx.clock() + auto_secs);
            } else {
                tx.cancel_wake(wk);
            }
            if let Some(cb) = &user_chg {
                cb(s, target, tx);
            }
            if !motion_enabled {
                tx.instant();
            }
        });

        let mut stack = el()
            .key(format!("{}/stage", self.key))
            .w_full()
            .h(self.height)
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT);

        let span = if vertical { self.height } else { known_w.unwrap_or(0.0) };
        let slides = if self.slides.is_empty() { vec![el()] } else { self.slides };
        let mut stage_children = Vec::with_capacity(len);
        for (i, slide) in slides.into_iter().enumerate() {
            let is_cur = i == cur;
            if self.fade {
                let mut wrapped = el()
                    .key(format!("{}/slide-{i}", self.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .w_full()
                    .h(self.height)
                    .opacity(if is_cur { 1.0 } else { 0.0 })
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .opacity_motion(slide_anim)
                    .child(slide.w_full().h_full());
                if is_cur {
                    wrapped = wrapped.paint_order(1);
                } else {
                    wrapped = wrapped.inert().a11y_hidden();
                }
                if theme.motion && !snap_all {
                    wrapped = wrapped.animated_changes();
                } else {
                    wrapped = wrapped.instant_changes();
                }
                stage_children.push(self.parts.apply_part(CarouselPart::Slide, wrapped, theme));
            } else if !vertical && known_w.is_none() {
                let mut wrapped = el()
                    .key(format!("{}/slide-{i}", self.key))
                    .pin(Some(0.0), Some(0.0), None, None)
                    .w_full()
                    .h(self.height)
                    .opacity(if is_cur { 1.0 } else { 0.0 })
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .offset_motion(Anim::INSTANT)
                    .opacity_motion(Anim::INSTANT)
                    .instant_changes()
                    .child(slide.w_full().h_full());
                if !is_cur {
                    wrapped = wrapped.inert().a11y_hidden();
                }
                stage_children.push(self.parts.apply_part(CarouselPart::Slide, wrapped, theme));
            } else {
                let slot_pos = ui.slots.get(i).copied().unwrap_or(0) as f32 * span + drag_px;
                let (ox, oy) = if vertical { (0.0, slot_pos) } else { (slot_pos, 0.0) };
                let wrap2_match =
                    wrap2_enter.filter(|&(wi, _, _)| wi == i && theme.motion && !snap_all && !width_resized && !dragging);
                let mut wrapped = if let Some((_, dir, tgen)) = wrap2_match {
                    let enter_tr = if vertical {
                        Transition::offset(0.0, f32::from(dir) * span)
                    } else {
                        Transition::offset(f32::from(dir) * span, 0.0)
                    };
                    el().key(format!("{}/slide-{i}-w{tgen}", self.key))
                        .transition(enter_tr)
                        .transition_motion(slide_anim, Anim::INSTANT)
                        .animated_changes()
                } else {
                    let use_instant = !theme.motion
                        || dragging
                        || snap_all
                        || width_resized
                        || snap_mask.get(i).copied().unwrap_or(false);
                    let mut node = el()
                        .key(format!("{}/slide-{i}", self.key))
                        .transition(Transition::none())
                        .offset_motion(if use_instant { Anim::INSTANT } else { slide_anim });
                    node = if use_instant { node.instant_changes() } else { node.animated_changes() };
                    node
                };
                wrapped = wrapped
                    .pin(Some(0.0), Some(0.0), None, None)
                    .h(self.height)
                    .offset(ox, oy)
                    .frame_motion(Anim::INSTANT);
                wrapped = if vertical {
                    wrapped.w_full()
                } else if let Some(vp_w) = known_w {
                    wrapped.w(vp_w)
                } else {
                    wrapped.w_full()
                };
                wrapped = wrapped.child(slide.w_full().h_full());
                if !is_cur {
                    wrapped = wrapped.inert().a11y_hidden();
                }
                stage_children.push(self.parts.apply_part(CarouselPart::Slide, wrapped, theme));
            }
        }
        stack = stack.children(stage_children);

        let mut root = el()
            .key(self.key.clone())
            .w_full()
            .h(self.height)
            .clip_soft(0.0)
            .child(stack);

        if !self.fade && (!vertical || self.arrows) {
            let k_vp = self.key.clone();
            let st_vp = store.clone();
            let sc_vp = scope.to_owned();
            root = root.on_layout_any(move |rect, tx| {
                let mut changed = false;
                st_vp.update(
                    &sc_vp,
                    &k_vp,
                    || CarouselUiState {
                        active: cur,
                        slots: initial_slots(cur, len, inf_flag),
                        slots_for: Some(cur),
                        layout_sig,
                        slide_count: len,
                        infinite: inf_flag,
                        last_slide: Some(cur),
                        ..CarouselUiState::default()
                    },
                    |st| {
                        let prev = st.width.unwrap_or(0.0);
                        if rect[2] > 1.0 && (rect[2] - prev).abs() > 0.5 {
                            st.width = Some(rect[2]);
                            st.width_resized = true;
                            changed = true;
                        }
                    },
                );
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            });
        }

        if self.draggable && len > 1 && (vertical || known_w.is_some()) {
            let st_d = store.clone();
            let sc_d = scope.to_owned();
            let k_d = self.key.clone();
            let ec_d = Rc::clone(&emit_change);
            let drag_span = span.max(1.0);
            let edge_clamp = move |raw: f32| -> f32 {
                if inf_flag {
                    raw
                } else if (raw > 0.0 && cur == 0) || (raw < 0.0 && cur + 1 >= len) {
                    raw * 0.35
                } else {
                    raw
                }
            };
            root = root.on_drag_handler(DragHandler::from_erased(move |s, d: &mut Drag, tx: &mut Tx| {
                let raw = if vertical { d.dy } else { d.dx };
                let eff = edge_clamp(raw);
                match d.phase {
                    Phase::Down => {
                        st_d.update(
                            &sc_d,
                            &k_d,
                            || CarouselUiState {
                                active: cur,
                                slots: initial_slots(cur, len, inf_flag),
                                slots_for: Some(cur),
                                layout_sig,
                                slide_count: len,
                                infinite: inf_flag,
                                last_slide: Some(cur),
                                ..CarouselUiState::default()
                            },
                            |st| {
                                st.dragging = true;
                                st.drag_px = 0.0;
                                st.dot_tween = None;
                            },
                        );
                        tx.live_only();
                    }
                    Phase::Move => {
                        st_d.update(&sc_d, &k_d, CarouselUiState::default, |st| {
                            st.dragging = true;
                            st.drag_px = eff;
                        });
                        tx.instant();
                    }
                    Phase::Up => {
                        st_d.update(&sc_d, &k_d, CarouselUiState::default, |st| {
                            st.dragging = false;
                            st.drag_px = 0.0;
                        });
                        if d.cancelled() {
                            tx.instant();
                            return;
                        }
                        if eff.abs() >= drag_span / 5.0 {
                            let step = if eff < 0.0 { 1isize } else { -1isize };
                            let can_step = inf_flag || (step < 0 && cur > 0) || (step > 0 && cur + 1 < len);
                            if can_step {
                                let target = (cur as isize + step).rem_euclid(len as isize) as usize;
                                ec_d(s, target, Some(step), tx);
                                return;
                            }
                        }
                        if !motion_enabled {
                            tx.instant();
                        }
                    }
                }
            }));
        }

        if self.autoplay && self.pause_on_hover {
            let k_hov = self.key.clone();
            let st_hov = store.clone();
            let sc_hov = scope.to_owned();
            root = root.on_hover_change_any(move |inside, tx| {
                let mut changed = false;
                st_hov.update(&sc_hov, &k_hov, CarouselUiState::default, |st| {
                    if st.paused != inside {
                        st.paused = inside;
                        if inside {
                            st.dot_tween = None;
                        }
                        changed = true;
                    }
                });
                if changed {
                    tx.instant();
                    if inside {
                        tx.cancel_wake(wk);
                    } else {
                        tx.wake_after_key(wk, std::time::Duration::ZERO);
                    }
                } else {
                    tx.live_only();
                }
            });
        }

        if self.arrows {
            root = build_carousel_arrows(
                cx,
                root,
                ArrowsCfg {
                    key: &self.key,
                    cur,
                    len,
                    height: self.height,
                    known_w,
                    infinite: self.infinite,
                    vertical,
                    emit_change: &emit_change,
                    parts: &self.parts,
                },
            );
        }

        if self.autoplay && self.autoplay_badge {
            let mut pulse = el()
                .w(6.0)
                .h(6.0)
                .radius(3.0)
                .fill(theme.color_text_light_solid);
            if theme.motion && !is_paused && !self.dot_duration {
                pulse = pulse.looping(LoopSpec::opacity(1.8, 0.0, 0.25, 1.0));
            }
            root = root.child(
                row()
                    .key(format!("{}/autoplay-badge", self.key))
                    .pin(None, Some(10.0), Some(12.0), None)
                    .px(8.0)
                    .h(20.0)
                    .gap(5.0)
                    .center_y()
                    .radius(10.0)
                    .fill(rgba(0, 0, 0, 0.35))
                    .child(pulse)
                    .child(
                        text(if is_paused { "Paused" } else { "Auto" })
                            .font(rune::TextStyle::new(11.0, 500.0))
                            .color(Color::WHITE),
                    ),
            );
        }

        if self.dots {
            let dots_wrap = build_carousel_dots(
                cx,
                DotsCfg {
                    key: &self.key,
                    cur,
                    len,
                    dot_position: self.dot_position,
                    vertical_axis: vertical,
                    autoplay: self.autoplay,
                    dot_duration: self.dot_duration,
                    is_paused,
                    autoplay_speed: self.autoplay_speed,
                    paused_elapsed_secs,
                    run_gen,
                    active_tween,
                    emit_change: &emit_change,
                    parts: &self.parts,
                },
            );
            root = root.child(dots_wrap);
        }

        let root = self.parts.apply_part(CarouselPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_math_handles_linear_3slide_and_4slide_wraps_without_crossing() {
        let init4 = initial_slots(0, 4, true);
        assert_eq!(init4, vec![0, 1, 2, -1]);

        let (fwd, snap_fwd, w2_fwd) = advance_slots(&init4, 0, 1, Some(1), 4, true);
        assert_eq!(fwd, vec![-1, 0, 1, 2]);
        assert_eq!(snap_fwd, vec![false, false, false, true]);
        assert_eq!(w2_fwd, None);

        let (bwd, snap_bwd, _) = advance_slots(&init4, 0, 3, Some(-1), 4, true);
        assert_eq!(bwd, vec![1, 2, -1, 0]);
        assert_eq!(snap_bwd, vec![false, false, true, false]);

        let init2 = initial_slots(0, 2, true);
        assert_eq!(init2, vec![0, 1]);
        let (s1, sn1, w1) = advance_slots(&init2, 0, 1, Some(1), 2, true);
        assert_eq!((s1.clone(), sn1, w1), (vec![-1, 0], vec![false, false], None));
        let (s0, sn0, w0) = advance_slots(&s1, 1, 0, Some(1), 2, true);
        assert_eq!((s0, sn0, w0), (vec![0, -1], vec![false, true], Some(1)));
    }
}
