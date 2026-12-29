//! OS-level floating Desktop Notification Overlay host ([`DesktopNotificationHost`]),
//! managing lazy per-corner [`OverlayHandle`]s and headless synchronization.

use std::fmt;
use std::sync::{Arc, Mutex};

use rune::{App, AppHandle, OverlayHandle};

use super::desktop_state::{DesktopOverlayInit, build_desktop_overlay_spec};
pub use super::desktop_state::{
    DesktopIcon, DesktopNotificationItem, DesktopOverlayCardRect, DesktopOverlayConfig,
    DesktopOverlayEntry, DesktopOverlayLayoutPlan, DesktopOverlayState, DesktopThemeSnapshot,
    DesktopWorkArea, SHADOW_GUTTER, plan_desktop_overlay_layout, resolve_work_area_logical,
};
use super::types::{
    DesktopNotificationEvent, DesktopNotificationEventKind, NotificationPlacement,
    NotificationShowMode, NotificationStackConfig,
};

type OverlaySpawner = Arc<
    dyn Fn(
            NotificationPlacement,
            DesktopOverlayConfig,
            DesktopOverlayInit,
        ) -> OverlayHandle<DesktopOverlayState>
        + Send
        + Sync,
>;

struct DesktopHostInner {
    config: DesktopOverlayConfig,
    spawner: Option<OverlaySpawner>,
    wake_main: Arc<dyn Fn() + Send + Sync>,
    show_mode: NotificationShowMode,
    stack: NotificationStackConfig,
    max_count: usize,
    theme_snapshot: DesktopThemeSnapshot,
    events: Arc<Mutex<Vec<DesktopNotificationEvent>>>,
    slots: [Option<OverlayHandle<DesktopOverlayState>>; 6],
    slot_counts: [usize; 6],
    headless_items: Vec<DesktopNotificationItem>,
}

/// Host bridge connecting [`super::NotificationState`] to OS-level floating desktop overlays
/// (one lazy [`OverlayHandle`] per corner placement) or a headless mock for tests.
#[derive(Clone)]
pub struct DesktopNotificationHost {
    inner: Arc<Mutex<DesktopHostInner>>,
}

impl fmt::Debug for DesktopNotificationHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Ok(g) = self.inner.lock() {
            f.debug_struct("DesktopNotificationHost")
                .field("is_live", &g.spawner.is_some())
                .field("slot_counts", &g.slot_counts)
                .field("headless_items", &g.headless_items.len())
                .finish()
        } else {
            f.debug_struct("DesktopNotificationHost").finish_non_exhaustive()
        }
    }
}

impl DesktopNotificationHost {
    /// Creates a lazy desktop notification host from [`AppHandle<S>`].
    ///
    /// No OS overlays are allocated until the first [`super::NotificationTarget::Desktop`] notification is
    /// opened, keeping normal single-window startup and `--snap` renders unaffected.
    pub fn from_app_handle<S: 'static>(handle: AppHandle<S>) -> Self {
        Self::from_app_handle_with_config(handle, DesktopOverlayConfig::default())
    }

    /// Creates a lazy desktop notification host with custom [`DesktopOverlayConfig`].
    pub fn from_app_handle_with_config<S: 'static>(
        handle: AppHandle<S>,
        config: DesktopOverlayConfig,
    ) -> Self {
        let wake_h = handle.clone();
        let wake_main: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_h.wake());
        let spawn_h = handle;
        let spawner: OverlaySpawner = Arc::new(move |placement, cfg, init| {
            spawn_h.overlay(move || {
                (
                    build_desktop_overlay_spec(placement, &cfg),
                    DesktopOverlayState::from_init(init),
                )
            })
        });
        Self {
            inner: Arc::new(Mutex::new(DesktopHostInner {
                config,
                spawner: Some(spawner),
                wake_main,
                show_mode: NotificationShowMode::Append,
                stack: NotificationStackConfig::default(),
                max_count: 0,
                theme_snapshot: DesktopThemeSnapshot::default(),
                events: Arc::new(Mutex::new(Vec::new())),
                slots: [const { None }; 6],
                slot_counts: [0; 6],
                headless_items: Vec::new(),
            })),
        }
    }

    /// Eagerly registers the `initial_placement` overlay directly on `app` before `app.run()`,
    /// while spawning additional placements lazily through `app.handle()`.
    pub fn attach_eager<S: 'static>(
        app: &mut App<S>,
        config: DesktopOverlayConfig,
        initial_placement: NotificationPlacement,
    ) -> Self {
        let host = Self::from_app_handle_with_config(app.handle(), config.clone());
        let (init, spawner_opt) = {
            let guard = host.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let init = DesktopOverlayInit {
                placement: initial_placement,
                config: guard.config.clone(),
                show_mode: guard.show_mode,
                stack: guard.stack,
                max_count: guard.max_count,
                theme_snapshot: guard.theme_snapshot.clone(),
                events: Arc::clone(&guard.events),
                wake_main: Arc::clone(&guard.wake_main),
            };
            (init, guard.spawner.clone())
        };
        if let Some(spawner) = spawner_opt {
            let handle = spawner(initial_placement, config, init);
            let mut guard = host.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.slots[initial_placement.index()] = Some(handle);
        }
        host
    }

    /// Creates a headless desktop host that tracks active placements and items in memory without OS windows.
    pub fn headless() -> Self {
        Self::headless_with_config(DesktopOverlayConfig::default())
    }

    pub fn headless_with_config(config: DesktopOverlayConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(DesktopHostInner {
                config,
                spawner: None,
                wake_main: Arc::new(|| {}),
                show_mode: NotificationShowMode::Append,
                stack: NotificationStackConfig::default(),
                max_count: 0,
                theme_snapshot: DesktopThemeSnapshot::default(),
                events: Arc::new(Mutex::new(Vec::new())),
                slots: [const { None }; 6],
                slot_counts: [0; 6],
                headless_items: Vec::new(),
            })),
        }
    }

    pub fn is_live(&self) -> bool {
        self.inner.lock().is_ok_and(|g| g.spawner.is_some())
    }

    fn get_or_spawn_slot(
        guard: &mut DesktopHostInner,
        placement: NotificationPlacement,
    ) -> Option<&OverlayHandle<DesktopOverlayState>> {
        let idx = placement.index();
        if guard.slots[idx].is_none()
            && let Some(ref spawner) = guard.spawner
        {
            let init = DesktopOverlayInit {
                placement,
                config: guard.config.clone(),
                show_mode: guard.show_mode,
                stack: guard.stack,
                max_count: guard.max_count,
                theme_snapshot: guard.theme_snapshot.clone(),
                events: Arc::clone(&guard.events),
                wake_main: Arc::clone(&guard.wake_main),
            };
            let handle = spawner(placement, guard.config.clone(), init);
            guard.slots[idx] = Some(handle);
        }
        guard.slots[idx].as_ref()
    }

    pub fn push_item(&self, item: DesktopNotificationItem) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let placement = item.placement;
        let idx = placement.index();
        if guard.spawner.is_some() {
            if let Some(handle) = Self::get_or_spawn_slot(&mut guard, placement).cloned() {
                let next_count = guard.slot_counts[idx] + 1;
                guard.slot_counts[idx] = if guard.max_count > 0 {
                    next_count.min(guard.max_count)
                } else {
                    next_count
                };
                handle.update(move |st, tx| st.push_item(item, tx.clock(), tx));
                handle.show();
            }
        } else {
            let key_opt = item.key.clone();
            if let Some(ref k) = key_opt
                && let Some(existing) = guard
                    .headless_items
                    .iter_mut()
                    .find(|n| n.key.as_deref() == Some(k.as_str()) && n.placement == placement)
            {
                let id = existing.id;
                *existing = item;
                existing.id = id;
                return;
            }
            match guard.show_mode {
                NotificationShowMode::Append => guard.headless_items.push(item),
                NotificationShowMode::Prepend => guard.headless_items.insert(0, item),
            }
            if guard.max_count > 0 {
                let cap = guard.max_count;
                while guard
                    .headless_items
                    .iter()
                    .filter(|n| n.placement == placement)
                    .count()
                    > cap
                {
                    if let Some((pos, _)) = guard
                        .headless_items
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.placement == placement)
                        .min_by_key(|(_, n)| n.id)
                    {
                        guard.headless_items.remove(pos);
                    } else {
                        break;
                    }
                }
            }
            guard.slot_counts[idx] = guard
                .headless_items
                .iter()
                .filter(|n| n.placement == placement)
                .count();
        }
    }

    pub fn dismiss(&self, id: u64) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if guard.spawner.is_some() {
            for idx in 0..guard.slots.len() {
                if let Some(ref handle) = guard.slots[idx] {
                    handle.update(move |st, tx| {
                        let removed = st.dismiss_item(id);
                        if removed && st.items.is_empty() {
                            tx.close_window();
                        }
                    });
                    if guard.slot_counts[idx] > 0 {
                        guard.slot_counts[idx] -= 1;
                    }
                }
            }
        } else {
            guard.headless_items.retain(|n| n.id != id);
            Self::recompute_headless_counts(&mut guard);
        }
    }

    pub fn dismiss_by_key(&self, key: &str) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if guard.spawner.is_some() {
            let owned_key = key.to_owned();
            for slot in guard.slots.iter().flatten() {
                let k = owned_key.clone();
                slot.update(move |st, tx| {
                    let removed = st.dismiss_by_key(&k);
                    if removed && st.items.is_empty() {
                        tx.close_window();
                    }
                });
            }
        } else {
            guard.headless_items.retain(|n| n.key.as_deref() != Some(key));
            Self::recompute_headless_counts(&mut guard);
        }
    }

    pub fn clear_all(&self) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        guard.slot_counts = [0; 6];
        guard.headless_items.clear();
        for handle in guard.slots.iter().flatten() {
            handle.update(|st, tx| {
                st.clear_all();
                tx.close_window();
            });
            handle.hide();
        }
    }

    pub fn clear_placement(&self, placement: NotificationPlacement) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let idx = placement.index();
        guard.slot_counts[idx] = 0;
        guard.headless_items.retain(|n| n.placement != placement);
        if let Some(ref handle) = guard.slots[idx] {
            handle.update(|st, tx| {
                st.clear_all();
                tx.close_window();
            });
            handle.hide();
        }
    }

    pub fn sync_appearance(&self, snapshot: DesktopThemeSnapshot) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if guard.theme_snapshot == snapshot {
            return;
        }
        guard.theme_snapshot = snapshot.clone();
        for handle in guard.slots.iter().flatten() {
            let snap = snapshot.clone();
            handle.update(move |st, _| st.theme_snapshot = snap);
        }
    }

    pub fn sync_settings(
        &self,
        show_mode: NotificationShowMode,
        stack: NotificationStackConfig,
        max_count: usize,
    ) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        if guard.show_mode == show_mode
            && guard.stack == stack
            && guard.max_count == max_count
        {
            return;
        }
        guard.show_mode = show_mode;
        guard.stack = stack;
        guard.max_count = max_count;
        for handle in guard.slots.iter().flatten() {
            handle.update(move |st, _| {
                st.show_mode = show_mode;
                st.stack = stack;
                st.max_count = max_count;
            });
        }
    }

    pub fn drain_events(&self) -> Vec<DesktopNotificationEvent> {
        let Ok(mut guard) = self.inner.lock() else {
            return Vec::new();
        };
        let drained = guard
            .events
            .lock()
            .map(|mut ev| std::mem::take(&mut *ev))
            .unwrap_or_default();
        for ev in &drained {
            let idx = ev.placement.index();
            match ev.kind {
                DesktopNotificationEventKind::ClearedAll => {
                    guard.slot_counts[idx] = 0;
                    guard.headless_items.retain(|n| n.placement != ev.placement);
                }
                DesktopNotificationEventKind::Confirmed
                | DesktopNotificationEventKind::Cancelled
                | DesktopNotificationEventKind::Closed
                | DesktopNotificationEventKind::Expired => {
                    if guard.slot_counts[idx] > 0 {
                        guard.slot_counts[idx] -= 1;
                    }
                    guard.headless_items.retain(|n| n.id != ev.id);
                }
            }
        }
        drained
    }

    /// Returns which corner overlays currently hold at least one desktop notification (headless/telemetry).
    pub fn visible_placements(&self) -> Vec<NotificationPlacement> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        NotificationPlacement::ALL
            .into_iter()
            .filter(|p| guard.slot_counts[p.index()] > 0)
            .collect()
    }

    /// Headless inspection helper returning active desktop notification items.
    pub fn headless_items(&self) -> Vec<DesktopNotificationItem> {
        self.inner
            .lock()
            .map(|g| g.headless_items.clone())
            .unwrap_or_default()
    }

    /// Headless test helper simulating an overlay user event (Confirm/Cancel/Close/Expired).
    pub fn headless_push_event(&self, event: DesktopNotificationEvent) {
        if let Ok(guard) = self.inner.lock() {
            if let Ok(mut evs) = guard.events.lock() {
                evs.push(event);
            }
            (guard.wake_main)();
        }
    }

    fn recompute_headless_counts(guard: &mut DesktopHostInner) {
        guard.slot_counts = [0; 6];
        for item in &guard.headless_items {
            guard.slot_counts[item.placement.index()] += 1;
        }
    }
}
