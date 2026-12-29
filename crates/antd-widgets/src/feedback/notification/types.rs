//! Notification types, desktop notification specs, targets, transitions, and timestamp formatting.

use std::fmt;
use std::sync::Arc;

use antd_tokens::theme::{AntTheme, CustomToken};
use antd_tokens::types::alpha_over;
use rune::time::LocalTime;
use rune::{Align, Color, El, OverlayPlacement, ScreenEdge, Transition, Tx, TxHandler};

use crate::primitives::{IconSource, PartModifiers, Slot};

use crate::feedback::message::NoticeKind;

/// Returns `true` to allow closing the notification, or `false` to veto close
/// (the `bool` parameter indicates `true` for confirmed Ask actions and `false` for cancelled or
/// close-button dismissals).
pub type NotificationBeforeCloseFn = Arc<dyn Fn(bool) -> bool + Send + Sync>;

/// Default notification duration in seconds matching Ant Design (`4.5s`).
pub const DEFAULT_NOTIFICATION_DURATION_SECS: f64 = 4.5;

/// Surface fill supporting solid colors or sRGB linear gradients for notification cards and
/// countdown progress bars.
#[derive(Clone, Debug, PartialEq)]
pub enum NotificationFill {
    Solid(Color),
    LinearGradient {
        angle_rad: f32,
        stops: Vec<(f32, Color)>,
    },
}

impl NotificationFill {
    /// Constructs a solid notification fill.
    pub fn solid(color: Color) -> Self {
        Self::Solid(color)
    }

    /// Constructs a CSS-angle linear gradient fill (degrees converted to radians; stops are
    /// passed directly in sRGB space to Rune's [`El::linear_gradient`]).
    pub fn linear_gradient(angle_deg: f32, stops: impl Into<Vec<(f32, Color)>>) -> Self {
        Self::LinearGradient {
            angle_rad: angle_deg.to_radians(),
            stops: stops.into(),
        }
    }

    /// Applies this fill directly onto `el` (used for progress bars and raw backgrounds).
    pub fn apply(&self, el: El) -> El {
        match self {
            Self::Solid(color) => el.fill(*color),
            Self::LinearGradient { angle_rad, stops } => {
                if stops.is_empty() {
                    el
                } else {
                    el.linear_gradient(*angle_rad, stops.clone())
                }
            }
        }
    }

    /// Applies this fill onto a notification card ensuring solid fills and gradient stops are
    /// composited opaque (`a == 1.0`) over `backdrop`.
    pub fn apply_opaque_over(&self, el: El, backdrop: Color) -> El {
        match self {
            Self::Solid(color) => {
                let opaque = Color {
                    a: 1.0,
                    ..alpha_over(*color, backdrop)
                };
                el.fill(opaque)
            }
            Self::LinearGradient { angle_rad, stops } => {
                if stops.is_empty() {
                    el.fill(backdrop)
                } else {
                    let opaque_stops: Vec<(f32, Color)> = stops
                        .iter()
                        .map(|(t, c)| {
                            let oc = if c.a < 1.0 {
                                Color {
                                    a: 1.0,
                                    ..alpha_over(*c, backdrop)
                                }
                            } else {
                                *c
                            };
                            (*t, oc)
                        })
                        .collect();
                    el.fill(backdrop).linear_gradient(*angle_rad, opaque_stops)
                }
            }
        }
    }
}

/// Optional per-status background fills (`notification/demo/component-token.tsx`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationTypeBgs {
    pub success: Option<NotificationFill>,
    pub info: Option<NotificationFill>,
    pub warning: Option<NotificationFill>,
    pub error: Option<NotificationFill>,
}

impl NotificationTypeBgs {
    /// Looks up the background fill configured for `kind`.
    pub fn for_kind(&self, kind: NoticeKind) -> Option<&NotificationFill> {
        match kind {
            NoticeKind::Success => self.success.as_ref(),
            NoticeKind::Info => self.info.as_ref(),
            NoticeKind::Warning => self.warning.as_ref(),
            NoticeKind::Error => self.error.as_ref(),
            NoticeKind::Loading => None,
        }
    }
}

/// Official Ant Design `Notification` component tokens (`CustomToken`).
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationTokens {
    pub width: f32,
    pub progress_bg: Option<NotificationFill>,
    pub color_success_bg: Option<NotificationFill>,
    pub color_info_bg: Option<NotificationFill>,
    pub color_warning_bg: Option<NotificationFill>,
    pub color_error_bg: Option<NotificationFill>,
}

impl CustomToken for NotificationTokens {
    fn derive(_theme: &AntTheme) -> Self {
        Self {
            width: 384.0,
            progress_bg: None,
            color_success_bg: None,
            color_info_bg: None,
            color_warning_bg: None,
            color_error_bg: None,
        }
    }
}

/// Semantic sub-parts of [`super::NotificationState`] and [`super::NotificationContainer`]
/// customizable via [`crate::primitives::PartModifiers<NotificationPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotificationPart {
    Stack,
    Card,
    Icon,
    Title,
    Description,
    Timestamp,
    Actions,
    AskActions,
    ConfirmButton,
    CancelButton,
    CloseButton,
    ProgressTrack,
    ProgressBar,
    Container,
    ClearBar,
}

/// Official Ant Design 6-corner notification placement (also mapped to OS work-area edges for
/// [`NotificationTarget::Desktop`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationPlacement {
    Top,
    TopLeft,
    #[default]
    TopRight,
    Bottom,
    BottomLeft,
    BottomRight,
}

impl NotificationPlacement {
    pub const ALL: [Self; 6] = [
        Self::Top,
        Self::TopLeft,
        Self::TopRight,
        Self::Bottom,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::TopLeft => 1,
            Self::TopRight => 2,
            Self::Bottom => 3,
            Self::BottomLeft => 4,
            Self::BottomRight => 5,
        }
    }

    pub(crate) fn stack_key(self) -> &'static str {
        match self {
            Self::TopRight => "antd-notification-stack",
            Self::Top => "antd-notification-stack-top",
            Self::TopLeft => "antd-notification-stack-topLeft",
            Self::Bottom => "antd-notification-stack-bottom",
            Self::BottomLeft => "antd-notification-stack-bottomLeft",
            Self::BottomRight => "antd-notification-stack-bottomRight",
        }
    }

    /// Converts this 6-corner placement into a native [`rune::OverlayPlacement`] anchored inside the
    /// display work area (excluding taskbar/dock).
    pub(crate) fn to_overlay_edge(self, margin: f32, inset: f32) -> OverlayPlacement {
        let (edge, align) = match self {
            Self::Top => (ScreenEdge::Top, Align::Center),
            Self::TopLeft => (ScreenEdge::Top, Align::Start),
            Self::TopRight => (ScreenEdge::Top, Align::End),
            Self::Bottom => (ScreenEdge::Bottom, Align::Center),
            Self::BottomLeft => (ScreenEdge::Bottom, Align::Start),
            Self::BottomRight => (ScreenEdge::Bottom, Align::End),
        };
        OverlayPlacement::Edge {
            edge,
            margin,
            align,
            inset,
        }
    }
}

/// Collapsible stack configuration for [`super::NotificationState`] (`notification/demo/stack.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotificationStackConfig {
    pub enabled: bool,
    pub threshold: usize,
}

impl Default for NotificationStackConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold: 3,
        }
    }
}

/// Routing destination for a notification.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationTarget {
    /// Primary application window (`cx.window_key()` is `None` or `Some("main")`).
    #[default]
    Window,
    /// Specific named application window (`cx.window_key() == Some(key)`).
    WindowKey(String),
    /// Clipped in-layout container (`NotificationContainer::new(token, ...)`).
    Canvas(String),
    /// Real OS-level floating desktop overlay.
    Desktop,
}

impl NotificationTarget {
    /// Returns `true` when an entry with this target should render inside the window identified by `window_key`.
    pub fn matches_window(&self, window_key: Option<&str>) -> bool {
        match self {
            Self::Window => matches!(window_key, None | Some("main")),
            Self::WindowKey(target) => match window_key {
                Some(active) => active == target,
                None => target == "main",
            },
            Self::Canvas(_) | Self::Desktop => false,
        }
    }
}

/// Visual and behavioral variant beyond standard Ant Design notifications (`Fatal` / `Ask`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationVariant {
    /// Standard Ant Design notification card.
    #[default]
    Standard,
    /// Persistent critical alert with crimson left accent and no auto-close.
    Fatal,
    /// Persistent confirmation prompt with Confirm / Cancel actions.
    Ask,
}

/// Stack insertion order when new notifications arrive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationShowMode {
    /// Appends newest notifications at the bottom of the stack (Ant Design default).
    #[default]
    Append,
    /// Prepends newest notifications at the top of the stack.
    Prepend,
}

/// Entrance/exit slide and fade transition (`TransitionMode` parity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationTransition {
    /// Automatically derives slide direction from [`NotificationPlacement`] + fade.
    #[default]
    Auto,
    Right2Left,
    Left2Right,
    Bottom2Top,
    Top2Bottom,
    Right2LeftWithFade,
    Left2RightWithFade,
    Bottom2TopWithFade,
    Top2BottomWithFade,
    Fade,
    None,
}

impl NotificationTransition {
    /// Resolves this transition mode into a Rune [`rune::Transition`].
    pub fn to_rune_transition(self, placement: NotificationPlacement, motion_enabled: bool) -> Transition {
        if !motion_enabled {
            return Transition::none();
        }
        match self {
            Self::Auto => {
                // Keep Auto entrance/exit opaque (pure directional slide) so Rune's inherited
                // `ElementInfo::opacity` stays `1.0` mid-slide (matching `notification_desktop.rs`).
                let (dx, dy) = match placement {
                    NotificationPlacement::TopLeft | NotificationPlacement::BottomLeft => (-64.0, 0.0),
                    NotificationPlacement::TopRight | NotificationPlacement::BottomRight => (64.0, 0.0),
                    NotificationPlacement::Top => (0.0, -48.0),
                    NotificationPlacement::Bottom => (0.0, 48.0),
                };
                Transition::offset(dx, dy)
            }
            Self::Right2Left => Transition::offset(48.0, 0.0),
            Self::Left2Right => Transition::offset(-48.0, 0.0),
            Self::Bottom2Top => Transition::offset(0.0, 36.0),
            Self::Top2Bottom => Transition::offset(0.0, -36.0),
            Self::Right2LeftWithFade => Transition::offset(48.0, 0.0).combined(Transition::opacity()),
            Self::Left2RightWithFade => Transition::offset(-48.0, 0.0).combined(Transition::opacity()),
            Self::Bottom2TopWithFade => Transition::offset(0.0, 36.0).combined(Transition::opacity()),
            Self::Top2BottomWithFade => Transition::offset(0.0, -36.0).combined(Transition::opacity()),
            Self::Fade => Transition::opacity(),
            Self::None => Transition::none(),
        }
    }
}

/// Interactive `Ask` prompt button copy overrides (defaults resolve lazily from `cx.locale()`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationAskSpec {
    pub confirm_text: Option<String>,
    pub cancel_text: Option<String>,
}

/// Lifecycle event emitted from [`NotificationTarget::Desktop`] overlays back to the host app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DesktopNotificationEventKind {
    Confirmed,
    Cancelled,
    Closed,
    Expired,
    ClearedAll,
}

/// Event record drained via [`super::NotificationState::drain_desktop_events`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopNotificationEvent {
    pub id: u64,
    pub key: Option<String>,
    pub placement: NotificationPlacement,
    pub kind: DesktopNotificationEventKind,
}

/// Formats `epoch_ms` in the OS local timezone as `"yyyy/MM/dd HH:mm:ss"`.
pub fn format_local_timestamp(epoch_ms: i64) -> String {
    let t = LocalTime::at(epoch_ms);
    format!(
        "{:04}/{:02}/{:02} {:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// Formats `epoch_ms` with an explicit UTC offset in seconds as `"yyyy/MM/dd HH:mm:ss"` for deterministic tests.
pub fn format_utc_offset_timestamp(epoch_ms: i64, offset_secs: i32) -> String {
    let t = LocalTime::at_offset(epoch_ms, offset_secs);
    format!(
        "{:04}/{:02}/{:02} {:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[derive(Clone)]
pub struct NotificationEntry {
    pub id: u64,
    pub key: Option<String>,
    pub kind: NoticeKind,
    pub placement: NotificationPlacement,
    pub title: String,
    pub description: String,
    pub duration: f64,
    pub expires_at: Option<f64>,
    pub paused_remaining: Option<f64>,
    pub show_progress: bool,
    pub pause_on_hover: bool,
    pub show_icon: bool,
    pub closable: bool,
    pub custom_icon: Option<IconSource>,
    pub close_icon: Option<IconSource>,
    pub width: Option<f32>,
    pub actions: Option<Slot>,
    pub bg: Option<Color>,
    pub bg_fill: Option<NotificationFill>,
    pub progress_bg: Option<NotificationFill>,
    pub target: NotificationTarget,
    pub variant: NotificationVariant,
    pub transition: NotificationTransition,
    pub show_date_time: bool,
    pub created_at_ms: Option<i64>,
    pub timestamp_text: Option<String>,
    pub close_on_hover: bool,
    pub stays_open: bool,
    pub ask: Option<NotificationAskSpec>,
    pub on_before_close: Option<NotificationBeforeCloseFn>,
    pub on_click_handler: Option<TxHandler>,
    pub on_close_handler: Option<TxHandler>,
    pub on_close_notify: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_confirm_handler: Option<TxHandler>,
    pub on_cancel_handler: Option<TxHandler>,
    pub parts: Option<PartModifiers<NotificationPart>>,
}

impl fmt::Debug for NotificationEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NotificationEntry")
            .field("id", &self.id)
            .field("key", &self.key)
            .field("kind", &self.kind)
            .field("target", &self.target)
            .field("variant", &self.variant)
            .field("placement", &self.placement)
            .field("transition", &self.transition)
            .field("title", &self.title)
            .field("width", &self.width)
            .field("duration", &self.duration)
            .field("stays_open", &self.stays_open)
            .field("show_progress", &self.show_progress)
            .field("pause_on_hover", &self.pause_on_hover)
            .field("show_date_time", &self.show_date_time)
            .field("close_on_hover", &self.close_on_hover)
            .finish()
    }
}

/// Rich builder specification for [`super::NotificationState::open_entry`], supporting standard
/// Ant Design options as well as desktop presets, OS overlays, Canvas containers,
/// and secondary Windows.
#[derive(Clone)]
pub struct NotificationSpec {
    pub key: Option<String>,
    pub kind: NoticeKind,
    pub placement: NotificationPlacement,
    pub title: String,
    pub description: String,
    pub duration_secs: f64,
    pub show_progress: bool,
    pub pause_on_hover: bool,
    pub show_icon: bool,
    pub closable: bool,
    pub custom_icon: Option<IconSource>,
    pub close_icon: Option<IconSource>,
    pub width: Option<f32>,
    pub actions: Option<Slot>,
    pub bg: Option<Color>,
    pub bg_fill: Option<NotificationFill>,
    pub progress_bg: Option<NotificationFill>,
    pub target: NotificationTarget,
    pub variant: NotificationVariant,
    pub transition: NotificationTransition,
    pub show_date_time: bool,
    pub timestamp_text: Option<String>,
    pub close_on_hover: bool,
    pub stays_open: bool,
    pub ask: Option<NotificationAskSpec>,
    pub on_before_close: Option<NotificationBeforeCloseFn>,
    pub on_click_handler: Option<TxHandler>,
    pub on_close_handler: Option<TxHandler>,
    pub on_close_notify: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_confirm_handler: Option<TxHandler>,
    pub on_cancel_handler: Option<TxHandler>,
    pub parts: Option<PartModifiers<NotificationPart>>,
}

impl fmt::Debug for NotificationSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NotificationSpec")
            .field("key", &self.key)
            .field("kind", &self.kind)
            .field("target", &self.target)
            .field("variant", &self.variant)
            .field("placement", &self.placement)
            .field("title", &self.title)
            .field("width", &self.width)
            .field("duration_secs", &self.duration_secs)
            .field("stays_open", &self.stays_open)
            .finish()
    }
}

impl NotificationSpec {
    pub fn new(kind: NoticeKind, title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            key: None,
            kind,
            placement: NotificationPlacement::TopRight,
            title: title.into(),
            description: description.into(),
            duration_secs: DEFAULT_NOTIFICATION_DURATION_SECS,
            show_progress: false,
            pause_on_hover: true,
            show_icon: true,
            closable: true,
            custom_icon: None,
            close_icon: None,
            width: None,
            actions: None,
            bg: None,
            bg_fill: None,
            progress_bg: None,
            target: NotificationTarget::Window,
            variant: NotificationVariant::Standard,
            transition: NotificationTransition::Auto,
            show_date_time: false,
            timestamp_text: None,
            close_on_hover: false,
            stays_open: false,
            ask: None,
            on_before_close: None,
            on_click_handler: None,
            on_close_handler: None,
            on_close_notify: None,
            on_confirm_handler: None,
            on_cancel_handler: None,
            parts: None,
        }
    }

    /// Timestamped `Info` preset with local timestamp enabled.
    pub fn info(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Info, title, description).show_date_time(true)
    }

    /// Timestamped `Success` preset with local timestamp enabled.
    pub fn success(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Success, title, description).show_date_time(true)
    }

    /// Timestamped `Warning` preset with local timestamp enabled.
    pub fn warning(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Warning, title, description).show_date_time(true)
    }

    /// Timestamped `Error` preset with local timestamp enabled.
    pub fn error(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Error, title, description).show_date_time(true)
    }

    /// `Fatal` preset: stays open indefinitely, non-closable by default, crimson styling.
    pub fn fatal(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Error, title, description)
            .variant(NotificationVariant::Fatal)
            .stays_open(true)
            .closable(false)
            .show_date_time(true)
    }

    /// `Ask` preset: stays open with Confirm / Cancel buttons and close-veto hook.
    pub fn ask(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(NoticeKind::Info, title, description)
            .variant(NotificationVariant::Ask)
            .stays_open(true)
            .closable(true)
            .show_date_time(true)
            .ask_spec(NotificationAskSpec::default())
    }

    /// Convenience builder enabling both local timestamp and hover-revealed close button.
    pub fn timestamped(kind: NoticeKind, title: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(kind, title, description)
            .show_date_time(true)
            .close_on_hover(true)
    }

    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    pub fn placement(mut self, placement: NotificationPlacement) -> Self { self.placement = placement; self }
    pub fn duration(mut self, secs: f64) -> Self { self.duration_secs = secs.max(0.0); self }
    pub fn show_progress(mut self, show: bool) -> Self { self.show_progress = show; self }
    pub fn pause_on_hover(mut self, pause: bool) -> Self { self.pause_on_hover = pause; self }
    pub fn show_icon(mut self, show: bool) -> Self { self.show_icon = show; self }
    pub fn closable(mut self, closable: bool) -> Self { self.closable = closable; self }
    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self { self.custom_icon = Some(icon.into()); self }
    pub fn close_icon(mut self, icon: impl Into<IconSource>) -> Self { self.close_icon = Some(icon.into()); self }
    pub fn width(mut self, width: f32) -> Self { self.width = Some(width.max(200.0)); self }
    pub fn actions(mut self, btn: impl Into<Slot>) -> Self { self.actions = Some(btn.into()); self }
    pub fn bg(mut self, color: Color) -> Self { self.bg = Some(color); self }
    pub fn bg_fill(mut self, fill: NotificationFill) -> Self { self.bg_fill = Some(fill); self }
    pub fn progress_bg(mut self, fill: NotificationFill) -> Self { self.progress_bg = Some(fill); self }

    pub fn target(mut self, target: NotificationTarget) -> Self { self.target = target; self }
    pub fn in_window(mut self, window_key: impl Into<String>) -> Self {
        self.target = NotificationTarget::WindowKey(window_key.into());
        self
    }
    pub fn in_canvas(mut self, token: impl Into<String>) -> Self {
        self.target = NotificationTarget::Canvas(token.into());
        self
    }
    pub fn desktop(mut self) -> Self { self.target = NotificationTarget::Desktop; self }

    pub fn variant(mut self, variant: NotificationVariant) -> Self { self.variant = variant; self }
    pub fn transition(mut self, transition: NotificationTransition) -> Self { self.transition = transition; self }
    pub fn show_date_time(mut self, show: bool) -> Self { self.show_date_time = show; self }
    pub fn timestamp_text(mut self, text: impl Into<String>) -> Self {
        self.show_date_time = true;
        self.timestamp_text = Some(text.into());
        self
    }
    pub fn close_on_hover(mut self, close_on_hover: bool) -> Self {
        self.close_on_hover = close_on_hover;
        self
    }
    pub fn stays_open(mut self, stays_open: bool) -> Self {
        self.stays_open = stays_open;
        if stays_open {
            self.duration_secs = 0.0;
        }
        self
    }
    pub fn ask_spec(mut self, ask: NotificationAskSpec) -> Self {
        self.ask = Some(ask);
        self
    }
    pub fn confirm_text(mut self, label: impl Into<String>) -> Self {
        let ask = self.ask.get_or_insert_with(NotificationAskSpec::default);
        ask.confirm_text = Some(label.into());
        self
    }
    pub fn cancel_text(mut self, label: impl Into<String>) -> Self {
        let ask = self.ask.get_or_insert_with(NotificationAskSpec::default);
        ask.cancel_text = Some(label.into());
        self
    }
    pub fn on_before_close(
        mut self,
        f: impl Fn(bool) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.on_before_close = Some(Arc::new(f));
        self
    }
    pub fn on_confirm<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.on_confirm_handler = Some(TxHandler::new(f));
        self
    }
    pub fn on_cancel<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.on_cancel_handler = Some(TxHandler::new(f));
        self
    }
    pub fn on_confirm_handler(mut self, handler: TxHandler) -> Self {
        self.on_confirm_handler = Some(handler);
        self
    }
    pub fn on_cancel_handler(mut self, handler: TxHandler) -> Self {
        self.on_cancel_handler = Some(handler);
        self
    }
    pub fn on_click<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_click_handler = Some(TxHandler::new(f));
        self
    }
    pub fn on_click_handler(mut self, handler: TxHandler) -> Self {
        self.on_click_handler = Some(handler);
        self
    }
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_close_handler = Some(TxHandler::new(f));
        self
    }
    pub fn on_close_handler(mut self, handler: TxHandler) -> Self {
        self.on_close_handler = Some(handler);
        self
    }
    pub fn on_close_notify(mut self, f: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_close_notify = Some(Arc::new(f));
        self
    }
    pub fn parts(mut self, parts: PartModifiers<NotificationPart>) -> Self {
        match self.parts {
            Some(ref mut existing) => existing.extend_from(parts),
            None => self.parts = Some(parts),
        }
        self
    }
    pub fn map_part(
        mut self,
        part: NotificationPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts
            .get_or_insert_with(PartModifiers::new)
            .push_part(part, f);
        self
    }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts
            .get_or_insert_with(PartModifiers::new)
            .push_root(f);
        self
    }
}
