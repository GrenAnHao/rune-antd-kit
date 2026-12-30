//! Shared grid types: pin/sort/align enums, palette, `GridConfig`, `GridCallbacks`, `GridShared`,
//! pinned summary rows, and key/range helpers.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Deref;
use std::rc::Rc;
use rune::{Color, Cursor, El, Key, KeyEvent, Mods, OverlayTarget, StateAccess, Tx};
use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility;
use antd_primitives::primitives::{PartModifiers, SelectionMode};
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{alpha_over, rgba};
use crate::context_menu::ContextMenuItem;
use crate::data_grid::export::pdf_font::GridPdfFont;
use crate::data_grid::formula::dag::{A1Coord, FormulaError};
use crate::data_grid::interact::batch::GridBatchEdit;
use crate::data_grid::interact::column_dnd::{GridColDnd, GridColumnReorderFn};
use crate::data_grid::interact::fill_series::GridFillHandleDirection;
use crate::data_grid::interact::notes::{GridNoteChangeFn, NotesMap};
use crate::data_grid::interact::ranges::GridCellRange;
use crate::data_grid::interact::row_edit::GridEditType;
use crate::data_grid::interact::selection::{CheckTriState, GridGroupSelects, GridSelectAllScope, GridSelectionSnapshot};
use crate::data_grid::model::column::{GridAutoGroupColumnDef, GridAutoSizeStrategy, GridCellStyleFn, GridColumn, GridColumnGroup, GridRowDisabledFn, GridRowStyleFn};
use crate::data_grid::model::infinite::{GridInfiniteGroup, InfiniteCache};
use crate::data_grid::model::row_model::{DisplayRowRef, GridAggregation, GridDetailRenderFn, GridGroupConfig, GridRows, GridTreeParentFn, ProjectedBacking, ProjectedRows};
use crate::data_grid::model::transaction::GridTransactionResult;
use crate::data_grid::model::tree_model::GridTreeFilterMode;
use crate::data_grid::model::value::{
    GridAggEditStrategy, GridCellValue, GridClipboardCellHook, GridCustomAggFn, GridDetailHeightFn,
    GridExternalFilterPassFn, GridExternalFilterPresentFn, GridFullWidthPredicate, GridPostSortFn,
    GridQuickFilterTextFn, GridRowHeightFn, GridRowMasterFn, GridRowPin, GridRowPinFn,
};
use crate::data_grid::query::find::{FindRender, GridFindMatch, GridFindOptions, GridFindState};
use crate::data_grid::state_snapshot::GridState;
use crate::data_grid::view::charts::GridChartKind;
use crate::data_grid::query::search_cache::SearchTextCache;
use crate::data_grid::view::pagination::GridPaginationChangeFn;
use crate::data_grid::view::row_group_panel::{GridGrandTotalPosition, GridGroupDisplayType, GridRowGroupChangeFn, GridRowGroupPanelShow};
use super::state::{ActiveCellEdit, CellChangeTracker, CopyFlashTracker, RangeDragState};
use super::GridStoreState;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DataGridPart {
    Root, Header, FloatingFilter, PinnedSummary, Row, Cell, Footer,
    Pagination, RowGroupPanel, ColumnPanel, FindBar, Toolbar, ChartPanel, SideBar,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridPanelTab { #[default] Columns, Filters, Pivot, Custom(String) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridPin { #[default] None, Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridSortOrder { Ascend, Descend }

impl GridSortOrder {
    pub const fn flip(self) -> Self { match self { Self::Ascend => Self::Descend, Self::Descend => Self::Ascend } }
    pub const fn cycle(current: Option<Self>) -> Option<Self> {
        match current { None => Some(Self::Ascend), Some(Self::Ascend) => Some(Self::Descend), Some(Self::Descend) => None }
    }
    pub const fn is_ascending(self) -> bool { matches!(self, Self::Ascend) }
    pub const fn apply(self, ord: std::cmp::Ordering) -> std::cmp::Ordering { match self { Self::Ascend => ord, Self::Descend => ord.reverse() } }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GridSortState { pub column_id: String, pub order: GridSortOrder }
impl GridSortState {
    pub fn new(column_id: impl Into<String>, order: GridSortOrder) -> Self { Self { column_id: column_id.into(), order } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridAlign { #[default] Left, Center, Right }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridPasteError { pub row_id: String, pub col_id: String, pub raw: String, pub message: String }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridLoseFocusPolicy { #[default] Commit, Cancel, Ignore }

/// Origin of a cell edit mutation or read-only edit request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridEditSource { Inline, FullRow, Paste, Fill, Clear, Api, BatchCommit }

/// Payload delivered to `on_cell_edit_request` when `read_only_edit` is enabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridCellEditRequest {
    pub orig_idx: usize,
    pub display_row: usize,
    pub row_id: String,
    pub column_id: String,
    pub old_value: String,
    pub new_value: String,
    pub source: GridEditSource,
}

/// Payload delivered to `on_row_click` and `on_row_double_click`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridRowClickEvent {
    pub orig_idx: Option<usize>,
    pub display_row: usize,
    pub row_id: String,
    pub is_group: bool,
    pub mods: Mods,
    pub clicks: u8,
}

/// Payload delivered to `on_cell_click` and `on_cell_double_click`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridCellClickEvent {
    pub orig_idx: Option<usize>,
    pub display_row: usize,
    pub row_id: String,
    pub column_id: String,
    pub visual_col: usize,
    pub value: String,
    pub mods: Mods,
    pub clicks: u8,
}

/// Payload delivered to cell/row editing start and stop lifecycle events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridCellEditEvent {
    pub orig_idx: usize,
    pub display_row: usize,
    pub row_id: String,
    pub column_id: String,
    pub value: String,
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridChartEventKind { Created, KindChanged, Closed }

/// Payload delivered to `on_chart_event`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridChartEvent {
    pub kind: GridChartEventKind,
    pub chart_kind: GridChartKind,
    pub source_range: Option<((usize, usize), (usize, usize))>,
}

/// Input parameters passed to `navigate_to_next_cell` and `tab_to_next_cell`.
#[derive(Clone, Debug, PartialEq)]
pub struct GridNavigateCellParams {
    pub key: Key,
    pub previous_cell: (usize, usize),
    pub next_cell: Option<(usize, usize)>,
    pub backwards: bool,
    pub editing: bool,
}

/// Decision returned by `navigate_to_next_cell` and `tab_to_next_cell`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridNavDecision { #[default] Default, Suppress, Redirect(usize, usize) }

/// Trigger mode for displaying cell note previews.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridNoteTrigger { #[default] Click, Hover }

/// Cross-grid row drop callback.
pub(crate) type GridRowDropFn = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;
/// Normalized inclusive `(row, col)` cell range pair.
pub(crate) type CellRange = ((usize, usize), (usize, usize));
/// Evaluated formula cell cache map keyed by `(orig_idx, column_id)`.
pub(crate) type FormulaEvalMap = HashMap<(usize, String), Result<GridCellValue, FormulaError>>;

/// Cross-grid row drop zone registered in `WidgetStore`.
#[derive(Clone)]
pub struct GridRowDropZone {
    pub target_grid_key: String,
    pub on_drop: GridRowDropFn,
}
impl std::fmt::Debug for GridRowDropZone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GridRowDropZone").field("target_grid_key", &self.target_grid_key).finish_non_exhaustive()
    }
}
impl GridRowDropZone {
    pub fn new(
        target_grid_key: impl Into<String>,
        on_drop: impl Fn(StateAccess<'_>, &[String], &mut Tx) + 'static,
    ) -> Self {
        Self { target_grid_key: target_grid_key.into(), on_drop: Rc::new(on_drop) }
    }
}

pub type GridSortChangeFn = Rc<dyn Fn(StateAccess<'_>, &[GridSortState], &mut Tx)>;
pub type GridColumnResizeFn = Rc<dyn Fn(StateAccess<'_>, &str, f32, &mut Tx)>;
pub type GridSelectionChangeFn = Rc<dyn Fn(StateAccess<'_>, &GridSelectionSnapshot, &mut Tx)>;
pub type GridPinChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, GridPin, &mut Tx)>;
pub type GridFilterChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, &[String], &mut Tx)>;
pub type GridCopyFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type GridCellChangeFn = Rc<dyn Fn(StateAccess<'_>, usize, &str, &str, &mut Tx)>;
pub type GridCellEditRequestFn = Rc<dyn Fn(StateAccess<'_>, &GridCellEditRequest, &mut Tx)>;
pub type GridRowClickFn = Rc<dyn Fn(StateAccess<'_>, &GridRowClickEvent, &mut Tx)>;
pub type GridCellClickFn = Rc<dyn Fn(StateAccess<'_>, &GridCellClickEvent, &mut Tx)>;
pub type GridCellEditEventFn = Rc<dyn Fn(StateAccess<'_>, &GridCellEditEvent, &mut Tx)>;
pub type GridRowEditEventFn = Rc<dyn Fn(StateAccess<'_>, &GridCellEditEvent, &mut Tx)>;
pub type GridCellSelectionChangeFn = Rc<dyn Fn(StateAccess<'_>, &[GridCellRange], &mut Tx)>;
pub type GridStateUpdatedFn = Rc<dyn Fn(StateAccess<'_>, &GridState, &mut Tx)>;
pub type GridFindChangeFn = Rc<dyn Fn(StateAccess<'_>, &GridFindState, &mut Tx)>;
pub type GridBodyScrollFn = Rc<dyn Fn(StateAccess<'_>, f32, f32, &mut Tx)>;
pub type GridColumnVisibleFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;
pub type GridGroupOpenedFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;
pub type GridPinnedRowChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, Option<GridRowPin>, &mut Tx)>;
pub type GridChartEventFn = Rc<dyn Fn(StateAccess<'_>, &GridChartEvent, &mut Tx)>;
pub type GridStoreRefreshedFn = Rc<dyn Fn(StateAccess<'_>, Option<&[String]>, &mut Tx)>;
pub type GridBatchLifecycleFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;
pub type GridAsyncFlushedFn = Rc<dyn Fn(StateAccess<'_>, &GridTransactionResult, &mut Tx)>;
pub type GridNavigateCellFn = Rc<dyn Fn(&GridNavigateCellParams) -> GridNavDecision>;
pub type GridSuppressKeyboardFn = Rc<dyn Fn(&KeyEvent, Option<(usize, &str)>, bool) -> bool>;
pub type GridFindTextFn<T> = Rc<dyn Fn(&T, usize, &str) -> String>;
pub type GridRowReorderFn = Rc<dyn Fn(StateAccess<'_>, &[usize], &mut Tx)>;
pub type GridTreeMoveFn = Rc<dyn Fn(StateAccess<'_>, &str, Option<&str>, &mut Tx)>;
pub type GridServerFindFn = Rc<dyn Fn(&str, &GridFindOptions) -> Vec<GridFindMatch>>;
pub type GridContextMenuItemsFn = Rc<dyn Fn(Option<(usize, &str)>) -> Vec<ContextMenuItem>>;
pub type GridMainMenuItemsFn = Rc<dyn Fn(&str) -> Vec<ContextMenuItem>>;
pub type GridPasteErrorsFn = Rc<dyn Fn(StateAccess<'_>, &[GridPasteError], &mut Tx)>;
pub type GridExportCsvFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type GridExportXlsxFn = Rc<dyn Fn(StateAccess<'_>, &[u8], &mut Tx)>;
pub type GridExportPdfFn = Rc<dyn Fn(StateAccess<'_>, &[u8], &mut Tx)>;

#[derive(Clone)]
pub enum GridStatusBarItem {
    TotalRowCount, FilteredRowCount, SelectedRowCount, SelectionAggregations,
    Custom { id: String, render: Rc<dyn Fn(&UiCtx) -> El> },
}

#[derive(Clone)]
pub enum GridSideBarPanel {
    Columns, Filters, Pivot,
    Custom { id: String, title: String, render: Rc<dyn Fn(&UiCtx) -> El> },
}

#[derive(Clone, Debug, Default)]
pub struct GridPinnedRow { pub cells: HashMap<String, String> }
impl GridPinnedRow {
    pub fn new() -> Self { Self::default() }
    pub fn cell(mut self, col_id: impl Into<String>, text: impl Into<String>) -> Self { self.cells.insert(col_id.into(), text.into()); self }
    pub fn cells(mut self, cells: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        for (k, v) in cells { self.cells.insert(k.into(), v.into()); }
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GridPalette {
    pub surface_bg: Color, pub header_bg: Color, pub row_bg: Color, pub row_striped_bg: Color,
    pub row_hover_bg: Color, pub row_selected_bg: Color, pub row_selected_hover_bg: Color,
    pub row_disabled_bg: Color, pub cell_active_border: Color, pub border_color: Color,
    pub footer_bg: Color, pub pin_shadow_color: Color,
}

impl GridPalette {
    pub(crate) fn from_theme(theme: &AntTheme) -> Self {
        let base = theme.color_bg_container;
        Self {
            surface_bg: base,
            header_bg: alpha_over(theme.components.table_header_bg, base),
            row_bg: base,
            row_striped_bg: alpha_over(theme.color_fill_alter, base),
            row_hover_bg: alpha_over(theme.components.table_row_hover_bg, base),
            row_selected_bg: alpha_over(theme.primary.base.alpha(0.12), base),
            row_selected_hover_bg: alpha_over(theme.primary.base.alpha(0.18), base),
            row_disabled_bg: alpha_over(theme.color_bg_container_disabled, base),
            cell_active_border: theme.primary.base,
            border_color: theme.color_border_secondary,
            footer_bg: alpha_over(theme.color_fill_alter, base),
            pin_shadow_color: if theme.dark { rgba(0, 0, 0, 0.45) } else { rgba(0, 0, 0, 0.08) },
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct GridCallbacks {
    pub on_selection_change: Option<GridSelectionChangeFn>,
    pub on_sort: Option<GridSortChangeFn>,
    pub on_column_resize: Option<GridColumnResizeFn>,
    pub on_pin_change: Option<GridPinChangeFn>,
    pub on_filter_change: Option<GridFilterChangeFn>,
    pub on_column_reorder: Option<GridColumnReorderFn>,
    pub on_copy: Option<GridCopyFn>,
    pub on_cell_change: Option<GridCellChangeFn>,
    pub on_export_csv: Option<GridExportCsvFn>,
    pub on_export_xlsx: Option<GridExportXlsxFn>,
    pub on_export_pdf: Option<GridExportPdfFn>,
    pub on_note_change: Option<GridNoteChangeFn>,
    pub on_pagination_change: Option<GridPaginationChangeFn>,
    pub on_row_group_change: Option<GridRowGroupChangeFn>,
    pub on_cell_edit_request: Option<GridCellEditRequestFn>,
    pub on_row_click: Option<GridRowClickFn>,
    pub on_row_double_click: Option<GridRowClickFn>,
    pub on_cell_click: Option<GridCellClickFn>,
    pub on_cell_double_click: Option<GridCellClickFn>,
    pub on_cell_editing_started: Option<GridCellEditEventFn>,
    pub on_cell_editing_stopped: Option<GridCellEditEventFn>,
    pub on_row_editing_started: Option<GridRowEditEventFn>,
    pub on_row_editing_stopped: Option<GridRowEditEventFn>,
    pub on_cell_selection_changed: Option<GridCellSelectionChangeFn>,
    pub on_state_updated: Option<GridStateUpdatedFn>,
    pub on_find_changed: Option<GridFindChangeFn>,
    pub on_body_scroll: Option<GridBodyScrollFn>,
    pub on_column_visible: Option<GridColumnVisibleFn>,
    pub on_column_group_opened: Option<GridGroupOpenedFn>,
    pub on_row_group_opened: Option<GridGroupOpenedFn>,
    pub on_pinned_rows_changed: Option<GridPinnedRowChangeFn>,
    pub on_chart_event: Option<GridChartEventFn>,
    pub on_store_refreshed: Option<GridStoreRefreshedFn>,
    pub on_batch_editing_started: Option<GridBatchLifecycleFn>,
    pub on_batch_editing_stopped: Option<GridBatchLifecycleFn>,
    pub on_async_transactions_flushed: Option<GridAsyncFlushedFn>,
}

/// Config & hook fields shared verbatim between `VirtualDataGrid<T>` and `GridShared<T>`.
/// Exposed on `GridShared<T>` via `Deref` so consumers keep `shared.<field>` without duplication.
pub(crate) struct GridConfig<T: 'static> {
    pub is_row_disabled: Option<GridRowDisabledFn<T>>,
    pub select_all_scope: GridSelectAllScope,
    pub group_selects: GridGroupSelects,
    pub selectable: bool,
    pub selection_mode: SelectionMode,
    pub cell_selection: bool,
    pub bordered: bool,
    pub cell_borders: bool,
    pub striped: bool,
    pub group_header_height: Option<f32>,
    pub floating_filters_height: Option<f32>,
    pub show_row_numbers: bool,
    pub show_checkbox_col: bool,
    pub draggable_rows: bool,
    pub floating_filters: bool,
    pub loading: bool,
    pub scroll_bar_visibility: ScrollBarVisibility,
    pub virtual_columns: bool,
    pub builtin_context_menu: bool,
    pub column_groups: Vec<GridColumnGroup>,
    pub group_config: GridGroupConfig,
    pub default_expanded_depth: u32,
    pub tree_parent: Option<GridTreeParentFn<T>>,
    pub detail_render: Option<GridDetailRenderFn<T>>,
    pub detail_height: f32,
    pub row_height_fn: Option<GridRowHeightFn<T>>,
    pub detail_height_fn: Option<GridDetailHeightFn<T>>,
    pub is_row_master: Option<GridRowMasterFn<T>>,
    pub is_full_width_row: Option<GridFullWidthPredicate<T>>,
    pub full_width_render: Option<GridDetailRenderFn<T>>,
    pub group_row_sticky: bool,
    pub group_hide_open_parents: bool,
    pub remove_pivot_header_row_when_single_value: bool,
    pub pivot_max_generated_columns: usize,
    pub agg_funcs: HashMap<String, GridCustomAggFn>,
    pub agg_edit_strategy: GridAggEditStrategy,
    pub tree_filter_mode: GridTreeFilterMode,
    pub enable_row_pinning: bool,
    pub is_row_pinned: Option<GridRowPinFn<T>>,
    pub post_sort_rows: Option<GridPostSortFn<T>>,
    pub is_external_filter_present: Option<GridExternalFilterPresentFn>,
    pub does_external_filter_pass: Option<GridExternalFilterPassFn<T>>,
    pub get_quick_filter_text: Option<GridQuickFilterTextFn<T>>,
    pub row_style: Option<GridRowStyleFn<T>>,
    pub cell_style: Option<GridCellStyleFn<T>>,
    pub empty_text: Option<String>,
    pub find_loaded_only: bool,
    pub infinite_group_lookup: Option<Rc<dyn Fn(usize) -> Option<GridInfiniteGroup>>>,
    pub copy_group_headers: bool,
    pub notes_enabled: bool,
    pub note_author: Option<String>,
    pub undo_redo_enabled: bool,
    pub edit_type: GridEditType,
    pub single_click_edit: bool,
    pub stop_editing_when_cells_lose_focus: GridLoseFocusPolicy,
    pub enable_cell_formulas: bool,
    pub process_cell_for_clipboard: Option<GridClipboardCellHook>,
    pub process_cell_from_clipboard: Option<GridClipboardCellHook>,
    pub on_paste_errors: Option<GridPasteErrorsFn>,
    pub on_server_find: Option<GridServerFindFn>,
    pub pdf_font: GridPdfFont,
    pub get_context_menu_items: Option<GridContextMenuItemsFn>,
    pub get_main_menu_items: Option<GridMainMenuItemsFn>,
    pub status_bar: Vec<GridStatusBarItem>,
    pub side_bar_panels: Vec<GridSideBarPanel>,
    pub fill_handle_direction: GridFillHandleDirection,
    pub fill_handle_smart_series: bool,
    pub row_group_panel: GridRowGroupPanelShow,
    pub grand_total_row: GridGrandTotalPosition,
    pub pagination: bool,
    pub pagination_page_size_selector: Vec<usize>,
    pub enable_charts: bool,
    pub show_side_bar: bool,
    pub read_only_edit: bool,
    pub include_hidden_columns_in_quick_filter: bool,
    pub get_find_text: Option<GridFindTextFn<T>>,
    pub auto_size_strategy: GridAutoSizeStrategy,
    pub auto_group_column_def: Option<GridAutoGroupColumnDef>,
    pub cell_flash_duration_ms: u32,
    pub cell_fade_duration_ms: u32,
    pub note_trigger: GridNoteTrigger,
    pub note_show_delay_ms: u32,
    pub note_hide_delay_ms: u32,
    pub navigate_to_next_cell: Option<GridNavigateCellFn>,
    pub tab_to_next_cell: Option<GridNavigateCellFn>,
    pub suppress_keyboard_event: Option<GridSuppressKeyboardFn>,
    pub async_transaction_wait_ms: u64,
    pub row_drop_zones: Vec<GridRowDropZone>,
    pub callbacks: GridCallbacks,
}

impl<T: 'static> Default for GridConfig<T> {
    fn default() -> Self {
        macro_rules! def { ($($f:ident),* $(,)?) => { Self { $($f: Default::default(),)* } }; }
        let mut s = def!(
            is_row_disabled, select_all_scope, group_selects, selectable, selection_mode,
            cell_selection, bordered, cell_borders, striped, group_header_height,
            floating_filters_height, show_row_numbers, show_checkbox_col, draggable_rows,
            floating_filters, loading, scroll_bar_visibility, virtual_columns, builtin_context_menu,
            column_groups, group_config, default_expanded_depth, tree_parent, detail_render,
            detail_height, row_height_fn, detail_height_fn, is_row_master, is_full_width_row,
            full_width_render, group_row_sticky, group_hide_open_parents,
            remove_pivot_header_row_when_single_value, pivot_max_generated_columns, agg_funcs,
            agg_edit_strategy, tree_filter_mode, enable_row_pinning, is_row_pinned, post_sort_rows,
            is_external_filter_present, does_external_filter_pass, get_quick_filter_text,
            row_style, cell_style, empty_text, find_loaded_only, infinite_group_lookup,
            copy_group_headers, notes_enabled, note_author, undo_redo_enabled, edit_type,
            single_click_edit, stop_editing_when_cells_lose_focus, enable_cell_formulas,
            process_cell_for_clipboard, process_cell_from_clipboard, on_paste_errors,
            on_server_find, pdf_font, get_context_menu_items, get_main_menu_items, status_bar,
            side_bar_panels, fill_handle_direction, fill_handle_smart_series, row_group_panel,
            grand_total_row, pagination, pagination_page_size_selector, enable_charts,
            show_side_bar, read_only_edit, include_hidden_columns_in_quick_filter, get_find_text,
            auto_size_strategy, auto_group_column_def, cell_flash_duration_ms,
            cell_fade_duration_ms, note_trigger, note_show_delay_ms, note_hide_delay_ms,
            navigate_to_next_cell, tab_to_next_cell, suppress_keyboard_event,
            async_transaction_wait_ms, row_drop_zones, callbacks,
        );
        s.cell_flash_duration_ms = 500;
        s.cell_fade_duration_ms = 1000;
        s.note_show_delay_ms = 160;
        s.note_hide_delay_ms = 160;
        s.async_transaction_wait_ms = 50;
        s
    }
}

pub(crate) struct ResolvedColumn<T: 'static> { pub def: GridColumn<T>, pub width: f32, pub pin: GridPin, pub visual_col: usize }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::data_grid) enum RowBandMode { Full, Left, Center, Right }

#[derive(Clone, Debug)]
pub(crate) struct RowRenderSnap {
    pub selected_ids: Option<Rc<BTreeSet<String>>>,
    pub active_cell: Option<(usize, usize)>,
    pub cell_ranges: Rc<[CellRange]>,
    pub editing: Option<(usize, Rc<str>)>,
    pub row_edit_row: Option<usize>,
    pub range_drag: Option<RangeDragState>,
    pub menu_open: bool,
    pub active_formula_refs: Rc<[(A1Coord, A1Coord)]>,
}

pub(crate) struct GridShared<T: 'static> {
    pub cfg: GridConfig<T>,
    pub key: String,
    pub scope: String,
    pub store: WidgetStore,
    pub host: Rc<dyn DesktopHost>,
    pub overlay_target: OverlayTarget,
    pub rows: GridRows<T>,
    pub data_identity_hash: u64,
    pub display: ProjectedRows,
    pub projection_hash: u64,
    pub row_key: Rc<dyn Fn(&T) -> String>,
    pub columns: Vec<ResolvedColumn<T>>,
    pub all_columns: Vec<GridColumn<T>>,
    pub left_count: usize,
    pub center_count: usize,
    pub right_count: usize,
    pub left_pinned_width: f32,
    pub right_pinned_width: f32,
    pub resolved_total_width: f32,
    pub col_dnd: Option<GridColDnd>,
    pub row_height: f32,
    pub header_height: f32,
    pub font_size: f32,
    pub font_size_sm: f32,
    pub cell_pad_x: f32,
    pub allow_h: bool,
    pub sys_w: f32,
    pub has_render_cols: bool,
    pub row_render_snap: RefCell<Option<(u64, Rc<RowRenderSnap>)>>,
    pub center_lead_w: f32,
    pub center_trail_w: f32,
    pub center_visible_start: usize,
    pub center_visible_end: usize,
    pub col_window_anchor_x: f32,
    pub pinned_active_column: Option<String>,
    pub pinned_top_rows: Vec<GridPinnedRow>,
    pub pinned_bottom_rows: Vec<GridPinnedRow>,
    pub pinned_bottom_h: f32,
    pub group_row_height: f32,
    pub has_auto_height_cols: bool,
    pub pinned_top_data_orig: Vec<usize>,
    pub pinned_bottom_data_orig: Vec<usize>,
    pub invalid_number_msg: String,
    pub invalid_date_msg: String,
    pub number_range_msg: String,
    pub cell_changes: Rc<RefCell<CellChangeTracker>>,
    pub copy_flash: Rc<RefCell<CopyFlashTracker>>,
    pub batch_edits: Rc<RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>,
    pub search_cache: Rc<RefCell<SearchTextCache>>,
    pub search_cache_key: u64,
    pub is_infinite: bool,
    pub infinite_cache: Option<Rc<RefCell<InfiniteCache>>>,
    pub find: Option<Rc<FindRender>>,
    pub notes: Rc<RefCell<NotesMap>>,
    pub formula_eval: Option<Rc<FormulaEvalMap>>,
    pub effective_group_columns: Vec<String>,
    pub effective_aggregations: Vec<GridAggregation>,
    pub pagination_page_offset: usize,
    pub pagination_data_offset: usize,
    pub pagination_total_nodes: usize,
    pub pagination_current_page: usize,
    pub pagination_total_pages: usize,
    pub pagination_page_size: usize,
    pub parts: PartModifiers<DataGridPart>,
    pub row_dnd: Option<(antd_primitives::dnd::DndHandle, antd_primitives::dnd::SortableContext)>,
}

impl<T: 'static> Deref for GridShared<T> {
    type Target = GridConfig<T>;
    #[inline] fn deref(&self) -> &Self::Target { &self.cfg }
}

impl<T: 'static> GridShared<T> {
    pub(crate) fn update(&self, f: impl FnOnce(&mut GridStoreState)) {
        super::state::update_grid_state_in_place(&self.store, &self.scope, &self.key, self.selection_mode, f);
    }
    pub(crate) fn update_clone(&self, f: impl FnOnce(&mut GridStoreState)) -> GridStoreState {
        super::state::update_grid_state(&self.store, &self.scope, &self.key, self.selection_mode, f)
    }
    pub(crate) fn update_silent(&self, f: impl FnOnce(&mut GridStoreState)) {
        super::state::update_grid_state_silent(&self.store, &self.scope, &self.key, self.selection_mode, f);
    }
    pub(crate) fn left_columns(&self) -> &[ResolvedColumn<T>] { &self.columns[..self.left_count] }
    pub(crate) fn center_columns(&self) -> &[ResolvedColumn<T>] { &self.columns[self.left_count..self.left_count + self.center_count] }
    pub(crate) fn visible_center_columns(&self) -> &[ResolvedColumn<T>] {
        let s = self.left_count + self.center_visible_start.min(self.center_count);
        let e = self.left_count + self.center_visible_end.min(self.center_count).max(self.center_visible_start.min(self.center_count));
        &self.columns[s..e]
    }
    pub(crate) fn right_columns(&self) -> &[ResolvedColumn<T>] {
        let s = self.left_count + self.center_count;
        &self.columns[s..s + self.right_count]
    }
    pub(crate) fn row_key_at(&self, orig_idx: usize, row: Option<&T>) -> Option<String> {
        self.rows.key_at(orig_idx, |r| (self.row_key)(r)).or_else(|| row.map(|r| (self.row_key)(r)))
    }
    pub(crate) fn infinite_loaded_revision(&self) -> u64 {
        if self.is_infinite { self.infinite_cache.as_ref().map_or(0, |c| c.borrow().revision()) } else { 0 }
    }
    pub(crate) fn is_find_row_available(&self, orig_idx: usize) -> bool {
        !(self.is_infinite && self.find_loaded_only) || self.infinite_cache.as_ref().is_some_and(|c| c.borrow().is_row_loaded(orig_idx))
    }
    pub(crate) fn is_display_row_disabled(&self, display_idx: usize) -> bool {
        let Some(pred) = &self.is_row_disabled else { return false };
        let Some(orig_idx) = self.display.orig_index(display_idx) else { return true };
        self.rows.with_row(orig_idx, |row| pred(row, orig_idx)).unwrap_or(true)
    }
    pub(crate) fn display_row_id(&self, display_idx: usize) -> Option<String> {
        self.row_key_at(self.display.data_orig_index(display_idx)?, None)
    }
    pub(crate) fn display_index_of_row_id(&self, row_id: &str) -> Option<usize> {
        (0..self.display.len()).find(|&i| self.display.data_orig_index(i).and_then(|o| self.row_key_at(o, None)).as_deref() == Some(row_id))
    }
    pub(crate) fn ordered_visible_row_ids(&self) -> Vec<String> {
        let mut ids = Vec::with_capacity(self.display.data_row_count());
        self.display.for_each_data_orig(|orig_idx| if let Some(id) = self.row_key_at(orig_idx, None) { ids.push(id); });
        ids
    }
    pub(crate) fn disabled_row_ids(&self) -> HashSet<String> {
        let (mut out, Some(pred)) = (HashSet::new(), self.is_row_disabled.as_ref()) else { return HashSet::new() };
        for i in 0..self.display.len() {
            if let Some(orig_idx) = self.display.data_orig_index(i)
                && let Some((Some(id), true)) = self.rows.with_row(orig_idx, |row| (self.row_key_at(orig_idx, Some(row)), pred(row, orig_idx)))
            {
                out.insert(id);
            }
        }
        out
    }
    pub(crate) fn ensure_id_to_orig(&self, st: &GridStoreState) -> Rc<HashMap<String, usize>> {
        if let Some((h, map)) = &st.id_to_orig_cache && *h == self.data_identity_hash { return Rc::clone(map); }
        let mut map = HashMap::with_capacity(self.rows.len());
        for orig_idx in 0..self.rows.len() { if let Some(id) = self.row_key_at(orig_idx, None) { map.insert(id, orig_idx); } }
        let (h, rc) = (self.data_identity_hash, Rc::new(map));
        let save = Rc::clone(&rc);
        self.update_silent(|s| s.id_to_orig_cache = Some((h, save)));
        rc
    }
    fn for_each_scope_orig(&self, scope: GridSelectAllScope, mut visit: impl FnMut(usize) -> bool) {
        match scope {
            GridSelectAllScope::All if !self.is_infinite => { for orig in 0..self.rows.len() { if !visit(orig) { break; } } }
            GridSelectAllScope::Filtered if let Some(filtered) = self.display.filtered_orig.as_deref() => {
                for &orig in filtered { if !visit(orig) { break; } }
            }
            _ => {
                for i in 0..self.display.len() {
                    if let Some(orig) = self.display.data_orig_index(i) && !visit(orig) { break; }
                }
            }
        }
    }
    fn row_id_if_enabled(&self, orig_idx: usize) -> (Option<String>, bool) {
        if let Some(p) = self.is_row_disabled.as_ref() {
            self.rows.with_row(orig_idx, |r| (self.row_key_at(orig_idx, Some(r)), p(r, orig_idx))).unwrap_or((None, true))
        } else {
            (self.row_key_at(orig_idx, None), false)
        }
    }
    pub(crate) fn header_select_state(&self, st: &GridStoreState, scope: GridSelectAllScope) -> CheckTriState {
        let selected = st.row_selection.selected_ids();
        if selected.is_empty() { return CheckTriState::Unchecked; }
        let (is_full, total) = match scope {
            GridSelectAllScope::All if !self.is_infinite => (true, self.rows.len()),
            GridSelectAllScope::Filtered => (false, self.display.filtered_orig.as_deref().map_or_else(|| self.display.data_row_count(), Vec::len)),
            GridSelectAllScope::CurrentPage | GridSelectAllScope::All => (false, self.display.data_row_count()),
        };
        if total == 0 { return CheckTriState::Unchecked; }
        if self.is_row_disabled.is_none() && is_full && selected.len() <= total {
            let map = self.ensure_id_to_orig(st);
            let hit = selected.iter().filter(|id| map.get(*id).is_some_and(|&idx| idx < total)).count();
            return if hit == 0 { CheckTriState::Unchecked } else if hit == total { CheckTriState::Checked } else { CheckTriState::Indeterminate };
        }
        let (mut any_sel, mut any_unsel) = (false, false);
        self.for_each_scope_orig(scope, |orig_idx| {
            let (id_opt, disabled) = self.row_id_if_enabled(orig_idx);
            if !disabled && let Some(id) = id_opt {
                if selected.contains(&id) { any_sel = true; } else { any_unsel = true; }
            }
            !(any_sel && any_unsel)
        });
        match (any_sel, any_unsel) { (false, _) => CheckTriState::Unchecked, (true, false) => CheckTriState::Checked, (true, true) => CheckTriState::Indeterminate }
    }
    pub(crate) fn selectable_candidate_ids(&self, scope: GridSelectAllScope) -> Vec<String> {
        let mut ids = Vec::new();
        self.for_each_scope_orig(scope, |orig_idx| {
            if let (Some(id), false) = self.row_id_if_enabled(orig_idx) { ids.push(id); }
            true
        });
        ids
    }
    fn scan_selected_display(&self, st: &GridStoreState, stop_first: bool) -> Vec<usize> {
        let mut out = Vec::new();
        let lookup = (st.row_selection.len() >= 16).then(|| st.row_selection.selected_ids().iter().map(String::as_str).collect::<HashSet<_>>());
        for i in 0..self.display.len() {
            if let Some(orig) = self.display.data_orig_index(i)
                && let Some(id) = self.row_key_at(orig, None)
                && lookup.as_ref().map_or_else(|| st.row_selection.is_selected(&id), |s| s.contains(id.as_str()))
            {
                out.push(i);
                if stop_first { break; }
            }
        }
        out
    }
    pub(crate) fn selected_display_row_count(&self, st: &GridStoreState) -> usize {
        if st.row_selection.is_empty() { return 0; }
        let sel_rev = st.row_selection.rev();
        if let Some((cr, cp, cd, count)) = st.selected_count_cache && cr == sel_rev && cp == self.projection_hash && cd == self.data_identity_hash {
            return count;
        }
        if st.row_selection.len() > 32 { return self.selected_display_rows(st).len(); }
        let count = if matches!(self.display.backing, ProjectedBacking::Identity { .. }) {
            let len = self.display.len();
            if let Some((h, map)) = &st.id_to_orig_cache && *h == self.data_identity_hash {
                st.row_selection.selected_ids().iter().filter(|id| map.get(*id).is_some_and(|&idx| idx < len)).count()
            } else {
                st.row_selection.selected_ids().iter().filter(|id| (0..len).any(|i| self.row_key_at(i, None).as_deref() == Some(id.as_str()))).count()
            }
        } else {
            let mut found = 0usize;
            self.display.for_each_data_orig(|orig| if let Some(id) = self.row_key_at(orig, None) && st.row_selection.is_selected(&id) { found += 1; });
            found
        };
        let (proj, data_h) = (self.projection_hash, self.data_identity_hash);
        self.update_silent(|s| s.selected_count_cache = Some((sel_rev, proj, data_h, count)));
        count
    }
    pub(crate) fn has_selected_data_row(&self, st: &GridStoreState) -> bool {
        !st.row_selection.is_empty() && !self.scan_selected_display(st, true).is_empty()
    }
    pub(crate) fn selected_display_rows(&self, st: &GridStoreState) -> Rc<[usize]> {
        if st.row_selection.is_empty() { return Rc::from([]); }
        let sel_rev = st.row_selection.rev();
        if let Some((cr, cp, cd, ref cached)) = st.selected_rows_cache && cr == sel_rev && cp == self.projection_hash && cd == self.data_identity_hash {
            return Rc::clone(cached);
        }
        let out = self.scan_selected_display(st, false);
        let (count, rc, proj, data_h): (usize, Rc<[usize]>, u64, u64) = (out.len(), Rc::from(out), self.projection_hash, self.data_identity_hash);
        let rc_save = Rc::clone(&rc);
        self.update_silent(|s| { s.selected_count_cache = Some((sel_rev, proj, data_h, count)); s.selected_rows_cache = Some((sel_rev, proj, data_h, rc_save)); });
        rc
    }
    pub(crate) fn resolve_selection_snapshot(&self, st: &GridStoreState) -> GridSelectionSnapshot {
        if st.row_selection.is_empty() { return GridSelectionSnapshot { selected_ids: Vec::new(), selected_indices: Vec::new(), active_cell: st.active_cell }; }
        let map = self.ensure_id_to_orig(st);
        st.row_selection.snapshot(&map, st.active_cell)
    }
    pub(super) fn row_renders_column_cells(&self, display_idx: usize) -> bool {
        if self.infinite_group_lookup.as_ref().is_some_and(|f| f(display_idx).is_some()) { return false; }
        match self.display.node_at(display_idx) {
            Some(DisplayRowRef::Data { .. } | DisplayRowRef::GroupFooter(_) | DisplayRowRef::GrandTotal(_)) => true,
            Some(DisplayRowRef::Group(_)) => self.group_config.display_type == GridGroupDisplayType::AlignedColumns,
            Some(DisplayRowRef::Detail { .. } | DisplayRowRef::FullWidth { .. }) | None => false,
        }
    }
    pub(super) fn range_outline_sides(&self, rect: ((usize, usize), (usize, usize)), display_idx: usize, visual_col: usize) -> [f32; 4] {
        range_outline_sides_for(rect, display_idx, visual_col, display_idx > 0 && self.row_renders_column_cells(display_idx - 1), self.row_renders_column_cells(display_idx + 1))
    }
}

pub(super) fn range_outline_sides_for(rect: ((usize, usize), (usize, usize)), r: usize, c: usize, prev_col: bool, next_col: bool) -> [f32; 4] {
    let ((r0, c0), (r1, c1)) = rect;
    [if r == r0 || (r > r0 && !prev_col) { 1.0 } else { 0.0 }, if c == c1 { 1.0 } else { 0.0 }, if r == r1 || (r < r1 && !next_col) { 1.0 } else { 0.0 }, if c == c0 { 1.0 } else { 0.0 }]
}

pub(crate) fn grid_focus_key(grid_key: &str) -> String { format!("{grid_key}-frame") }
pub(crate) fn grid_viewport_key(grid_key: &str) -> String { format!("{grid_key}-viewport") }
pub(crate) fn grid_h_viewport_key(grid_key: &str) -> String { format!("{grid_key}-h-viewport") }
const ROW_KEY_BASE36: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const ROW_KEY_BASE36_MOD: u64 = 2_176_782_336; // 36^6 (> 31 bits of entropy in 6 ASCII chars)

fn push_grid_row_key_prefix(grid_key: &str, out: &mut String) {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in grid_key.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let mut n = (h ^ (h >> 31)) % ROW_KEY_BASE36_MOD;
    let mut buf = [b'r', b'0', b'0', b'0', b'0', b'0', b'0', b'-'];
    for slot in (1..=6).rev() {
        buf[slot] = ROW_KEY_BASE36[(n % 36) as usize];
        n /= 36;
    }
    // SAFETY-free ASCII push: every byte in `buf` is strictly ASCII (`'r'`, `'0'..='9'`, `'a'..='z'`, `'-'`).
    for b in buf {
        out.push(b as char);
    }
}

/// Returns the compact deterministic 8-byte Rune element-key prefix used for rows of `grid_key`.
///
/// Keeping the prefix to 8 ASCII bytes (`r<6 base36>-`) lets typical row IDs plus pane suffixes
/// (`-L` / `-R`) fit inside Rune's 22-byte inline `RowKey` storage without heap allocation.
pub fn grid_row_key_prefix(grid_key: &str) -> String {
    let mut out = String::with_capacity(8);
    push_grid_row_key_prefix(grid_key, &mut out);
    out
}

/// Returns the Rune element key for row `row_id` within `VirtualDataGrid` `grid_key`.
pub fn grid_row_element_key(grid_key: &str, row_id: &str) -> String {
    let mut out = String::with_capacity(8 + row_id.len());
    push_grid_row_key_prefix(grid_key, &mut out);
    out.push_str(row_id);
    out
}

pub(crate) fn icon_button(el: El, theme: &AntTheme, size: f32) -> El {
    el.size(size, size).center().radius(theme.border_radius_xs).hover_fill(theme.color_bg_text_hover)
        .cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return()
}

pub(crate) fn apply_editing_key<T: 'static>(shared: &GridShared<T>, ev: &KeyEvent, on_change: impl FnOnce(&mut ActiveCellEdit)) -> bool {
    let mut handled = false;
    shared.update(|st| {
        if let Some(ed) = st.editing.as_mut() {
            let prev = ed.draft.text.clone();
            ed.draft.focused = true;
            ed.draft.set_return_inserts_newline(false);
            let outcome = ed.draft.key(ev, None);
            if ed.draft.text != prev { on_change(ed); handled = true; }
            else if outcome.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::Backspace | Key::Delete) { handled = true; }
        }
    });
    handled
}

#[inline]
fn push_escaped_key_part(out: &mut String, part: &str) {
    if !part.contains('\u{1f}') { out.push_str(part); } else { for ch in part.chars() { out.push(if ch == '\u{1f}' { '\u{1e}' } else { ch }); } }
}

pub(crate) fn grid_cell_pair_key(row_id: &str, col_id: &str) -> String {
    if col_id.contains('-') || row_id.contains('\u{1f}') || col_id.contains('\u{1f}') {
        format!("{}\u{1f}{}", row_id.replace('\u{1f}', "\u{1e}"), col_id.replace('\u{1f}', "\u{1e}"))
    } else { format!("{row_id}-{col_id}") }
}

pub(crate) fn grid_cell_key(grid_key: &str, row_id: &str, col_id: &str) -> String {
    let mut out = String::with_capacity(grid_key.len() + row_id.len() + col_id.len() + 4);
    out.push_str(grid_key); out.push_str("-c-");
    if col_id.contains('-') || row_id.contains('\u{1f}') || col_id.contains('\u{1f}') {
        push_escaped_key_part(&mut out, row_id); out.push('\u{1f}'); push_escaped_key_part(&mut out, col_id);
    } else { out.push_str(row_id); out.push('-'); out.push_str(col_id); }
    out
}

pub(crate) fn is_select_all_shortcut(ev: &KeyEvent) -> bool {
    !ev.mods.shift && !ev.mods.alt && crate::data_grid::interact::sheet_keys::is_primary_char(ev, 'a')
}

pub(crate) fn selected_cell_count(state: &GridStoreState) -> usize {
    let count = crate::data_grid::interact::ranges::unique_cell_count(&crate::data_grid::interact::ranges::normalized_ranges_of(state));
    if count > 0 { count } else { usize::from(state.active_cell.is_some()) }
}

pub(crate) fn normalized_cell_range(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}
