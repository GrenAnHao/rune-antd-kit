//! Pure-Rust serialized FIFO coordinator for browser `wasm32` Mermaid renders.
//!
//! Upstream `rune-mermaid` dispatches all queued jobs simultaneously to a single-threaded Blob
//! Web Worker sharing a `REQUEST_DEADLINE_MS = 500` budget from dispatch time. When a page mounts
//! 6+ diagrams concurrently (e.g. `Mermaid Diagrams`), the queue storm causes a cascade timeout
//! (`FaultCause::Timeout` -> `teardown_worker` -> `MermaidError::LayoutLimitExceeded`).
//!
//! This coordinator enforces **at most 1 in-flight Mermaid job** per [`WidgetStore`] instance
//! (zero `thread_local!`), tracks each job by stable [`MermaidOwnerKey`] so dynamic changes
//! (`measured_width` settling on Frame 0 -> Frame 1, source/theme switches, `font_epoch` bumps, or
//! panel collapse) immediately evict superseded jobs instead of stranding a phantom `in_flight`
//! slot, deduplicates identical `(source, style, hover, accent, kind, font_epoch)` requests across
//! sibling owners, caches settled outputs, advances the FIFO queue on both `Ok` and `Err`, and
//! invokes the registered [`rune::Waker`] whenever a slot completes or vacates.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_primitives::store::WidgetStore;
use rune::{Color, El, Tx, Waker};
use rune_mermaid::{DiagramStyle, FenceId, Hover, MermaidError};

const WEB_QUEUE_SCOPE: &str = "__mermaid_web_queue";
const WEB_QUEUE_KEY: &str = "coordinator";
const MAX_SETTLED_ENTRIES: usize = 32;
const STALE_IN_FLIGHT_EPOCHS: u64 = 6;
/// Maximum bounded retries after a transient [`MermaidError::LayoutLimitExceeded`] timeout
/// (initial attempt + 2 retries = 3 total attempts; never retries indefinitely).
pub(crate) const MAX_TIMEOUT_RETRIES: u8 = 2;
/// One-time cold-start settle window before the very first `wasm32` Mermaid Worker dispatch so
/// Frame 0 -> Frame 1 `measured_width` settling and concurrent `highlights.wasm` / math boot
/// spikes clear before the Worker's 500 ms request deadline starts.
pub(crate) const COLD_START_SETTLE_SECS: f64 = 0.25;
/// Per-retry cooldown windows after transient `LayoutLimitExceeded` timeouts (seconds).
pub(crate) const RETRY_BACKOFF_SECS: [f64; MAX_TIMEOUT_RETRIES as usize] = [0.45, 1.00];

/// Returns a retry-scoped [`DiagramStyle`] that perturbs `max_width` by `attempt` ULPs
/// (`~0.00006 px` per ULP around `680 px`, visually identical) so retries bypass upstream
/// `rune-mermaid`'s `scenes_slot()` error cache without re-fetching `mermaid.wasm`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn style_for_attempt(mut style: DiagramStyle, attempt: u8) -> DiagramStyle {
    if attempt > 0 && style.max_width.is_finite() && style.max_width > 0.0 {
        let next = f32::from_bits(style.max_width.to_bits().saturating_add(u32::from(attempt)));
        if next.is_finite() && next > 0.0 {
            style.max_width = next;
        }
    }
    style
}

/// Stable identity of one mounted Mermaid render site.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MermaidOwnerKey {
    pub(crate) scope: String,
    pub(crate) widget_key: String,
    pub(crate) is_lightbox: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl MermaidOwnerKey {
    pub(crate) fn new(scope: &str, widget_key: &str, is_lightbox: bool) -> Self {
        Self {
            scope: scope.to_owned(),
            widget_key: widget_key.to_owned(),
            is_lightbox,
        }
    }
}

/// Render output kind tracked separately so framed cards, borderless/lightbox drawings, and
/// streaming fences never collide in the coordinator cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) enum MermaidJobKind {
    Card,
    Drawing,
    Fence(FenceId),
}

/// Exact deduplication key for a single Mermaid render job.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MermaidJobKey {
    pub(crate) source: String,
    pub(crate) style_sig: u64,
    pub(crate) hover_sig: u8,
    pub(crate) accent_bits: [u32; 4],
    pub(crate) kind: MermaidJobKind,
    pub(crate) font_epoch: u64,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl MermaidJobKey {
    pub(crate) fn new(
        source: &str,
        style: &DiagramStyle,
        hover: Hover,
        accent: Color,
        kind: MermaidJobKind,
        font_epoch: u64,
    ) -> Self {
        let mut h = DefaultHasher::new();
        style.hash(&mut h);
        let hover_sig = match hover {
            Hover::Off => 0,
            Hover::Edges => 1,
            Hover::Neighbours => 2,
        };
        Self {
            source: source.to_owned(),
            style_sig: h.finish(),
            hover_sig,
            accent_bits: [
                accent.r.to_bits(),
                accent.g.to_bits(),
                accent.b.to_bits(),
                accent.a.to_bits(),
            ],
            kind,
            font_epoch,
        }
    }
}

/// Cached outcome stored by the coordinator once a job completes (`Ok` or non-`ModuleUnavailable` `Err`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone)]
pub(crate) enum SettledDiagram {
    Card(El),
    Drawing { el: El, size: [f32; 2] },
    Error(MermaidError),
}

/// Decision returned by [`acquire`].
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) enum AcquireStatus {
    /// Already completed — render immediately without touching the Worker.
    Cached(SettledDiagram),
    /// Caller owns the single active Worker slot — invoke `rune_mermaid::try_render_*` using
    /// [`style_for_attempt`] for `attempt`.
    Active { attempt: u8 },
    /// Another job, sibling owner, cold-start settle, or retry cooldown holds the slot.
    Queued,
}

struct InFlightSlot {
    key: MermaidJobKey,
    /// Live owners subscribed to `key` paired with each owner's last-seen epoch; `owners[0]` is
    /// the sole primary owner authorized to call `rune_mermaid::try_render_*` and `complete`.
    owners: Vec<(MermaidOwnerKey, u64)>,
}

impl InFlightSlot {
    fn last_epoch(&self) -> u64 {
        self.owners.iter().map(|(_, ep)| *ep).max().unwrap_or(0)
    }

    #[cfg(test)]
    fn primary_owner(&self) -> Option<&MermaidOwnerKey> {
        self.owners.first().map(|(o, _)| o)
    }

    fn refresh_owner(&mut self, owner: &MermaidOwnerKey, epoch: u64) -> bool {
        if let Some(pos) = self.owners.iter().position(|(o, _)| o == owner) {
            self.owners[pos].1 = epoch;
            return pos == 0;
        }
        self.owners.push((owner.clone(), epoch));
        self.owners.len() == 1
    }

    fn prune_stale_owners(&mut self, epoch: u64, owner_jobs: &mut HashMap<MermaidOwnerKey, MermaidJobKey>) {
        self.owners.retain(|(o, ep)| {
            let keep = epoch.saturating_sub(*ep) <= STALE_IN_FLIGHT_EPOCHS;
            if !keep && owner_jobs.get(o) == Some(&self.key) {
                owner_jobs.remove(o);
            }
            keep
        });
    }
}

struct PendingEntry {
    key: MermaidJobKey,
    owners: Vec<(MermaidOwnerKey, u64)>,
}

impl PendingEntry {
    fn upsert_owner(&mut self, owner: MermaidOwnerKey, epoch: u64) {
        if let Some((_, ep)) = self.owners.iter_mut().find(|(o, _)| *o == owner) {
            *ep = epoch;
        } else {
            self.owners.push((owner, epoch));
        }
    }

    fn prune_stale_owners(&mut self, epoch: u64, owner_jobs: &mut HashMap<MermaidOwnerKey, MermaidJobKey>) {
        self.owners.retain(|(o, ep)| {
            let keep = epoch.saturating_sub(*ep) <= STALE_IN_FLIGHT_EPOCHS;
            if !keep && owner_jobs.get(o) == Some(&self.key) {
                owner_jobs.remove(o);
            }
            keep
        });
    }
}

struct CoordinatorInner {
    generation: u64,
    waker: Option<Waker>,
    tick_wired: bool,
    cold_settle_enabled: bool,
    cold_settle_pending: bool,
    settled_ok_count: u64,
    last_now: Option<f64>,
    cooldown_pending: Option<f64>,
    cooldown_until: Option<f64>,
    in_flight: Option<InFlightSlot>,
    pending: VecDeque<PendingEntry>,
    owner_jobs: HashMap<MermaidOwnerKey, MermaidJobKey>,
    retry_counts: HashMap<MermaidJobKey, u8>,
    settled: HashMap<MermaidJobKey, SettledDiagram>,
    settled_order: VecDeque<MermaidJobKey>,
}

impl Default for CoordinatorInner {
    fn default() -> Self {
        let cold_settle_enabled = cfg!(target_arch = "wasm32");
        Self {
            generation: 0,
            waker: None,
            tick_wired: false,
            cold_settle_enabled,
            cold_settle_pending: cold_settle_enabled,
            settled_ok_count: 0,
            last_now: None,
            cooldown_pending: None,
            cooldown_until: None,
            in_flight: None,
            pending: VecDeque::new(),
            owner_jobs: HashMap::new(),
            retry_counts: HashMap::new(),
            settled: HashMap::new(),
            settled_order: VecDeque::new(),
        }
    }
}

impl CoordinatorInner {
    fn has_active_cooldown(&self) -> bool {
        self.cooldown_pending.is_some() || self.cooldown_until.is_some()
    }

    fn clear_cooldown(&mut self) {
        self.cooldown_pending = None;
        self.cooldown_until = None;
    }

    fn schedule_cooldown(&mut self, delay_secs: f64) {
        if let Some(now) = self.last_now {
            self.cooldown_pending = None;
            self.cooldown_until = Some(now + delay_secs);
        } else {
            self.cooldown_until = None;
            self.cooldown_pending = Some(delay_secs);
        }
    }

    fn refresh_pending_epochs(&mut self, epoch: u64) {
        for entry in &mut self.pending {
            for (_, ep) in &mut entry.owners {
                *ep = epoch;
            }
        }
    }

    fn promote_next_live(&mut self, epoch: u64) -> bool {
        while let Some(mut entry) = self.pending.pop_front() {
            if self.settled.contains_key(&entry.key) {
                self.retry_counts.remove(&entry.key);
                for (o, _) in entry.owners {
                    if self.owner_jobs.get(&o) == Some(&entry.key) {
                        self.owner_jobs.remove(&o);
                    }
                }
                continue;
            }
            entry.prune_stale_owners(epoch, &mut self.owner_jobs);
            if entry.owners.is_empty() {
                self.retry_counts.remove(&entry.key);
                continue;
            }
            self.in_flight = Some(InFlightSlot {
                key: entry.key,
                owners: entry.owners,
            });
            return true;
        }
        false
    }

    fn detach_owner_from_job(
        &mut self,
        owner: &MermaidOwnerKey,
        old_key: &MermaidJobKey,
    ) -> bool {
        let mut vacated_in_flight = false;
        if let Some(cur) = self.in_flight.as_mut()
            && cur.key == *old_key
        {
            cur.owners.retain(|(o, _)| o != owner);
            if cur.owners.is_empty() {
                self.in_flight = None;
                self.retry_counts.remove(old_key);
                self.generation = self.generation.wrapping_add(1);
                vacated_in_flight = true;
            }
        }
        if let Some(idx) = self.pending.iter().position(|e| e.key == *old_key) {
            self.pending[idx].owners.retain(|(o, _)| o != owner);
            if self.pending[idx].owners.is_empty() {
                self.pending.remove(idx);
                self.retry_counts.remove(old_key);
            }
        }
        if self.in_flight.is_none() && self.pending.is_empty() {
            self.clear_cooldown();
        }
        vacated_in_flight
    }

    fn clear_owner_refs(&mut self, key: &MermaidJobKey) {
        self.owner_jobs.retain(|_, v| v != key);
    }

    fn enqueue_owner(&mut self, owner: MermaidOwnerKey, key: MermaidJobKey, epoch: u64) {
        self.owner_jobs.insert(owner.clone(), key.clone());
        if let Some(entry) = self.pending.iter_mut().find(|e| e.key == key) {
            entry.upsert_owner(owner, epoch);
        } else {
            self.pending.push_back(PendingEntry {
                key,
                owners: vec![(owner, epoch)],
            });
        }
    }

    fn take_pending_owners(&mut self, key: &MermaidJobKey) -> Vec<(MermaidOwnerKey, u64)> {
        if let Some(idx) = self.pending.iter().position(|e| e.key == *key) {
            self.pending.remove(idx).map_or_else(Vec::new, |e| e.owners)
        } else {
            Vec::new()
        }
    }

    fn acquire(
        &mut self,
        owner: MermaidOwnerKey,
        key: MermaidJobKey,
        epoch: u64,
    ) -> (AcquireStatus, Option<Waker>) {
        let mut vacated = false;
        if let Some(prev_key) = self.owner_jobs.get(&owner).cloned()
            && prev_key != key
        {
            self.owner_jobs.remove(&owner);
            vacated = self.detach_owner_from_job(&owner, &prev_key);
        }

        if let Some(hit) = self.settled.get(&key).cloned() {
            if self.owner_jobs.get(&owner) == Some(&key) {
                self.owner_jobs.remove(&owner);
            }
            let wake = if vacated {
                if !self.has_active_cooldown() {
                    self.promote_next_live(epoch);
                }
                self.waker.clone()
            } else {
                None
            };
            return (AcquireStatus::Cached(hit), wake);
        }

        // Reclaim stale owners on the active slot before deciding whether it stays occupied.
        if let Some(cur) = self.in_flight.as_mut() {
            cur.prune_stale_owners(epoch, &mut self.owner_jobs);
            if cur.owners.is_empty() || epoch.saturating_sub(cur.last_epoch()) > STALE_IN_FLIGHT_EPOCHS {
                let stale_key = cur.key.clone();
                self.clear_owner_refs(&stale_key);
                self.retry_counts.remove(&stale_key);
                self.in_flight = None;
                self.generation = self.generation.wrapping_add(1);
            }
        }

        if let Some(cur) = self.in_flight.as_mut() {
            if cur.key == key {
                let is_primary = cur.refresh_owner(&owner, epoch);
                self.owner_jobs.insert(owner, key.clone());
                let attempt = self.retry_counts.get(&key).copied().unwrap_or(0);
                let status = if is_primary {
                    AcquireStatus::Active { attempt }
                } else {
                    AcquireStatus::Queued
                };
                return (status, None);
            }
            self.enqueue_owner(owner, key, epoch);
            return (AcquireStatus::Queued, None);
        }

        // Defer the very first job on cold start (only when `tick_web_queue` is wired) so initial
        // layout width settling and concurrent WASM worker boots clear before the 500 ms deadline.
        if self.cold_settle_pending && self.tick_wired {
            self.cold_settle_pending = false;
            self.schedule_cooldown(COLD_START_SETTLE_SECS);
            self.enqueue_owner(owner, key, epoch);
            return (AcquireStatus::Queued, self.waker.clone());
        }

        if self.has_active_cooldown() {
            self.enqueue_owner(owner, key, epoch);
            return (AcquireStatus::Queued, None);
        }

        let mut merged = self.take_pending_owners(&key);
        if let Some((_, ep)) = merged.iter_mut().find(|(o, _)| *o == owner) {
            *ep = epoch;
        } else {
            merged.insert(0, (owner.clone(), epoch));
        }
        self.owner_jobs.insert(owner, key.clone());
        let attempt = self.retry_counts.get(&key).copied().unwrap_or(0);
        self.in_flight = Some(InFlightSlot {
            key,
            owners: merged,
        });
        (AcquireStatus::Active { attempt }, None)
    }

    fn release_owner(&mut self, owner: &MermaidOwnerKey, epoch: u64) -> Option<Waker> {
        let old_key = self.owner_jobs.remove(owner)?;
        if self.detach_owner_from_job(owner, &old_key) {
            if !self.has_active_cooldown() {
                self.promote_next_live(epoch);
            }
            return self.waker.clone();
        }
        None
    }

    fn complete(
        &mut self,
        key: MermaidJobKey,
        outcome: SettledDiagram,
        epoch: u64,
    ) -> (bool, Option<Waker>) {
        let was_active = self.in_flight.as_ref().is_some_and(|s| s.key == key);
        if matches!(
            &outcome,
            SettledDiagram::Error(MermaidError::LayoutLimitExceeded { .. })
        ) {
            if !was_active {
                return (false, None);
            }
            let used = self.retry_counts.get(&key).copied().unwrap_or(0);
            if self.tick_wired && used < MAX_TIMEOUT_RETRIES {
                self.retry_counts.insert(key.clone(), used + 1);
                let delay = RETRY_BACKOFF_SECS[usize::from(used)];
                self.schedule_cooldown(delay);
                let mut scheduled_retry = false;
                if let Some(mut slot) = self.in_flight.take() {
                    slot.prune_stale_owners(epoch, &mut self.owner_jobs);
                    if !slot.owners.is_empty() {
                        self.pending.push_back(PendingEntry {
                            key: slot.key,
                            owners: slot.owners,
                        });
                        scheduled_retry = true;
                    } else {
                        self.retry_counts.remove(&slot.key);
                        if self.pending.is_empty() {
                            self.clear_cooldown();
                        }
                    }
                }
                self.generation = self.generation.wrapping_add(1);
                return (scheduled_retry, self.waker.clone());
            }
        }

        if !matches!(&outcome, SettledDiagram::Error(_)) {
            self.cold_settle_pending = false;
            self.settled_ok_count = self.settled_ok_count.saturating_add(1);
        }
        self.retry_counts.remove(&key);

        // Streaming fence intermediates evolve continuously; keep only non-fence entries in the
        // cross-frame settled cache so rapidly growing fences do not churn settled static cards.
        if !matches!(key.kind, MermaidJobKind::Fence(_)) {
            if !self.settled.contains_key(&key) {
                while self.settled_order.len() >= MAX_SETTLED_ENTRIES {
                    if let Some(oldest) = self.settled_order.pop_front() {
                        self.settled.remove(&oldest);
                    }
                }
                self.settled_order.push_back(key.clone());
            }
            self.settled.insert(key.clone(), outcome);
        }

        self.clear_owner_refs(&key);
        self.pending.retain(|e| e.key != key);

        if !was_active {
            return (false, None);
        }

        self.in_flight = None;
        if !self.has_active_cooldown() {
            self.promote_next_live(epoch);
        }
        self.generation = self.generation.wrapping_add(1);
        (false, self.waker.clone())
    }

    fn tick(&mut self, epoch: u64, now: f64) -> (bool, Option<f64>) {
        self.tick_wired = true;
        self.last_now = Some(now);
        if let Some(delay) = self.cooldown_pending.take() {
            let due = now + delay;
            if self.pending.is_empty() && self.in_flight.is_none() {
                self.clear_cooldown();
                return (false, None);
            }
            self.cooldown_until = Some(due);
            return (false, Some(due));
        }
        let Some(due) = self.cooldown_until else {
            return (false, None);
        };
        if self.pending.is_empty() && self.in_flight.is_none() {
            self.clear_cooldown();
            return (false, None);
        }
        if now < due {
            return (false, Some(due));
        }
        self.cooldown_until = None;
        // Owners parked inside the coordinator's own settle/retry cooldown stay live for this
        // release frame; truly unmounted owners expire normally after STALE_IN_FLIGHT_EPOCHS.
        self.refresh_pending_epochs(epoch);
        if self.in_flight.is_none() {
            self.promote_next_live(epoch);
        }
        self.generation = self.generation.wrapping_add(1);
        (true, None)
    }

    fn forget_fence(&mut self, fence_id: FenceId, epoch: u64) -> Option<Waker> {
        let target = MermaidJobKind::Fence(fence_id);
        self.owner_jobs.retain(|_, v| v.kind != target);
        self.pending.retain(|e| e.key.kind != target);
        self.retry_counts.retain(|k, _| k.kind != target);
        if self
            .in_flight
            .as_ref()
            .is_some_and(|s| s.key.kind == target)
        {
            self.in_flight = None;
            if !self.has_active_cooldown() {
                self.promote_next_live(epoch);
            }
            self.generation = self.generation.wrapping_add(1);
            return self.waker.clone();
        }
        if self.in_flight.is_none() && self.pending.is_empty() {
            self.clear_cooldown();
        }
        None
    }

    fn reset_pending(&mut self) {
        let had_state = self.in_flight.is_some()
            || !self.pending.is_empty()
            || !self.owner_jobs.is_empty()
            || !self.retry_counts.is_empty()
            || self.has_active_cooldown();
        if !had_state {
            return;
        }
        self.in_flight = None;
        self.pending.clear();
        self.owner_jobs.clear();
        self.retry_counts.clear();
        self.clear_cooldown();
        self.cold_settle_pending = self.cold_settle_enabled && self.settled_ok_count == 0;
        self.generation = self.generation.wrapping_add(1);
    }

    #[cfg(test)]
    fn active_key(&self) -> Option<&MermaidJobKey> {
        self.in_flight.as_ref().map(|s| &s.key)
    }

    #[cfg(test)]
    fn pending_len(&self) -> usize {
        self.pending.len()
    }

    #[cfg(test)]
    fn primary_owner(&self) -> Option<&MermaidOwnerKey> {
        self.in_flight.as_ref().and_then(InFlightSlot::primary_owner)
    }
}

/// Cloneable `WidgetStore` handle wrapping the instance-isolated [`CoordinatorInner`].
#[derive(Clone, Default)]
struct WebMermaidHandle(Rc<RefCell<CoordinatorInner>>);

fn ensure_handle(store: &WidgetStore) -> WebMermaidHandle {
    store.preserve_scope(WEB_QUEUE_SCOPE);
    if let Some(handle) = store.get::<WebMermaidHandle>(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY) {
        return handle;
    }
    let handle = WebMermaidHandle::default();
    store.set_silent(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY, handle.clone());
    handle
}

/// Stores the window [`Waker`] invoked when a serialized Web Mermaid job completes and promotes
/// the next FIFO entry.
pub(crate) fn set_waker(store: &WidgetStore, waker: Waker) {
    let handle = ensure_handle(store);
    handle.0.borrow_mut().waker = Some(waker);
}

/// Monotonic generation counter bumped whenever the serialized Web Mermaid coordinator completes a
/// job, reclaims/evicts an active slot, or resets on route change.
pub(crate) fn generation(store: &WidgetStore) -> u64 {
    store
        .get::<WebMermaidHandle>(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY)
        .map_or(0, |h| h.0.borrow().generation)
}

/// Clears pending and active in-flight slots on route switch while preserving already-settled
/// cards so navigating back to a previously rendered page stays instant.
pub fn reset_web_queue(store: &WidgetStore) {
    if let Some(handle) = store.get::<WebMermaidHandle>(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY) {
        handle.0.borrow_mut().reset_pending();
    }
}

/// Attempts to acquire the single active render slot for `(owner, key)`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn acquire(
    store: &WidgetStore,
    owner: MermaidOwnerKey,
    key: MermaidJobKey,
) -> AcquireStatus {
    let epoch = store.current_epoch();
    let (status, waker) = {
        let handle = ensure_handle(store);
        let mut inner = handle.0.borrow_mut();
        inner.acquire(owner, key, epoch)
    };
    if let Some(w) = waker {
        w();
    }
    status
}

/// Releases any active or queued job held solely by `owner` (e.g. collapsed card or closed modal).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn release_owner(store: &WidgetStore, owner: &MermaidOwnerKey) {
    let epoch = store.current_epoch();
    let waker = store
        .get::<WebMermaidHandle>(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY)
        .and_then(|h| h.0.borrow_mut().release_owner(owner, epoch));
    if let Some(w) = waker {
        w();
    }
}

/// Records completion (`Ok` or non-`ModuleUnavailable` `Err`) of `key`, scheduling a bounded
/// retry (returning `true`) on transient [`MermaidError::LayoutLimitExceeded`] timeouts when
/// [`tick_web_queue`] is wired, or settling/caching and advancing FIFO (returning `false`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn complete(store: &WidgetStore, key: MermaidJobKey, outcome: SettledDiagram) -> bool {
    let epoch = store.current_epoch();
    let (retrying, waker) = {
        let handle = ensure_handle(store);
        let mut inner = handle.0.borrow_mut();
        inner.complete(key, outcome, epoch)
    };
    if let Some(w) = waker {
        w();
    }
    retrying
}

/// Removes any queued or active jobs belonging to streaming `fence_id`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn forget_fence(store: &WidgetStore, fence_id: FenceId) {
    let epoch = store.current_epoch();
    let waker = store
        .get::<WebMermaidHandle>(WEB_QUEUE_SCOPE, WEB_QUEUE_KEY)
        .and_then(|h| h.0.borrow_mut().forget_fence(fence_id, epoch));
    if let Some(w) = waker {
        w();
    }
}

/// Advances the serialized Web Mermaid coordinator's cold-start settle and bounded timeout-retry
/// cooldown timers using `tx.wake_at(...)` (strictly `0 FPS` while waiting and at idle).
pub fn tick_web_queue(store: &WidgetStore, now: f64, tx: &mut Tx) -> bool {
    let epoch = store.current_epoch();
    let (changed, wake_at) = {
        let handle = ensure_handle(store);
        let mut inner = handle.0.borrow_mut();
        inner.tick(epoch, now)
    };
    if let Some(due) = wake_at {
        tx.wake_at(due);
    }
    if changed {
        tx.animated();
    }
    changed
}

/// Returns `(rune_mermaid::web_ready_generation(), coordinator_generation)` so memoized Markdown
/// and ChatBubble views invalidate reliably when either upstream `mermaid.wasm` or the serialized
/// coordinator finishes a job.
pub fn mermaid_web_ready_generation(store: &WidgetStore) -> (u64, u64) {
    (rune_mermaid::web_ready_generation(), generation(store))
}

#[cfg(test)]
pub(crate) fn enable_cold_start_settle_for_test(store: &WidgetStore) {
    let handle = ensure_handle(store);
    let mut inner = handle.0.borrow_mut();
    inner.cold_settle_enabled = true;
    inner.cold_settle_pending = true;
}

#[cfg(test)]
pub(crate) fn active_and_pending_for_test(
    store: &WidgetStore,
) -> (Option<MermaidJobKey>, usize, Option<MermaidOwnerKey>) {
    let handle = ensure_handle(store);
    let inner = handle.0.borrow();
    (
        inner.active_key().cloned(),
        inner.pending_len(),
        inner.primary_owner().cloned(),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use rune::el;

    use super::*;

    fn owner(key: &str) -> MermaidOwnerKey {
        MermaidOwnerKey::new("doc/desktop-mermaid", key, false)
    }

    fn job_key(src: &str) -> MermaidJobKey {
        let style = DiagramStyle::neutral(false);
        MermaidJobKey::new(src, &style, Hover::Edges, Color::WHITE, MermaidJobKind::Card, 1)
    }

    fn job_key_with_width(src: &str, max_width: f32) -> MermaidJobKey {
        let mut style = DiagramStyle::neutral(false);
        style.max_width = max_width;
        MermaidJobKey::new(src, &style, Hover::Edges, Color::WHITE, MermaidJobKind::Card, 1)
    }

    #[test]
    fn enforces_max_one_in_flight_fifo_dedup_and_advances_on_ok_and_err() {
        let store = WidgetStore::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_c = Arc::clone(&wakes);
        set_waker(
            &store,
            Arc::new(move || {
                wakes_c.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let o1 = owner("d1");
        let o2 = owner("d2");
        let o2_dup = owner("d2-dup");
        let o3 = owner("d3");
        let k1 = job_key("flowchart LR\n A-->B");
        let k2 = job_key("sequenceDiagram\n A->>B: hi");
        let k3 = job_key("pie\n \"A\": 1");

        // First claim takes the active slot; duplicate owners & siblings queue cleanly.
        assert!(matches!(acquire(&store, o1.clone(), k1.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o1.clone(), k1.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2.clone(), k2.clone()), AcquireStatus::Queued));
        assert!(matches!(acquire(&store, o2_dup.clone(), k2.clone()), AcquireStatus::Queued));
        assert!(matches!(acquire(&store, o3.clone(), k3.clone()), AcquireStatus::Queued));

        let handle = ensure_handle(&store);
        assert_eq!(handle.0.borrow().pending_len(), 2);
        assert_eq!(handle.0.borrow().active_key(), Some(&k1));
        assert_eq!(generation(&store), 0);

        // Completing k1 with Ok caches k1, promotes k2 (with o2 as sole primary), bumps gen & wakes.
        complete(&store, k1.clone(), SettledDiagram::Card(el().key("card-1")));
        assert_eq!(generation(&store), 1);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert_eq!(handle.0.borrow().active_key(), Some(&k2));
        assert_eq!(handle.0.borrow().primary_owner(), Some(&o2));
        assert_eq!(handle.0.borrow().pending_len(), 1);
        assert!(matches!(acquire(&store, o1, k1), AcquireStatus::Cached(SettledDiagram::Card(_))));
        assert!(matches!(acquire(&store, o2.clone(), k2.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2_dup.clone(), k2.clone()), AcquireStatus::Queued));
        assert!(matches!(acquire(&store, o3.clone(), k3.clone()), AcquireStatus::Queued));

        // Completing k2 with Err (without tick_web_queue wired) caches error, advances to k3, bumps gen & wakes.
        complete(
            &store,
            k2.clone(),
            SettledDiagram::Error(MermaidError::LayoutLimitExceeded {
                diagram: "sequenceDiagram".into(),
            }),
        );
        assert_eq!(generation(&store), 2);
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        assert_eq!(handle.0.borrow().active_key(), Some(&k3));
        assert_eq!(handle.0.borrow().pending_len(), 0);
        assert!(matches!(acquire(&store, o2, k2.clone()), AcquireStatus::Cached(SettledDiagram::Error(_))));
        assert!(matches!(acquire(&store, o2_dup, k2), AcquireStatus::Cached(SettledDiagram::Error(_))));
        assert!(matches!(acquire(&store, o3.clone(), k3.clone()), AcquireStatus::Active { attempt: 0 }));

        // Completing k3 drains the queue cleanly with zero stuck active slot.
        complete(&store, k3.clone(), SettledDiagram::Card(el().key("card-3")));
        assert_eq!(generation(&store), 3);
        assert_eq!(wakes.load(Ordering::SeqCst), 3);
        assert!(handle.0.borrow().active_key().is_none());
        assert!(matches!(acquire(&store, o3, k3), AcquireStatus::Cached(SettledDiagram::Card(_))));
    }

    #[test]
    fn owner_width_or_source_change_evicts_phantom_slot_immediately_without_deadlock() {
        let store = WidgetStore::new();
        let o1 = owner("dmm-pg-mermaid");
        let o2 = owner("dmm-ff-mermaid");

        // Frame 0: both widgets acquire with fallback vp_fallback=1248.
        let k1_init = job_key_with_width("flowchart LR\n A-->B", 1248.0);
        let k2_init = job_key_with_width("sequenceDiagram\n A->>B: hi", 1248.0);
        assert!(matches!(acquire(&store, o1.clone(), k1_init), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2.clone(), k2_init), AcquireStatus::Queued));

        // Frame 1 (same epoch range, zero 6-epoch wait): layout measures 800px for both!
        // o1 immediately replaces its phantom 1248 job with 800 and stays Active; o2 replaces its
        // phantom 1248 pending entry with 800 (no phantom left in queue).
        let k1_real = job_key_with_width("flowchart LR\n A-->B", 800.0);
        let k2_real = job_key_with_width("sequenceDiagram\n A->>B: hi", 800.0);
        assert!(matches!(acquire(&store, o1.clone(), k1_real.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2.clone(), k2_real.clone()), AcquireStatus::Queued));
        assert_eq!(ensure_handle(&store).0.borrow().pending_len(), 1);

        // User switches o1 Flowchart -> Pie while Flowchart is still in flight; Pie replaces
        // Flowchart immediately without deadlocking behind the abandoned Flowchart request.
        let k1_pie = job_key_with_width("pie\n \"Dogs\": 386", 800.0);
        assert!(matches!(acquire(&store, o1.clone(), k1_pie.clone()), AcquireStatus::Active { attempt: 0 }));
        assert_eq!(ensure_handle(&store).0.borrow().active_key(), Some(&k1_pie));

        // Completing Pie immediately promotes k2_real (800px), never the evicted k2_init (1248px).
        complete(&store, k1_pie, SettledDiagram::Card(el().key("pie")));
        assert_eq!(ensure_handle(&store).0.borrow().active_key(), Some(&k2_real));
        assert!(matches!(acquire(&store, o2, k2_real), AcquireStatus::Active { attempt: 0 }));
        let _ = o1;
        let _ = k1_real;
    }

    #[test]
    fn release_owner_and_stale_reclaim_promote_next_live_sibling() {
        let store = WidgetStore::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_c = Arc::clone(&wakes);
        set_waker(
            &store,
            Arc::new(move || {
                wakes_c.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let o1 = owner("d1");
        let o2 = owner("d2");
        let o3 = owner("d3");
        let k1 = job_key("flowchart LR\n A-->B");
        let k2 = job_key("pie\n \"X\": 10");
        let k3 = job_key("stateDiagram-v2\n [*]-->Idle");

        assert!(matches!(acquire(&store, o1.clone(), k1.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2.clone(), k2.clone()), AcquireStatus::Queued));
        // Collapsing o1 immediately promotes o2 and wakes.
        release_owner(&store, &o1);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(matches!(acquire(&store, o2.clone(), k2.clone()), AcquireStatus::Active { attempt: 0 }));

        // Advance store epochs past STALE_IN_FLIGHT_EPOCHS without o2 refreshing.
        for _ in 0..=STALE_IN_FLIGHT_EPOCHS {
            store.finish_frame();
        }
        assert!(matches!(acquire(&store, o3.clone(), k3.clone()), AcquireStatus::Active { attempt: 0 }));

        // Route switch clears active/pending/owners while preserving settled entries.
        complete(&store, k3.clone(), SettledDiagram::Card(el().key("cached-state")));
        assert!(matches!(acquire(&store, o1.clone(), k1.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, o2.clone(), k2), AcquireStatus::Queued));
        reset_web_queue(&store);
        assert!(matches!(acquire(&store, o3, k3), AcquireStatus::Cached(SettledDiagram::Card(_))));
        assert!(matches!(acquire(&store, o1, k1), AcquireStatus::Active { attempt: 0 }));
    }

    #[test]
    fn forget_fence_releases_active_slot_and_promotes_waiting_diagram() {
        let store = WidgetStore::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_c = Arc::clone(&wakes);
        set_waker(
            &store,
            Arc::new(move || {
                wakes_c.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let style = DiagramStyle::neutral(false);
        let fid = FenceId { document: 7, index: 1, offset: 0 };
        let kf = MermaidJobKey::new(
            "flowchart TD\n A-->B",
            &style,
            Hover::Edges,
            Color::WHITE,
            MermaidJobKind::Fence(fid),
            1,
        );
        let k_next = job_key("pie\n \"Ok\": 1");

        assert!(matches!(acquire(&store, owner("stream"), kf), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&store, owner("pie"), k_next.clone()), AcquireStatus::Queued));

        forget_fence(&store, fid);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert!(matches!(acquire(&store, owner("pie"), k_next), AcquireStatus::Active { attempt: 0 }));
    }

    #[test]
    fn coordinator_isolation_between_separate_widget_stores() {
        let s1 = WidgetStore::new();
        let s2 = WidgetStore::new();
        let k1 = job_key("flowchart LR\n A-->B");
        let k2 = job_key("pie\n \"B\": 2");

        assert!(matches!(acquire(&s1, owner("a"), k1.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(matches!(acquire(&s2, owner("a"), k2), AcquireStatus::Active { attempt: 0 }));
        assert_eq!(generation(&s1), 0);
        assert_eq!(generation(&s2), 0);

        complete(&s1, k1, SettledDiagram::Card(el()));
        assert_eq!(generation(&s1), 1);
        assert_eq!(generation(&s2), 0);
    }

    #[test]
    fn style_for_attempt_bypasses_upstream_cache_with_subpixel_ulp_bump() {
        let mut base = DiagramStyle::neutral(false);
        base.max_width = 680.0;
        let s0 = style_for_attempt(base, 0);
        let s1 = style_for_attempt(base, 1);
        let s2 = style_for_attempt(base, 2);
        assert_eq!(s0.max_width.to_bits(), base.max_width.to_bits());
        assert_ne!(s1.max_width.to_bits(), base.max_width.to_bits());
        assert_ne!(s2.max_width.to_bits(), s1.max_width.to_bits());
        assert!((s1.max_width - base.max_width).abs() < 1e-3);
        assert!((s2.max_width - base.max_width).abs() < 1e-3);
        assert!(s1.max_width.is_finite() && s2.max_width.is_finite());
    }

    #[test]
    fn cold_start_settle_defers_first_job_then_skips_delay_after_first_ok() {
        let store = WidgetStore::new();
        enable_cold_start_settle_for_test(&store);
        let handle = ensure_handle(&store);
        // Simulate wired tick_web_queue at t = 1.0s.
        assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), 1.0), (false, None));

        let o1 = owner("mmd-1");
        let k1 = job_key("flowchart LR\n A-->B");
        assert!(matches!(acquire(&store, o1.clone(), k1.clone()), AcquireStatus::Queued));
        let (changed_early, due) = handle.0.borrow_mut().tick(store.current_epoch(), 1.1);
        assert!(!changed_early);
        assert!((due.unwrap() - (1.0 + COLD_START_SETTLE_SECS)).abs() < 1e-6);

        // Even if epochs advance past STALE_IN_FLIGHT_EPOCHS during cooldown, parked owners stay live.
        for _ in 0..=STALE_IN_FLIGHT_EPOCHS {
            store.finish_frame();
        }
        let (changed_ready, due_after) =
            handle.0.borrow_mut().tick(store.current_epoch(), 1.0 + COLD_START_SETTLE_SECS + 0.01);
        assert!(changed_ready);
        assert!(due_after.is_none());
        assert!(matches!(acquire(&store, o1, k1.clone()), AcquireStatus::Active { attempt: 0 }));

        // First Ok disables future cold-start settle delays.
        complete(&store, k1, SettledDiagram::Card(el().key("ok")));
        let o2 = owner("mmd-2");
        let k2 = job_key("sequenceDiagram\n A->>B: hi");
        assert!(matches!(acquire(&store, o2, k2), AcquireStatus::Active { attempt: 0 }));
    }

    #[test]
    fn layout_limit_exceeded_retries_are_strictly_bounded_and_recover_or_settle_idle() {
        let store = WidgetStore::new();
        let handle = ensure_handle(&store);
        let err = MermaidError::LayoutLimitExceeded {
            diagram: "sequenceDiagram".into(),
        };

        // Wire clock at t = 0.0s.
        assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), 0.0), (false, None));

        // Case A: Recovery on retry 1 caches Ok under the logical key.
        let oa = owner("md-seq-ok");
        let ka = job_key("sequenceDiagram\n User->>Agent: Render");
        assert!(matches!(acquire(&store, oa.clone(), ka.clone()), AcquireStatus::Active { attempt: 0 }));
        assert!(complete(&store, ka.clone(), SettledDiagram::Error(err.clone())));
        assert!(matches!(acquire(&store, oa.clone(), ka.clone()), AcquireStatus::Queued));
        let (changed, due1) = handle.0.borrow_mut().tick(store.current_epoch(), 0.10);
        assert!(!changed);
        assert!((due1.unwrap() - RETRY_BACKOFF_SECS[0]).abs() < 1e-6);
        assert_eq!(
            handle.0.borrow_mut().tick(store.current_epoch(), RETRY_BACKOFF_SECS[0] + 0.01),
            (true, None)
        );
        assert!(matches!(acquire(&store, oa.clone(), ka.clone()), AcquireStatus::Active { attempt: 1 }));
        complete(&store, ka.clone(), SettledDiagram::Card(el().key("recovered")));
        assert!(matches!(acquire(&store, oa, ka), AcquireStatus::Cached(SettledDiagram::Card(_))));
        assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), 10.0), (false, None));

        // Case B: Persistent timeout exhausts strictly after MAX_TIMEOUT_RETRIES (attempts 0, 1, 2)
        // and settles cleanly as Cached(Error) with zero further retries / wakes (0 FPS idle).
        let ob = owner("md-seq-bad");
        let kb = job_key("flowchart LR\n X-->Y");
        let mut t = 10.0;
        for expected_attempt in 0..=MAX_TIMEOUT_RETRIES {
            assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), t), (false, None));
            match acquire(&store, ob.clone(), kb.clone()) {
                AcquireStatus::Active { attempt } => assert_eq!(attempt, expected_attempt),
                _ => panic!("expected Active attempt={expected_attempt}"),
            }
            let retrying = complete(&store, kb.clone(), SettledDiagram::Error(err.clone()));
            assert_eq!(retrying, expected_attempt < MAX_TIMEOUT_RETRIES);
            if expected_attempt < MAX_TIMEOUT_RETRIES {
                let backoff = RETRY_BACKOFF_SECS[usize::from(expected_attempt)];
                t += backoff + 0.01;
                assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), t), (true, None));
            }
        }
        assert!(matches!(acquire(&store, ob, kb), AcquireStatus::Cached(SettledDiagram::Error(_))));
        assert_eq!(handle.0.borrow_mut().tick(store.current_epoch(), t + 10.0), (false, None));
        assert!(handle.0.borrow().active_key().is_none());
        assert_eq!(handle.0.borrow().pending_len(), 0);
        assert!(handle.0.borrow().retry_counts.is_empty());
    }
}
