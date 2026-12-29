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
    Color, Cx, Display, DisplayEvent, DisplayTarget, El, Icon, KeyPolicy, OverlayInput,
    OverlayLevel, OverlayOptions, OverlaySpec, OwnedIcon, Tx, TxHandler, col, el,
};

use crate::feedback::message::NoticeKind;

use super::ProgressLiveMap;
use super::render::{
    NotificationActionRole, RenderCallbacks, RenderCardData, RenderConfig, RenderSurface,
    build_placement_stacks, is_stack_expanded, measured_card_height,
};
use super::types::{
    DesktopNotificationEvent, DesktopNotificationEventKind, NotificationAskSpec,
    NotificationBeforeCloseFn, NotificationEntry, NotificationPlacement, NotificationShowMode,
    NotificationStackConfig, NotificationTransition, NotificationVariant,
};

/// Transparent halo margin kept around desktop overlay cards so `theme.box_shadow` never clips.
pub const SHADOW_GUTTER: f32 = 16.0;
const CLEAR_BAR_HEIGHT: f32 = 34.0;
const DEFAULT_CARD_HEIGHT_ESTIMATE: f32 = 112.0;
const DEFAULT_RICH_CARD_HEIGHT_ESTIMATE: f32 = 138.0;
const STACK_PEEK_STEP: f32 = 8.0;
const STACK_EXPANDED_GAP: f32 = 16.0;
const STACK_VISIBLE_LAYERS: usize = 3;

/// DPI-normalized logical monitor work area (excluding taskbar and docked app bars).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopWorkArea {
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

impl DesktopWorkArea {
    /// Converts a physical-pixel `(origin, size)` work area and monitor DPI `scale` into logical points.
    pub fn from_physical(origin: (i32, i32), size: (u32, u32), scale: f32) -> Self {
        let s = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        Self {
            origin_x: origin.0 as f32 / s,
            origin_y: origin.1 as f32 / s,
            width: (size.0 as f32 / s).max(1.0),
            height: (size.1 as f32 / s).max(1.0),
            scale: s,
        }
    }

    /// Queries `display.work_area()` (Windows `rcWork` / macOS `visibleFrame` / X11 `_NET_WORKAREA`)
    /// and converts it to logical points using `display.scale`.
    pub fn from_display(display: &Display) -> Self {
        let (origin, size) = display.work_area();
        Self::from_physical(origin, size, display.scale as f32)
    }
}

/// Resolves the target display's logical work area from a live [`rune::displays`] slice.
pub fn resolve_work_area_logical(
    displays: &[Display],
    target: &DisplayTarget,
) -> Option<DesktopWorkArea> {
    let matched = match target {
        DisplayTarget::Id(id) => displays.iter().find(|d| d.id.as_ref() == Some(id)),
        DisplayTarget::Native(nid) => displays.iter().find(|d| d.native_id() == Some(*nid)),
        _ => None,
    }
    .or_else(|| displays.iter().find(|d| d.primary))
    .or_else(|| displays.first())?;
    Some(DesktopWorkArea::from_display(matched))
}

/// Global logical `WorkArea`-space bounds of one visible card produced by [`plan_desktop_overlay_layout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopOverlayCardRect {
    /// Index into the newest-first `card_heights` slice (`0` = front/newest card).
    pub index: usize,
    pub top: f32,
    pub bottom: f32,
    pub height: f32,
    pub collapsed_back: bool,
}

/// Complete height-budgeted placement plan for one corner OS desktop notification overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopOverlayLayoutPlan {
    pub card_width: f32,
    pub max_overlay_height: f32,
    pub available_cards_height: f32,
    pub force_stack_collapse: bool,
    pub effective_stack: NotificationStackConfig,
    pub max_visible_expanded: usize,
    pub overflow_hidden_count: usize,
    pub show_clear_bar: bool,
    /// `[x, y, w, h]` of the overlay window in global logical `WorkArea` coordinates.
    pub overlay_rect: [f32; 4],
    pub visible_cards: Vec<DesktopOverlayCardRect>,
}

/// Pure, deterministic `WorkArea` height-budget planner guaranteeing zero half-clipped cards
/// across DPI scales, monitor heights, and all 6 notification placements.
///
/// `card_heights` must be ordered newest -> oldest (`card_heights[0]` is the front/newest card).
pub fn plan_desktop_overlay_layout(
    work_area: DesktopWorkArea,
    config: &DesktopOverlayConfig,
    placement: NotificationPlacement,
    stack: NotificationStackConfig,
    expanded: bool,
    card_heights: &[f32],
) -> DesktopOverlayLayoutPlan {
    let margin = config.margin.max(SHADOW_GUTTER);
    let inset = config.inset.max(SHADOW_GUTTER);
    let edge_margin = (margin - SHADOW_GUTTER).max(0.0);
    let edge_inset = (inset - SHADOW_GUTTER).max(0.0);
    let card_width = config
        .card_width
        .min((work_area.width - 2.0 * inset).max(200.0))
        .max(200.0);
    let overlay_w = card_width + 2.0 * SHADOW_GUTTER;
    let work_area_max_overlay_h = (work_area.height - 2.0 * edge_margin).max(1.0);
    let max_overlay_height = work_area_max_overlay_h.min(config.max_height.max(1.0));
    let inner_budget_h = (max_overlay_height - 2.0 * SHADOW_GUTTER).max(1.0);

    let is_bottom = matches!(
        placement,
        NotificationPlacement::Bottom
            | NotificationPlacement::BottomLeft
            | NotificationPlacement::BottomRight
    );
    let is_right = matches!(
        placement,
        NotificationPlacement::TopRight | NotificationPlacement::BottomRight
    );
    let is_center = matches!(
        placement,
        NotificationPlacement::Top | NotificationPlacement::Bottom
    );
    let ox = if is_center {
        work_area.origin_x + (work_area.width - overlay_w) * 0.5
    } else if is_right {
        work_area.origin_x + work_area.width - overlay_w - edge_inset
    } else {
        work_area.origin_x + edge_inset
    };

    if card_heights.is_empty() {
        let oy = if is_bottom {
            work_area.origin_y + work_area.height - 1.0 - edge_margin
        } else {
            work_area.origin_y + edge_margin
        };
        return DesktopOverlayLayoutPlan {
            card_width,
            max_overlay_height,
            available_cards_height: inner_budget_h,
            force_stack_collapse: false,
            effective_stack: stack,
            max_visible_expanded: 0,
            overflow_hidden_count: 0,
            show_clear_bar: false,
            overlay_rect: [ox, oy, overlay_w, 1.0],
            visible_cards: Vec::new(),
        };
    }

    let heights: Vec<f32> = card_heights
        .iter()
        .map(|&h| {
            if h.is_finite() && h > 1.0 {
                h
            } else {
                DEFAULT_CARD_HEIGHT_ESTIMATE
            }
        })
        .collect();
    let n = heights.len();
    let front_h = heights[0];
    let total_cards_h =
        heights.iter().sum::<f32>() + (n.saturating_sub(1) as f32) * STACK_EXPANDED_GAP;
    let base_show_clear = config.show_clear_bar && n >= 2;
    let base_budget = (inner_budget_h
        - if base_show_clear {
            CLEAR_BAR_HEIGHT
        } else {
            0.0
        })
    .max(front_h.min(inner_budget_h));
    let fits_all_unstacked = total_cards_h <= base_budget + 0.01;

    let (
        force_stack_collapse,
        effective_stack,
        show_clear_bar,
        available_cards_height,
        max_visible_expanded,
        overflow_hidden_count,
    ) = if !fits_all_unstacked {
        let forced = !stack.enabled;
        let eff_stack = if forced {
            NotificationStackConfig {
                enabled: true,
                threshold: 1,
            }
        } else {
            stack
        };
        let avail_h = (inner_budget_h - CLEAR_BAR_HEIGHT).max(front_h.min(inner_budget_h));
        let mut used = 0.0_f32;
        let mut k = 0_usize;
        for &h in &heights {
            let step = if k == 0 { h } else { STACK_EXPANDED_GAP + h };
            if k == 0 || used + step <= avail_h + 0.01 {
                used += step;
                k += 1;
            } else {
                break;
            }
        }
        let max_vis = k.max(1);
        let overflow = n.saturating_sub(max_vis);
        (forced, eff_stack, true, avail_h, max_vis, overflow)
    } else {
        (false, stack, base_show_clear, base_budget, n, 0)
    };

    let is_stacked = effective_stack.enabled && n > effective_stack.threshold;
    let clear_h = if show_clear_bar {
        CLEAR_BAR_HEIGHT
    } else {
        0.0
    };
    let content_cards_h = if is_stacked && !expanded {
        let visible_layers = n.min(STACK_VISIBLE_LAYERS);
        front_h + (visible_layers.saturating_sub(1) as f32) * STACK_PEEK_STEP
    } else {
        heights.iter().take(max_visible_expanded).sum::<f32>()
            + (max_visible_expanded.saturating_sub(1) as f32) * STACK_EXPANDED_GAP
    };
    let overlay_h = (content_cards_h + clear_h + 2.0 * SHADOW_GUTTER).min(max_overlay_height);
    let oy = if is_bottom {
        work_area.origin_y + work_area.height - overlay_h - edge_margin
    } else {
        work_area.origin_y + edge_margin
    };
    let content_top = oy + SHADOW_GUTTER + clear_h;

    let mut visible_cards = Vec::new();
    if is_stacked && !expanded {
        let visible_layers = n.min(STACK_VISIBLE_LAYERS);
        let deck_h = front_h + (visible_layers.saturating_sub(1) as f32) * STACK_PEEK_STEP;
        for depth in 0..visible_layers {
            let edge_off = depth as f32 * STACK_PEEK_STEP;
            let (top, bottom) = if is_bottom {
                let b = content_top + deck_h - edge_off;
                (b - front_h, b)
            } else {
                let t = content_top + edge_off;
                (t, t + front_h)
            };
            visible_cards.push(DesktopOverlayCardRect {
                index: depth,
                top,
                bottom,
                height: front_h,
                collapsed_back: depth >= 1,
            });
        }
    } else {
        let mut y = content_top;
        for (idx, &h) in heights.iter().take(max_visible_expanded).enumerate() {
            visible_cards.push(DesktopOverlayCardRect {
                index: idx,
                top: y,
                bottom: y + h,
                height: h,
                collapsed_back: false,
            });
            y += h + STACK_EXPANDED_GAP;
        }
    }

    DesktopOverlayLayoutPlan {
        card_width,
        max_overlay_height,
        available_cards_height,
        force_stack_collapse,
        effective_stack,
        max_visible_expanded,
        overflow_hidden_count,
        show_clear_bar,
        overlay_rect: [ox, oy, overlay_w, overlay_h],
        visible_cards,
    }
}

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
            max_height: 1400.0,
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
    work_area: Option<DesktopWorkArea>,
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
        let work_area = resolve_work_area_logical(&rune::displays(), &init.config.display);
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
            work_area,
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

    pub fn set_work_area_for_test(&mut self, work_area: DesktopWorkArea) {
        self.work_area = Some(work_area);
    }

    pub fn set_stack_for_test(&mut self, stack: NotificationStackConfig) {
        self.stack = stack;
    }

    pub fn on_displays(
        st: &mut DesktopOverlayState,
        _ev: &DisplayEvent,
        displays: &[Display],
        _tx: &mut Tx,
    ) {
        if let Some(wa) = resolve_work_area_logical(displays, &st.config.display) {
            st.work_area = Some(wa);
        }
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
        if self.work_area.is_none() {
            self.work_area = resolve_work_area_logical(&rune::displays(), &self.config.display);
        }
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

        let mut ordered_items: Vec<&DesktopOverlayEntry> = st.items.iter().collect();
        ordered_items.sort_by_key(|e| std::cmp::Reverse(e.item.id));
        let ordered_heights: Vec<f32> = ordered_items
            .iter()
            .map(|e| {
                measured_card_height(&st.store, ui.scope(), "antd-notif-desktop", e.item.id)
                    .unwrap_or(if e.item.variant == NotificationVariant::Ask || e.item.show_date_time {
                        DEFAULT_RICH_CARD_HEIGHT_ESTIMATE
                    } else {
                        DEFAULT_CARD_HEIGHT_ESTIMATE
                    })
            })
            .collect();
        let edge_margin = (st.config.margin.max(SHADOW_GUTTER) - SHADOW_GUTTER).max(0.0);
        let fallback_wa = DesktopWorkArea {
            origin_x: 0.0,
            origin_y: 0.0,
            width: 1920.0,
            height: st.config.max_height + 2.0 * edge_margin,
            scale: 1.0,
        };
        let wa = st.work_area.unwrap_or(fallback_wa);
        let stack_key = format!("{}-desktop-os", st.placement.stack_key());
        let expanded = is_stack_expanded(&st.store, ui.scope(), &stack_key);
        let plan = plan_desktop_overlay_layout(
            wa,
            &st.config,
            st.placement,
            st.stack,
            expanded,
            &ordered_heights,
        );

        let surface = RenderSurface::DesktopOverlay {
            card_width: plan.card_width,
            right_click_clear: st.config.right_click_clear,
            show_clear_bar: plan.show_clear_bar,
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
            width: plan.card_width,
            top: 0.0,
            bottom: 0.0,
            rtl: false,
            progress_bg: None,
            type_bgs: None,
            stack: plan.effective_stack,
            progress_lives: &st.progress_lives,
            max_visible_expanded: Some(plan.max_visible_expanded),
            total_count_override: Some(st.items.len()),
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
    let margin = (config.margin.max(SHADOW_GUTTER) - SHADOW_GUTTER).max(0.0);
    let inset = (config.inset.max(SHADOW_GUTTER) - SHADOW_GUTTER).max(0.0);
    let spec_max_h = resolve_work_area_logical(&rune::displays(), &config.display).map_or(
        config.max_height,
        |wa| (wa.height - 2.0 * margin).max(1.0).min(config.max_height),
    );
    OverlaySpec::new(config.name, (w, 0.0), DesktopOverlayState::view)
        .options(OverlayOptions {
            placement: Some(placement.to_overlay_edge(margin, inset)),
            display: config.display.clone(),
            level: config.level,
            keys: KeyPolicy::None,
            input: OverlayInput::Regions,
            ..Default::default()
        })
        .on_displays(DesktopOverlayState::on_displays)
        .poll(DesktopOverlayState::poll)
        .fit_content_height()
        .min_size((w, 1.0))
        .max_size((w, spec_max_h))
        .animate_reveal()
        .release_gpu_when_hidden()
}
