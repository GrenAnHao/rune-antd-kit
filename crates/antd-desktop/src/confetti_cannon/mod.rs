//! Particle confetti cannon (`ConfettiCannon`) and clipped container (`ConfettiCannonContainer`),
//! ported 1:1 from HandyControls `ConfettiCannon` / `canvas-confetti`.
//!
//! Particles simulate 2D ballistic velocity, exponential drag (`decay`), gravity, horizontal
//! `drift`, 3D ribbon `wobble` & `tilt`, and 3 shapes (`Square`, `Circle`, `Star`), packed into
//! a single hardware-antialiased triangle mesh via `canvas_with_live` + `LiveRev` so display-rate
//! animation runs with zero `view()` rebuilds and returns strictly to `0` FPS idle once settled.

mod container;
mod emitters;
pub mod physics;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{El, LiveRev, Transition, Tx, canvas_with_live};

use antd_primitives::context::UiCtx;
use antd_primitives::store::WidgetStore;

pub use container::{ConfettiCannonContainer, ConfettiCannonPart};
pub use emitters::ConfettiEmitterSpec;
pub use physics::{
    ConfettiOptions, ConfettiShape, MAX_PARTICLES_PER_CANNON, default_confetti_colors,
};

use emitters::{DelayedBurst, EmitterRuntime};
use physics::{ConfettiParticle, ConfettiRng, build_confetti_shape};

const REGISTRY_KEY: &str = "__antd_desktop_confetti_registry";
const SIZE_KEY_PREFIX: &str = "__antd_desktop_confetti_size:";
const MOTION_OFF_KEY_PREFIX: &str = "__antd_desktop_confetti_motion_off:";

static NEXT_SEED_SEQ: AtomicU64 = AtomicU64::new(0x517C_C1B7_2722_0A95);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConfettiCanvasSize(pub(crate) [f32; 2]);

#[derive(Clone, Copy, Debug)]
struct ConfettiMotionSuppressed;

pub(crate) fn size_store_key(token: Option<&str>) -> String {
    format!("{SIZE_KEY_PREFIX}{}", token.unwrap_or(""))
}

fn motion_suppressed_key(token: Option<&str>) -> String {
    format!("{MOTION_OFF_KEY_PREFIX}{}", token.unwrap_or(""))
}

pub(crate) fn set_motion_suppressed(store: &WidgetStore, token: Option<&str>, suppressed: bool) {
    let key = motion_suppressed_key(token);
    if suppressed {
        store.set("", &key, ConfettiMotionSuppressed);
    } else {
        store.remove::<ConfettiMotionSuppressed>("", &key);
    }
}

fn is_motion_suppressed(store: &WidgetStore, token: Option<&str>) -> bool {
    let norm = token.filter(|t| !t.is_empty());
    store
        .get::<ConfettiMotionSuppressed>("", &motion_suppressed_key(norm))
        .is_some()
}

pub(crate) fn next_rng_seed(opt_seed: Option<u64>, clock_hint: f64) -> u64 {
    if let Some(s) = opt_seed {
        return s;
    }
    let seq = NEXT_SEED_SEQ.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    seq ^ clock_hint.to_bits().rotate_left(17)
}

#[derive(Clone)]
struct PendingBurst {
    options: ConfettiOptions,
    queued_at: f64,
}

struct CannonSlot {
    live_rev: LiveRev,
    particles: VecDeque<ConfettiParticle>,
    pending_bursts: Vec<PendingBurst>,
    known_size: Option<[f32; 2]>,
    last_step_at: Option<f64>,
    rng: ConfettiRng,
}

impl CannonSlot {
    fn new(seed: u64) -> Self {
        Self {
            live_rev: LiveRev::new(),
            particles: VecDeque::new(),
            pending_bursts: Vec::new(),
            known_size: None,
            last_step_at: None,
            rng: ConfettiRng::new(seed),
        }
    }

    fn is_active(&self) -> bool {
        !self.particles.is_empty() || !self.pending_bursts.is_empty()
    }

    fn push_burst(&mut self, options: ConfettiOptions, now: f64, known_size: Option<[f32; 2]>) {
        if let Some(sz) = known_size.filter(|s| s[0] > 0.0 && s[1] > 0.0) {
            self.known_size = Some(sz);
            self.spawn_now(&options, sz);
        } else if let Some(sz) = self.known_size.filter(|s| s[0] > 0.0 && s[1] > 0.0) {
            self.spawn_now(&options, sz);
        } else {
            self.pending_bursts.push(PendingBurst {
                options,
                queued_at: now,
            });
        }
        if self.last_step_at.is_none() {
            self.last_step_at = Some(now);
        }
        self.live_rev.bump();
    }

    fn materialize_pending(&mut self, size: [f32; 2], now: f64) -> bool {
        if size[0] <= 0.0 || size[1] <= 0.0 {
            return false;
        }
        self.known_size = Some(size);
        if self.pending_bursts.is_empty() {
            return false;
        }
        let bursts = std::mem::take(&mut self.pending_bursts);
        for burst in bursts {
            let start_count = self.particles.len();
            self.spawn_now(&burst.options, size);
            let elapsed = (now - burst.queued_at).clamp(0.0, 0.1);
            if elapsed > 0.0 {
                for p in self.particles.iter_mut().skip(start_count) {
                    p.step(elapsed, &mut self.rng);
                }
            }
        }
        self.particles.retain(|p| !p.is_completed());
        true
    }

    fn spawn_now(&mut self, options: &ConfettiOptions, size: [f32; 2]) {
        if options.particle_count == 0 {
            return;
        }
        if let Some(seed) = options.seed {
            self.rng = ConfettiRng::new(seed);
        }
        let fallback_colors;
        let colors = if options.colors.is_empty() {
            fallback_colors = default_confetti_colors();
            fallback_colors.as_slice()
        } else {
            options.colors.as_slice()
        };
        let fallback_shapes = [ConfettiShape::Square, ConfettiShape::Circle];
        let shapes = if options.shapes.is_empty() {
            &fallback_shapes[..]
        } else {
            options.shapes.as_slice()
        };

        for idx in 0..options.particle_count {
            if self.particles.len() >= MAX_PARTICLES_PER_CANNON {
                self.particles.pop_front();
            }
            let particle =
                ConfettiParticle::spawn(options, idx, size, colors, shapes, &mut self.rng);
            self.particles.push_back(particle);
        }
    }

    fn step(&mut self, now: f64) {
        if let Some(sz) = self.known_size {
            self.materialize_pending(sz, now);
        }
        let prev = self.last_step_at.unwrap_or(now);
        let dt = (now - prev).max(0.0);
        self.last_step_at = Some(now);
        if dt > 0.0 && !self.particles.is_empty() {
            for p in &mut self.particles {
                p.step(dt, &mut self.rng);
            }
            self.particles.retain(|p| !p.is_completed());
        }
        if self.is_active() {
            self.live_rev.bump();
        }
    }
}

#[derive(Default)]
struct ConfettiRegistry {
    cannons: HashMap<Option<String>, CannonSlot>,
    delayed: Vec<DelayedBurst>,
    emitters: HashMap<String, EmitterRuntime>,
    active_tokens_snapshot: BTreeSet<Option<String>>,
}

impl ConfettiRegistry {
    fn is_completely_idle(&self) -> bool {
        self.delayed.is_empty()
            && self.emitters.is_empty()
            && !self.cannons.values().any(CannonSlot::is_active)
    }

    fn active_tokens(&self) -> BTreeSet<Option<String>> {
        self.cannons
            .iter()
            .filter_map(|(tok, slot)| slot.is_active().then_some(tok.clone()))
            .collect()
    }
}

#[derive(Clone)]
struct ConfettiRegistryHandle(Rc<RefCell<ConfettiRegistry>>);

impl Default for ConfettiRegistryHandle {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(ConfettiRegistry::default())))
    }
}

fn known_size_in_store(store: &WidgetStore, token: Option<&str>) -> Option<[f32; 2]> {
    store
        .get::<ConfettiCanvasSize>("", &size_store_key(token))
        .map(|s| s.0)
        .filter(|s| s[0] > 0.0 && s[1] > 0.0)
}

fn enqueue_burst(store: &WidgetStore, options: ConfettiOptions, now: f64) {
    let tok = options.token.clone().filter(|t| !t.is_empty());
    let known = known_size_in_store(store, tok.as_deref());
    let handle = store.get_or_insert_with("", REGISTRY_KEY, ConfettiRegistryHandle::default);
    let mut reg = handle.0.borrow_mut();
    let seed = next_rng_seed(options.seed, now);
    let slot = reg
        .cannons
        .entry(tok)
        .or_insert_with(|| CannonSlot::new(seed));
    slot.push_burst(options, now, known);
}

pub(crate) fn clear_token(store: &WidgetStore, token: Option<&str>) {
    let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
        return;
    };
    let should_remove = {
        let mut reg = handle.0.borrow_mut();
        reg.cannons.remove(&token.map(str::to_owned));
        reg.delayed.retain(|d| d.options.token.as_deref() != token);
        reg.emitters
            .retain(|_, em| em.spec.target_token() != token);
        reg.active_tokens_snapshot = reg.active_tokens();
        reg.is_completely_idle()
    };
    if should_remove {
        store.remove::<ConfettiRegistryHandle>("", REGISTRY_KEY);
    }
}

pub(crate) fn mount_cannon_canvas(
    cx: &UiCtx,
    token: Option<&str>,
    key_prefix: &str,
    fill_parent: bool,
) -> Option<El> {
    let store = cx.store();
    let handle = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY)?;
    let tok_key = token.filter(|t| !t.is_empty()).map(str::to_owned);
    let live_rev = {
        let mut reg = handle.0.borrow_mut();
        let live_rev = {
            let slot = reg.cannons.get(&tok_key)?;
            if !slot.is_active() {
                return None;
            }
            slot.live_rev.clone()
        };
        reg.active_tokens_snapshot.insert(tok_key.clone());
        live_rev
    };

    let handle_c = handle.clone();
    let tok_c = tok_key.clone();
    let store_c = store.clone();
    let mut canvas_el = canvas_with_live(&live_rev, move |size, _scale, shape| {
        if size[0] > 0.0 && size[1] > 0.0 {
            store_c.set("", &size_store_key(tok_c.as_deref()), ConfettiCanvasSize(size));
        }
        let mut reg = handle_c.0.borrow_mut();
        if let Some(slot) = reg.cannons.get_mut(&tok_c) {
            let clock_hint = slot.last_step_at.unwrap_or(0.0);
            slot.materialize_pending(size, clock_hint);
            let (front, back) = slot.particles.as_slices();
            if back.is_empty() {
                build_confetti_shape(front, size, shape)
            } else {
                let all: Vec<ConfettiParticle> =
                    front.iter().chain(back.iter()).cloned().collect();
                build_confetti_shape(&all, size, shape)
            }
        } else {
            let mut s = shape;
            s.clear();
            s
        }
    })
    .key(format!("{key_prefix}/canvas"))
    .inert()
    .a11y_hidden()
    .transition(Transition::none());

    if fill_parent {
        canvas_el = canvas_el.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    }

    let st_lay = store.clone();
    let tok_lay = tok_key;
    canvas_el = canvas_el.on_layout_any(move |rect, tx| {
        if rect[2] > 0.0 && rect[3] > 0.0 {
            st_lay.set(
                "",
                &size_store_key(tok_lay.as_deref()),
                ConfettiCanvasSize([rect[2], rect[3]]),
            );
        }
        tx.live_only();
    });

    Some(canvas_el)
}

/// Particle confetti cannon API mirroring HandyControls `ConfettiCannon`.
pub struct ConfettiCannon;

impl ConfettiCannon {
    /// Fires a burst using `options` at `tx.clock()` and schedules display-rate animation ticks.
    pub fn fire(store: &WidgetStore, options: ConfettiOptions, tx: &mut Tx) {
        if is_motion_suppressed(store, options.token.as_deref()) {
            return;
        }
        enqueue_burst(store, options, tx.clock());
        tx.wake_after(Duration::ZERO);
    }

    /// Fires a default burst (`50` particles from `[0.5, 0.5]`, `spread = 45°`, `angle = 90°`).
    pub fn fire_default(store: &WidgetStore, tx: &mut Tx) {
        Self::fire(store, ConfettiOptions::default(), tx);
    }

    /// Schedules a delayed burst `delay_secs` later (used for `Stars` multi-wave bursts).
    pub fn fire_delayed(
        store: &WidgetStore,
        delay_secs: f64,
        options: ConfettiOptions,
        tx: &mut Tx,
    ) {
        if is_motion_suppressed(store, options.token.as_deref()) {
            return;
        }
        let delay = if delay_secs.is_finite() && delay_secs > 0.0 {
            delay_secs
        } else {
            0.0
        };
        if delay <= 0.0 {
            Self::fire(store, options, tx);
            return;
        }
        let handle = store.get_or_insert_with("", REGISTRY_KEY, ConfettiRegistryHandle::default);
        handle.0.borrow_mut().delayed.push(DelayedBurst {
            due_at: tx.clock() + delay,
            options,
        });
        tx.wake_after(Duration::ZERO);
    }

    /// Deterministic test/imperative trigger at explicit timestamp `now` (seconds).
    pub fn fire_at(store: &WidgetStore, options: ConfettiOptions, now: f64) {
        enqueue_burst(store, options, now);
    }

    /// Deterministic test/imperative trigger with an explicit canvas `[width, height]`.
    pub fn fire_with_size_at(
        store: &WidgetStore,
        options: ConfettiOptions,
        size: [f32; 2],
        now: f64,
    ) {
        let tok = options.token.clone().filter(|t| !t.is_empty());
        if size[0] > 0.0 && size[1] > 0.0 {
            store.set("", &size_store_key(tok.as_deref()), ConfettiCanvasSize(size));
        }
        enqueue_burst(store, options, now);
    }

    /// HandyControls `Basic Cannon` preset (`particle_count = 100, spread = 70, origin = [0.5, 0.6]`).
    pub fn fire_basic(store: &WidgetStore, tx: &mut Tx) {
        Self::fire(
            store,
            ConfettiOptions::new()
                .particle_count(100)
                .spread(70.0)
                .origin(0.5, 0.6),
            tx,
        );
    }

    /// HandyControls `Random Direction` preset (`angle ∈ [55, 125], spread ∈ [50, 70], count ∈ [50, 100]`).
    pub fn fire_random_direction(store: &WidgetStore, tx: &mut Tx) {
        let mut rng = ConfettiRng::new(next_rng_seed(None, tx.clock()));
        Self::fire(
            store,
            ConfettiOptions::new()
                .angle(rng.next_range(55.0, 125.0))
                .spread(rng.next_range(50.0, 70.0))
                .particle_count(rng.next_range(50.0, 100.0) as usize)
                .origin(0.5, 0.6),
            tx,
        );
    }

    /// HandyControls `Realistic Look` 5-layer burst (`total = 200`).
    pub fn fire_realistic(store: &WidgetStore, tx: &mut Tx) {
        const TOTAL: f32 = 200.0;
        let waves = [
            (0.25, ConfettiOptions::new().spread(26.0).start_velocity(55.0)),
            (0.20, ConfettiOptions::new().spread(60.0)),
            (
                0.35,
                ConfettiOptions::new()
                    .spread(100.0)
                    .decay(0.91)
                    .scalar(0.8),
            ),
            (
                0.10,
                ConfettiOptions::new()
                    .spread(120.0)
                    .start_velocity(25.0)
                    .decay(0.92)
                    .scalar(1.2),
            ),
            (0.10, ConfettiOptions::new().spread(120.0).start_velocity(45.0)),
        ];
        for (ratio, opts) in waves {
            let count = (TOTAL * ratio).floor() as usize;
            Self::fire(store, opts.particle_count(count), tx);
        }
    }

    /// HandyControls `Stars` 3-wave delayed preset (`0ms`, `100ms`, `200ms`).
    pub fn fire_stars(store: &WidgetStore, tx: &mut Tx) {
        let star_colors = ["#FFE400", "#FFBD00", "#E89400", "#FFCA6C", "#FDFFB8"];
        for delay in [0.0, 0.1, 0.2] {
            Self::fire_delayed(
                store,
                delay,
                ConfettiOptions::new()
                    .spread(360.0)
                    .ticks(50)
                    .gravity(0.0)
                    .decay(0.94)
                    .start_velocity(30.0)
                    .hex_colors(&star_colors)
                    .particle_count(40)
                    .scalar(1.2)
                    .shapes([ConfettiShape::Star]),
                tx,
            );
            Self::fire_delayed(
                store,
                delay,
                ConfettiOptions::new()
                    .spread(360.0)
                    .ticks(50)
                    .gravity(0.0)
                    .decay(0.94)
                    .start_velocity(30.0)
                    .hex_colors(&star_colors)
                    .particle_count(10)
                    .scalar(0.75)
                    .shapes([ConfettiShape::Circle]),
                tx,
            );
        }
    }

    /// Starts a named continuous emitter (`Fireworks`, `Snow`, or `SchoolPride`).
    pub fn start_emitter(
        store: &WidgetStore,
        emitter_key: impl Into<String>,
        spec: ConfettiEmitterSpec,
        tx: &mut Tx,
    ) {
        if is_motion_suppressed(store, spec.target_token()) {
            return;
        }
        let handle = store.get_or_insert_with("", REGISTRY_KEY, ConfettiRegistryHandle::default);
        let now = tx.clock();
        handle
            .0
            .borrow_mut()
            .emitters
            .insert(emitter_key.into(), EmitterRuntime::new(spec, Some(now)));
        tx.wake_after(Duration::ZERO);
    }

    /// Stops a named continuous emitter (in-flight particles finish naturally).
    pub fn stop_emitter(store: &WidgetStore, emitter_key: &str) {
        let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
            return;
        };
        let empty = {
            let mut reg = handle.0.borrow_mut();
            reg.emitters.remove(emitter_key);
            reg.is_completely_idle()
        };
        if empty {
            store.remove::<ConfettiRegistryHandle>("", REGISTRY_KEY);
        }
    }

    /// Stops all active continuous emitters and delayed bursts (used on route navigation).
    pub fn stop_emitters(store: &WidgetStore) {
        let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
            return;
        };
        let empty = {
            let mut reg = handle.0.borrow_mut();
            reg.emitters.clear();
            reg.delayed.clear();
            reg.is_completely_idle()
        };
        if empty {
            store.remove::<ConfettiRegistryHandle>("", REGISTRY_KEY);
        }
    }

    /// Immediately clears all emitters, delayed bursts, and live particles.
    pub fn clear(store: &WidgetStore) {
        if let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) {
            let mut reg = handle.0.borrow_mut();
            reg.emitters.clear();
            reg.delayed.clear();
            reg.cannons.clear();
            reg.active_tokens_snapshot.clear();
        }
        store.remove::<ConfettiRegistryHandle>("", REGISTRY_KEY);
    }

    /// Mounts the global (`token = None`) inert confetti canvas via `cx.push_message(...)`
    /// whenever active particles exist and `cx.theme().motion` is enabled.
    pub fn mount_global(cx: &UiCtx) {
        let motion_ok = cx.theme().motion;
        set_motion_suppressed(cx.store(), None, !motion_ok);
        if !motion_ok {
            clear_token(cx.store(), None);
            return;
        }
        if let Some(canvas_el) = mount_cannon_canvas(cx, None, "antd-confetti-global", true) {
            cx.push_message(canvas_el);
        }
    }

    /// Mounts a named window-level confetti overlay via `cx.push_message(...)`.
    pub fn mount_token_overlay(cx: &UiCtx, token: &str) {
        let motion_ok = cx.theme().motion;
        set_motion_suppressed(cx.store(), Some(token), !motion_ok);
        if !motion_ok {
            clear_token(cx.store(), Some(token));
            return;
        }
        if let Some(canvas_el) =
            mount_cannon_canvas(cx, Some(token), &format!("antd-confetti-{token}"), true)
        {
            cx.push_message(canvas_el);
        }
    }

    /// Advances all emitters, delayed bursts, and active cannons without needing a `Tx`.
    /// Returns `(mounted_set_changed, still_active)`.
    pub fn step_store(store: &WidgetStore, now: f64) -> (bool, bool) {
        let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
            return (false, false);
        };
        let mut to_spawn: Vec<ConfettiOptions> = Vec::new();
        {
            let mut reg = handle.0.borrow_mut();
            let mut pending_due = Vec::new();
            let mut keep_delayed = Vec::with_capacity(reg.delayed.len());
            for item in reg.delayed.drain(..) {
                if item.due_at <= now {
                    pending_due.push(item.options);
                } else {
                    keep_delayed.push(item);
                }
            }
            reg.delayed = keep_delayed;
            to_spawn.extend(pending_due);

            reg.emitters.retain(|_, em| em.step(now, &mut to_spawn));
        }

        for opts in to_spawn {
            enqueue_burst(store, opts, now);
        }

        let (mounted_changed, still_active, fully_idle) = {
            let mut reg = handle.0.borrow_mut();
            for slot in reg.cannons.values_mut() {
                slot.step(now);
            }
            reg.cannons.retain(|_, slot| slot.is_active());
            let next_active = reg.active_tokens();
            let changed = next_active != reg.active_tokens_snapshot;
            reg.active_tokens_snapshot = next_active;
            let active = !reg.is_completely_idle();
            (changed, active, !active)
        };

        if fully_idle {
            store.remove::<ConfettiRegistryHandle>("", REGISTRY_KEY);
        }
        (mounted_changed, still_active)
    }

    /// Advances confetti physics at `now` seconds from `AppSpec::poll`.
    ///
    /// Bumps each active cannon's [`LiveRev`] so GPU geometry repaints with zero `view()` rebuilds,
    /// schedules `tx.wake_after(Duration::ZERO)` while active, and returns `true` ONLY when an
    /// overlay mounts or unmounts so settled views rest cleanly at `0` FPS idle.
    pub fn tick(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
        let (mounted_changed, still_active) = Self::step_store(store, now);
        if still_active {
            tx.wake_after(Duration::ZERO);
        }
        mounted_changed
    }

    /// Returns the count of materialized and queued particles currently active for `token`.
    pub fn active_particle_count(store: &WidgetStore, token: Option<&str>) -> usize {
        let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
            return 0;
        };
        let key = token.filter(|t| !t.is_empty()).map(str::to_owned);
        handle.0.borrow().cannons.get(&key).map_or(0, |s| {
            let pending: usize = s
                .pending_bursts
                .iter()
                .map(|b| b.options.particle_count)
                .sum();
            s.particles.len().saturating_add(pending)
        })
    }

    /// Returns `true` when any particles, pending bursts, delayed bursts, or emitters are active.
    pub fn has_active_effects(store: &WidgetStore) -> bool {
        let Some(handle) = store.get::<ConfettiRegistryHandle>("", REGISTRY_KEY) else {
            return false;
        };
        !handle.0.borrow().is_completely_idle()
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
