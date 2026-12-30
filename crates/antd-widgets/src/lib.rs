//! `antd-widgets`: All 71 standard Ant Design (v5/v6) components and SVG icon catalog built on
//! `antd-tokens` and `antd-primitives`, with acyclic category Cargo feature gating.

#![forbid(unsafe_code)]

pub use antd_primitives::{
    circular_arc, context, core_icons, drawer, host, ime, motion, overlay, primitives, store, wave,
};
#[cfg(any(test, feature = "testing"))]
pub use antd_primitives::testing;
pub use antd_tokens::{breakpoint, calendar, locale, types};

pub mod theme {
    //! Ant Design v5/v6 design tokens and context/element extension traits (`AntThemeExt`,
    //! `ConfigProviderCtxExt`, `RenderEmptyHook`).

    pub use antd_primitives::theme_ext::{AntThemeExt, ConfigProviderCtxExt, RenderEmptyHook};
    pub use antd_tokens::theme::*;
}

pub mod app_root;
#[cfg(any(feature = "data-display", feature = "__tag", feature = "__tooltip"))]
pub mod data_display;
#[cfg(any(feature = "data-entry", feature = "__choice"))]
pub mod data_entry;
#[cfg(feature = "feedback")]
pub mod feedback;
#[cfg(feature = "general")]
pub mod general;
pub mod icons;
#[cfg(feature = "layout")]
pub mod layout;
#[cfg(any(feature = "navigation", feature = "__pagination"))]
pub mod navigation;
#[cfg(feature = "other")]
pub mod other;
pub mod prelude;

pub use app_root::{AntApp, configure_cx, default_font_families, default_font_smoothing};
#[cfg(feature = "feedback")]
pub use app_root::{AppFeedback, AppModalDialog};
pub use context::{FieldScope, UiCtx, WindowChromeState};
#[cfg(feature = "data-display")]
pub use data_display::*;
#[cfg(feature = "data-entry")]
pub use data_entry::*;
#[cfg(feature = "feedback")]
pub use feedback::*;
#[cfg(feature = "general")]
pub use general::*;
pub use host::{
    ClipboardData, ClipboardProvider, DesktopHost, FileDialogOptions, FileDialogProvider,
    FileDropHooks, FileFilter, HeadlessHost, HostState, NoopHost, WindowAction,
    WindowControlProvider,
};
pub use icons::AntIcon;
#[cfg(feature = "layout")]
pub use layout::*;
pub use locale::{AntLocale, CustomLocale, LocaleExtensions};
pub use motion::{SLIDE_DURATION, SLIDE_EASING, slide_anim};
#[cfg(feature = "navigation")]
pub use navigation::*;
#[cfg(feature = "other")]
pub use other::*;
pub use overlay::{OverlayCollector, OverlayLayer, OverlaySink, OverlaySlice, OverlayTier};
pub use primitives::{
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
pub use store::WidgetStore;
pub use theme::{
    AntTheme, AntThemeExt, ColorRamp, ComponentTokenOverrides, ConfigProvider,
    ConfigProviderCtxExt, CustomToken, DensityProfile, RenderEmptyHook, ResolvedComponentTokens,
    SeedToken, ThemeAlgorithm, ThemeConfig, ThemeExtensions, generate_palette,
};
pub use types::{
    ComponentSize, Placement, PresetColor, ValidateStatus, Variant, hex, mix, parse_hex,
    relative_luminance, rgba, to_hex,
};

/// Returns all custom WGSL [`rune::ShaderSpec`]s used by `antd-primitives` and the enabled
/// `antd-widgets` feature set, deduplicated by `content_hash()`.
pub fn builtin_shaders() -> Vec<rune::ShaderSpec> {
    let mut out = antd_primitives::builtin_shaders();
    let mut push = |spec: rune::ShaderSpec| {
        if !out
            .iter()
            .any(|s: &rune::ShaderSpec| s.content_hash() == spec.content_hash())
        {
            out.push(spec);
        }
    };
    #[cfg(feature = "data-display")]
    {
        push(data_display::avatar_badge::badge::shader_spec());
        push(data_display::image::image_progress::shader_spec());
        push(data_display::tour::shader_spec());
    }
    #[cfg(feature = "general")]
    push(general::typography_edit::shader_spec());
    #[cfg(feature = "navigation")]
    push(navigation::steps::steps_panel::shader_spec());
    #[cfg(feature = "other")]
    push(other::border_beam::shader_spec());
    let _ = &mut push;
    out
}
