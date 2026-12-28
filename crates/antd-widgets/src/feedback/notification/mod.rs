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
use std::collections::HashSet;
use std::rc::Rc;

use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;
use rune::Tx;

use super::message::NoticeKind;

pub use container::NotificationContainer;
pub use desktop::{
    DesktopIcon, DesktopNotificationHost, DesktopNotificationItem, DesktopOverlayConfig,
    DesktopOverlayEntry, DesktopOverlayState, DesktopThemeSnapshot,
};
pub use types::{
    DEFAULT_NOTIFICATION_DURATION_SECS, DesktopNotificationEvent, DesktopNotificationEventKind,
    NotificationAskSpec, NotificationBeforeCloseFn, NotificationEntry, NotificationPart,
    NotificationPlacement, NotificationShowMode, NotificationSpec, NotificationStackConfig,
    NotificationTarget, NotificationTransition, NotificationVariant, format_local_timestamp,
    format_utc_offset_timestamp,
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
            max_count: 4,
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
        for ev in events {
            match ev.kind {
                DesktopNotificationEventKind::ClearedAll => {
                    self.items.retain(|n| {
                        !(n.target == NotificationTarget::Desktop && n.placement == ev.placement)
                    });
                }
                DesktopNotificationEventKind::Confirmed
                | DesktopNotificationEventKind::Cancelled
                | DesktopNotificationEventKind::Closed
                | DesktopNotificationEventKind::Expired => {
                    self.items.retain(|n| n.id != ev.id);
                    self.hovered_ids.0.borrow_mut().remove(&ev.id);
                }
            }
        }
    }

    pub(crate) fn trim_to_max_for(&mut self, target: &NotificationTarget) {
        let cap = self.max_count.max(1);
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
                tx.wake_at(deadline);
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
            existing.actions = spec.actions;
            existing.bg = spec.bg;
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
            existing.on_confirm_handler = spec.on_confirm_handler;
            existing.on_cancel_handler = spec.on_cancel_handler;
            let id = existing.id;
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
            actions: spec.actions,
            bg: spec.bg,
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
            on_confirm_handler: spec.on_confirm_handler,
            on_cancel_handler: spec.on_cancel_handler,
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
            actions: spec.actions,
            bg: spec.bg,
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
            on_confirm_handler: spec.on_confirm_handler,
            on_cancel_handler: spec.on_cancel_handler,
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
