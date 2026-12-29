//! Backwards-compatible facade re-exporting [`super::message`] and [`super::notification`].

pub use super::message::{
    MessageEntry, MessagePart, MessageStackConfig, MessageState, MessageStyle, NoticeKind,
};
pub use super::notification::{
    DEFAULT_NOTIFICATION_DURATION_SECS, DesktopIcon, DesktopNotificationEvent,
    DesktopNotificationEventKind, DesktopNotificationHost, DesktopNotificationItem,
    DesktopOverlayConfig, DesktopOverlayEntry, DesktopOverlayState, DesktopThemeSnapshot,
    NotificationAskSpec, NotificationBeforeCloseFn, NotificationContainer, NotificationEntry,
    NotificationFill, NotificationPart, NotificationPlacement, NotificationShowMode,
    NotificationSpec, NotificationStackConfig, NotificationState, NotificationTarget,
    NotificationTokens, NotificationTransition, NotificationTypeBgs, NotificationVariant,
    format_local_timestamp, format_utc_offset_timestamp,
};
