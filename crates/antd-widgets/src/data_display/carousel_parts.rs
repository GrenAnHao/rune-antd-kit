//! Sub-parts, transition slot mathematics, and interactive navigation controls
//! for [`super::Carousel`].

use std::rc::Rc;
use std::time::Duration;

use rune::{
    Anim, Color, Cursor, Curve, Easing, El, Key, KeyEvent, KeyHandler, Transition, Tween, Tx,
    TxHandler, WakeKey, col, el, row,
};

use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::locale::is_zh_cn_tag;
use crate::primitives::{IconSource, PartModifiers};
use crate::theme::AntTheme;

/// Default slide/fade transition duration in milliseconds (`@ant-design/react-slick` `speed = 500`).
pub(super) const DEFAULT_CAROUSEL_SPEED_MS: f32 = 500.0;

#[derive(Clone, Default)]
pub(super) struct CarouselUiState {
    pub active: usize,
    pub slots: Vec<isize>,
    pub slots_for: Option<usize>,
    pub snap_mask: Vec<bool>,
    pub transition_gen: u64,
    pub last_applied_gen: u64,
    pub wrap2_enter: Option<(usize, i8, u64)>,
    pub layout_sig: (usize, bool, bool, bool),
    pub slide_count: usize,
    pub infinite: bool,
    pub paused: bool,
    pub width: Option<f32>,
    pub width_resized: bool,
    pub last_slide: Option<usize>,
    pub last_advance_at: Option<f64>,
    pub paused_elapsed_secs: Option<f64>,
    pub dot_tween: Option<(usize, u64, u32, Tween<f32>)>,
    pub drag_px: f32,
    pub dragging: bool,
    pub run_gen: u64,
}

/// Semantic part identifiers for `Carousel` styling overrides via [`PartModifiers<CarouselPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CarouselPart {
    Root,
    Slide,
    PrevArrow,
    NextArrow,
    Dots,
    Dot,
    DotProgress,
}

/// Indicator placement for `Carousel` (`Top`, `Bottom`, `Left`, `Right`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DotPosition {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

/// CSS `ease` (`cubic-bezier(0.25, 0.1, 0.25, 1.0)`) transition curve matching `@ant-design/react-slick`.
pub(super) fn carousel_anim(theme: &AntTheme, speed_ms: f32) -> Anim {
    if theme.motion && speed_ms > 0.0 {
        Curve::tween(
            (speed_ms / 1000.0).max(0.01),
            Easing::cubic(0.25, 0.1, 0.25, 1.0),
        )
        .into()
    } else {
        Anim::INSTANT
    }
}

/// Official `motionDurationSlow` (`0.30s ease-out`) curve for dots and arrow hover fades.
pub(super) fn carousel_control_anim(theme: &AntTheme) -> Anim {
    if theme.motion {
        Curve::tween(0.30, Easing::EASE_OUT).into()
    } else {
        Anim::INSTANT
    }
}

/// Computes initial relative slide slots around `cur` (`-1` wraps left of `0` when `infinite && len >= 2`).
pub(super) fn initial_slots(cur: usize, len: usize, infinite: bool) -> Vec<isize> {
    if len <= 1 {
        return vec![0];
    }
    let c = cur % len;
    if !infinite {
        return (0..len).map(|i| i as isize - c as isize).collect();
    }
    if len == 2 {
        return if c == 0 { vec![0, 1] } else { vec![-1, 0] };
    }
    (0..len)
        .map(|i| {
            let d = ((i + len - c) % len) as isize;
            if d == len as isize - 1 { -1 } else { d }
        })
        .collect()
}

/// Advances cyclic/linear slide slots from `from` to `to`.
///
/// Returns `(new_slots, snap_instant, wrap2_enter_dir)`. Only off-screen wing refills wrap when
/// `infinite && len >= 3`, so neither entering nor exiting slides ever jump across the viewport.
pub(super) fn advance_slots(
    old: &[isize],
    from: usize,
    to: usize,
    step_hint: Option<isize>,
    len: usize,
    infinite: bool,
) -> (Vec<isize>, Vec<bool>, Option<i8>) {
    if len <= 1 {
        return (vec![0], vec![false], None);
    }
    let f = from % len;
    let t = to % len;
    if f == t {
        let base = if old.len() == len && old[f] == 0 {
            old.to_vec()
        } else {
            initial_slots(f, len, infinite)
        };
        return (base, vec![false; len], None);
    }
    if !infinite {
        return (initial_slots(t, len, false), vec![false; len], None);
    }
    if len == 2 {
        let dir = match step_hint {
            Some(s) if s > 0 => 1isize,
            Some(s) if s < 0 => -1isize,
            _ => {
                if old.len() == 2 && old[t] != 0 {
                    old[t].signum()
                } else if t > f {
                    1
                } else {
                    -1
                }
            }
        };
        if old.len() == 2 && old[t] == dir {
            let mut next = vec![0isize; 2];
            next[t] = 0;
            next[f] = -dir;
            return (next, vec![false, false], None);
        }
        let mut next = vec![0isize; 2];
        next[t] = 0;
        next[f] = -dir;
        return (next, vec![f == 0, f == 1], Some(dir as i8));
    }

    let base = if old.len() == len && old[f] == 0 {
        old.to_vec()
    } else {
        initial_slots(f, len, true)
    };
    let step = match step_hint {
        Some(s) if s != 0 => s,
        _ => base[t],
    };
    if step == 0 {
        return (base, vec![false; len], None);
    }

    // Keep the exiting slide (-step) and its adjacent viewport neighbors {-1, 0, +1} inside [lo..=hi]
    // so only far-side offscreen wing slides wrap around.
    let raw_from = -step;
    let n = len as isize;
    let mut lo = raw_from.min(-1);
    let mut hi = lo + n - 1;
    if hi < 1 {
        hi = 1;
        lo = hi - n + 1;
    }
    if raw_from > hi {
        hi = raw_from;
        lo = hi - n + 1;
    }

    let mut next = Vec::with_capacity(len);
    let mut snap = Vec::with_capacity(len);
    for &b in &base {
        let raw = b - step;
        let wrapped = lo + (raw - lo).rem_euclid(n);
        next.push(wrapped);
        snap.push(wrapped != raw);
    }
    (next, snap, None)
}

pub(super) type ChangeEmitFn = Rc<dyn Fn(rune::StateAccess<'_>, usize, Option<isize>, &mut Tx)>;

pub(super) struct ArrowsCfg<'a> {
    pub key: &'a str,
    pub cur: usize,
    pub len: usize,
    pub height: f32,
    pub known_w: Option<f32>,
    pub infinite: bool,
    pub vertical: bool,
    pub emit_change: &'a ChangeEmitFn,
    pub parts: &'a PartModifiers<CarouselPart>,
}

pub(super) fn build_carousel_arrows(cx: &UiCtx, root: El, cfg: ArrowsCfg<'_>) -> El {
    let theme = cx.theme();
    let ctrl_anim = carousel_control_anim(theme);
    let prev_disabled = !cfg.infinite && cfg.cur == 0;
    let next_disabled = !cfg.infinite && cfg.cur + 1 >= cfg.len;
    let prev_idx = if cfg.cur == 0 { cfg.len - 1 } else { cfg.cur - 1 };
    let next_idx = (cfg.cur + 1) % cfg.len;

    let prev_icon: IconSource = if cfg.vertical {
        (&crate::icons::UP).into()
    } else {
        (&crate::icons::LEFT).into()
    };
    let next_icon: IconSource = if cfg.vertical {
        (&crate::icons::DOWN).into()
    } else {
        (&crate::icons::RIGHT).into()
    };

    let zh = is_zh_cn_tag(cx.locale().lang_tag());
    let prev_label = if zh { "上一张幻灯片" } else { "Previous Slide" };
    let next_label = if zh { "下一张幻灯片" } else { "Next Slide" };

    let nav_arrow = |sub: &str,
                     a11y_label: &str,
                     glyph: IconSource,
                     target: usize,
                     step_hint: isize,
                     disabled: bool,
                     part: CarouselPart| {
        let ec = Rc::clone(cfg.emit_change);
        let icon_el = el()
            .center()
            .group_opacity(0.4, 1.0)
            .group_motion(ctrl_anim, ctrl_anim)
            .child(AntIcon::new(glyph).size(16.0).color(Color::WHITE).build(cx));
        let mut btn = el()
            .key(format!("{}/{sub}", cfg.key))
            .w(16.0)
            .h(16.0)
            .center()
            .fill(Color::TRANSPARENT)
            .opacity(if disabled { 0.0 } else { 1.0 })
            .child(icon_el);
        if disabled {
            btn = btn.role("none").disabled(true).inert().a11y_hidden();
        } else {
            btn = btn
                .role("button")
                .label(a11y_label.to_owned())
                .hover_group()
                .hover_motion(ctrl_anim, ctrl_anim)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .on_press(TxHandler::from_erased(move |s, tx| {
                    ec(s, target, Some(step_hint), tx);
                }));
        }
        cfg.parts.apply_part(part, btn, theme)
    };

    let prev_btn = nav_arrow(
        "prev",
        prev_label,
        prev_icon,
        prev_idx,
        -1,
        prev_disabled,
        CarouselPart::PrevArrow,
    );
    let next_btn = nav_arrow(
        "next",
        next_label,
        next_icon,
        next_idx,
        1,
        next_disabled,
        CarouselPart::NextArrow,
    );

    if cfg.vertical {
        if let Some(vp_w) = cfg.known_w {
            let cx_pin = (vp_w * 0.5 - 8.0).max(0.0);
            root.child(prev_btn.pin(Some(cx_pin), Some(theme.margin_xs), None, None))
                .child(next_btn.pin(Some(cx_pin), None, None, Some(theme.margin_xs)))
        } else {
            root.child(
                row()
                    .w_full()
                    .justify_center()
                    .pin(Some(0.0), Some(theme.margin_xs), Some(0.0), None)
                    .child(prev_btn),
            )
            .child(
                row()
                    .w_full()
                    .justify_center()
                    .pin(Some(0.0), None, Some(0.0), Some(theme.margin_xs))
                    .child(next_btn),
            )
        }
    } else {
        root.child(prev_btn.pin(Some(theme.margin_xs), Some(cfg.height * 0.5 - 8.0), None, None))
            .child(next_btn.pin(None, Some(cfg.height * 0.5 - 8.0), Some(theme.margin_xs), None))
    }
}

pub(super) struct DotsCfg<'a> {
    pub key: &'a str,
    pub cur: usize,
    pub len: usize,
    pub dot_position: DotPosition,
    pub vertical_axis: bool,
    pub autoplay: bool,
    pub dot_duration: bool,
    pub is_paused: bool,
    pub autoplay_speed: f32,
    pub paused_elapsed_secs: Option<f64>,
    pub run_gen: u64,
    pub active_tween: Option<Tween<f32>>,
    pub emit_change: &'a ChangeEmitFn,
    pub parts: &'a PartModifiers<CarouselPart>,
}

fn make_dot_key_handler(
    car_key: String,
    dot_idx: usize,
    len: usize,
    vertical_dots: bool,
    emit_change: ChangeEmitFn,
) -> KeyHandler {
    KeyHandler::from_erased(move |s, ev: &KeyEvent, tx: &mut Tx| {
        if len <= 1 {
            return false;
        }
        let next: Option<(usize, Option<isize>)> = match &ev.key {
            Key::Left if !vertical_dots => Some(((dot_idx + len - 1) % len, Some(-1))),
            Key::Right if !vertical_dots => Some(((dot_idx + 1) % len, Some(1))),
            Key::Up if vertical_dots => Some(((dot_idx + len - 1) % len, Some(-1))),
            Key::Down if vertical_dots => Some(((dot_idx + 1) % len, Some(1))),
            Key::Home => Some((0, None)),
            Key::End => Some((len - 1, None)),
            Key::Enter => Some((dot_idx, None)),
            Key::Text(ch) if ch == " " => Some((dot_idx, None)),
            _ => None,
        };
        let Some((target, hint)) = next else {
            return false;
        };
        if target != dot_idx {
            emit_change(s, target, hint, tx);
        } else {
            tx.instant();
        }
        tx.focus(format!("{car_key}/dot-{target}"), true);
        true
    })
}

pub(super) fn build_carousel_dots(cx: &UiCtx, cfg: DotsCfg<'_>) -> El {
    let theme = cx.theme();
    let ctrl_anim = carousel_control_anim(theme);
    let vertical_dots = matches!(cfg.dot_position, DotPosition::Left | DotPosition::Right);
    let mut dots_box = if vertical_dots {
        col().gap(8.0).items_center()
    } else {
        row().gap(8.0).center_y()
    }
    .hover_motion_within(ctrl_anim, ctrl_anim)
    .frame_motion(ctrl_anim);
    if !theme.motion {
        dots_box = dots_box.instant_changes();
    }

    let dur_secs = (cfg.autoplay_speed / 1000.0).max(0.1);
    let mut dots_box_inner = Vec::with_capacity(cfg.len);
    for i in 0..cfg.len {
        let is_cur = i == cfg.cur;
        let ec_pill = Rc::clone(cfg.emit_change);
        let ec_hit = Rc::clone(cfg.emit_change);
        let (dw, dh, hit_w, hit_h) = if vertical_dots {
            let len_px = if is_cur { 24.0 } else { 16.0 };
            (3.0, len_px, 15.0, len_px)
        } else {
            let len_px = if is_cur { 24.0 } else { 16.0 };
            (len_px, 3.0, len_px, 15.0)
        };
        let show_progress = is_cur && cfg.dot_duration;
        let track_fill = if show_progress || !is_cur {
            Color::WHITE.alpha(0.20)
        } else {
            theme.color_text_light_solid
        };
        let hover_fill = if is_cur && !show_progress {
            theme.color_text_light_solid
        } else if show_progress {
            Color::WHITE.alpha(0.45)
        } else {
            Color::WHITE.alpha(0.75)
        };

        let kb = make_dot_key_handler(
            cfg.key.to_owned(),
            i,
            cfg.len,
            vertical_dots,
            Rc::clone(cfg.emit_change),
        );
        let mut pill = el()
            .key(format!("{}/dot-{i}", cfg.key))
            .role("button")
            .label(format!("{}", i + 1))
            .w(dw)
            .h(dh)
            .radius(1.5)
            .clip_rounded(1.5)
            .fill(track_fill)
            .group_fill(hover_fill)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .frame_motion(ctrl_anim)
            .group_motion(ctrl_anim, ctrl_anim)
            .on_key_handler(kb)
            .on_press(TxHandler::from_erased(move |s, tx| ec_pill(s, i, None, tx)));
        if theme.motion {
            pill = pill.animated_changes();
        } else {
            pill = pill.instant_changes();
        }

        if show_progress {
            let mut prog = el()
                .key(format!("{}/dot-prog-{i}-{}", cfg.key, cfg.run_gen))
                .radius(1.5)
                .fill(theme.color_text_light_solid)
                .transition(Transition::none())
                .inert();
            if cfg.autoplay && !cfg.is_paused && theme.motion {
                let tw = cfg.active_tween.clone().unwrap_or_else(|| {
                    Tween::linear(0.0_f32, 24.0_f32, Duration::from_secs_f32(dur_secs))
                });
                prog = if vertical_dots {
                    prog.w(3.0).live_height(&tw)
                } else {
                    prog.h(3.0).live_width(&tw)
                };
            } else if cfg.is_paused && cfg.autoplay {
                let frozen_px = cfg.paused_elapsed_secs.map_or(12.0, |elapsed| {
                    ((elapsed as f32 / dur_secs) * 24.0).clamp(0.0, 24.0)
                });
                prog = if vertical_dots {
                    prog.w(3.0).h(frozen_px)
                } else {
                    prog.w(frozen_px).h(3.0)
                };
            } else {
                prog = if vertical_dots {
                    prog.w(3.0).h(24.0)
                } else {
                    prog.w(24.0).h(3.0)
                };
            }
            prog = cfg.parts.apply_part(CarouselPart::DotProgress, prog, theme);
            pill = pill.child(prog);
        }

        let pill = cfg.parts.apply_part(CarouselPart::Dot, pill, theme);
        let mut dot_hit = el()
            .key(format!("{}/dot-hit-{i}", cfg.key))
            .role("none")
            .w(hit_w)
            .h(hit_h)
            .center()
            .hover_group_pointer()
            .hover_motion(ctrl_anim, ctrl_anim)
            .cursor(Cursor::Pointer)
            .frame_motion(ctrl_anim)
            .on_press(TxHandler::from_erased(move |s, tx| ec_hit(s, i, None, tx)))
            .child(pill);
        if theme.motion {
            dot_hit = dot_hit.animated_changes();
        } else {
            dot_hit = dot_hit.instant_changes();
        }
        dots_box_inner.push(dot_hit);
    }

    dots_box = dots_box.children(dots_box_inner);
    let dots_box = cfg.parts.apply_part(CarouselPart::Dots, dots_box, theme);
    let edge_pin = 6.0;
    let _ = cfg.vertical_axis;
    let mut dots_wrap = match cfg.dot_position {
        DotPosition::Bottom => row()
            .w_full()
            .justify_center()
            .pin(Some(0.0), None, Some(0.0), Some(edge_pin))
            .child(dots_box),
        DotPosition::Top => row()
            .w_full()
            .justify_center()
            .pin(Some(0.0), Some(edge_pin), Some(0.0), None)
            .child(dots_box),
        DotPosition::Left => col()
            .h_full()
            .justify_center()
            .pin(Some(edge_pin), Some(0.0), None, Some(0.0))
            .child(dots_box),
        DotPosition::Right => col()
            .h_full()
            .justify_center()
            .pin(None, Some(0.0), Some(edge_pin), Some(0.0))
            .child(dots_box),
    }
    .frame_motion(Anim::INSTANT);
    if !theme.motion {
        dots_wrap = dots_wrap.instant_changes();
    }
    dots_wrap
}

/// Resolves or initializes `dot_tween` inside `ui` so rebuilds do not reset live progress.
pub(super) fn sync_dot_tween(
    ui: &mut CarouselUiState,
    cur: usize,
    autoplay: bool,
    dot_duration: bool,
    is_paused: bool,
    motion: bool,
    autoplay_speed: f32,
) -> bool {
    let speed_bits = autoplay_speed.to_bits();
    let need_live = autoplay && dot_duration && !is_paused && motion;
    if !need_live {
        if ui.dot_tween.is_some() {
            ui.dot_tween = None;
            return true;
        }
        return false;
    }
    let matches = ui
        .dot_tween
        .as_ref()
        .is_some_and(|(idx, rgen, sb, _)| *idx == cur && *rgen == ui.run_gen && *sb == speed_bits);
    if matches {
        return false;
    }
    let total_secs = (autoplay_speed / 1000.0).max(0.1) as f64;
    let elapsed = ui.paused_elapsed_secs.unwrap_or(0.0).clamp(0.0, total_secs);
    let rem = (total_secs - elapsed).max(0.05);
    let from_px = ((elapsed / total_secs) * 24.0) as f32;
    let tw = Tween::linear(from_px, 24.0_f32, Duration::from_secs_f64(rem));
    ui.dot_tween = Some((cur, ui.run_gen, speed_bits, tw));
    true
}

/// Deterministic [`WakeKey`] scoped to a single `Carousel` instance for cancellable autoplay wakes.
pub(super) fn carousel_wake_key(scope: &str, key: &str) -> WakeKey {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ 0x9e37_79b9_7f4a_7c15;
    for &b in scope.as_bytes().iter().chain(&[0xff]).chain(key.as_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    WakeKey::new(h)
}

pub(super) fn cancel_carousel_wake(cx: &UiCtx, key_str: &str, tx: &mut Tx) {
    tx.cancel_wake(carousel_wake_key(cx.scope(), key_str));
}

pub(super) fn tick_carousel(
    cx: &UiCtx,
    key_str: &str,
    slide_count: usize,
    autoplay_speed_ms: f32,
    now: f64,
    tx: &mut Tx,
) -> Option<usize> {
    if slide_count <= 1 {
        return None;
    }
    let store = cx.store();
    let scope = cx.scope();
    let wk = carousel_wake_key(scope, key_str);
    let mut st = store.get::<CarouselUiState>(scope, key_str)?;
    let interval = f64::from((autoplay_speed_ms / 1000.0).max(0.2));
    if st.paused || st.dragging {
        tx.cancel_wake(wk);
        if let Some(start) = st.last_advance_at.take() {
            let next_elapsed =
                (st.paused_elapsed_secs.unwrap_or(0.0) + (now - start).max(0.0)).clamp(0.0, interval);
            st.paused_elapsed_secs = Some(next_elapsed);
            st.dot_tween = None;
            store.set(scope, key_str, st);
        }
        return None;
    }

    let start = *st.last_advance_at.get_or_insert(now);
    let carried = st.paused_elapsed_secs.unwrap_or(0.0).clamp(0.0, interval);
    let total_elapsed = carried + (now - start).max(0.0);
    if total_elapsed >= interval {
        let len = st.slide_count.max(slide_count).max(1);
        let cur = st.active % len;
        if !st.infinite && cur + 1 >= len {
            tx.cancel_wake(wk);
            st.paused_elapsed_secs = Some(interval);
            st.last_advance_at = None;
            st.dot_tween = None;
            store.set(scope, key_str, st);
            return None;
        }
        let next = (cur + 1) % len;
        let old_slots = if st.slots.len() == len {
            st.slots.clone()
        } else {
            initial_slots(cur, len, st.infinite)
        };
        let (new_slots, snap_mask, wrap2_dir) =
            advance_slots(&old_slots, cur, next, Some(1), len, st.infinite);
        st.active = next;
        st.slots = new_slots;
        st.slots_for = Some(next);
        st.snap_mask = snap_mask;
        st.transition_gen = st.transition_gen.saturating_add(1);
        st.wrap2_enter = wrap2_dir.map(|d| (next, d, st.transition_gen));
        st.last_slide = Some(next);
        st.last_advance_at = Some(now);
        st.paused_elapsed_secs = None;
        st.dot_tween = None;
        st.run_gen = st.run_gen.saturating_add(1);
        store.set(scope, key_str, st);
        tx.animated();
        tx.wake_at_key(wk, now + interval);
        Some(next)
    } else {
        store.set(scope, key_str, st);
        tx.wake_at_key(wk, now + (interval - total_elapsed).max(0.016));
        None
    }
}
