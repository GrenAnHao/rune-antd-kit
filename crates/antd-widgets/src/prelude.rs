//! Convenience prelude for `antd-widgets`, re-exporting enabled component categories alongside
//! `antd-primitives` and `antd-tokens`.

pub use crate::app_root::{AntApp, configure_cx, default_font_families, default_font_smoothing};
#[cfg(feature = "feedback")]
pub use crate::app_root::{AppFeedback, AppModalDialog};
pub use crate::context::{FieldScope, UiCtx, WindowChromeState};
#[cfg(feature = "data-display")]
pub use crate::data_display::*;
#[cfg(feature = "data-entry")]
pub use crate::data_entry::*;
#[cfg(feature = "feedback")]
pub use crate::feedback::*;
#[cfg(feature = "general")]
pub use crate::general::*;
pub use crate::host::{
    ClipboardData, ClipboardProvider, DesktopHost, FileDialogOptions, FileDialogProvider,
    FileDropHooks, FileFilter, HeadlessHost, HostState, NoopHost, WindowAction,
    WindowControlProvider,
};
pub use crate::icons::{self, AntIcon};
#[cfg(feature = "layout")]
pub use crate::layout::*;
pub use crate::locale::{AntLocale, CustomLocale, LocaleExtensions};
pub use crate::motion::{SLIDE_DURATION, SLIDE_EASING, slide_anim};
#[cfg(feature = "navigation")]
pub use crate::navigation::*;
#[cfg(feature = "other")]
pub use crate::other::*;
pub use crate::overlay::{
    OverlayCollector, OverlayLayer, OverlaySink, OverlaySlice, OverlayTier,
};
pub use crate::primitives::{
    CheckIndicator, CheckIndicatorHover, CheckIndicatorState, CircularArc, CircularArcCap,
    CloseIconButton, ConcentricRing, DragAxis, DragOutcome, DragSession, DrawerEdge,
    DrawerTransition, FieldChrome, FieldChromePalette, FieldClearButton, IconSource,
    MenuFocusState, MenuKeyOutcome, MenuNavItem, MenuNavKind, MenuRow, MenuRowPalette,
    MenuSurfaceCard, ModalTransition, MotionPrimitives, OVERLAY_SCROLLBAR_SIZE, OpenChangeFn,
    OverlayScrollBarHandles, OverlayScrollBarInsets, OverlayScrollBarStyle,
    POPUP_ARROW_ALONG_PT, POPUP_ARROW_OUT_EXT_PT, POPUP_SURFACE_APRON_PT, PartModifierFn,
    PartModifiers, PopupArrow, PopupDismiss, PopupFrame, PopupSearchBox, PopupSurface,
    PopupTriggerController, PopupTriggerMode, PopupTriggerState, PopupWidthMode, ScrollBarConfig,
    ScrollBarVisibility, SelectionKeyOutcome, SelectionMode, SelectionModel, SelectionOverflowTag,
    SelectionTag, Slot, attach_menu_kb_pointer_exit, build_overlay_scrollbar_track,
    find_interactive_item, first_enabled_id, get_or_init_overlay_scrollbar_handles,
    handle_menu_key, items_at_path, menu_divider, menu_group_header,
    resolve_popup_arrow_cross_offset, step_active_id,
};
pub use crate::store::WidgetStore;
pub use crate::theme::{
    AntTheme, AntThemeExt, ConfigProvider, ConfigProviderCtxExt, CustomToken, DensityProfile,
    RenderEmptyHook, SeedToken, ThemeAlgorithm, ThemeConfig, ThemeExtensions,
};
pub use crate::types::{ComponentSize, Placement, PresetColor, ValidateStatus, Variant, hex, rgba};
