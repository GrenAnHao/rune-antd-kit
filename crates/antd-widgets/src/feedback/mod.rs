//! Ant Design `Feedback` category (all 11 feedback components).

pub mod alert;
pub mod app_feedback;
pub use antd_primitives::circular_arc;
pub mod drawer;
pub mod indicators;
pub mod message;
pub mod modal;
pub mod modal_queue;
pub mod notices;
pub mod notification;
pub mod overlays;
pub mod popconfirm;
pub mod popconfirm_styles;
pub mod progress;
pub mod result;
pub mod skeleton;
pub mod spin;
pub mod spin_watermark;
pub mod watermark;

pub use alert::{Alert, AlertErrorBoundary, AlertPart, AlertType, AlertVariant};
pub use app_feedback::{AppFeedback, AppModalDialog};
pub use drawer::{
    Drawer, DrawerClosePlacement, DrawerPart, DrawerPlacement, DrawerResizeFn, DrawerSize,
};
pub use message::{
    MessageEntry, MessagePart, MessageStackConfig, MessageState, MessageStyle, NoticeKind,
};
pub use modal::{
    Modal, ModalConfirmKind, ModalFooterRenderFn, ModalMaskStyle, ModalPart, ModalRenderFn,
    modal_with_typed_dismiss,
};
pub use modal_queue::{ModalConfirmInstance, ModalConfirmQueue};
pub use notification::{
    DEFAULT_NOTIFICATION_DURATION_SECS, DesktopIcon, DesktopNotificationEvent,
    DesktopNotificationEventKind, DesktopNotificationHost, DesktopNotificationItem,
    DesktopOverlayCardRect, DesktopOverlayConfig, DesktopOverlayEntry, DesktopOverlayLayoutPlan,
    DesktopOverlayState, DesktopThemeSnapshot, DesktopWorkArea, NotificationAskSpec,
    NotificationBeforeCloseFn, NotificationContainer, NotificationEntry, NotificationFill,
    NotificationPart, NotificationPlacement, NotificationShowMode, NotificationSpec,
    NotificationStackConfig, NotificationState, NotificationTarget, NotificationTokens,
    NotificationTransition, NotificationTypeBgs, NotificationVariant, SHADOW_GUTTER,
    format_local_timestamp, format_utc_offset_timestamp, plan_desktop_overlay_layout,
    resolve_work_area_logical,
};
pub use popconfirm::{
    Popconfirm, PopconfirmButtonProps, PopconfirmPart, PopconfirmStyleInfo, PopconfirmStyles,
};
pub use progress::{
    Progress, ProgressGapPlacement, ProgressLineCap, ProgressPart, ProgressPercentAlign,
    ProgressPercentType, ProgressStatus, ProgressType,
};
pub use result::{ResultPart, ResultStatus, ResultView};
pub use skeleton::{
    Skeleton, SkeletonAvatar, SkeletonButton, SkeletonImage, SkeletonInput, SkeletonNode,
    SkeletonPart, SkeletonShape,
};
pub use spin::{Spin, SpinPart};
pub use watermark::{Watermark, WatermarkPart, WatermarkSpec};
