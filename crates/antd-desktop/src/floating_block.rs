//! Pointer-triggered floating feedback overlay (`FloatingBlock`, `FloatingBlockArea`,
//! `FloatingBlockExt`).
//!
//! Attaches onto any interactive or wrapped element so each click (or keyboard activation) spawns
//! a non-hitting (`inert`), non-accessible (`a11y_hidden`) floating block at the click origin
//! that translates toward `(to_x, to_y)` while fading opacity to `0.0` over `duration`, then
//! unmounts cleanly back to `0` FPS idle.
//!
//! All active floating instances are stored in [`WidgetStore`](antd_primitives::store::WidgetStore)
//! (instance-isolated per window/runtime, zero `thread_local!`) and driven at display rate via
//! [`FloatingBlock::tick`] in `AppSpec::poll`.

use std::collections::HashMap;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Cursor, Easing, El, Live, Transition, Tx, TxHandler, el};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PartModifiers, Slot};
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;

const REGISTRY_KEY: &str = "__antd_desktop_floating_block_registry";
const DEFAULT_MAX_CONCURRENT: usize = 64;
const REDUCED_MOTION_DURATION_CAP_SECS: f64 = 0.25;

static NEXT_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

/// Semantic sub-part identifiers for [`FloatingBlock`] customization via
/// [`PartModifiers<FloatingBlockPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatingBlockPart {
    Root,
    Block,
}

/// Easing curve driving [`FloatingBlock`] translation and opacity fade.
///
/// Defaults to [`FloatingEasing::PowerInOut(2.0)`], matching WPF's `PowerEase`
/// (`EasingMode.EaseInOut`, exponent `2.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FloatingEasing {
    /// Symmetric power ease-in-out `(t < 0.5 ? 0.5*(2t)^p : 1 - 0.5*(2(1-t))^p)`.
    PowerInOut(f32),
    /// Constant velocity linear interpolation.
    Linear,
    /// CSS ease-in (`Easing::EASE_IN`).
    EaseIn,
    /// CSS ease-out (`Easing::EASE_OUT`).
    EaseOut,
    /// CSS ease-in-out (`Easing::EASE_IN_OUT`).
    EaseInOut,
    /// Arbitrary Rune [`Easing`] curve (cubic-bezier, steps, or piecewise).
    Cubic(Easing),
}

impl Default for FloatingEasing {
    fn default() -> Self {
        Self::PowerInOut(2.0)
    }
}

impl FloatingEasing {
    /// Evaluates eased progress in `[0.0, 1.0]` for normalized elapsed fraction `t`.
    pub fn eval(self, t: f32) -> f32 {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
        match self {
            Self::PowerInOut(power) => {
                let p = if power.is_finite() && power > 0.0 { power } else { 2.0 };
                if t < 0.5 {
                    0.5 * (2.0 * t).powf(p)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - t)).powf(p)
                }
            }
            Self::Linear => t,
            Self::EaseIn => Easing::EASE_IN.eval(t),
            Self::EaseOut => Easing::EASE_OUT.eval(t),
            Self::EaseInOut => Easing::EASE_IN_OUT.eval(t),
            Self::Cubic(easing) => easing.eval(t),
        }
    }
}

#[derive(Clone)]
struct FloatingInstance {
    id: u64,
    scoped_key: String,
    start_xy: [f32; 2],
    to_xy: [f32; 2],
    started_at: f64,
    duration_secs: f64,
    easing: FloatingEasing,
    live_offset: Live<[f32; 2]>,
    live_opacity: Live<f32>,
}

impl FloatingInstance {
    fn progress(&self, now: f64) -> f32 {
        if self.duration_secs <= 0.0 {
            return 1.0;
        }
        let elapsed = (now - self.started_at).max(0.0);
        (elapsed / self.duration_secs).clamp(0.0, 1.0) as f32
    }

    fn is_finished(&self, now: f64) -> bool {
        self.duration_secs <= 0.0 || (now - self.started_at) >= self.duration_secs
    }

    fn sync_live(&self, now: f64) {
        let raw_t = self.progress(now);
        let k = self.easing.eval(raw_t);
        self.live_offset.set([self.to_xy[0] * k, self.to_xy[1] * k]);
        self.live_opacity.set((1.0 - k).clamp(0.0, 1.0));
    }
}

#[derive(Default)]
struct FloatingRegistry {
    instances: Vec<FloatingInstance>,
    slots_by_key: HashMap<String, Slot>,
}

impl FloatingRegistry {
    fn prune_expired(&mut self, now: f64) -> bool {
        let before = self.instances.len();
        self.instances.retain(|inst| !inst.is_finished(now));
        self.instances.len() != before
    }

    // Private helper spawning a floating animation instance from full config parameters.
    #[allow(clippy::too_many_arguments)]
    fn spawn(
        &mut self,
        scoped_key: String,
        origin_xy: [f32; 2],
        to_xy: [f32; 2],
        duration_secs: f64,
        easing: FloatingEasing,
        max_concurrent: usize,
        now: f64,
    ) {
        self.prune_expired(now);
        let cap = max_concurrent.max(1);
        let current_for_key = self
            .instances
            .iter()
            .filter(|inst| inst.scoped_key == scoped_key)
            .count();
        if current_for_key >= cap
            && let Some(oldest_pos) = self
                .instances
                .iter()
                .position(|inst| inst.scoped_key == scoped_key)
        {
            self.instances.remove(oldest_pos);
        }
        let id = NEXT_INSTANCE_ID.fetch_add(1, Ordering::Relaxed);
        let inst = FloatingInstance {
            id,
            scoped_key,
            start_xy: [
                if origin_xy[0].is_finite() { origin_xy[0] } else { 0.0 },
                if origin_xy[1].is_finite() { origin_xy[1] } else { 0.0 },
            ],
            to_xy: [
                if to_xy[0].is_finite() { to_xy[0] } else { 0.0 },
                if to_xy[1].is_finite() { to_xy[1] } else { -100.0 },
            ],
            started_at: if now.is_finite() { now } else { 0.0 },
            duration_secs: if duration_secs.is_finite() && duration_secs > 0.0 {
                duration_secs
            } else {
                0.0
            },
            easing,
            live_offset: Live::new([0.0, 0.0]),
            live_opacity: Live::new(1.0),
        };
        if inst.duration_secs > 0.0 {
            self.instances.push(inst);
        }
    }
}

#[derive(Clone)]
struct FloatingRegistryHandle(Rc<RefCell<FloatingRegistry>>);

impl Default for FloatingRegistryHandle {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(FloatingRegistry::default())))
    }
}

fn scoped_block_key(scope: &str, key: &str) -> String {
    let base = scope.trim_matches('/');
    let leaf = key.trim_start_matches('/');
    if base.is_empty() {
        leaf.to_owned()
    } else if leaf.is_empty() {
        base.to_owned()
    } else {
        format!("{base}/{leaf}")
    }
}

// Private store-backed spawner forwarding all floating-block animation options.
#[allow(clippy::too_many_arguments)]
fn spawn_with_config(
    store: &WidgetStore,
    scoped_key: String,
    origin_xy: [f32; 2],
    to_xy: [f32; 2],
    duration_secs: f64,
    easing: FloatingEasing,
    max_concurrent: usize,
    now: f64,
    slot: Option<Slot>,
) {
    let handle = store.get_or_insert_with("", REGISTRY_KEY, FloatingRegistryHandle::default);
    let mut reg = handle.0.borrow_mut();
    if let Some(s) = slot {
        reg.slots_by_key.insert(scoped_key.clone(), s);
    }
    reg.spawn(
        scoped_key,
        origin_xy,
        to_xy,
        duration_secs,
        easing,
        max_concurrent,
        now,
    );
    if reg.instances.is_empty() {
        reg.slots_by_key.clear();
        drop(reg);
        store.remove::<FloatingRegistryHandle>("", REGISTRY_KEY);
    }
}

/// Click-triggered floating feedback overlay.
///
/// Defaults (`to_x = 0.0`, `to_y = -100.0`, `duration = 2s`,
/// `horizontal_offset = 0.0`, `vertical_offset = 0.0`, `PowerInOut(2.0)` easing).
#[derive(Clone)]
pub struct FloatingBlock {
    key: String,
    content: Slot,
    to_x: f32,
    to_y: f32,
    duration_secs: f64,
    horizontal_offset: f32,
    vertical_offset: f32,
    easing: FloatingEasing,
    disabled: bool,
    max_concurrent: usize,
    respect_reduced_motion: bool,
    parts: PartModifiers<FloatingBlockPart>,
}

impl FloatingBlock {
    /// Creates a new [`FloatingBlock`] scoped by `key` rendering `content`.
    pub fn new(key: impl Into<String>, content: impl Into<Slot>) -> Self {
        Self {
            key: key.into(),
            content: content.into(),
            to_x: 0.0,
            to_y: -100.0,
            duration_secs: 2.0,
            horizontal_offset: 0.0,
            vertical_offset: 0.0,
            easing: FloatingEasing::default(),
            disabled: false,
            max_concurrent: DEFAULT_MAX_CONCURRENT,
            respect_reduced_motion: true,
            parts: PartModifiers::new(),
        }
    }

    /// Horizontal travel distance in logical points from the spawn position (default `0.0`).
    pub fn to_x(mut self, x: f32) -> Self {
        self.to_x = if x.is_finite() { x } else { 0.0 };
        self
    }

    /// Vertical travel distance in logical points from the spawn position (default `-100.0`).
    pub fn to_y(mut self, y: f32) -> Self {
        self.to_y = if y.is_finite() { y } else { -100.0 };
        self
    }

    /// Sets both `(to_x, to_y)` travel distances in logical points.
    pub fn to(self, x: f32, y: f32) -> Self {
        self.to_x(x).to_y(y)
    }

    /// Float animation duration (default `2s`).
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration_secs = duration.as_secs_f64().max(0.0);
        self
    }

    /// Float animation duration in seconds (default `2.0`).
    pub fn duration_secs(mut self, secs: f64) -> Self {
        self.duration_secs = if secs.is_finite() && secs > 0.0 { secs } else { 0.0 };
        self
    }

    /// Initial horizontal spawn offset relative to the pointer release coordinate (default `0.0`).
    pub fn horizontal_offset(mut self, offset: f32) -> Self {
        self.horizontal_offset = if offset.is_finite() { offset } else { 0.0 };
        self
    }

    /// Initial vertical spawn offset relative to the pointer release coordinate (default `0.0`).
    pub fn vertical_offset(mut self, offset: f32) -> Self {
        self.vertical_offset = if offset.is_finite() { offset } else { 0.0 };
        self
    }

    /// Sets both `(horizontal_offset, vertical_offset)` in logical points.
    pub fn offset(self, horizontal: f32, vertical: f32) -> Self {
        self.horizontal_offset(horizontal).vertical_offset(vertical)
    }

    /// Overrides the easing curve (default [`FloatingEasing::PowerInOut(2.0)`]).
    pub fn easing(mut self, easing: FloatingEasing) -> Self {
        self.easing = easing;
        self
    }

    /// Disables spawning new floating blocks when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Maximum simultaneous live floating instances per attached element key (default `64`).
    pub fn max_concurrent(mut self, max: usize) -> Self {
        self.max_concurrent = max.max(1);
        self
    }

    /// When `true` (default), `AntTheme::motion == false` suppresses spatial travel (`to = (0, 0)`)
    /// and clamps fade duration to `0.25s`.
    pub fn respect_reduced_motion(mut self, respect: bool) -> Self {
        self.respect_reduced_motion = respect;
        self
    }

    /// Appends a root wrapper modifier.
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    /// Appends a sub-part modifier (`Root` or `Block`).
    pub fn map_part(
        mut self,
        part: FloatingBlockPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    /// Merges semantic [`PartModifiers<FloatingBlockPart>`].
    pub fn parts(mut self, parts: PartModifiers<FloatingBlockPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Attaches click-triggered floating feedback onto `target` while preserving `target`'s
    /// existing `on_press` behavior and `<Wave />` halo, and mounts active floating blocks into
    /// `cx.push_message(...)`.
    pub fn attach(self, cx: &UiCtx, mut target: El) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scoped_key = cx.scoped_key(&self.key);
        let trigger_key = target
            .key_ref()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{}-trigger", self.key));
        if target.key_ref().is_none() {
            target = target.key(trigger_key.clone());
        }

        let reduced = !theme.motion && self.respect_reduced_motion;
        let eff_to = if reduced {
            [0.0, 0.0]
        } else {
            [self.to_x, self.to_y]
        };
        let eff_dur = if reduced {
            self.duration_secs.min(REDUCED_MOTION_DURATION_CAP_SECS)
        } else {
            self.duration_secs
        };

        if !self.disabled && eff_dur > 0.0 {
            let st_c = store.clone();
            let sk_c = scoped_key.clone();
            let trig_c = trigger_key.clone();
            let h_off = self.horizontal_offset;
            let v_off = self.vertical_offset;
            let easing = self.easing;
            let max_c = self.max_concurrent;
            let slot_snap = self.content.clone();

            target = target.chain_on_press(TxHandler::from_erased(move |_, tx| {
                let now = tx.clock();
                if let Some(pt) = tx.press_point() {
                    let origin = [pt.window_x + h_off, pt.window_y + v_off];
                    spawn_with_config(
                        &st_c,
                        sk_c.clone(),
                        origin,
                        eff_to,
                        eff_dur,
                        easing,
                        max_c,
                        now,
                        Some(slot_snap.clone()),
                    );
                    tx.wake_after(Duration::ZERO);
                } else {
                    let st_k = st_c.clone();
                    let sk_k = sk_c.clone();
                    let slot_k = slot_snap.clone();
                    tx.read_layout_erased(trig_c.clone(), move |_, rect, tx| {
                        if let Some([rx, ry, rw, rh]) = rect {
                            let origin = [rx + rw * 0.5 + h_off, ry + rh * 0.5 + v_off];
                            spawn_with_config(
                                &st_k,
                                sk_k,
                                origin,
                                eff_to,
                                eff_dur,
                                easing,
                                max_c,
                                tx.clock(),
                                Some(slot_k),
                            );
                            tx.wake_after(Duration::ZERO);
                        }
                    });
                }
            }));
        }

        if let Some(handle) = store.get::<FloatingRegistryHandle>("", REGISTRY_KEY) {
            let instances: Vec<FloatingInstance> = {
                let reg = handle.0.borrow();
                reg.instances
                    .iter()
                    .filter(|inst| inst.scoped_key == scoped_key)
                    .cloned()
                    .collect()
            };
            for inst in instances {
                let rendered = self
                    .content
                    .render_styled(cx, theme.font_base(), theme.color_text);
                let block = el()
                    .key(format!("{}/float-{}", self.key, inst.id))
                    .absolute(inst.start_xy[0], inst.start_xy[1])
                    .w_fit()
                    .h_fit()
                    .inert()
                    .a11y_hidden()
                    .transition(Transition::none())
                    .live_offset(&inst.live_offset)
                    .live_opacity(&inst.live_opacity)
                    .child(rendered);
                let block = self.parts.apply_part(FloatingBlockPart::Block, block, theme);
                cx.push_message(block);
            }
        }

        let target = self.parts.apply_part(FloatingBlockPart::Root, target, theme);
        self.parts.apply_root(target, theme)
    }

    /// Wraps arbitrary non-interactive `child` content in a clickable container (`keyboard_focus_only`
    /// + pointer cursor) and attaches floating block behavior onto it.
    pub fn build_area(self, cx: &UiCtx, child: El) -> El {
        let area = el()
            .key(format!("{}-trigger", self.key))
            .role("button")
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .child(child);
        self.attach(cx, area)
    }

    /// Imperatively spawns a floating block instance for `(scope, key)` using `tx.clock()`
    /// (paired with a mounted [`FloatingBlock`] or [`Self::mount_imperative`]).
    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        store: &WidgetStore,
        scope: &str,
        key: &str,
        origin_xy: [f32; 2],
        to_xy: [f32; 2],
        duration_secs: f64,
        easing: FloatingEasing,
        tx: &mut Tx,
    ) {
        Self::trigger_at(
            store,
            scope,
            key,
            origin_xy,
            to_xy,
            duration_secs,
            easing,
            tx.clock(),
        );
        tx.wake_after(Duration::ZERO);
    }

    /// Deterministic test/imperative spawn at explicit timestamp `now` (seconds).
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_at(
        store: &WidgetStore,
        scope: &str,
        key: &str,
        origin_xy: [f32; 2],
        to_xy: [f32; 2],
        duration_secs: f64,
        easing: FloatingEasing,
        now: f64,
    ) {
        let sk = scoped_block_key(scope, key);
        spawn_with_config(
            store,
            sk,
            origin_xy,
            to_xy,
            duration_secs,
            easing,
            DEFAULT_MAX_CONCURRENT,
            now,
            None,
        );
    }

    /// Mounts imperatively triggered blocks (if any) for `(cx.scope(), key)` using `content` when
    /// no clickable `target` element is attached.
    pub fn mount_imperative(cx: &UiCtx, key: &str, content: &Slot) {
        let theme = cx.theme();
        let scoped_key = cx.scoped_key(key);
        let Some(handle) = cx.store().get::<FloatingRegistryHandle>("", REGISTRY_KEY) else {
            return;
        };
        let instances: Vec<FloatingInstance> = {
            let reg = handle.0.borrow();
            reg.instances
                .iter()
                .filter(|inst| inst.scoped_key == scoped_key)
                .cloned()
                .collect()
        };
        for inst in instances {
            let rendered = content.render_styled(cx, theme.font_base(), theme.color_text);
            let block = el()
                .key(format!("{key}/float-{}", inst.id))
                .absolute(inst.start_xy[0], inst.start_xy[1])
                .w_fit()
                .h_fit()
                .inert()
                .a11y_hidden()
                .transition(Transition::none())
                .live_offset(&inst.live_offset)
                .live_opacity(&inst.live_opacity)
                .child(rendered);
            cx.push_message(block);
        }
    }

    /// Advances all active [`FloatingBlock`] instances at `now` seconds from `AppSpec::poll`.
    ///
    /// Updates `Live<[f32; 2]>` offsets and `Live<f32>` opacities in-place (`false` return = zero
    /// view rebuilds while animating), schedules `tx.wake_after(Duration::ZERO)` while active,
    /// and returns `true` ONLY when expired instances are removed so `view()` unmounts them
    /// cleanly and settles back to `0` FPS idle.
    pub fn tick(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
        let Some(handle) = store.get::<FloatingRegistryHandle>("", REGISTRY_KEY) else {
            return false;
        };
        let (removed_any, still_active) = {
            let mut reg = handle.0.borrow_mut();
            let removed = reg.prune_expired(now);
            for inst in &reg.instances {
                inst.sync_live(now);
            }
            let alive = !reg.instances.is_empty();
            if !alive {
                reg.slots_by_key.clear();
            }
            (removed, alive)
        };
        if still_active {
            tx.wake_after(Duration::ZERO);
        } else {
            store.remove::<FloatingRegistryHandle>("", REGISTRY_KEY);
        }
        removed_any
    }

    /// Returns the number of currently active floating instances for `(scope, key)`.
    pub fn active_count(store: &WidgetStore, scope: &str, key: &str) -> usize {
        let Some(handle) = store.get::<FloatingRegistryHandle>("", REGISTRY_KEY) else {
            return 0;
        };
        let sk = scoped_block_key(scope, key);
        let reg = handle.0.borrow();
        reg.instances.iter().filter(|i| i.scoped_key == sk).count()
    }

    /// Returns the total number of active floating instances across all scopes/keys in `store`.
    pub fn total_active_count(store: &WidgetStore) -> usize {
        let Some(handle) = store.get::<FloatingRegistryHandle>("", REGISTRY_KEY) else {
            return 0;
        };
        handle.0.borrow().instances.len()
    }

    /// Immediately clears all active floating instances from `store`.
    pub fn clear(store: &WidgetStore) {
        if let Some(handle) = store.get::<FloatingRegistryHandle>("", REGISTRY_KEY) {
            let mut reg = handle.0.borrow_mut();
            reg.instances.clear();
            reg.slots_by_key.clear();
        }
        store.remove::<FloatingRegistryHandle>("", REGISTRY_KEY);
    }
}

/// Convenience wrapper area binding a [`FloatingBlock`] around a child subtree.
pub struct FloatingBlockArea {
    target: El,
    block: FloatingBlock,
    wrap_clickable: bool,
}

impl FloatingBlockArea {
    /// Wraps `target` in a clickable [`FloatingBlock`] host with default `""` content until set.
    pub fn new(key: impl Into<String>, target: El) -> Self {
        Self {
            target,
            block: FloatingBlock::new(key, ""),
            wrap_clickable: true,
        }
    }

    /// Sets the floating content slot.
    pub fn content(mut self, content: impl Into<Slot>) -> Self {
        self.block.content = content.into();
        self
    }

    pub fn to_x(mut self, x: f32) -> Self {
        self.block = self.block.to_x(x);
        self
    }

    pub fn to_y(mut self, y: f32) -> Self {
        self.block = self.block.to_y(y);
        self
    }

    pub fn to(mut self, x: f32, y: f32) -> Self {
        self.block = self.block.to(x, y);
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.block = self.block.duration(duration);
        self
    }

    pub fn duration_secs(mut self, secs: f64) -> Self {
        self.block = self.block.duration_secs(secs);
        self
    }

    pub fn horizontal_offset(mut self, offset: f32) -> Self {
        self.block = self.block.horizontal_offset(offset);
        self
    }

    pub fn vertical_offset(mut self, offset: f32) -> Self {
        self.block = self.block.vertical_offset(offset);
        self
    }

    pub fn offset(mut self, horizontal: f32, vertical: f32) -> Self {
        self.block = self.block.offset(horizontal, vertical);
        self
    }

    pub fn easing(mut self, easing: FloatingEasing) -> Self {
        self.block = self.block.easing(easing);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.block = self.block.disabled(disabled);
        self
    }

    pub fn max_concurrent(mut self, max: usize) -> Self {
        self.block = self.block.max_concurrent(max);
        self
    }

    pub fn respect_reduced_motion(mut self, respect: bool) -> Self {
        self.block = self.block.respect_reduced_motion(respect);
        self
    }

    /// Attaches directly to `target` without adding a clickable focus wrapper (useful when
    /// `target` is already an interactive `Button`).
    pub fn attach_directly(mut self, direct: bool) -> Self {
        self.wrap_clickable = !direct;
        self
    }

    /// Builds the wrapped [`El`] and emits active floating blocks via `cx.push_message(...)`.
    pub fn build(self, cx: &UiCtx) -> El {
        if self.wrap_clickable {
            self.block.build_area(cx, self.target)
        } else {
            self.block.attach(cx, self.target)
        }
    }
}

/// Extension trait adding `.with_floating_block(&cx, block)` directly onto any [`El`].
pub trait FloatingBlockExt {
    fn with_floating_block(self, cx: &UiCtx, block: FloatingBlock) -> El;
}

impl FloatingBlockExt for El {
    fn with_floating_block(self, cx: &UiCtx, block: FloatingBlock) -> El {
        block.attach(cx, self)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rune::{Key, KeyEvent, Tx, col, el, text};

    use super::*;
    use antd_primitives::testing::RuneTestHarness;
    use antd_primitives::testing::assertions::{
        assert_no_duplicate_keys, assert_no_sticky_mouse_focus,
    };
    use antd_primitives::testing::drivers::key_center;
    use antd_tokens::theme::ConfigProvider;

    #[derive(Default)]
    struct PollStoreState {
        store: Option<WidgetStore>,
        clicks: usize,
    }

    fn poll_floating(s: &mut PollStoreState, now: f64, tx: &mut Tx) -> bool {
        s.store
            .as_ref()
            .is_some_and(|st| FloatingBlock::tick(st, now, tx))
    }

    #[test]
    fn power_in_out_easing_matches_wpf_power_ease() {
        let ease = FloatingEasing::PowerInOut(2.0);
        assert!((ease.eval(0.0) - 0.0).abs() < 1e-6);
        assert!((ease.eval(0.25) - 0.125).abs() < 1e-6);
        assert!((ease.eval(0.5) - 0.5).abs() < 1e-6);
        assert!((ease.eval(0.75) - 0.875).abs() < 1e-6);
        assert!((ease.eval(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pointer_click_preserves_target_press_spawns_offsets_animates_and_idles() {
        let mut h = RuneTestHarness::new(
            PollStoreState::default(),
            |_, ui| {
                let btn = el()
                    .key("like-btn")
                    .size(180.0, 40.0)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(|s: &mut PollStoreState| s.clicks += 1);
                FloatingBlock::new("fb-like", Slot::el(text("+1").key("fb-glyph")))
                    .duration(Duration::from_secs(1))
                    .offset(12.0, -20.0)
                    .to(50.0, -80.0)
                    .attach(ui, btn)
                    .key("like-btn")
            },
            (400.0, 300.0),
        );
        h.state_mut().store = Some(h.store());
        h.runtime_mut().poll = Some(poll_floating);
        h.step(0.0);

        let baseline_store = h.store().active_entry_count();
        assert_eq!(baseline_store, 0);
        assert!(h.next_wake().is_none(), "must start idle at 0 FPS");

        // Click at (90.0, 20.0) inside `like-btn` ([0..180, 0..40]).
        h.click_at(90.0, 20.0);
        assert_eq!(h.state().clicks, 1, "existing on_press must remain intact");
        assert_no_sticky_mouse_focus(h.runtime());
        assert_no_duplicate_keys(h.runtime());

        let store = h.store();
        assert_eq!(FloatingBlock::active_count(&store, "", "fb-like"), 1);

        let spawned: Vec<_> = h
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("fb-like/float-"))
            })
            .collect();
        assert_eq!(spawned.len(), 1);
        let r0 = spawned[0].rect;
        // Pointer click (90, 20) + offset (12, -20) => start at (102, 0), before motion advances.
        assert!((r0[0] - 102.0).abs() < 2.0, "expected x~102, got {:?}", r0);
        assert!((r0[1] - 0.0).abs() < 2.0, "expected y~0, got {:?}", r0);
        assert!(spawned[0].opacity > 0.9, "spawn opacity should start near 1.0");

        // Advance 0.5s (30 frames at 1/60): PowerInOut(2.0) at t=0.5 gives k=0.5 => offset (25, -40), opacity 0.5.
        h.pump_frames(30, 1.0 / 60.0);
        let mid = h
            .elements()
            .into_iter()
            .find(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("fb-like/float-"))
            })
            .expect("mid-flight floating block");
        assert!(
            (mid.rect[0] - 127.0).abs() < 4.5,
            "mid x expected ~127, got {:?}",
            mid.rect
        );
        assert!(
            (mid.rect[1] - (-40.0)).abs() < 4.5,
            "mid y expected ~-40, got {:?}",
            mid.rect
        );
        assert!(
            (mid.opacity - 0.5).abs() < 0.08,
            "mid opacity expected ~0.5, got {}",
            mid.opacity
        );

        // Advance past 1.0s duration: block expires, unmounts without ghosting, and returns to 0 FPS idle.
        h.pump_frames(35, 1.0 / 60.0);
        assert_eq!(FloatingBlock::total_active_count(&store), 0);
        assert!(
            h.elements().into_iter().all(|e| {
                !e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("fb-like/float-"))
            }),
            "expired floating block must unmount cleanly without ghosting"
        );
        assert!(h.next_wake().is_none(), "must return to 0 FPS idle after expiry");
        h.pump_grace_epochs(1.0 / 60.0);
        h.assert_store_gc_clean(baseline_store);
    }

    #[test]
    fn rapid_spawns_keep_unique_keys_and_cap_concurrent_instances() {
        let mut h = RuneTestHarness::new(
            PollStoreState::default(),
            |_, ui| {
                FloatingBlockArea::new("fb-cap", col().size(120.0, 40.0).child(text("Tap")))
                    .content("Good")
                    .max_concurrent(3)
                    .duration_secs(2.0)
                    .build(ui)
            },
            (300.0, 200.0),
        );
        let store = h.store();
        h.state_mut().store = Some(store.clone());
        h.runtime_mut().poll = Some(poll_floating);
        h.step(0.0);

        for _ in 0..5 {
            h.click_key("fb-cap-trigger");
        }
        assert_eq!(FloatingBlock::active_count(&store, "", "fb-cap"), 3);
        assert_no_duplicate_keys(h.runtime());

        let live_blocks: Vec<_> = h
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("fb-cap/float-"))
            })
            .collect();
        assert_eq!(live_blocks.len(), 3);
    }

    #[test]
    fn keyboard_activation_spawns_at_element_center() {
        let mut h = RuneTestHarness::new(
            PollStoreState::default(),
            |_, ui| {
                el()
                    .key("kb-host")
                    .size(200.0, 60.0)
                    .child(
                        FloatingBlockArea::new("fb-kb", el().size(100.0, 40.0).child(text("Go")))
                            .content("OK")
                            .build(ui),
                    )
            },
            (300.0, 200.0),
        );
        let store = h.store();
        h.state_mut().store = Some(store.clone());
        h.runtime_mut().poll = Some(poll_floating);
        h.step(0.0);

        h.press_key(Key::Tab);
        h.runtime_mut().key(KeyEvent::from(Key::Enter));
        h.step(0.0);

        assert_eq!(FloatingBlock::active_count(&store, "", "fb-kb"), 1);
        let spawned = h
            .elements()
            .into_iter()
            .find(|e| {
                !e.exiting
                    && e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("fb-kb/float-"))
            })
            .expect("keyboard activation should spawn floating block");
        // Spawn origin matches element layout center directly.
        let (cx, cy) = key_center(h.runtime(), "fb-kb-trigger");
        assert!((spawned.rect[0] - cx).abs() < 2.0, "got {:?}, expected ({cx}, {cy})", spawned.rect);
        assert!((spawned.rect[1] - cy).abs() < 2.0, "got {:?}, expected ({cx}, {cy})", spawned.rect);
    }

    #[test]
    fn reduced_motion_and_dual_store_isolation_hold() {
        let mut h_a = RuneTestHarness::new(
            PollStoreState::default(),
            |_, ui| {
                FloatingBlock::new("fb-iso", "A")
                    .to(80.0, -120.0)
                    .duration_secs(2.0)
                    .build_area(ui, text("A"))
            },
            (240.0, 160.0),
        );
        let mut h_b = RuneTestHarness::new(
            PollStoreState::default(),
            |_, ui| {
                FloatingBlock::new("fb-iso", "B")
                    .to(80.0, -120.0)
                    .duration_secs(2.0)
                    .build_area(ui, text("B"))
            },
            (240.0, 160.0),
        );
        h_b.set_theme(ConfigProvider::new().motion(false).resolve());

        let store_a = h_a.store();
        let store_b = h_b.store();
        h_a.state_mut().store = Some(store_a.clone());
        h_b.state_mut().store = Some(store_b.clone());
        h_a.runtime_mut().poll = Some(poll_floating);
        h_b.runtime_mut().poll = Some(poll_floating);
        h_a.step(0.0);
        h_b.step(0.0);

        h_a.click_key("fb-iso-trigger");
        assert_eq!(FloatingBlock::active_count(&store_a, "", "fb-iso"), 1);
        assert_eq!(FloatingBlock::active_count(&store_b, "", "fb-iso"), 0);

        h_b.click_key("fb-iso-trigger");
        let before = h_b
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("fb-iso/float-")))
            .unwrap()
            .rect;
        h_b.pump_frames(6, 1.0 / 60.0);
        let mid = h_b
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref().is_some_and(|k| k.starts_with("fb-iso/float-")))
            .unwrap()
            .rect;
        assert!(
            (mid[0] - before[0]).abs() < 0.1 && (mid[1] - before[1]).abs() < 0.1,
            "reduced motion must suppress spatial flight: before={before:?} mid={mid:?}"
        );
        h_b.pump_frames(15, 1.0 / 60.0);
        assert_eq!(
            FloatingBlock::active_count(&store_b, "", "fb-iso"),
            0,
            "reduced motion fade must settle cleanly within 0.25s"
        );
        assert!(h_b.next_wake().is_none());
    }
}
