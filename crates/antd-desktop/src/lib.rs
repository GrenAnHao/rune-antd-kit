//! `antd-desktop`: Native desktop widget suite for `antd-rune`.
//!
//! This crate implements desktop-first productivity components (custom window chrome,
//! pointer-anchored context menus, scoped shortcut registry, command palette, native host-backed
//! file/folder pickers, virtual data grid, and split/dock workspace) using only core foundation
//! layers (`antd-tokens` and `antd-primitives`) without depending on `antd-widgets`.
//!
//! All built-in UI strings, tooltips, accessibility labels, and count formatters are driven lazily
//! through [`DesktopLocale`] (via [`UiCtx::locale_ext`](antd_primitives::UiCtx::locale_ext)), with
//! automatic `en-US` / `zh-CN` derivation and full override support through
//! [`AntLocale::with_ext`](antd_tokens::AntLocale::with_ext) and
//! [`ConfigProvider::locale`](antd_tokens::ConfigProvider::locale).

#![forbid(unsafe_code)]

mod action_button;
pub mod command_palette;
pub mod compare_slider;
pub mod confetti_cannon;
pub mod context_menu;
pub mod data_grid;
pub mod dock;
pub mod file_picker;
pub mod floating_block;
pub(crate) mod inline_controls;
pub mod locale;
pub mod magnifier;
pub mod prelude;
pub mod preview_slider;
pub mod property_grid;
pub mod ribbon;
pub mod screenshot;
pub mod shortcuts;
pub mod time_bar;
pub mod window_chrome;

pub use command_palette::{CommandPalette, CommandSpec, FuzzyMatch, fuzzy_match_score};
pub use compare_slider::{CompareChangeFn, CompareOrientation, CompareSlider, CompareSliderPart};
pub use confetti_cannon::{
    ConfettiCannon, ConfettiCannonContainer, ConfettiCannonPart, ConfettiEmitterSpec,
    ConfettiOptions, ConfettiShape, default_confetti_colors,
};
pub use context_menu::{
    ContextMenu, ContextMenuActionFn, ContextMenuArea, ContextMenuCheckFn, ContextMenuExt,
    ContextMenuItem, ContextMenuOpenFn, ContextMenuPart, ContextMenuSelectFn, StandardEditAction,
};
pub use data_grid::{
    DataGridPart, GridAggFunc, GridAggregation, GridAlign, GridCellChangeFn, GridCellEditorKind,
    GridCellRange, GridCellRender, GridCellStyle, GridCellStyleFn, GridCellValidator, GridColumn,
    GridColumnGroup, GridColumnGroupShow, GridColumnReorderFn, GridColumnResizeFn, GridColumnState,
    GridColumnStateEntry, GridCopyFn, GridDateEditorSpec, GridDetailRenderFn, GridEditType,
    GridEditorOption, GridExportCsvFn, GridExportExcelFn, GridExportPdfFn,
    GridFillHandleDirection, GridFilterChangeFn, GridFilterCondition, GridFilterFn,
    GridFilterLogic, GridFilterOption, GridFindMatch,
    GridFindOptions, GridFindState, GridGrandTotalPosition, GridGroupConfig, GridGroupDisplayType,
    GridInfiniteFetchFn, GridInfiniteFilterModel, GridInfiniteRequest, GridInfiniteResponse,
    GridInfiniteStats, GridInfiniteGroup, GridInfiniteGroupedResponse, GridInfiniteEntry,
    GridInfiniteGroupedFetchFn, GridLargeTextEditorSpec, GridActiveChart, GridCellChange,
    GridPaginationChangeFn, GridRowGroupChangeFn, GridRowGroupPanelShow, GridTotalRowPosition,
    GridUndoAction, ActiveRowEdit,
    server_group_keys, set_server_group_keys,
    GridMultiFilter, GridNote,
    GridNoteChangeFn, GridToolbarAlign, GridToolbarBuiltin, GridToolbarButton, GridToolbarItem,
    GridFormula, GridFormulaColumn, GridFormulaValue, evaluate_formula, validate_formula,
    GridBatchEdit, batch_edits, cancel_batch_edit, commit_batch_edit, is_batch_editing,
    start_batch_edit,
    GridPivotField, GridPivotResult, GridPivotRow, GridPivotSpec, GridPivotValue, build_pivot,
    GridChartKind, GridChartModel, GridChartSeries, render_grid_chart,
    GridNumericFn,
    GridNumberEditorSpec, GridPanelTab, GridPin, GridPinChangeFn, GridPinnedRow,
    GridRowDisabledFn, GridRowKeyFn, GridRowReorderFn, GridRowStyleFn, GridRows,
    GridSelectionChangeFn, GridSelectionUpdate, GridSortChangeFn, GridSortOrder, GridSortState,
    GridSorter, GridTextFn, GridTreeParentFn, GridVisualCell, SelectionAgg, VirtualDataGrid,
    add_cell_range, advanced_filter_matches, build_sparkline_bars_shader, cell_ranges,
    clear_range_selection,
    clear_undo_redo_stacks, close_grid_chart, compute_auto_fit_width,
    copy_selection_to_host, create_range_chart, estimate_text_width, find_active_match,
    find_clear_active, find_go_to, find_next, find_previous, find_refresh, find_set_options,
    find_set_search_value, find_state, find_total_matches, get_advanced_filter, get_note,
    infinite_refresh, infinite_stats, is_column_group_opened, is_copy_shortcut,
    pagination_current_page, pagination_go_to_next_page, pagination_go_to_page,
    pagination_go_to_previous_page, pagination_page_size, pagination_set_page_size,
    pagination_total_pages, redo_cell_editing, redo_stack_size, refresh_notes, row_group_columns,
    serialize_selection_tsv, set_advanced_filter, set_cell_ranges, set_column_group_opened,
    set_note, set_row_group_columns, snapshot_column_state, undo_cell_editing, undo_stack_size,
    validate_advanced_filter,
};
pub use dock::{
    DockPanel, DockPanelPart, DockTab, DockTabState, SashDragStep, SplitAxis, SplitWorkspace,
    SplitWorkspacePart, TabReorderFn, WorkspaceNode, apply_sash_drag_step,
    effective_split_ratios, normalize_ratios, snap_threshold,
};
pub use file_picker::{
    DirectoryPicker, DropHoverState, FileDropZone, FilePicker, PathInput, PathPickerMode,
    PickerValidationError, normalize_path, normalize_path_str,
};
pub use floating_block::{
    FloatingBlock, FloatingBlockArea, FloatingBlockExt, FloatingBlockPart, FloatingEasing,
};
pub use locale::{
    CommandPaletteLocale, CompareSliderLocale, ContextMenuLocale, DataGridLocale, DesktopLocale,
    DockWorkspaceLocale, FilePickerLocale, MagnifierLocale, PropertyGridLocale, RibbonLocale,
    ScreenshotLocale, ShortcutLocale, TimeBarLocale, WindowChromeLocale,
};
pub use magnifier::{Magnifier, MagnifierPart, MagnifierSample, MagnifierSampleFn, MagnifierShape};
pub use preview_slider::{
    PreviewHoverChangeFn, PreviewSlider, PreviewSliderPart, PreviewSlotFn, PreviewValueChangeFn,
};
pub use property_grid::{
    ActivePropertyFn, LabelWidthChangeFn, PropertyAlign, PropertyChangeFn, PropertyEnumOption,
    PropertyGrid, PropertyGridPart, PropertyItem, PropertyKind, PropertyValue,
};
pub use ribbon::{
    Ribbon, RibbonCollapseChangeFn, RibbonCommand, RibbonCommandFn, RibbonCommandKind,
    RibbonGroup, RibbonMenuItem, RibbonPart, RibbonTab, RibbonTabChangeFn,
};
pub use screenshot::{
    CropRect, ScreenshotActionFn, ScreenshotConfirmFn, ScreenshotOpenFn, ScreenshotOverlay,
    ScreenshotPart, ScreenshotSelectionFn,
};
pub use shortcuts::{
    KeyChord, PlatformTarget, ShortcutBinding, ShortcutConflict, ShortcutRegistry, ShortcutScope,
};
pub use time_bar::{
    TimeBar, TimeBarPart, TimeChangeFn, TimeHotspot, TimeHotspotClickFn, TimeWindowChangeFn,
};
pub use window_chrome::{
    CaptionStyle, TitleBar, WindowActionFn, WindowChromePart, WindowFrame,
};
