//! `antd-rune`: Native GPU-rendered Ant Design (v5/v6) component library for Rune.

#![forbid(unsafe_code)]

pub mod app_root {
    //! `AntApp` re-export plus `AppFeedback` (under `feedback` feature).

    pub use antd_primitives::app_root::{
        AntApp, configure_cx, default_font_families, default_font_smoothing,
    };
    #[cfg(feature = "feedback")]
    pub use antd_widgets::feedback::{AppFeedback, AppModalDialog};
}

#[cfg(feature = "desktop")]
pub use antd_desktop as desktop;
#[cfg(feature = "desktop")]
pub use antd_desktop::blockly;
#[cfg(feature = "ai")]
pub use antd_desktop::ai;
#[cfg(feature = "charts")]
pub use antd_desktop::charts;
#[cfg(feature = "devtools")]
pub use antd_desktop::devtools;
#[cfg(feature = "industrial")]
pub use antd_desktop::industrial;
#[cfg(feature = "node-graph")]
pub use antd_desktop::node_graph;
#[cfg(feature = "signal")]
pub use antd_desktop::signal;
#[cfg(feature = "pro")]
pub use antd_pro_kit as pro;

#[cfg(feature = "data-display")]
pub use antd_widgets::data_display;
#[cfg(feature = "data-entry")]
pub use antd_widgets::data_entry;
#[cfg(feature = "feedback")]
pub use antd_widgets::feedback;
#[cfg(feature = "general")]
pub use antd_widgets::general;
/// Unified icon namespace combining official Ant Design SVG icons (Tier-1) and, when `desktop`
/// is enabled, the full vendored extended vector catalog (382 brand icons + 37 extended stroke
/// icons as `STROKE_*`).
pub mod icons {
    #[cfg(not(feature = "__widgets"))]
    pub use antd_primitives::icons::*;
    #[cfg(feature = "__widgets")]
    pub use antd_widgets::icons::*;
    #[cfg(feature = "desktop")]
    pub use antd_desktop::brand_icons::*;
}
#[cfg(feature = "layout")]
pub use antd_widgets::layout;
#[cfg(feature = "navigation")]
pub use antd_widgets::navigation;
#[cfg(feature = "other")]
pub use antd_widgets::other;

pub use antd_primitives::{context, dnd, host, ime, motion, overlay, plot, primitives, store, wave};
#[cfg(any(test, feature = "testing"))]
pub use antd_primitives::testing;
pub use antd_tokens::{breakpoint, calendar, locale, types};

pub mod theme {
    //! Ant Design v5/v6 design tokens and context/element extension traits (`AntThemeExt`,
    //! `ConfigProviderCtxExt`, `RenderEmptyHook`).

    pub use antd_primitives::theme_ext::{AntThemeExt, ConfigProviderCtxExt, RenderEmptyHook};
    pub use antd_tokens::theme::*;
}

pub use antd_primitives::drawer::DrawerPlacement;
pub use antd_tokens::{
    Breakpoint, CalendarDate, ScreenMap, TimeValue, active_breakpoints, alpha_over,
};
pub use app_root::{AntApp, configure_cx, default_font_families, default_font_smoothing};
#[cfg(feature = "feedback")]
pub use app_root::{AppFeedback, AppModalDialog};
pub use context::{FieldScope, UiCtx, WindowChromeState};
#[cfg(feature = "data-display")]
pub use data_display::*;
#[cfg(feature = "data-entry")]
pub use data_entry::*;
#[cfg(feature = "desktop")]
pub use desktop::*;
pub use dnd::{
    ActiveDrag, CollisionArgs, CollisionDetection, CollisionDetectorFn, DndContext, DndData,
    DndHandle, DndId, DndItemRef, DragCancelEvent, DragEndEvent, DragModifier, DragModifierFn,
    DragMoveEvent, DragOverEvent, DragOverlay, DragOverlayStyle, DragStartEvent, DraggableHandle,
    DroppableEntry, DroppableHandle, ModifierArgs, PersistentDragOffset, PointerActivation,
    SortableContext, SortableDragStyle, SortableItem, SortingStrategy, VerticalDropZone,
    array_move, array_move_vec, reorder_keys_at, resolve_vertical_drop_zone, sortable_curve,
};
#[cfg(feature = "feedback")]
pub use feedback::*;
#[cfg(feature = "general")]
pub use general::*;
#[cfg(feature = "native-host")]
pub use host::native::{NativeHost, RuneNativeHost};
pub use host::{
    ClipboardData, ClipboardProvider, DesktopHost, FileDialogOptions, FileDialogProvider,
    FileDropHooks, FileFilter, HeadlessHost, HostState, NoopHost, WindowAction,
    WindowControlProvider,
};
pub use ime::{
    ImeCommitFn, TextEditPool, TextEditPoolSnap, TextEditSlotState, active_app_ime_preedit,
    clear_app_ime_preedit, handle_ime, is_app_ime_focused, mirror_slot_edit, mirror_slot_text,
    read_slot_state, read_slot_text, set_app_ime_focus, sweep_stale_app_ime, sync_app_ime_target,
    touch_text_slot_alive, write_slot_edit, write_slot_text,
};
pub use icons::{
    AntIcon, BrandIconCategory, BrandIconMeta, BrandIconVariant, DEFAULT_STROKE_WIDTH,
    IconAvatarShape, IconSizePreset,
};
#[cfg(feature = "layout")]
pub use layout::*;
pub use locale::{AntLocale, CustomLocale, LocaleExtensions, is_zh_cn_tag};
pub use motion::{SLIDE_DURATION, SLIDE_EASING, slide_anim};
#[cfg(feature = "navigation")]
pub use navigation::*;
#[cfg(feature = "other")]
pub use other::*;
pub use overlay::{OverlayCollector, OverlayLayer, OverlaySink, OverlaySlice, OverlayTier};
pub use plot::{
    AxisConfig, AxisRange, AxisScale, AxisTick, AxisUnit, ChannelLane, CursorOverlayLayer,
    CursorsChangeFn, CurveInterpolation, GridLayer, GridStyle, HoverChangeFn, LayerChannel,
    MipmapSeries, MultiChannelRing, PlayheadChangeFn, PlotBounds, PlotCanvas, PlotController,
    PlotCursorPair, PlotDragMode, PlotInteraction, PlotLayer, PlotLayerEntry, PlotPaintCtx,
    PlotPart, PlotRegion, PlotTheme, PlotTransform, PlotViewport, PlotVisualPreset, RegionLayer,
    SampleBin, SelectionChangeFn, SignalRingBuffer, TraceLayer, TraceSource, TriggerChangeFn,
    TriggerConfig, TriggerEdge, TriggerMode, TriggerResult, ViewportChangeFn,
    WaveformEnvelopeLayer, WaveformSource, WaveformStyle, YAxisSide, decimate_lttb,
    decimate_minmax_slice, format_axis_value, format_timecode, generate_division_ticks,
    generate_linear_ticks, generate_log10_ticks, nice_step,
};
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
#[cfg(feature = "pro")]
pub use pro::{
    CrudModalLocale, CrudToolbar, ProBulkAction, ProLocale, ProLocaleExt, ProToolbar,
    ProToolbarLocale, ProToolbarSnapshot, ProToolbarTag, ProToolbarViewOption, SchemaField,
    SchemaFieldError, SchemaFieldKind, SchemaForm, SchemaFormLocale, SchemaFormValues,
    SchemaValidatorFn, SchemaValue,
};
pub use store::WidgetStore;
pub use theme::{
    AntTheme, AntThemeExt, ColorRamp, ComponentTokenOverrides, ConfigProvider,
    ConfigProviderCtxExt, CustomToken, DensityMetrics, DensityProfile, OpaqueHook,
    RenderEmptyHook, ResolvedComponentTokens, SeedToken, ThemeAlgorithm, ThemeConfig,
    ThemeExtensionRegistry, ThemeExtensions, generate_palette, hsv_to_rgb, rgb_to_hsv,
};
pub use types::{
    ComponentSize, Placement, PresetColor, SRGB_U8_TO_LINEAR, ValidateStatus, Variant, hex,
    linear_to_srgb, mix, parse_hex, relative_luminance, rgba, srgb_to_linear, to_hex,
};

/// Returns all custom WGSL [`rune::ShaderSpec`]s used across `antd-primitives` and enabled
/// `antd-widgets` / `antd-desktop` features, deduplicated by `content_hash()`.
pub fn builtin_shaders() -> Vec<rune::ShaderSpec> {
    let mut out = antd_primitives::builtin_shaders();
    let mut merge = |specs: Vec<rune::ShaderSpec>| {
        for spec in specs {
            if !out
                .iter()
                .any(|s: &rune::ShaderSpec| s.content_hash() == spec.content_hash())
            {
                out.push(spec);
            }
        }
    };
    #[cfg(feature = "__widgets")]
    merge(antd_widgets::builtin_shaders());
    #[cfg(feature = "desktop")]
    merge(antd_desktop::builtin_shaders());
    let _ = &mut merge;
    out
}

pub mod prelude {
    pub use crate::app_root::{
        AntApp, configure_cx, default_font_families, default_font_smoothing,
    };
    #[cfg(feature = "feedback")]
    pub use crate::app_root::{AppFeedback, AppModalDialog};
    pub use crate::context::{FieldScope, UiCtx, WindowChromeState};
    pub use antd_primitives::drawer::DrawerPlacement;
    #[cfg(feature = "data-display")]
    pub use crate::data_display::*;
    #[cfg(feature = "data-entry")]
    pub use crate::data_entry::*;
    #[cfg(feature = "desktop")]
    pub use crate::desktop::*;
    pub use crate::dnd::{
        ActiveDrag, CollisionArgs, CollisionDetection, CollisionDetectorFn, DndContext, DndData,
        DndHandle, DndId, DndItemRef, DragCancelEvent, DragEndEvent, DragModifier, DragModifierFn,
        DragMoveEvent, DragOverEvent, DragOverlay, DragOverlayStyle, DragStartEvent, DraggableHandle,
        DroppableEntry, DroppableHandle, ModifierArgs, PersistentDragOffset, PointerActivation,
        SortableContext, SortableDragStyle, SortableItem, SortingStrategy, VerticalDropZone,
        array_move, array_move_vec, reorder_keys_at, resolve_vertical_drop_zone, sortable_curve,
    };
    #[cfg(feature = "feedback")]
    pub use crate::feedback::*;
    #[cfg(feature = "general")]
    pub use crate::general::*;
    #[cfg(feature = "native-host")]
    pub use crate::host::native::{NativeHost, RuneNativeHost};
    pub use crate::host::{
        ClipboardData, ClipboardProvider, DesktopHost, FileDialogOptions, FileDialogProvider,
        FileDropHooks, FileFilter, HeadlessHost, HostState, NoopHost, WindowAction,
        WindowControlProvider,
    };
    pub use crate::ime::{
        ImeCommitFn, TextEditPool, active_app_ime_preedit, clear_app_ime_preedit, handle_ime,
        is_app_ime_focused, mirror_slot_edit, mirror_slot_text, read_slot_text, set_app_ime_focus,
        sync_app_ime_target, write_slot_edit, write_slot_text,
    };
    pub use crate::icons::{
        self, AntIcon, BrandIconCategory, BrandIconMeta, BrandIconVariant, DEFAULT_STROKE_WIDTH,
        IconAvatarShape, IconSizePreset,
    };
    #[cfg(feature = "layout")]
    pub use crate::layout::*;
    pub use crate::locale::{AntLocale, CustomLocale, LocaleExtensions, is_zh_cn_tag};
    pub use crate::motion::{SLIDE_DURATION, SLIDE_EASING, slide_anim};
    #[cfg(feature = "navigation")]
    pub use crate::navigation::*;
    #[cfg(feature = "other")]
    pub use crate::other::*;
    pub use crate::overlay::{
        OverlayCollector, OverlayLayer, OverlaySink, OverlaySlice, OverlayTier,
    };
    pub use crate::plot::{
        AxisConfig, AxisRange, AxisScale, AxisTick, AxisUnit, ChannelLane, CursorOverlayLayer,
        CursorsChangeFn, CurveInterpolation, GridLayer, GridStyle, HoverChangeFn, LayerChannel,
        MipmapSeries, MultiChannelRing, PlayheadChangeFn, PlotBounds, PlotCanvas, PlotController,
        PlotCursorPair, PlotDragMode, PlotInteraction, PlotLayer, PlotLayerEntry, PlotPaintCtx,
        PlotPart, PlotRegion, PlotTheme, PlotTransform, PlotViewport, PlotVisualPreset,
        RegionLayer, SampleBin, SelectionChangeFn, SignalRingBuffer, TraceLayer, TraceSource,
        TriggerChangeFn, TriggerConfig, TriggerEdge, TriggerMode, TriggerResult, ViewportChangeFn,
        WaveformEnvelopeLayer, WaveformSource, WaveformStyle, YAxisSide, decimate_lttb,
        decimate_minmax_slice, format_axis_value, format_timecode, generate_division_ticks,
        generate_linear_ticks, generate_log10_ticks, nice_step,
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
        PopupTriggerController, PopupTriggerMode, PopupTriggerState, PopupWidthMode,
        ScrollBarConfig, ScrollBarVisibility, SelectionKeyOutcome, SelectionMode, SelectionModel,
        SelectionOverflowTag, SelectionTag, Slot, attach_menu_kb_pointer_exit,
        build_overlay_scrollbar_track, find_interactive_item, first_enabled_id,
        get_or_init_overlay_scrollbar_handles, handle_menu_key, items_at_path, menu_divider,
        menu_group_header, resolve_popup_arrow_cross_offset, step_active_id,
    };
    #[cfg(feature = "pro")]
    pub use crate::pro::{
        CrudModalLocale, CrudToolbar, ProBulkAction, ProLocale, ProLocaleExt, ProToolbar,
        ProToolbarLocale, ProToolbarSnapshot, ProToolbarTag, ProToolbarViewOption, SchemaField,
        SchemaFieldError, SchemaFieldKind, SchemaForm, SchemaFormLocale, SchemaFormValues,
        SchemaValidatorFn, SchemaValue,
    };
    pub use crate::store::WidgetStore;
    pub use crate::theme::{
        AntTheme, AntThemeExt, ColorRamp, ComponentTokenOverrides, ConfigProvider,
        ConfigProviderCtxExt, CustomToken, DensityProfile, RenderEmptyHook,
        ResolvedComponentTokens, SeedToken, ThemeAlgorithm, ThemeConfig, ThemeExtensions,
        generate_palette,
    };
    pub use crate::types::{
        ComponentSize, Placement, PresetColor, ValidateStatus, Variant, alpha_over, hex, mix,
        parse_hex, relative_luminance, rgba, to_hex,
    };
    pub use crate::{Breakpoint, CalendarDate, ScreenMap, TimeValue, active_breakpoints};
}
