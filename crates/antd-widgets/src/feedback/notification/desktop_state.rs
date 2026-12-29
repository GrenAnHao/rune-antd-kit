//! Overlay-local state, `Send`-safe theme/item projections, view, and poll for OS-level
//! desktop notifications (`DesktopOverlayState`).

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use antd_primitives::app_root::configure_cx;
use antd_primitives::context::UiCtx;
use antd_primitives::host::NoopHost;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_primitives::store::WidgetStore;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::{AntTheme, DensityProfile, SeedToken, ThemeAlgorithm, ThemeConfig};
use rune::{
    Color, Cx, DisplayTarget, El, Icon, KeyPolicy, OverlayInput, OverlayLevel, OverlayOptions,
    OverlaySpec, OwnedIcon, Tx, TxHandler, col, el,
};

use crate::feedback::message::NoticeKind;

use super::ProgressLiveMap;
use super::render::{
    NotificationActionRole, RenderCallbacks, RenderCardData, RenderConfig, RenderSurface,
    build_placement_stacks,
};
use super::types::{
    DesktopNotificationEvent, DesktopNotificationEventKind, NotificationAskSpec,
    NotificationBeforeCloseFn, NotificationEntry, NotificationPlacement, NotificationShowMode,
    NotificationStackConfig, NotificationTransition, NotificationVariant,
};

/// Transparent halo margin kept around desktop overlay cards so `theme.box_shadow` never clips.
pub(crate) const SHADOW_GUTTER: f32 = 16.0;

/// Configuration for OS-level floating desktop notification overlays ([`super::desktop::DesktopNotificationHost`]).
#[derive(Clone, Debug)]
pub struct DesktopOverlayConfig {
    pub name: &'static str,
    pub card_width: f32,
    pub margin: f32,
    pub inset: f32,
    pub max_height: f32,
    pub display: DisplayTarget,
    pub level: OverlayLevel,
    pub right_click_clear: bool,
    pub show_clear_bar: bool,
}

impl Default for DesktopOverlayConfig {
    fn default() -> Self {
        Self {
            name: "antd-desktop-notification",
            card_width: 384.0,
            margin: 24.0,
            inset: 24.0,
            max_height: 860.0,
            display: DisplayTarget::Primary,
            level: OverlayLevel::AboveStatus,
            right_click_clear: true,
            show_clear_bar: false,
        }
    }
}

/// `Send`-safe theme/locale projection transferred across `OverlayHandle::update` boundaries.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopThemeSnapshot {
    pub dark: bool,
    pub seed: SeedToken,
    pub density: DensityProfile,
    pub motion: bool,
    pub lang_tag: String,
}

impl Default for DesktopThemeSnapshot {
    fn default() -> Self {
        Self {
            dark: false,
            seed: SeedToken::default(),
            density: DensityProfile::Standard,
            motion: true,
            lang_tag: "en-US".to_owned(),
        }
    }
}

impl DesktopThemeSnapshot {
    pub fn from_ui(theme: &AntTheme, locale: &AntLocale) -> Self {
        let mut seed = theme.seed.clone();
        seed.motion = theme.motion;
        Self {
            dark: theme.dark,
            seed,
            density: theme.density,
            motion: theme.motion,
            lang_tag: locale.lang_tag().to_owned(),
        }
    }

    pub fn to_theme_and_locale(&self, surface_width: f32) -> (AntTheme, AntLocale) {
        let mut algorithms = Vec::new();
        if self.dark {
            algorithms.push(ThemeAlgorithm::Dark);
        }
        if self.density == DensityProfile::Compact {
            algorithms.push(ThemeAlgorithm::Compact);
        }
        if algorithms.is_empty() {
            algorithms.push(ThemeAlgorithm::Default);
        }
        let density = match self.density {
            DensityProfile::Standard | DensityProfile::Compact => None,
            other => Some(other),
        };
        let mut seed = self.seed.clone();
        seed.motion = self.motion;
        let theme = AntTheme::from_config(&ThemeConfig {
            seed,
            algorithms,
            density,
            ..ThemeConfig::default()
        })
        .with_viewport(surface_width);
        let locale = AntLocale::from_lang_tag(&self.lang_tag);
        (theme, locale)
    }
}

/// `Send + Sync` icon representation for desktop OS overlays (`Static` & `Dynamic`).
#[derive(Clone)]
pub enum DesktopIcon {
    Static(&'static Icon),
    Dynamic(OwnedIcon),
}

impl fmt::Debug for DesktopIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Static(ic) => f.debug_tuple("Static").field(&ic.name).finish(),
            Self::Dynamic(ow) => f.debug_tuple("Dynamic").field(&ow.name()).finish(),
        }
    }
}

impl DesktopIcon {
    pub fn from_icon_source(src: &IconSource) -> Option<Self> {
        match src {
            IconSource::Static(ic) => Some(Self::Static(ic)),
            IconSource::Dynamic(ow) => Some(Self::Dynamic(ow.clone())),
            IconSource::Custom(_) => None,
        }
    }

    pub fn to_icon_source(&self) -> IconSource {
        match self {
            Self::Static(ic) => IconSource::Static(ic),
            Self::Dynamic(ow) => IconSource::Dynamic(ow.clone()),
        }
    }
}

/// `Send`-safe desktop notification payload sent into native [`DesktopOverlayState`] queues.
#[derive(Clone)]
pub struct DesktopNotificationItem {
    pub id: u64,
    pub key: Option<String>,
    pub kind: NoticeKind,
    pub variant: NotificationVariant,
    pub placement: NotificationPlacement,
    pub transition: NotificationTransition,
    pub title: String,
    pub description: String,
    pub duration: f64,
    pub show_progress: bool,
    pub pause_on_hover: bool,
    pub show_icon: bool,
    pub closable: bool,
    pub close_on_hover: bool,
    pub stays_open: bool,
    pub show_date_time: bool,
    pub timestamp_text: Option<String>,
    pub ask: Option<NotificationAskSpec>,
    pub bg: Option<Color>,
    pub custom_icon: Option<DesktopIcon>,
    pub on_before_close: Option<NotificationBeforeCloseFn>,
}

impl fmt::Debug for DesktopNotificationItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesktopNotificationItem")
            .field("id", &self.id)
            .field("key", &self.key)
            .field("kind", &self.kind)
            .field("variant", &self.variant)
            .field("placement", &self.placement)
            .field("title", &self.title)
            .field("duration", &self.duration)
            .field("stays_open", &self.stays_open)
            .finish()
    }
}

impl DesktopNotificationItem {
    pub fn from_entry(entry: &NotificationEntry) -> Self {
        Self {
            id: entry.id,
            key: entry.key.clone(),
            kind: entry.kind,
            variant: entry.variant,
            placement: entry.placement,
            transition: entry.transition,
            title: entry.title.clone(),
            description: entry.description.clone(),
            duration: entry.duration,
            show_progress: entry.show_progress,
            pause_on_hover: entry.pause_on_hover,
            show_icon: entry.show_icon,
            closable: entry.closable,
            close_on_hover: entry.close_on_hover,
            stays_open: entry.stays_open,
            show_date_time: entry.show_date_time,
            timestamp_text: entry.timestamp_text.clone(),
            ask: entry.ask.clone(),
            bg: entry.bg,
            custom_icon: entry
                .custom_icon
                .as_ref()
                .and_then(DesktopIcon::from_icon_source),
            on_before_close: entry.on_before_close.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct DesktopOverlayEntry {
    pub item: DesktopNotificationItem,
    pub expires_at: Option<f64>,
    pub paused_remaining: Option<f64>,
}

#[derive(Clone)]
pub(crate) struct DesktopOverlayInit {
    pub placement: NotificationPlacement,
    pub config: DesktopOverlayConfig,
    pub show_mode: NotificationShowMode,
    pub stack: NotificationStackConfig,
    pub max_count: usize,
    pub theme_snapshot: DesktopThemeSnapshot,
    pub events: Arc<Mutex<Vec<DesktopNotificationEvent>>>,
    pub wake_main: Arc<dyn Fn() + Send + Sync>,
}

/// Overlay-local runtime state for one corner of OS-level desktop notifications.
pub struct DesktopOverlayState {
    pub(crate) placement: NotificationPlacement,
    pub(crate) config: DesktopOverlayConfig,
    pub(crate) show_mode: NotificationShowMode,
    pub(crate) stack: NotificationStackConfig,
    pub(crate) max_count: usize,
    pub(crate) theme_snapshot: DesktopThemeSnapshot,
    cached_ui: RefCell<Option<(DesktopThemeSnapshot, f32, AntTheme, AntLocale)>>,
    store: WidgetStore,
    last_now: f64,
    pub(crate) items: Vec<DesktopOverlayEntry>,
    hovered_ids: Rc<RefCell<HashSet<u64>>>,
    stack_hovered: Rc<RefCell<bool>>,
    progress_lives: ProgressLiveMap,
    events: Arc<Mutex<Vec<DesktopNotificationEvent>>>,
    wake_main: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for DesktopOverlayState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesktopOverlayState")
            .field("placement", &self.placement)
            .field("item_count", &self.items.len())
            .finish()
    }
}

impl DesktopOverlayState {
    pub(crate) fn from_init(init: DesktopOverlayInit) -> Self {
        Self {
            placement: init.placement,
            config: init.config,
            show_mode: init.show_mode,
            stack: init.stack,
            max_count: init.max_count,
            theme_snapshot: init.theme_snapshot,
            cached_ui: RefCell::new(None),
            store: WidgetStore::new(),
            last_now: 0.0,
            items: Vec::new(),
            hovered_ids: Rc::new(RefCell::new(HashSet::new())),
            stack_hovered: Rc::new(RefCell::new(false)),
            progress_lives: ProgressLiveMap::default(),
            events: init.events,
            wake_main: init.wake_main,
        }
    }

    /// Constructs a standalone [`DesktopOverlayState`] for headless unit testing of the overlay view & poll.
    pub fn new_for_test(
        placement: NotificationPlacement,
        config: DesktopOverlayConfig,
        theme_snapshot: DesktopThemeSnapshot,
        events: Arc<Mutex<Vec<DesktopNotificationEvent>>>,
        wake_main: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self::from_init(DesktopOverlayInit {
            placement,
            config,
            show_mode: NotificationShowMode::Append,
            stack: NotificationStackConfig::default(),
            max_count: 0,
            theme_snapshot,
            events,
            wake_main,
        })
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn item_ids(&self) -> Vec<u64> {
        self.items.iter().map(|e| e.item.id).collect()
    }

    pub fn is_hovered(&self, id: u64) -> bool {
        self.hovered_ids.borrow().contains(&id)
    }

    pub fn push_item(&mut self, mut item: DesktopNotificationItem, now: f64, tx: &mut Tx) {
        self.last_now = now;
        item.placement = self.placement;
        let dur = if item.stays_open {
            0.0
        } else {
            item.duration.max(0.0)
        };
        let expires = if dur > 0.0 {
            let due = now + dur;
            let wake = if item.show_progress {
                (now + 1.0 / 60.0).min(due)
            } else {
                due
            };
            tx.wake_at(wake);
            Some(due)
        } else {
            None
        };
        if let Some(ref k) = item.key
            && let Some(existing) = self
                .items
                .iter_mut()
                .find(|e| e.item.key.as_deref() == Some(k.as_str()))
        {
            let keep_id = existing.item.id;
            existing.item = item;
            existing.item.id = keep_id;
            existing.expires_at = expires;
            existing.paused_remaining = None;
            if existing.item.show_progress && dur > 0.0 {
                self.progress_lives.reset(keep_id, 1.0);
            } else {
                self.progress_lives.remove(keep_id);
            }
            return;
        }
        if item.show_progress && dur > 0.0 {
            self.progress_lives.reset(item.id, 1.0);
        }
        let entry = DesktopOverlayEntry {
            item,
            expires_at: expires,
            paused_remaining: None,
        };
        match self.show_mode {
            NotificationShowMode::Append => self.items.push(entry),
            NotificationShowMode::Prepend => self.items.insert(0, entry),
        }
        if self.max_count > 0 {
            while self.items.len() > self.max_count {
                if let Some((oldest_idx, _)) = self
                    .items
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, e)| e.item.id)
                {
                    let removed = self.items.remove(oldest_idx);
                    self.hovered_ids.borrow_mut().remove(&removed.item.id);
                    self.progress_lives.remove(removed.item.id);
                } else {
                    break;
                }
            }
        }
    }

    pub fn dismiss_item(&mut self, id: u64) -> bool {
        self.hovered_ids.borrow_mut().remove(&id);
        self.progress_lives.remove(id);
        let before = self.items.len();
        self.items.retain(|e| e.item.id != id);
        self.items.len() != before
    }

    pub fn dismiss_by_key(&mut self, key: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.item.key.as_deref() != Some(key));
        self.hovered_ids
            .borrow_mut()
            .retain(|id| self.items.iter().any(|e| e.item.id == *id));
        self.progress_lives
            .retain_by(|id| self.items.iter().any(|e| e.item.id == id));
        self.items.len() != before
    }

    pub fn clear_all(&mut self) {
        self.hovered_ids.borrow_mut().clear();
        self.progress_lives.clear();
        *self.stack_hovered.borrow_mut() = false;
        self.items.clear();
    }

    fn emit_event(&self, event: DesktopNotificationEvent) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(event);
        }
        (self.wake_main)();
    }

    fn resolve_theme_locale(&self) -> (AntTheme, AntLocale) {
        let surf_w = self.config.card_width + SHADOW_GUTTER * 2.0;
        let mut cache = self.cached_ui.borrow_mut();
        if let Some((ref snap, w, ref th, ref loc)) = *cache
            && snap == &self.theme_snapshot
            && (w - surf_w).abs() < 0.5
        {
            return (th.clone(), loc.clone());
        }
        let (th, loc) = self.theme_snapshot.to_theme_and_locale(surf_w);
        *cache = Some((self.theme_snapshot.clone(), surf_w, th.clone(), loc.clone()));
        (th, loc)
    }

    /// Overlay view function passed to [`OverlaySpec::new`] (never wraps in `AntApp` so `fit_content_height()` measures accurately).
    pub fn view(st: &DesktopOverlayState, cx: &mut Cx<DesktopOverlayState>) -> El {
        let (theme, locale) = st.resolve_theme_locale();
        configure_cx(cx, &theme);
        let ui = UiCtx::new(theme, locale, st.store.clone(), Rc::new(NoopHost));

        if st.items.is_empty() {
            let _ = ui.finish_frame();
            return el().key("antd-desktop-notif-empty").w(1.0).h(1.0);
        }

        let icon_sources: Vec<Option<IconSource>> = st
            .items
            .iter()
            .map(|e| e.item.custom_icon.as_ref().map(DesktopIcon::to_icon_source))
            .collect();
        let cards: Vec<RenderCardData<'_>> = st
            .items
            .iter()
            .zip(icon_sources)
            .map(|(e, custom_icon)| RenderCardData {
                id: e.item.id,
                kind: e.item.kind,
                variant: e.item.variant,
                placement: st.placement,
                transition: e.item.transition,
                title: &e.item.title,
                description: &e.item.description,
                duration: e.item.duration,
                expires_at: e.expires_at,
                paused_remaining: e.paused_remaining,
                stays_open: e.item.stays_open,
                show_progress: e.item.show_progress,
                pause_on_hover: e.item.pause_on_hover,
                show_icon: e.item.show_icon,
                closable: e.item.closable,
                close_on_hover: e.item.close_on_hover,
                show_date_time: e.item.show_date_time,
                timestamp_text: e.item.timestamp_text.as_deref(),
                custom_icon,
                close_icon: None,
                width: None,
                actions: None,
                ask: e.item.ask.as_ref(),
                bg: e.item.bg,
                bg_fill: None,
                progress_bg: None,
                on_before_close: e.item.on_before_close.clone(),
                on_click_handler: None,
                on_close_handler: None,
                on_close_notify: None,
                on_confirm_handler: None,
                on_cancel_handler: None,
                parts: None,
            })
            .collect();

        let make_action = Rc::new(
            |id: u64,
             role: NotificationActionRole,
             before_close: Option<NotificationBeforeCloseFn>,
             _extra: Option<TxHandler>,
             _notify: Option<Arc<dyn Fn() + Send + Sync>>| {
                TxHandler::new(move |st: &mut DesktopOverlayState, tx: &mut Tx| {
                    if !before_close.as_ref().is_none_or(|f| f(role.is_confirm())) {
                        return;
                    }
                    let Some(pos) = st.items.iter().position(|e| e.item.id == id) else {
                        return;
                    };
                    let removed = st.items.remove(pos);
                    st.hovered_ids.borrow_mut().remove(&id);
                    st.progress_lives.remove(id);
                    let kind = match role {
                        NotificationActionRole::Confirm => DesktopNotificationEventKind::Confirmed,
                        NotificationActionRole::Cancel => DesktopNotificationEventKind::Cancelled,
                        NotificationActionRole::Close => DesktopNotificationEventKind::Closed,
                    };
                    st.emit_event(DesktopNotificationEvent {
                        id,
                        key: removed.item.key,
                        placement: st.placement,
                        kind,
                    });
                    if st.items.is_empty() {
                        *st.stack_hovered.borrow_mut() = false;
                        tx.close_window();
                    }
                })
            },
        );

        let on_clear_group = Some(TxHandler::new(
            |st: &mut DesktopOverlayState, tx: &mut Tx| {
                if st.items.is_empty() {
                    tx.close_window();
                    return;
                }
                let pl = st.placement;
                st.clear_all();
                st.emit_event(DesktopNotificationEvent {
                    id: 0,
                    key: None,
                    placement: pl,
                    kind: DesktopNotificationEventKind::ClearedAll,
                });
                tx.close_window();
            },
        ));

        let stack_hov = Rc::clone(&st.stack_hovered);
        let on_stack_hover = Rc::new(move |_pl: NotificationPlacement, inside: bool, tx: &mut Tx| {
            *stack_hov.borrow_mut() = inside;
            tx.wake_at(tx.clock());
        });

        let surface = RenderSurface::DesktopOverlay {
            card_width: st.config.card_width,
            right_click_clear: st.config.right_click_clear,
            show_clear_bar: st.config.show_clear_bar,
        };
        let callbacks = RenderCallbacks {
            make_action,
            on_clear_group,
            hovered_ids: Rc::clone(&st.hovered_ids),
            on_stack_hover,
            clear_on_right_click_global: st.config.right_click_clear,
        };
        let parts = PartModifiers::new();
        let render_cfg = RenderConfig {
            last_now: st.last_now,
            width: st.config.card_width,
            top: 0.0,
            bottom: 0.0,
            rtl: false,
            progress_bg: None,
            type_bgs: None,
            stack: st.stack,
            progress_lives: &st.progress_lives,
        };
        let stacks = build_placement_stacks(
            &ui,
            &cards,
            &render_cfg,
            &surface,
            &callbacks,
            &parts,
        );

        let mut body = col()
            .key("antd-desktop-notif-root")
            .w_full()
            .px(SHADOW_GUTTER)
            .py(SHADOW_GUTTER);
        for (_pl, stack_el) in stacks {
            body = body.child(stack_el);
        }
        let extra = ui.drain_overlays();
        let out = if extra.is_empty() {
            body
        } else {
            col().w_full().child(body).children(extra.into_elements())
        };
        let _ = ui.finish_frame();
        out
    }

    /// Overlay poll function stepping expiry timers with hover pause and 0-FPS idle settle.
    pub fn poll(st: &mut DesktopOverlayState, now: f64, tx: &mut Tx) -> bool {
        if st.items.is_empty() {
            st.hovered_ids.borrow_mut().clear();
            st.progress_lives.clear();
            *st.stack_hovered.borrow_mut() = false;
            return false;
        }
        st.last_now = now;
        let hovered_snapshot = st.hovered_ids.borrow().clone();
        let stack_hov = *st.stack_hovered.borrow();
        let mut next_deadline: Option<f64> = None;
        let mut has_progress = false;

        for entry in &mut st.items {
            let dur = entry.item.duration;
            if entry.item.stays_open || dur <= 0.0 {
                continue;
            }
            if entry.item.pause_on_hover
                && (stack_hov || hovered_snapshot.contains(&entry.item.id))
            {
                if entry.paused_remaining.is_none() {
                    let rem = entry
                        .expires_at
                        .map_or(dur, |due| (due - now).max(0.0));
                    entry.paused_remaining = Some(rem);
                }
                entry.expires_at = None;
                if entry.item.show_progress
                    && let Some(rem) = entry.paused_remaining
                {
                    st.progress_lives
                        .snap(entry.item.id, (rem / dur).clamp(0.0, 1.0) as f32);
                }
                continue;
            }
            if let Some(rem) = entry.paused_remaining.take() {
                entry.expires_at = Some(now + rem);
            }
            let due = *entry.expires_at.get_or_insert(now + dur);
            if due > now {
                next_deadline = Some(next_deadline.map_or(due, |d| d.min(due)));
                if entry.item.show_progress {
                    has_progress = true;
                    st.progress_lives
                        .snap(entry.item.id, ((due - now) / dur).clamp(0.0, 1.0) as f32);
                }
            }
        }

        let mut expired_events = Vec::new();
        st.items.retain(|entry| {
            let keep = entry.item.stays_open
                || entry.item.duration <= 0.0
                || entry.paused_remaining.is_some()
                || entry.expires_at.is_none_or(|due| due > now);
            if !keep {
                expired_events.push(DesktopNotificationEvent {
                    id: entry.item.id,
                    key: entry.item.key.clone(),
                    placement: st.placement,
                    kind: DesktopNotificationEventKind::Expired,
                });
            }
            keep
        });
        st.hovered_ids
            .borrow_mut()
            .retain(|id| st.items.iter().any(|e| e.item.id == *id));
        st.progress_lives
            .retain_by(|id| st.items.iter().any(|e| e.item.id == id));

        let expired_any = !expired_events.is_empty();
        for ev in expired_events {
            st.emit_event(ev);
        }

        if st.items.is_empty() {
            *st.stack_hovered.borrow_mut() = false;
            tx.close_window();
            return expired_any;
        }
        if expired_any {
            tx.animated();
        }
        if let Some(due) = next_deadline {
            let wake = if has_progress {
                (now + 1.0 / 60.0).min(due)
            } else {
                due
            };
            tx.wake_at(wake);
        }
        expired_any
    }
}

pub(crate) fn build_desktop_overlay_spec(
    placement: NotificationPlacement,
    config: &DesktopOverlayConfig,
) -> OverlaySpec<DesktopOverlayState> {
    let w = config.card_width + SHADOW_GUTTER * 2.0;
    let margin = (config.margin - SHADOW_GUTTER).max(0.0);
    let inset = (config.inset - SHADOW_GUTTER).max(0.0);
    OverlaySpec::new(config.name, (w, 0.0), DesktopOverlayState::view)
        .options(OverlayOptions {
            placement: Some(placement.to_overlay_edge(margin, inset)),
            display: config.display.clone(),
            level: config.level,
            keys: KeyPolicy::None,
            input: OverlayInput::Regions,
            ..Default::default()
        })
        .poll(DesktopOverlayState::poll)
        .fit_content_height()
        .min_size((w, 1.0))
        .max_size((w, config.max_height))
        .animate_reveal()
        .release_gpu_when_hidden()
}
