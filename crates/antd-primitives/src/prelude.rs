//! Convenience prelude for `antd-primitives` and `antd-tokens`.

pub use antd_tokens::prelude::*;

pub use crate::app_root::{AntApp, configure_cx, default_font_families, default_font_smoothing};
pub use crate::context::{FieldScope, UiCtx, WindowChromeState};
pub use crate::dnd::{
    ActiveDrag, CollisionArgs, CollisionDetection, CollisionDetectorFn, DndContext, DndData,
    DndHandle, DndId, DndItemRef, DragCancelEvent, DragEndEvent, DragModifier, DragModifierFn,
    DragMoveEvent, DragOverEvent, DragOverlay, DragOverlayStyle, DragStartEvent, DraggableHandle,
    DroppableEntry, DroppableHandle, ModifierArgs, PersistentDragOffset, PointerActivation,
    SortableContext, SortableDragStyle, SortableItem, SortingStrategy, VerticalDropZone,
    array_move, array_move_vec, reorder_keys_at, resolve_vertical_drop_zone, sortable_curve,
};
pub use crate::drawer::DrawerPlacement;
pub use antd_tokens::locale::is_zh_cn_tag;
pub use antd_tokens::types::{alpha_over, mix};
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
pub use crate::motion::{SLIDE_DURATION, SLIDE_EASING, slide_anim};
pub use crate::overlay::{OverlayCollector, OverlayLayer, OverlaySink, OverlaySlice, OverlayTier};
pub use crate::plot::{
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
pub use crate::theme_ext::{AntThemeExt, ConfigProviderCtxExt, RenderEmptyHook};
