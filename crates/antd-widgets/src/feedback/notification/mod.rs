//! Ant Design `NotificationState` desktop extensions:
//! - 6-corner Window & Desktop OS overlay (`DesktopNotificationHost`)
//! - Designated clipped Canvas containers (`NotificationContainer`)
//! - Multi-window routing (`UiCtx::window_key()` / `NotificationTarget::WindowKey`)
//! - `Fatal` / `Ask` variants (`on_before_close` veto), `ShowDateTime`, `ShowMode`, `TransitionMode`,
//!   `CloseOnHover`, collapsible `stack` + hover pause, and `PartModifiers<NotificationPart>`.

pub mod container;
pub mod desktop;
pub(crate) mod desktop_state;
pub(crate) mod render;
mod runtime;
pub mod types;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use rune::{Live, Tx};

use super::message::NoticeKind;

pub use container::NotificationContainer;
pub use desktop::{
    DesktopIcon, DesktopNotificationHost, DesktopNotificationItem, DesktopOverlayCardRect,
    DesktopOverlayConfig, DesktopOverlayEntry, DesktopOverlayLayoutPlan, DesktopOverlayState,
    DesktopThemeSnapshot, DesktopWorkArea, SHADOW_GUTTER, plan_desktop_overlay_layout,
    resolve_work_area_logical,
};
pub use types::{
    DEFAULT_NOTIFICATION_DURATION_SECS, DesktopNotificationEvent, DesktopNotificationEventKind,
    NotificationAskSpec, NotificationBeforeCloseFn, NotificationEntry, NotificationFill,
    NotificationPart, NotificationPlacement, NotificationShowMode, NotificationSpec,
    NotificationStackConfig, NotificationTarget, NotificationTokens, NotificationTransition,
    NotificationTypeBgs, NotificationVariant, format_local_timestamp, format_utc_offset_timestamp,
};

#[derive(Debug, Default)]
pub(crate) struct HoverTracker(pub(crate) Rc<RefCell<HashSet<u64>>>);

impl Clone for HoverTracker {
    fn clone(&self) -> Self {
        Self(Rc::new(RefCell::new(self.0.borrow().clone())))
    }
}

#[derive(Debug, Default)]
pub(crate) struct StackHoverTracker(pub(crate) Rc<RefCell<HashSet<NotificationPlacement>>>);

impl Clone for StackHoverTracker {
    fn clone(&self) -> Self {
        Self(Rc::new(RefCell::new(self.0.borrow().clone())))
    }
}

#[derive(Default)]
pub(crate) struct ProgressLiveMap(pub(crate) Rc<RefCell<HashMap<u64, Live<f32>>>>);

impl Clone for ProgressLiveMap {
    fn clone(&self) -> Self {
        Self(Rc::new(RefCell::new(self.0.borrow().clone())))
    }
}

impl fmt::Debug for ProgressLiveMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgressLiveMap")
            .field("len", &self.0.borrow().len())
            .finish()
    }
}

impl ProgressLiveMap {
    pub(crate) fn get_or_init(&self, id: u64, initial: f32) -> Live<f32> {
        let mut map = self.0.borrow_mut();
        map.entry(id)
            .or_insert_with(|| Live::new(initial.clamp(0.0, 1.0)))
            .clone()
    }

    pub(crate) fn reset(&self, id: u64, value: f32) {
        let clamped = value.clamp(0.0, 1.0);
        let mut map = self.0.borrow_mut();
        if let Some(live) = map.get(&id) {
            live.snap(clamped);
        } else {
            map.insert(id, Live::new(clamped));
        }
    }

    pub(crate) fn snap(&self, id: u64, value: f32) {
        let clamped = value.clamp(0.0, 1.0);
        let mut map = self.0.borrow_mut();
        if let Some(live) = map.get(&id) {
            live.snap(clamped);
        } else {
            map.insert(id, Live::new(clamped));
        }
    }

    pub(crate) fn remove(&self, id: u64) {
        self.0.borrow_mut().remove(&id);
    }

    pub(crate) fn retain_by(&self, mut keep: impl FnMut(u64) -> bool) {
        self.0.borrow_mut().retain(|&id, _| keep(id));
    }

    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

pub(crate) fn same_target_bucket(a: &NotificationTarget, b: &NotificationTarget) -> bool {
    match (a, b) {
        (NotificationTarget::Window, NotificationTarget::Window) => true,
        (NotificationTarget::Window, NotificationTarget::WindowKey(k))
        | (NotificationTarget::WindowKey(k), NotificationTarget::Window) => k == "main",
        (NotificationTarget::WindowKey(ka), NotificationTarget::WindowKey(kb)) => ka == kb,
        (NotificationTarget::Canvas(ta), NotificationTarget::Canvas(tb)) => ta == tb,
        (NotificationTarget::Desktop, NotificationTarget::Desktop) => true,
        _ => false,
    }
}

/// App-owned queue for Ant Design desktop notifications across Primary Window, Named Windows,
/// Designated Canvas containers, and Floating OS Desktop Overlays.
#[derive(Clone, Debug)]
pub struct NotificationState {
    pub(crate) next_id: u64,
    pub(crate) last_now: f64,
    pub(crate) hovered_ids: HoverTracker,
    pub(crate) stack_hovered: StackHoverTracker,
    pub(crate) progress_lives: ProgressLiveMap,
    pub width: f32,
    pub top: f32,
    pub bottom: f32,
    pub rtl: bool,
    pub progress_bg: Option<NotificationFill>,
    pub type_bgs: NotificationTypeBgs,
    pub max_count: usize,
    pub default_placement: NotificationPlacement,
    pub stack: NotificationStackConfig,
    pub show_mode: NotificationShowMode,
    pub default_transition: NotificationTransition,
    pub clear_on_right_click: bool,
    pub items: Vec<NotificationEntry>,
    pub(crate) desktop_host: Option<DesktopNotificationHost>,
    pub(crate) pending_desktop_events: Vec<DesktopNotificationEvent>,
}

impl Default for NotificationState {
    fn default() -> Self {
        Self {
            next_id: 0,
            last_now: 0.0,
            hovered_ids: HoverTracker::default(),
            stack_hovered: StackHoverTracker::default(),
            progress_lives: ProgressLiveMap::default(),
            width: 384.0,
            top: 24.0,
            bottom: 24.0,
            rtl: false,
            progress_bg: None,
            type_bgs: NotificationTypeBgs::default(),
            max_count: 0,
            default_placement: NotificationPlacement::TopRight,
            stack: NotificationStackConfig::default(),
            show_mode: NotificationShowMode::Append,
            default_transition: NotificationTransition::Auto,
            clear_on_right_click: false,
            items: Vec::new(),
            desktop_host: None,
            pending_desktop_events: Vec::new(),
        }
    }
}

impl NotificationState {
    pub const DEFAULT_DURATION_SECS: f64 = DEFAULT_NOTIFICATION_DURATION_SECS;

    pub fn with_width(mut self, width: f32) -> Self {
        self.set_width(width);
        self
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width.max(200.0);
    }

    pub fn with_top(mut self, top: f32) -> Self {
        self.set_top(top);
        self
    }

    pub fn set_top(&mut self, top: f32) {
        self.top = top.max(0.0);
    }

    pub fn with_bottom(mut self, bottom: f32) -> Self {
        self.set_bottom(bottom);
        self
    }

    pub fn set_bottom(&mut self, bottom: f32) {
        self.bottom = bottom.max(0.0);
    }

    pub fn with_rtl(mut self, rtl: bool) -> Self {
        self.set_rtl(rtl);
        self
    }

    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    pub fn with_progress_bg(mut self, bg: Option<NotificationFill>) -> Self {
        self.set_progress_bg(bg);
        self
    }

    pub fn set_progress_bg(&mut self, bg: Option<NotificationFill>) {
        self.progress_bg = bg;
    }

    pub fn with_type_bgs(mut self, type_bgs: NotificationTypeBgs) -> Self {
        self.set_type_bgs(type_bgs);
        self
    }

    pub fn set_type_bgs(&mut self, type_bgs: NotificationTypeBgs) {
        self.type_bgs = type_bgs;
    }

    pub fn with_placement(mut self, placement: NotificationPlacement) -> Self {
        self.default_placement = placement;
        self
    }

    pub fn set_default_placement(&mut self, placement: NotificationPlacement) {
        self.default_placement = placement;
    }

    pub fn set_max_count(&mut self, max_count: usize) {
        self.max_count = max_count.max(1);
        let mut buckets: Vec<NotificationTarget> = Vec::new();
        for item in &self.items {
            if !buckets.iter().any(|b| same_target_bucket(b, &item.target)) {
                buckets.push(item.target.clone());
            }
        }
        for bucket in buckets {
            self.trim_to_max_for(&bucket);
        }
        if let Some(ref host) = self.desktop_host {
            host.sync_settings(self.show_mode, self.stack, self.max_count);
        }
    }

    /// Removes any maximum count cap (`0` = unlimited, matching official Ant Design default).
    pub fn clear_max_count(&mut self) {
        self.max_count = 0;
        if let Some(ref host) = self.desktop_host {
            host.sync_settings(self.show_mode, self.stack, self.max_count);
        }
    }

    /// Configures collapsible stack compression (`notification/demo/stack.tsx`).
    pub fn with_stack(mut self, enabled: bool, threshold: usize) -> Self {
        self.set_stack(enabled, threshold);
        self
    }

    pub fn set_stack(&mut self, enabled: bool, threshold: usize) {
        self.stack = NotificationStackConfig {
            enabled,
            threshold: threshold.max(1),
        };
        if let Some(ref host) = self.desktop_host {
            host.sync_settings(self.show_mode, self.stack, self.max_count);
        }
    }

    pub fn with_show_mode(mut self, mode: NotificationShowMode) -> Self {
        self.set_show_mode(mode);
        self
    }

    pub fn set_show_mode(&mut self, mode: NotificationShowMode) {
        self.show_mode = mode;
        if let Some(ref host) = self.desktop_host {
            host.sync_settings(self.show_mode, self.stack, self.max_count);
        }
    }

    pub fn with_default_transition(mut self, transition: NotificationTransition) -> Self {
        self.default_transition = transition;
        self
    }

    pub fn set_default_transition(&mut self, transition: NotificationTransition) {
        self.default_transition = transition;
    }

    pub fn with_clear_on_right_click(mut self, enabled: bool) -> Self {
        self.clear_on_right_click = enabled;
        self
    }

    pub fn set_clear_on_right_click(&mut self, enabled: bool) {
        self.clear_on_right_click = enabled;
    }

    /// Attaches an OS-level or headless [`DesktopNotificationHost`] for [`NotificationTarget::Desktop`] cards.
    pub fn attach_desktop_host(&mut self, host: DesktopNotificationHost) {
        host.sync_settings(self.show_mode, self.stack, self.max_count);
        self.desktop_host = Some(host);
    }

    pub fn with_desktop_host(mut self, host: DesktopNotificationHost) -> Self {
        self.attach_desktop_host(host);
        self
    }

    pub fn desktop_host(&self) -> Option<&DesktopNotificationHost> {
        self.desktop_host.as_ref()
    }

    /// Syncs current Ant Design theme/locale into the attached desktop overlay host (no-op if unchanged).
    pub fn sync_desktop_appearance(&self, theme: &AntTheme, locale: &AntLocale) {
        if let Some(ref host) = self.desktop_host {
            host.sync_appearance(DesktopThemeSnapshot::from_ui(theme, locale));
        }
    }

    /// Drains lifecycle events (`Confirmed`, `Cancelled`, `Closed`, `Expired`, `ClearedAll`)
    /// emitted by OS desktop notification overlays.
    pub fn drain_desktop_events(&mut self) -> Vec<DesktopNotificationEvent> {
        if let Some(ref host) = self.desktop_host {
            let events = host.drain_events();
            self.apply_desktop_events(&events);
            self.pending_desktop_events.extend(events);
        }
        std::mem::take(&mut self.pending_desktop_events)
    }

    pub(crate) fn apply_desktop_events(&mut self, events: &[DesktopNotificationEvent]) {
        let mut notify_cbs = Vec::new();
        for ev in events {
            match ev.kind {
                DesktopNotificationEventKind::ClearedAll => {
                    self.items.retain(|n| {
                        !(n.target == NotificationTarget::Desktop && n.placement == ev.placement)
                    });
                    self.progress_lives
                        .retain_by(|id| self.items.iter().any(|n| n.id == id));
                }
                DesktopNotificationEventKind::Confirmed
                | DesktopNotificationEventKind::Cancelled
                | DesktopNotificationEventKind::Closed
                | DesktopNotificationEventKind::Expired => {
                    if matches!(
                        ev.kind,
                        DesktopNotificationEventKind::Closed
                            | DesktopNotificationEventKind::Expired
                    ) && let Some(item) = self.items.iter().find(|n| n.id == ev.id)
                        && let Some(ref cb) = item.on_close_notify
                    {
                        notify_cbs.push(std::sync::Arc::clone(cb));
                    }
                    self.items.retain(|n| n.id != ev.id);
                    self.hovered_ids.0.borrow_mut().remove(&ev.id);
                    self.progress_lives.remove(ev.id);
                }
            }
        }
        for cb in notify_cbs {
            cb();
        }
    }

    pub(crate) fn trim_to_max_for(&mut self, target: &NotificationTarget) {
        if self.max_count == 0 {
            return;
        }
        let cap = self.max_count;
        loop {
            let count = self
                .items
                .iter()
                .filter(|n| same_target_bucket(&n.target, target))
                .count();
            if count <= cap {
                break;
            }
            if let Some((oldest_idx, _)) = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, n)| same_target_bucket(&n.target, target))
                .min_by_key(|(_, n)| n.id)
            {
                let removed = self.items.remove(oldest_idx);
                self.hovered_ids.0.borrow_mut().remove(&removed.id);
                self.progress_lives.remove(removed.id);
                if removed.target == NotificationTarget::Desktop
                    && let Some(ref host) = self.desktop_host
                {
                    host.dismiss(removed.id);
                }
            } else {
                break;
            }
        }
    }

    pub fn open(&mut self, kind: NoticeKind, title: impl Into<String>, description: impl Into<String>) {
        self.open_with_duration(kind, title, description, Self::DEFAULT_DURATION_SECS, None);
    }

    pub fn open_timed(
        &mut self,
        kind: NoticeKind,
        title: impl Into<String>,
        description: impl Into<String>,
        tx: &mut Tx,
    ) {
        let placement = self.default_placement;
        self.open_placed(
            kind,
            placement,
            title,
            description,
            Self::DEFAULT_DURATION_SECS,
            tx,
        );
    }

    pub fn open_placed(
        &mut self,
        kind: NoticeKind,
        placement: NotificationPlacement,
        title: impl Into<String>,
        description: impl Into<String>,
        duration_secs: f64,
        tx: &mut Tx,
    ) {
        self.open_full(
            None,
            kind,
            placement,
            title,
            description,
            duration_secs,
            false,
            true,
            true,
            tx,
        );
    }

    pub fn open_with_progress(
        &mut self,
        kind: NoticeKind,
        placement: NotificationPlacement,
        title: impl Into<String>,
        description: impl Into<String>,
        duration_secs: f64,
        tx: &mut Tx,
    ) {
        self.open_full(
            None,
            kind,
            placement,
            title,
            description,
            duration_secs,
            true,
            true,
            true,
            tx,
        );
    }

    // Public convenience method matching Ant Design's keyed notification.open(...) API.
    #[allow(clippy::too_many_arguments)]
    pub fn open_or_update(
        &mut self,
        key: impl Into<String>,
        kind: NoticeKind,
        placement: NotificationPlacement,
        title: impl Into<String>,
        description: impl Into<String>,
        duration_secs: f64,
        tx: &mut Tx,
    ) {
        self.open_full(
            Some(key.into()),
            kind,
            placement,
            title,
            description,
            duration_secs,
            false,
            true,
            true,
            tx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_full(
        &mut self,
        key: Option<String>,
        kind: NoticeKind,
        placement: NotificationPlacement,
        title: impl Into<String>,
        description: impl Into<String>,
        duration_secs: f64,
        show_progress: bool,
        show_icon: bool,
        closable: bool,
        tx: &mut Tx,
    ) {
        let mut spec = NotificationSpec::new(kind, title, description)
            .placement(placement)
            .duration(duration_secs)
            .show_progress(show_progress)
            .show_icon(show_icon)
            .closable(closable);
        spec.key = key;
        self.open_entry(spec, tx);
    }

    /// Inserts or updates a rich [`NotificationSpec`] entry with multi-target routing support.
    pub fn open_entry(&mut self, mut spec: NotificationSpec, tx: &mut Tx) -> u64 {
        let dur = if spec.stays_open {
            0.0
        } else {
            spec.duration_secs.max(0.0)
        };
        let now = tx.clock();
        self.last_now = now;
        if spec.transition == NotificationTransition::Auto
            && self.default_transition != NotificationTransition::Auto
        {
            spec.transition = self.default_transition;
        }
        let (created_at_ms, timestamp_text) = if spec.show_date_time {
            let ms = tx.unix_ms();
            let ts = spec
                .timestamp_text
                .take()
                .unwrap_or_else(|| format_local_timestamp(ms));
            (Some(ms), Some(ts))
        } else {
            (None, spec.timestamp_text.take())
        };
        let live_desktop = spec.target == NotificationTarget::Desktop
            && self
                .desktop_host
                .as_ref()
                .is_some_and(DesktopNotificationHost::is_live);
        let expires = if dur > 0.0 {
            let deadline = now + dur;
            if !live_desktop {
                let wake = if spec.show_progress {
                    (now + 1.0 / 60.0).min(deadline)
                } else {
                    deadline
                };
                tx.wake_at(wake);
            }
            Some(deadline)
        } else {
            None
        };

        if let Some(ref k) = spec.key
            && let Some(idx) = self.items.iter().position(|n| {
                n.key.as_deref() == Some(k.as_str()) && same_target_bucket(&n.target, &spec.target)
            })
        {
            let existing = &mut self.items[idx];
            existing.kind = spec.kind;
            existing.placement = spec.placement;
            existing.title = spec.title;
            existing.description = spec.description;
            existing.duration = dur;
            existing.expires_at = expires;
            existing.paused_remaining = None;
            existing.show_progress = spec.show_progress;
            existing.pause_on_hover = spec.pause_on_hover;
            existing.show_icon = spec.show_icon;
            existing.closable = spec.closable;
            existing.custom_icon = spec.custom_icon;
            existing.close_icon = spec.close_icon;
            existing.width = spec.width;
            existing.actions = spec.actions;
            existing.bg = spec.bg;
            existing.bg_fill = spec.bg_fill;
            existing.progress_bg = spec.progress_bg;
            existing.target = spec.target;
            existing.variant = spec.variant;
            existing.transition = spec.transition;
            existing.show_date_time = spec.show_date_time;
            existing.created_at_ms = created_at_ms;
            existing.timestamp_text = timestamp_text;
            existing.close_on_hover = spec.close_on_hover;
            existing.stays_open = spec.stays_open;
            existing.ask = spec.ask;
            existing.on_before_close = spec.on_before_close;
            existing.on_click_handler = spec.on_click_handler;
            existing.on_close_handler = spec.on_close_handler;
            existing.on_close_notify = spec.on_close_notify;
            existing.on_confirm_handler = spec.on_confirm_handler;
            existing.on_cancel_handler = spec.on_cancel_handler;
            existing.parts = spec.parts;
            let id = existing.id;
            if existing.show_progress && dur > 0.0 {
                self.progress_lives.reset(id, 1.0);
            } else {
                self.progress_lives.remove(id);
            }
            if existing.target == NotificationTarget::Desktop
                && let Some(ref host) = self.desktop_host
            {
                host.push_item(DesktopNotificationItem::from_entry(existing));
            }
            return id;
        }

        self.next_id += 1;
        let id = self.next_id;
        let target_clone = spec.target.clone();
        if spec.show_progress && dur > 0.0 {
            self.progress_lives.reset(id, 1.0);
        }
        let entry = NotificationEntry {
            id,
            key: spec.key,
            kind: spec.kind,
            placement: spec.placement,
            title: spec.title,
            description: spec.description,
            duration: dur,
            expires_at: expires,
            paused_remaining: None,
            show_progress: spec.show_progress,
            pause_on_hover: spec.pause_on_hover,
            show_icon: spec.show_icon,
            closable: spec.closable,
            custom_icon: spec.custom_icon,
            close_icon: spec.close_icon,
            width: spec.width,
            actions: spec.actions,
            bg: spec.bg,
            bg_fill: spec.bg_fill,
            progress_bg: spec.progress_bg,
            target: spec.target,
            variant: spec.variant,
            transition: spec.transition,
            show_date_time: spec.show_date_time,
            created_at_ms,
            timestamp_text,
            close_on_hover: spec.close_on_hover,
            stays_open: spec.stays_open,
            ask: spec.ask,
            on_before_close: spec.on_before_close,
            on_click_handler: spec.on_click_handler,
            on_close_handler: spec.on_close_handler,
            on_close_notify: spec.on_close_notify,
            on_confirm_handler: spec.on_confirm_handler,
            on_cancel_handler: spec.on_cancel_handler,
            parts: spec.parts,
        };
        let desktop_item = if entry.target == NotificationTarget::Desktop {
            Some(DesktopNotificationItem::from_entry(&entry))
        } else {
            None
        };
        match self.show_mode {
            NotificationShowMode::Append => self.items.push(entry),
            NotificationShowMode::Prepend => self.items.insert(0, entry),
        }
        self.trim_to_max_for(&target_clone);
        if let (Some(item), Some(host)) = (desktop_item, &self.desktop_host) {
            host.push_item(item);
        }
        id
    }

    pub fn open_desktop(&mut self, spec: NotificationSpec, tx: &mut Tx) -> u64 {
        self.open_entry(spec.desktop(), tx)
    }

    /// Inserts a static notification entry without `Tx` (useful for initial scenes or static previews
    /// before live timers/OS overlays start).
    pub fn open_static(&mut self, mut spec: NotificationSpec) -> u64 {
        if spec.transition == NotificationTransition::Auto
            && self.default_transition != NotificationTransition::Auto
        {
            spec.transition = self.default_transition;
        }
        let timestamp_text = spec.timestamp_text.take();
        self.next_id += 1;
        let id = self.next_id;
        let target_clone = spec.target.clone();
        let entry = NotificationEntry {
            id,
            key: spec.key,
            kind: spec.kind,
            placement: spec.placement,
            title: spec.title,
            description: spec.description,
            duration: 0.0,
            expires_at: None,
            paused_remaining: None,
            show_progress: spec.show_progress,
            pause_on_hover: spec.pause_on_hover,
            show_icon: spec.show_icon,
            closable: spec.closable,
            custom_icon: spec.custom_icon,
            close_icon: spec.close_icon,
            width: spec.width,
            actions: spec.actions,
            bg: spec.bg,
            bg_fill: spec.bg_fill,
            progress_bg: spec.progress_bg,
            target: spec.target,
            variant: spec.variant,
            transition: spec.transition,
            show_date_time: spec.show_date_time,
            created_at_ms: None,
            timestamp_text,
            close_on_hover: spec.close_on_hover,
            stays_open: true,
            ask: spec.ask,
            on_before_close: spec.on_before_close,
            on_click_handler: spec.on_click_handler,
            on_close_handler: spec.on_close_handler,
            on_close_notify: spec.on_close_notify,
            on_confirm_handler: spec.on_confirm_handler,
            on_cancel_handler: spec.on_cancel_handler,
            parts: spec.parts,
        };
        match self.show_mode {
            NotificationShowMode::Append => self.items.push(entry),
            NotificationShowMode::Prepend => self.items.insert(0, entry),
        }
        self.trim_to_max_for(&target_clone);
        id
    }

    pub fn open_in_canvas(
        &mut self,
        token: impl Into<String>,
        spec: NotificationSpec,
        tx: &mut Tx,
    ) -> u64 {
        self.open_entry(spec.in_canvas(token), tx)
    }

    pub fn open_in_window(
        &mut self,
        window_key: impl Into<String>,
        spec: NotificationSpec,
        tx: &mut Tx,
    ) -> u64 {
        self.open_entry(spec.in_window(window_key), tx)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use antd_primitives::app_root::{AntApp, configure_cx};
    use antd_primitives::context::UiCtx;
    use antd_primitives::host::NoopHost;
    use antd_primitives::primitives::PartModifiers;
    use antd_primitives::store::WidgetStore;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ConfigProvider;
    use antd_tokens::types::hex;
    use rune::{Cx, El, Env, Runtime, col};

    use super::*;

    #[derive(Default)]
    struct TestState {
        ntf: NotificationState,
        store: WidgetStore,
        custom_width_tok: Option<f32>,
        click_hits: usize,
        close_hits: usize,
        view_calls: Rc<std::cell::Cell<usize>>,
    }

    fn test_view(s: &TestState, cx: &mut Cx<TestState>) -> El {
        s.view_calls.set(s.view_calls.get() + 1);
        let mut cfg = ConfigProvider::new();
        if s.custom_width_tok.is_some() {
            cfg = cfg.register_token::<NotificationTokens>();
        }
        let mut theme = cfg.resolve().with_viewport(cx.window_size().0);
        if let Some(w) = s.custom_width_tok {
            theme.extensions.insert(NotificationTokens {
                width: w,
                progress_bg: Some(NotificationFill::linear_gradient(
                    135.0,
                    [(0.0, hex(0x6253E1)), (1.0, hex(0x04BEFE))],
                )),
                color_success_bg: Some(NotificationFill::solid(hex(0xF6FFED))),
                color_info_bg: None,
                color_warning_bg: None,
                color_error_bg: None,
            });
        }
        configure_cx(cx, &theme);
        let ui = UiCtx::new(theme, AntLocale::en_us(), s.store.clone(), Rc::new(NoopHost));
        s.ntf.render(&ui, |st: &mut TestState, id| st.ntf.dismiss(id));
        AntApp::new(col().w_full().h_full()).build(&ui)
    }

    fn find_live(rt: &Runtime<TestState>, key: &str) -> Option<rune::ElementInfo> {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
    }

    #[test]
    fn default_unlimited_max_count_and_stack_enabled_threshold_3() {
        let mut ntf = NotificationState::default();
        assert_eq!(ntf.max_count, 0);
        assert!(ntf.stack.enabled);
        assert_eq!(ntf.stack.threshold, 3);
        assert!((ntf.width - 384.0).abs() < f32::EPSILON);
        assert!((ntf.top - 24.0).abs() < f32::EPSILON);
        assert!((ntf.bottom - 24.0).abs() < f32::EPSILON);
        assert!(!ntf.rtl);

        // Opening 6 notifications keeps all 6 under default unlimited max_count.
        let mut rt = Runtime::new(TestState::default(), test_view, (1280.0, 720.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, tx| {
            for i in 0..6 {
                s.ntf.success(format!("N{i}"), "Body", tx);
            }
        });
        assert_eq!(rt.state.ntf.items.len(), 6);

        // Explicit set_max_count trims down and clear_max_count restores unlimited.
        rt.update(|s, tx| {
            s.ntf.set_max_count(3);
            assert_eq!(s.ntf.items.len(), 3);
            s.ntf.clear_max_count();
            for i in 6..10 {
                s.ntf.info(format!("N{i}"), "Body", tx);
            }
            assert_eq!(s.ntf.items.len(), 7);
        });
        ntf.destroy("missing");
        assert!(ntf.items.is_empty());
    }

    #[test]
    fn desktop_host_treats_zero_max_count_as_unlimited() {
        let host = DesktopNotificationHost::headless();
        let mut rt = Runtime::new(
            TestState {
                ntf: NotificationState::default().with_desktop_host(host.clone()),
                ..TestState::default()
            },
            test_view,
            (960.0, 640.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.update(|s, tx| {
            for i in 0..6 {
                s.ntf.open_desktop(
                    NotificationSpec::info(format!("D{i}"), "Desktop body").duration(0.0),
                    tx,
                );
            }
        });
        assert_eq!(host.headless_items().len(), 6);
        rt.update(|s, _| s.ntf.set_max_count(2));
        rt.update(|s, tx| {
            s.ntf.open_desktop(NotificationSpec::info("D6", "Cap check").duration(0.0), tx);
        });
        assert_eq!(host.headless_items().len(), 2);
        rt.update(|s, _| s.ntf.clear_max_count());
        rt.update(|s, tx| {
            for i in 7..10 {
                s.ntf.open_desktop(NotificationSpec::info(format!("D{i}"), "Unlimited").duration(0.0), tx);
            }
        });
        assert_eq!(host.headless_items().len(), 5);
    }

    #[test]
    fn stack_3d_deck_collapses_clips_back_expands_on_hover_and_idles_at_zero_fps() {
        let mut rt = Runtime::new(TestState::default(), test_view, (1280.0, 720.0), Env::new(true, 1.0));
        rt.poll = Some(|s, now, tx| s.ntf.tick(now, tx));
        rt.frame(0.0);

        let mut ids = Vec::new();
        rt.update(|s, tx| {
            // Older cards have tall 5-line descriptions; newest (id=4) is compact 1-line.
            for i in 0..3 {
                ids.push(s.ntf.open_entry(
                    NotificationSpec::info(
                        format!("Tall Back {i}"),
                        "Line 1\nLine 2\nLine 3\nLine 4\nLine 5",
                    )
                    .duration(0.0),
                    tx,
                ));
            }
            ids.push(s.ntf.open_entry(
                NotificationSpec::success("Front Notice", "One short line.").duration(0.0),
                tx,
            ));
        });
        for _ in 0..45 {
            rt.frame(1.0 / 60.0);
        }

        let front_slot = find_live(&rt, &format!("antd-notif-slot-{}", ids[3])).expect("front slot");
        let back1_slot = find_live(&rt, &format!("antd-notif-slot-{}", ids[2])).expect("back1 slot");
        let back2_slot = find_live(&rt, &format!("antd-notif-slot-{}", ids[1])).expect("back2 slot");
        let back3_slot = find_live(&rt, &format!("antd-notif-slot-{}", ids[0])).expect("back3 slot");
        let front_card = find_live(&rt, &format!("antd-notif-{}", ids[3])).expect("front card");
        let back1_card = find_live(&rt, &format!("antd-notif-{}", ids[2])).expect("back1 card");

        assert!((front_slot.opacity - 1.0).abs() < 1e-3);
        assert!((back1_slot.opacity - 1.0).abs() < 1e-3);
        assert!((back2_slot.opacity - 1.0).abs() < 1e-3);
        assert!(back3_slot.opacity < 0.05, "4th+ collapsed card must fade out: {}", back3_slot.opacity);
        assert!(
            back1_card.rect[3] <= front_card.rect[3] + 1.0,
            "tall back card must clip to front height while collapsed: back={} front={}",
            back1_card.rect[3],
            front_card.rect[3]
        );
        assert!(
            back1_slot.rect[2] < front_slot.rect[2],
            "back1 card must scale down: {} vs {}",
            back1_slot.rect[2],
            front_slot.rect[2]
        );
        assert!(
            back2_slot.rect[2] < back1_slot.rect[2],
            "back2 card must scale smaller than back1: {} vs {}",
            back2_slot.rect[2],
            back1_slot.rect[2]
        );
        assert!(
            !rt.animating() && rt.next_wake().is_none(),
            "settled collapsed stack must idle at 0 FPS (animating={}, next_wake={:?})",
            rt.animating(),
            rt.next_wake()
        );

        // Hovering front card expands all 4 cards with full natural height and 16px gaps.
        let cx = front_card.rect[0] + front_card.rect[2] * 0.5;
        let cy = front_card.rect[1] + front_card.rect[3] * 0.5;
        rt.pointer_move(cx, cy);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let f_exp = find_live(&rt, &format!("antd-notif-slot-{}", ids[3])).unwrap();
        let b1_exp = find_live(&rt, &format!("antd-notif-slot-{}", ids[2])).unwrap();
        let b3_exp = find_live(&rt, &format!("antd-notif-slot-{}", ids[0])).unwrap();
        assert!((b3_exp.opacity - 1.0).abs() < 1e-3);
        assert!(
            (b1_exp.rect[1] - (f_exp.rect[1] + f_exp.rect[3]) - 16.0).abs() < 2.0,
            "expanded gap should be 16px: front={:?} back1={:?}",
            f_exp.rect,
            b1_exp.rect
        );
        assert!(
            b1_exp.rect[3] > f_exp.rect[3] + 20.0,
            "expanded tall back card must restore natural height: {} vs {}",
            b1_exp.rect[3],
            f_exp.rect[3]
        );

        // Moving pointer into the 16px gap keeps stack expanded without flicker.
        let gap_y = f_exp.rect[1] + f_exp.rect[3] + 8.0;
        rt.pointer_move(cx, gap_y);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        let b3_gap = find_live(&rt, &format!("antd-notif-slot-{}", ids[0])).unwrap();
        assert!((b3_gap.opacity - 1.0).abs() < 1e-3, "hovering 16px gap must keep stack expanded");

        // Leaving collapses back and settles to strict 0 FPS.
        rt.pointer_move(10.0, 10.0);
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        let b3_col = find_live(&rt, &format!("antd-notif-slot-{}", ids[0])).unwrap();
        assert!(b3_col.opacity < 0.05);
        assert!(
            !rt.animating() && rt.next_wake().is_none(),
            "collapsed stack after leave must idle at 0 FPS (animating={}, next_wake={:?})",
            rt.animating(),
            rt.next_wake()
        );
    }

    #[test]
    fn live_progress_shrinks_without_view_rebuilds_pauses_and_fires_callbacks() {
        let mut rt = Runtime::new(TestState::default(), test_view, (1280.0, 720.0), Env::new(true, 1.0));
        rt.poll = Some(|s, now, tx| s.ntf.tick(now, tx));
        rt.frame(0.0);

        let notify_hits = Arc::new(AtomicUsize::new(0));
        let nh1 = Arc::clone(&notify_hits);
        let mut id = 0u64;
        rt.update(|s, tx| {
            id = s.ntf.open_entry(
                NotificationSpec::info("Progress", "Live width fraction")
                    .duration(2.0)
                    .show_progress(true)
                    .pause_on_hover(true)
                    .on_close_notify(move || {
                        nh1.fetch_add(1, Ordering::Relaxed);
                    }),
                tx,
            );
        });
        rt.frame(0.016);
        rt.frame(0.016);
        let prog_key = format!("antd-notif-prog-{id}");
        let track = find_live(&rt, &prog_key).expect("progress track");
        let views_after_open = rt.state.view_calls.get();

        // Advance ~0.5s with NO view rebuilds expected while progress shrinks via live_w_frac.
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(
            rt.state.view_calls.get(),
            views_after_open,
            "live progress bar shrinking must NOT rebuild view() every frame"
        );
        let frac_mid = rt.state.ntf.progress_lives.0.borrow().get(&id).unwrap().get();
        assert!(frac_mid < 0.80 && frac_mid > 0.65, "expected ~0.75 progress left, got {frac_mid}");

        // Check actual bar element rect width shrank proportionally (track width * frac).
        let bar_w = rt
            .elements()
            .into_iter()
            .filter(|e| !e.exiting && e.rect[1] >= track.rect[1] - 0.5 && e.rect[1] <= track.rect[1] + 3.0 && (e.rect[3] - 2.5).abs() < 0.5 && e.key.is_none())
            .map(|e| e.rect[2])
            .fold(0.0_f32, f32::max);
        assert!(
            bar_w < track.rect[2] * 0.85 && bar_w > track.rect[2] * 0.60,
            "live_w_frac must update ElementInfo::rect[2]: bar_w={bar_w} track_w={}",
            track.rect[2]
        );

        // Hover pauses timer and settles to 0-FPS idle.
        let card = find_live(&rt, &format!("antd-notif-{id}")).unwrap();
        rt.pointer_move(card.rect[0] + card.rect[2] * 0.5, card.rect[1] + card.rect[3] * 0.5);
        rt.frame(0.016);
        for _ in 0..60 {
            rt.frame(0.05);
        }
        assert_eq!(rt.state.ntf.items.len(), 1);
        assert!(rt.next_wake().is_none(), "paused progress notice must idle at 0 FPS");

        // Unhover resumes and expires, firing on_close_notify exactly once and animating exit.
        rt.pointer_move(10.0, 10.0);
        for _ in 0..40 {
            rt.frame(0.05);
        }
        assert!(rt.state.ntf.items.is_empty());
        assert_eq!(notify_hits.load(Ordering::Relaxed), 1);
        for _ in 0..30 {
            rt.frame(0.02);
        }
        assert!(!rt.animating() && rt.next_wake().is_none());
    }

    #[test]
    fn placements_centering_offsets_rtl_custom_tokens_callbacks_and_inplace_update() {
        let mut st = TestState {
            custom_width_tok: Some(420.0),
            ..TestState::default()
        };
        st.ntf.set_top(64.0);
        st.ntf.set_bottom(72.0);

        let mut rt = Runtime::new(st, test_view, (1280.0, 720.0), Env::new(true, 1.0));
        rt.poll = Some(|s, now, tx| s.ntf.tick(now, tx));
        rt.frame(0.0);

        let manual_notify = Arc::new(AtomicUsize::new(0));
        let mn = Arc::clone(&manual_notify);
        let mut top_id = 0;
        let mut bot_id = 0;
        let mut upd_id = 0;
        rt.update(|s, tx| {
            top_id = s.ntf.open_entry(
                NotificationSpec::success("Top Centered", "Uses token width 420")
                    .placement(NotificationPlacement::Top)
                    .duration(0.0)
                    .on_click(|st: &mut TestState, _| st.click_hits += 1)
                    .on_close(|st: &mut TestState, _| st.close_hits += 1)
                    .on_close_notify(move || {
                        mn.fetch_add(1, Ordering::Relaxed);
                    }),
                tx,
            );
            bot_id = s.ntf.open_entry(
                NotificationSpec::info("Bottom Centered", "Offset bottom 72")
                    .placement(NotificationPlacement::Bottom)
                    .width(360.0)
                    .duration(0.0),
                tx,
            );
            upd_id = s.ntf.open_entry(
                NotificationSpec::info("Initial", "First body")
                    .key("upd")
                    .placement(NotificationPlacement::TopRight)
                    .duration(10.0)
                    .show_progress(true),
                tx,
            );
            let same_id = s.ntf.open_entry(
                NotificationSpec::warning("Updated", "Second body")
                    .key("upd")
                    .placement(NotificationPlacement::TopRight)
                    .width(440.0)
                    .duration(5.0)
                    .show_progress(true)
                    .close_icon(&crate::icons::CHECK_CIRCLE)
                    .parts(PartModifiers::new().map_part(NotificationPart::Card, |e, _| e.radius(16.0))),
                tx,
            );
            assert_eq!(upd_id, same_id);
        });
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }

        let top_c = find_live(&rt, &format!("antd-notif-{top_id}")).unwrap();
        let bot_c = find_live(&rt, &format!("antd-notif-{bot_id}")).unwrap();
        let upd_c = find_live(&rt, &format!("antd-notif-{upd_id}")).unwrap();

        assert!((top_c.rect[2] - 420.0).abs() < 1.0, "token width 420 expected, got {}", top_c.rect[2]);
        assert!((top_c.rect[1] - 64.0).abs() < 1.0, "top offset 64 expected, got {}", top_c.rect[1]);
        assert!(
            ((top_c.rect[0] + top_c.rect[2] * 0.5) - 640.0).abs() < 2.0,
            "Top must center at 640px: {:?}",
            top_c.rect
        );
        assert!(
            ((bot_c.rect[1] + bot_c.rect[3]) - (720.0 - 72.0)).abs() < 2.0,
            "Bottom offset 72 expected: {:?}",
            bot_c.rect
        );
        assert!((upd_c.rect[2] - 440.0).abs() < 1.0, "in-place update width 440 expected");
        assert!((upd_c.fill.a - 1.0).abs() < 1e-3, "warning card fill must be opaque");
        assert_eq!(top_c.fill, hex(0xF6FFED), "NotificationTokens.color_success_bg must apply");

        // Click card body fires on_click_handler; close button fires on_close_handler + on_close_notify.
        rt.pointer_down(top_c.rect[0] + 60.0, top_c.rect[1] + 40.0);
        rt.pointer_up(top_c.rect[0] + 60.0, top_c.rect[1] + 40.0);
        rt.frame(0.016);
        assert_eq!(rt.state.click_hits, 1);

        let close_btn = find_live(&rt, &format!("antd-notif-close-{top_id}")).unwrap();
        rt.pointer_down(close_btn.rect[0] + 10.0, close_btn.rect[1] + 10.0);
        rt.pointer_up(close_btn.rect[0] + 10.0, close_btn.rect[1] + 10.0);
        rt.frame(0.016);
        assert_eq!(rt.state.close_hits, 1);
        assert_eq!(manual_notify.load(Ordering::Relaxed), 1);

        // Toggle RTL: close button moves to left edge of card.
        rt.update(|s, _| s.ntf.set_rtl(true));
        rt.frame(0.016);
        let bot_rtl = find_live(&rt, &format!("antd-notif-{bot_id}")).unwrap();
        let close_rtl = find_live(&rt, &format!("antd-notif-close-{bot_id}")).unwrap();
        assert!(
            close_rtl.rect[0] < bot_rtl.rect[0] + 60.0,
            "RTL close button must sit on left: close={:?} card={:?}",
            close_rtl.rect,
            bot_rtl.rect
        );
    }
}
