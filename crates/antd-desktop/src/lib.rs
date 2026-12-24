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
pub mod audio_waveform;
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
pub mod mermaid;
pub mod prelude;
pub mod preview_slider;
pub mod property_grid;
pub mod ribbon;
pub mod screenshot;
pub mod shortcuts;
pub mod time_bar;
pub mod window_chrome;

pub use audio_waveform::{
    AudioPlayToggleFn, AudioSeekFn, AudioSelectionFn, AudioViewportFn, AudioWaveform,
    AudioWaveformChannelLayout, AudioWaveformMode, AudioWaveformPart, AudioWaveformRegion,
    AudioWaveformSource,
};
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
    A1Coord, ActiveRowEdit, CheckTriState, DataGridPart, FilterBuilderNode, FilterBuilderOp,
    FormulaError, FormulaSuggestion, GridActiveChart, GridAggEditDistributeFn,
    GridAggEditStrategy, GridAggFunc, GridAggregation, GridAlign, GridAsyncFlushedFn,
    GridAutoGroupColumnDef, GridAutoSizeStrategy, GridBatchEdit, GridBatchLifecycleFn,
    GridBlankFilterPolicy, GridBodyScrollFn, GridCellChange, GridCellChangeFn,
    GridCellClickEvent, GridCellClickFn, GridCellDataType, GridCellEditEvent, GridCellEditEventFn,
    GridCellEditRequest, GridCellEditRequestFn, GridCellEditorKind, GridCellRange, GridCellRender,
    GridCellSelectionChangeFn, GridCellStyle, GridCellStyleFn, GridCellValidator, GridCellValue,
    GridChartEvent, GridChartEventFn, GridChartEventKind, GridChartKind, GridChartModel,
    GridChartSeries, GridClipboardCellHook, GridColSpanFn, GridColumn, GridColumnEditorSelector,
    GridColumnGroup, GridColumnGroupInfo, GridColumnGroupShow, GridColumnInfo,
    GridColumnReorderFn, GridColumnResizeFn, GridColumnSchema, GridColumnState,
    GridColumnStateEntry, GridColumnVisibleFn, GridContextMenuItemsFn, GridCopyFn, GridCustomAggFn,
    GridCustomSortFn, GridDataTypeDef, GridDateEditorSpec, GridDefaultColDef,
    GridDefaultColGroupDef, GridDetailGridInfo, GridDetailHeightFn, GridDetailRenderFn,
    GridEditSource, GridEditType, GridEditableFn, GridEditorOption, GridExcelExportOptions,
    GridExcelSheet, GridExportCsvFn, GridExportExcelFn, GridExportPdfFn,
    GridExternalFilterPassFn, GridExternalFilterPresentFn, GridFillHandleDirection,
    GridFilterChangeFn, GridFilterCondition, GridFilterFn, GridFilterLogic, GridFilterOption,
    GridFilterType, GridFindChangeFn, GridFindMatch, GridFindOptions, GridFindState,
    GridFindTextFn, GridFormula, GridFormulaColumn, GridFormulaValue, GridFullWidthPredicate,
    GridGrandTotalPosition, GridGroupConfig, GridGroupDisplayType, GridGroupOpenedFn,
    GridGroupSelects, GridHandle, GridHeaderValueGetter, GridInfiniteEntry, GridInfiniteFetchFn,
    GridInfiniteFilterModel, GridInfiniteGroup, GridInfiniteGroupedFetchFn,
    GridInfiniteGroupedResponse, GridInfiniteRequest, GridInfiniteResponse, GridInfiniteStats,
    GridKeyCreator, GridLargeTextEditorSpec, GridLoseFocusPolicy, GridMainMenuItemsFn,
    GridMultiFilter, GridMutableRows, GridNavDecision, GridNavigateCellFn, GridNavigateCellParams,
    GridNote, GridNoteChangeFn, GridNoteTrigger, GridNullsOrder, GridNumberEditorSpec,
    GridNumericFn, GridPaginationChangeFn, GridPanelTab, GridPasteError, GridPasteErrorsFn,
    GridPdfExportOptions, GridPdfExportResult, GridPdfFont, GridPin, GridPinChangeFn,
    GridPinnedRow, GridPinnedRowChangeFn, GridPivotField, GridPivotResult, GridPivotRow,
    GridPivotSpec, GridPivotValue, GridPostSortFn, GridQuickFilterTextFn, GridRowClickEvent,
    GridRowClickFn, GridRowDisabledFn, GridRowDropZone, GridRowEditEventFn, GridRowGroupChangeFn,
    GridRowGroupPanelShow, GridRowHeightFn, GridRowKeyFn, GridRowMasterFn, GridRowNode,
    GridRowPin, GridRowPinFn, GridRowReorderFn, GridRowSelection, GridRowSpanFn, GridRowStyleFn,
    GridRows, GridSchema, GridScrollAlign, GridScrollTarget, GridSelectAllScope,
    GridSelectionChangeFn, GridSelectionSnapshot, GridSelectionUpdate, GridServerFindFn,
    GridSideBarPanel, GridSortChangeFn, GridSortOrder, GridSortState, GridSorter, GridState,
    GridStateUpdatedFn, GridStatusBarItem, GridStoreRefreshedFn, GridStoreState,
    GridSuppressKeyboardFn, GridTextFn, GridToolbarAlign, GridToolbarBuiltin, GridToolbarButton,
    GridToolbarItem, GridTotalRowPosition, GridTransaction, GridTransactionResult,
    GridTreeFilterMode, GridTreeMode, GridTreeMoveFn, GridTreeParentFn, GridUndoAction,
    GridValueEquals, GridValueFormatter, GridValueGetter, GridValueParser, GridValueSetter,
    GridViewportFeed, GridVisualCell, SafeRegex, SelectionAgg, VirtualDataGrid, add_cell_range,
    advanced_filter_matches, apply_grid_state, apply_server_side_transaction, batch_edits,
    build_pivot, build_sparkline_bars_live, build_sparkline_bars_shader, cancel_batch_edit,
    cell_ranges, clear_range_selection, clear_undo_redo_stacks, close_grid_chart,
    commit_batch_edit, compute_auto_fit_width, copy_selection_to_host, create_range_chart,
    data_grid_has_active_projection, default_parse_value, dispatch_row_drop_to_zone,
    ensure_column_visible, ensure_row_visible, estimate_text_width, estimate_wrapped_row_height,
    evaluate_formula, evaluate_formula_dag, export_excel_multi_sheet, extract_referenced_ranges,
    find_active_match, find_clear_active, find_go_to, find_next, find_previous, find_refresh,
    find_set_options, find_set_search_value, find_state, find_total_matches,
    flash_transaction_cells, flatten_nested_tree, get_advanced_filter, get_note, infer_data_type,
    infinite_refresh, infinite_stats, is_batch_editing, is_column_group_opened, is_copy_shortcut,
    is_formula_text, is_pivot_mode, notify_rows_changed, pagination_current_page,
    pagination_go_to_next_page, pagination_go_to_page, pagination_go_to_previous_page,
    pagination_page_size, pagination_set_page_size, pagination_total_pages, parse_iso_date,
    redo_cell_editing, redo_stack_size, refresh_notes, refresh_server_side, render_grid_chart,
    retry_server_side_loads, revert_batch_edit, row_group_columns, serialize_selection_tsv,
    set_advanced_filter, set_cell_ranges, set_column_group_opened, set_note, set_pivot_columns,
    set_pivot_mode, set_row_group_columns, set_value_columns, snapshot_column_state,
    snapshot_grid_state, start_batch_edit, suggest_formula_completions, undo_cell_editing,
    undo_stack_size, validate_advanced_filter, validate_formula,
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
    AudioWaveformLocale, CommandPaletteLocale, CompareSliderLocale, ContextMenuLocale,
    DataGridLocale, DesktopLocale, DockWorkspaceLocale, FilePickerLocale, MagnifierLocale,
    MermaidLocale, PropertyGridLocale, RibbonLocale, ScreenshotLocale, ShortcutLocale,
    TimeBarLocale, WindowChromeLocale,
};
pub use magnifier::{Magnifier, MagnifierPart, MagnifierSample, MagnifierSampleFn, MagnifierShape};
pub use mermaid::{
    Mermaid, MermaidActionCtx, MermaidActionsRenderFn, MermaidBodyCtx, MermaidBodyRenderFn,
    MermaidCopyFn, MermaidError, MermaidExpandChangeFn, MermaidExportSvgFn, MermaidHover,
    MermaidPart, MermaidPreviewChangeFn, MermaidTheme, MermaidThemeMeta, MermaidVariant,
    SyntaxMermaid, is_mermaid_supported, mermaid_themes, render_mermaid_svg,
    render_mermaid_svg_bare,
};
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
    CaptionStyle, TitleBar, TitleBarDragMode, WindowActionFn, WindowChromePart, WindowFrame,
    sync_rune_caption_labels,
};
