//! Builder methods for [`VirtualDataGrid`](super::VirtualDataGrid).

use std::collections::HashMap;
use std::rc::Rc;
use rune::{El, Tx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility;
use antd_primitives::primitives::{PartModifiers, SelectionMode};
use antd_tokens::theme::AntTheme;
use crate::data_grid::interact::column_dnd::GridColumnReorderFn;
use crate::data_grid::interact::fill_series::GridFillHandleDirection;
use crate::data_grid::interact::notes::{GridNote, GridNoteChangeFn};
use crate::data_grid::interact::row_edit::GridEditType;
use crate::data_grid::model::column::{
    GridAutoGroupColumnDef, GridAutoSizeStrategy, GridCellStyle, GridColumn, GridColumnGroup,
    GridColumnState, GridDefaultColGroupDef,
};
use crate::data_grid::model::row_model::{GridGroupConfig, GridRows};
use crate::data_grid::model::transaction::GridTransactionResult;
use crate::data_grid::model::value::{GridDataTypeDef, GridRowPin};
use crate::data_grid::view::pagination::{DEFAULT_PAGE_SIZE, DEFAULT_PAGE_SIZE_SELECTOR, GridPaginationChangeFn};
use crate::data_grid::view::row_group_panel::{GridGrandTotalPosition, GridRowGroupChangeFn, GridRowGroupPanelShow};
use super::{
    DataGridPart, GridAsyncFlushedFn, GridBatchLifecycleFn, GridBodyScrollFn, GridCellChangeFn,
    GridCellClickEvent, GridCellClickFn, GridCellEditEvent, GridCellEditEventFn,
    GridCellEditRequest, GridCellEditRequestFn, GridCellRange, GridCellSelectionChangeFn,
    GridChartEvent, GridChartEventFn, GridColumnResizeFn, GridColumnVisibleFn, GridConfig,
    GridCopyFn, GridExportCsvFn, GridFindChangeFn, GridFindState, GridGroupOpenedFn,
    GridNavDecision, GridNavigateCellParams, GridNoteTrigger, GridPin, GridPinnedRow,
    GridPinnedRowChangeFn, GridRowClickEvent, GridRowClickFn, GridRowDropZone, GridRowEditEventFn,
    GridRowReorderFn, GridSelectionChangeFn, GridSortChangeFn, GridSortState, GridState,
    GridStateUpdatedFn, GridStoreRefreshedFn, VirtualDataGrid,
};

macro_rules! cfg_bool { ($($m:ident),* $(,)?) => { $(pub fn $m(mut self, v: bool) -> Self { self.cfg.$m = v; self })* }; }
macro_rules! cfg_val { ($($m:ident : $t:ty),* $(,)?) => { $(pub fn $m(mut self, v: $t) -> Self { self.cfg.$m = v; self })* }; }
macro_rules! cfg_opt_f32 { ($($m:ident >= $min:expr),* $(,)?) => { $(pub fn $m(mut self, v: f32) -> Self { if v.is_finite() && v >= $min { self.cfg.$m = Some(v); } self })* }; }
macro_rules! self_opt_f32 { ($($m:ident : $op:tt $min:expr),* $(,)?) => { $(pub fn $m(mut self, v: f32) -> Self { if v.is_finite() && v $op $min { self.$m = Some(v); } self })* }; }
macro_rules! cfg_cb_pair {
    ($setter:ident, $erased:ident, $field:ident, $erased_ty:ty, ($($arg:ident : $ty:ty),* $(,)?)) => {
        pub fn $setter<S: 'static>(mut self, f: impl Fn(&mut S, $($ty),*) + 'static) -> Self {
            self.cfg.callbacks.$field = Some(Rc::new(move |s, $($arg),*| f(s.downcast::<S>(), $($arg),*)));
            self
        }
        pub fn $erased(mut self, f: $erased_ty) -> Self { self.cfg.callbacks.$field = Some(f); self }
    };
}

impl<T: 'static> VirtualDataGrid<T> {
    fn defaults() -> Self {
        macro_rules! def { ($($f:ident),* $(,)?) => { Self { row_key: Rc::new(|_| String::new()), cfg: GridConfig::default(), $($f: Default::default(),)* } }; }
        def!(
            key, columns, default_col_def, column_types, data_type_definitions,
            default_col_group_def, parent_master_grid, rows, selected_row_ids, sort_state, sorts,
            column_widths, column_order, hidden_columns, draggable_columns, row_drag_managed,
            row_drag_multi_row, pinned_columns, filters, multi_filters, advanced_filter,
            floating_filter_values, quick_filter, find_search, find_options, find_bar,
            column_state, grid_state, width, height, fill_height, row_height, header_height,
            show_header, show_footer, copy_enabled, copy_label, reset_widths_label, rows_version,
            pinned_top_rows, pinned_bottom_rows, tree_mode, on_tree_move, on_row_reorder, parts,
            infinite, infinite_initial_count, infinite_datasource_id, infinite_grouped, toolbar,
            toolbar_alignment, formula_columns, undo_redo_limit, pagination_page,
            pagination_page_size, suppress_pagination_panel,
        )
    }

    /// Creates a new [`VirtualDataGrid`] keyed by `key`.
    pub fn new(key: impl Into<String>, columns: Vec<GridColumn<T>>, rows: impl Into<GridRows<T>>, row_key: impl Fn(&T) -> String + 'static) -> Self {
        let mut s = Self { key: key.into(), columns, rows: rows.into(), row_key: Rc::new(row_key), ..Self::defaults() };
        s.cfg.selection_mode = SelectionMode::Multiple;
        s.cfg.selectable = true;
        s.cfg.find_loaded_only = true;
        s.cfg.bordered = true;
        s.cfg.scroll_bar_visibility = ScrollBarVisibility::Always;
        s.cfg.builtin_context_menu = true;
        s.cfg.detail_height = 120.0;
        s.cfg.pivot_max_generated_columns = 128;
        s.cfg.pagination_page_size_selector = DEFAULT_PAGE_SIZE_SELECTOR.to_vec();
        s.show_header = true;
        s.copy_enabled = true;
        s.undo_redo_limit = crate::data_grid::interact::undo_redo::DEFAULT_UNDO_REDO_LIMIT;
        s.pagination_page_size = DEFAULT_PAGE_SIZE;
        s
    }

    bool_setters!(draggable_columns, row_drag_managed, row_drag_multi_row, fill_height, show_header, copy_enabled);
    cfg_bool!(
        selectable, cell_selection, draggable_rows, floating_filters, bordered, cell_borders,
        striped, show_row_numbers, show_checkbox_col, virtual_columns, loading,
        builtin_context_menu, find_loaded_only, copy_group_headers, notes_enabled,
        group_row_sticky, group_hide_open_parents, remove_pivot_header_row_when_single_value,
        enable_row_pinning, single_click_edit, enable_cell_formulas, fill_handle_smart_series,
        pagination, enable_charts, show_side_bar, read_only_edit,
        include_hidden_columns_in_quick_filter,
    );
    into_option_setters!(advanced_filter: String, quick_filter: String, copy_label: String, reset_widths_label: String);
    option_setters!(
        sort_state: Option<GridSortState>, column_widths: HashMap<String, f32>,
        column_order: Vec<String>, column_state: GridColumnState, grid_state: super::GridState,
        pinned_columns: HashMap<String, GridPin>, filters: HashMap<String, Vec<String>>,
        multi_filters: HashMap<String, super::GridMultiFilter>,
        floating_filter_values: HashMap<String, String>,
        find_options: crate::data_grid::GridFindOptions, rows_version: u64,
    );
    cfg_val!(
        select_all_scope: super::GridSelectAllScope, group_selects: super::GridGroupSelects,
        column_groups: Vec<GridColumnGroup>, default_expanded_depth: u32,
        agg_edit_strategy: super::GridAggEditStrategy, tree_filter_mode: super::GridTreeFilterMode,
        edit_type: GridEditType, stop_editing_when_cells_lose_focus: super::GridLoseFocusPolicy,
        pdf_font: super::GridPdfFont, fill_handle_direction: GridFillHandleDirection,
        row_group_panel: GridRowGroupPanelShow, grand_total_row: GridGrandTotalPosition,
        auto_size_strategy: GridAutoSizeStrategy, note_trigger: GridNoteTrigger,
        cell_flash_duration_ms: u32, cell_fade_duration_ms: u32,
        note_show_delay_ms: u32, note_hide_delay_ms: u32,
        async_transaction_wait_ms: u64,
    );
    cfg_opt_f32!(group_header_height >= 20.0, floating_filters_height >= 20.0);
    self_opt_f32!(width: > 0.0, height: > 0.0, row_height: >= 16.0, header_height: >= 20.0);

    pub fn default_col_def(mut self, def: super::GridDefaultColDef<T>) -> Self { self.default_col_def = Some(def); self }
    pub fn column_types(mut self, types: HashMap<String, super::GridDefaultColDef<T>>) -> Self {
        self.column_types = Some(types); self
    }
    pub fn data_type_definitions(mut self, defs: HashMap<String, GridDataTypeDef<T>>) -> Self {
        self.data_type_definitions = Some(defs); self
    }
    pub fn default_col_group_def(mut self, def: GridDefaultColGroupDef) -> Self {
        self.default_col_group_def = Some(def); self
    }
    pub fn auto_group_column_def(mut self, def: GridAutoGroupColumnDef) -> Self {
        self.cfg.auto_group_column_def = Some(def); self
    }
    pub fn get_find_text(mut self, f: impl Fn(&T, usize, &str) -> String + 'static) -> Self {
        self.cfg.get_find_text = Some(Rc::new(f)); self
    }
    pub fn navigate_to_next_cell(mut self, f: impl Fn(&GridNavigateCellParams) -> GridNavDecision + 'static) -> Self {
        self.cfg.navigate_to_next_cell = Some(Rc::new(f)); self
    }
    pub fn tab_to_next_cell(mut self, f: impl Fn(&GridNavigateCellParams) -> GridNavDecision + 'static) -> Self {
        self.cfg.tab_to_next_cell = Some(Rc::new(f)); self
    }
    pub fn suppress_keyboard_event(mut self, f: impl Fn(&rune::KeyEvent, Option<(usize, &str)>, bool) -> bool + 'static) -> Self {
        self.cfg.suppress_keyboard_event = Some(Rc::new(f)); self
    }
    pub fn row_drop_zones(mut self, zones: impl IntoIterator<Item = GridRowDropZone>) -> Self {
        self.cfg.row_drop_zones = zones.into_iter().collect(); self
    }
    pub fn parent_master_grid(
        mut self,
        parent_scope: impl Into<String>,
        parent_key: impl Into<String>,
        master_row_id: impl Into<String>,
    ) -> Self {
        self.parent_master_grid = Some((parent_scope.into(), parent_key.into(), master_row_id.into())); self
    }
    /// Convenience constructor for [`GridHandle`](super::GridHandle) pointing at `key` in `cx`.
    pub fn handle(cx: &UiCtx, key: impl Into<String>) -> super::GridHandle {
        super::GridHandle::new(cx, key)
    }
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self { self.cfg.selection_mode = mode; self.cfg.selectable = true; self }
    pub fn selected_row_ids(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected_row_ids = Some(Rc::from(ids.into_iter().map(Into::into).collect::<Vec<_>>())); self
    }
    pub fn selected_row_ids_shared(mut self, ids: Rc<[String]>) -> Self { self.selected_row_ids = Some(ids); self }
    pub fn sorts(mut self, sorts: impl IntoIterator<Item = GridSortState>) -> Self { self.sorts = Some(sorts.into_iter().collect()); self }
    pub fn hidden_columns(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self { self.hidden_columns = Some(ids.into_iter().map(Into::into).collect()); self }
    pub fn find_search_value(mut self, query: impl Into<String>) -> Self { self.find_search = Some(query.into()); self }
    pub fn find_case_sensitive(mut self, enabled: bool) -> Self {
        let mut opts = self.find_options.unwrap_or_default(); opts.case_sensitive = enabled; self.find_options = Some(opts); self
    }
    pub fn show_find_bar(mut self, show: bool) -> Self { self.find_bar = show; self }
    pub fn empty_text(mut self, v: impl Into<String>) -> Self { self.cfg.empty_text = Some(v.into()); self }
    pub fn note_author(mut self, author: impl Into<String>) -> Self { self.cfg.note_author = Some(author.into()); self }
    pub fn show_footer(mut self, show: bool) -> Self { self.show_footer = Some(show); self }
    pub fn show_scroll_bar(mut self, vis: impl Into<ScrollBarVisibility>) -> Self { self.cfg.scroll_bar_visibility = vis.into(); self }
    pub fn toolbar(mut self, items: impl IntoIterator<Item = super::GridToolbarItem>) -> Self { self.toolbar = items.into_iter().collect(); self }
    pub fn toolbar_alignment(mut self, alignment: super::GridToolbarAlign) -> Self { self.toolbar_alignment = alignment; self }
    pub fn formula_column(mut self, col: super::GridFormulaColumn) -> Self { self.formula_columns.push(col); self }
    pub fn formula_columns(mut self, cols: impl IntoIterator<Item = super::GridFormulaColumn>) -> Self { self.formula_columns.extend(cols); self }
    pub fn pinned_top_rows(mut self, rows: impl IntoIterator<Item = GridPinnedRow>) -> Self { self.pinned_top_rows = rows.into_iter().collect(); self }
    pub fn pinned_bottom_rows(mut self, rows: impl IntoIterator<Item = GridPinnedRow>) -> Self { self.pinned_bottom_rows = rows.into_iter().collect(); self }
    pub fn group_by(mut self, config: GridGroupConfig) -> Self { self.cfg.group_config = config; self }
    pub fn pivot_max_generated_columns(mut self, max: usize) -> Self { self.cfg.pivot_max_generated_columns = max.max(1); self }
    pub fn agg_func_custom(mut self, name: impl Into<String>, f: impl Fn(&[super::GridCellValue]) -> super::GridCellValue + 'static) -> Self {
        self.cfg.agg_funcs.insert(name.into(), Rc::new(f)); self
    }
    pub fn is_row_disabled(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self { self.cfg.is_row_disabled = Some(Rc::new(f)); self }
    pub fn tree_parent(mut self, f: impl Fn(&T, usize) -> Option<(usize, bool)> + 'static) -> Self { self.cfg.tree_parent = Some(Rc::new(f)); self }
    pub fn tree_parent_id(mut self, f: impl Fn(&T, usize) -> Option<String> + 'static) -> Self { self.tree_mode = Some(super::GridTreeMode::ParentId(Rc::new(f))); self }
    pub fn tree_data_path(mut self, f: impl Fn(&T, usize) -> Vec<String> + 'static) -> Self { self.tree_mode = Some(super::GridTreeMode::DataPath(Rc::new(f))); self }
    pub fn detail_render(mut self, f: impl Fn(&T, usize, &UiCtx) -> El + 'static) -> Self { self.cfg.detail_render = Some(Rc::new(f)); self }
    pub fn detail_height(mut self, h: f32) -> Self { if h.is_finite() && h >= 40.0 { self.cfg.detail_height = h; } self }
    pub fn get_row_height(mut self, f: impl Fn(&T, usize) -> f32 + 'static) -> Self { self.cfg.row_height_fn = Some(Rc::new(f)); self }
    pub fn get_detail_row_height(mut self, f: impl Fn(&T, usize) -> f32 + 'static) -> Self { self.cfg.detail_height_fn = Some(Rc::new(f)); self }
    pub fn is_row_master(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self { self.cfg.is_row_master = Some(Rc::new(f)); self }
    pub fn is_full_width_row(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self { self.cfg.is_full_width_row = Some(Rc::new(f)); self }
    pub fn full_width_render(mut self, f: impl Fn(&T, usize, &UiCtx) -> El + 'static) -> Self { self.cfg.full_width_render = Some(Rc::new(f)); self }
    pub fn is_row_pinned(mut self, f: impl Fn(&T, usize) -> Option<super::GridRowPin> + 'static) -> Self { self.cfg.is_row_pinned = Some(Rc::new(f)); self }
    pub fn row_style(mut self, f: impl Fn(&T, usize) -> Option<GridCellStyle> + 'static) -> Self { self.cfg.row_style = Some(Rc::new(f)); self }
    pub fn cell_style(mut self, f: impl Fn(&T, usize, &str) -> Option<GridCellStyle> + 'static) -> Self { self.cfg.cell_style = Some(Rc::new(f)); self }
    pub fn post_sort_rows(mut self, f: impl Fn(&mut Vec<usize>, &GridRows<T>) + 'static) -> Self { self.cfg.post_sort_rows = Some(Rc::new(f)); self }
    pub fn is_external_filter_present(mut self, f: impl Fn() -> bool + 'static) -> Self { self.cfg.is_external_filter_present = Some(Rc::new(f)); self }
    pub fn does_external_filter_pass(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self { self.cfg.does_external_filter_pass = Some(Rc::new(f)); self }
    pub fn get_quick_filter_text(mut self, f: impl Fn(&T, usize) -> String + 'static) -> Self { self.cfg.get_quick_filter_text = Some(Rc::new(f)); self }
    pub fn process_cell_for_clipboard(mut self, f: impl Fn(&str, &str, &str) -> String + 'static) -> Self { self.cfg.process_cell_for_clipboard = Some(Rc::new(f)); self }
    pub fn process_cell_from_clipboard(mut self, f: impl Fn(&str, &str, &str) -> String + 'static) -> Self { self.cfg.process_cell_from_clipboard = Some(Rc::new(f)); self }
    pub fn on_server_find(mut self, f: impl Fn(&str, &super::GridFindOptions) -> Vec<super::GridFindMatch> + 'static) -> Self { self.cfg.on_server_find = Some(Rc::new(f)); self }
    pub fn get_context_menu_items(mut self, f: impl Fn(Option<(usize, &str)>) -> Vec<crate::context_menu::ContextMenuItem> + 'static) -> Self { self.cfg.get_context_menu_items = Some(Rc::new(f)); self }
    pub fn get_main_menu_items(mut self, f: impl Fn(&str) -> Vec<crate::context_menu::ContextMenuItem> + 'static) -> Self { self.cfg.get_main_menu_items = Some(Rc::new(f)); self }
    pub fn status_bar(mut self, items: impl IntoIterator<Item = super::GridStatusBarItem>) -> Self { self.cfg.status_bar = items.into_iter().collect(); self }
    pub fn side_bar_panels(mut self, panels: impl IntoIterator<Item = super::GridSideBarPanel>) -> Self { self.cfg.side_bar_panels = panels.into_iter().collect(); self }
    pub fn undo_redo_cell_editing(mut self, enabled: bool) -> Self { self.cfg.undo_redo_enabled = enabled; self }
    pub fn undo_redo_limit(mut self, limit: usize) -> Self { self.undo_redo_limit = limit.max(1); self }
    pub fn pagination_page_size(mut self, size: usize) -> Self { self.pagination_page_size = size.max(1); self }
    pub fn pagination_page_size_selector(mut self, sizes: impl IntoIterator<Item = usize>) -> Self {
        self.cfg.pagination_page_size_selector = sizes.into_iter().filter(|&n| n > 0).collect(); self
    }
    pub fn pagination_page(mut self, page: usize) -> Self { self.pagination_page = Some(page); self }
    pub fn suppress_pagination_panel(mut self, suppress: bool) -> Self { self.suppress_pagination_panel = suppress; self }
    pub fn parts(mut self, parts: PartModifiers<DataGridPart>) -> Self { self.parts.extend_from(parts); self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: DataGridPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }

    pub fn on_tree_move<S: 'static>(mut self, f: impl Fn(&mut S, &str, Option<&str>, &mut Tx) + 'static) -> Self {
        self.on_tree_move = Some(Rc::new(move |s, a, b, tx| f(s.downcast::<S>(), a, b, tx))); self
    }
    pub fn on_tree_move_erased(mut self, f: super::GridTreeMoveFn) -> Self { self.on_tree_move = Some(f); self }
    pub fn on_row_reorder<S: 'static>(mut self, f: impl Fn(&mut S, &[usize], &mut Tx) + 'static) -> Self {
        self.on_row_reorder = Some(Rc::new(move |s, a, tx| f(s.downcast::<S>(), a, tx))); self
    }
    pub fn on_row_reorder_erased(mut self, f: GridRowReorderFn) -> Self { self.on_row_reorder = Some(f); self }
    pub fn on_paste_errors<S: 'static>(mut self, f: impl Fn(&mut S, &[super::GridPasteError], &mut Tx) + 'static) -> Self {
        self.cfg.on_paste_errors = Some(Rc::new(move |s, a, tx| f(s.downcast::<S>(), a, tx))); self
    }
    pub fn on_paste_errors_erased(mut self, f: super::GridPasteErrorsFn) -> Self { self.cfg.on_paste_errors = Some(f); self }

    cfg_cb_pair!(on_note_change, on_note_change_erased, on_note_change, GridNoteChangeFn, (row_id: &str, col_id: &str, note: Option<&GridNote>, tx: &mut Tx));
    cfg_cb_pair!(on_selection_change, on_selection_change_erased, on_selection_change, GridSelectionChangeFn, (snapshot: &super::GridSelectionSnapshot, tx: &mut Tx));
    cfg_cb_pair!(on_sort, on_sort_erased, on_sort, GridSortChangeFn, (sorts: &[GridSortState], tx: &mut Tx));
    cfg_cb_pair!(on_column_resize, on_column_resize_erased, on_column_resize, GridColumnResizeFn, (id: &str, width: f32, tx: &mut Tx));
    cfg_cb_pair!(on_column_reorder, on_column_reorder_erased, on_column_reorder, GridColumnReorderFn, (ids: &[String], tx: &mut Tx));
    cfg_cb_pair!(on_pin_change, on_pin_change_erased, on_pin_change, super::types::GridPinChangeFn, (id: &str, pin: GridPin, tx: &mut Tx));
    cfg_cb_pair!(on_filter_change, on_filter_change_erased, on_filter_change, super::types::GridFilterChangeFn, (id: &str, vals: &[String], tx: &mut Tx));
    cfg_cb_pair!(on_copy, on_copy_erased, on_copy, GridCopyFn, (tsv: &str, tx: &mut Tx));
    cfg_cb_pair!(on_cell_change, on_cell_change_erased, on_cell_change, GridCellChangeFn, (row: usize, col: &str, val: &str, tx: &mut Tx));
    cfg_cb_pair!(on_export_csv, on_export_csv_erased, on_export_csv, GridExportCsvFn, (csv: &str, tx: &mut Tx));
    cfg_cb_pair!(on_export_excel, on_export_excel_erased, on_export_excel, super::types::GridExportExcelFn, (bytes: &[u8], tx: &mut Tx));
    cfg_cb_pair!(on_export_pdf, on_export_pdf_erased, on_export_pdf, super::types::GridExportPdfFn, (bytes: &[u8], tx: &mut Tx));
    cfg_cb_pair!(on_row_group_change, on_row_group_change_erased, on_row_group_change, GridRowGroupChangeFn, (cols: &[String], tx: &mut Tx));
    cfg_cb_pair!(on_pagination_change, on_pagination_change_erased, on_pagination_change, GridPaginationChangeFn, (page: usize, page_size: usize, tx: &mut Tx));
    cfg_cb_pair!(on_cell_edit_request, on_cell_edit_request_erased, on_cell_edit_request, GridCellEditRequestFn, (req: &GridCellEditRequest, tx: &mut Tx));
    cfg_cb_pair!(on_row_click, on_row_click_erased, on_row_click, GridRowClickFn, (ev: &GridRowClickEvent, tx: &mut Tx));
    cfg_cb_pair!(on_row_double_click, on_row_double_click_erased, on_row_double_click, GridRowClickFn, (ev: &GridRowClickEvent, tx: &mut Tx));
    cfg_cb_pair!(on_cell_click, on_cell_click_erased, on_cell_click, GridCellClickFn, (ev: &GridCellClickEvent, tx: &mut Tx));
    cfg_cb_pair!(on_cell_double_click, on_cell_double_click_erased, on_cell_double_click, GridCellClickFn, (ev: &GridCellClickEvent, tx: &mut Tx));
    cfg_cb_pair!(on_cell_editing_started, on_cell_editing_started_erased, on_cell_editing_started, GridCellEditEventFn, (ev: &GridCellEditEvent, tx: &mut Tx));
    cfg_cb_pair!(on_cell_editing_stopped, on_cell_editing_stopped_erased, on_cell_editing_stopped, GridCellEditEventFn, (ev: &GridCellEditEvent, tx: &mut Tx));
    cfg_cb_pair!(on_row_editing_started, on_row_editing_started_erased, on_row_editing_started, GridRowEditEventFn, (ev: &GridCellEditEvent, tx: &mut Tx));
    cfg_cb_pair!(on_row_editing_stopped, on_row_editing_stopped_erased, on_row_editing_stopped, GridRowEditEventFn, (ev: &GridCellEditEvent, tx: &mut Tx));
    cfg_cb_pair!(on_cell_selection_changed, on_cell_selection_changed_erased, on_cell_selection_changed, GridCellSelectionChangeFn, (ranges: &[GridCellRange], tx: &mut Tx));
    cfg_cb_pair!(on_state_updated, on_state_updated_erased, on_state_updated, GridStateUpdatedFn, (state: &GridState, tx: &mut Tx));
    cfg_cb_pair!(on_find_changed, on_find_changed_erased, on_find_changed, GridFindChangeFn, (state: &GridFindState, tx: &mut Tx));
    cfg_cb_pair!(on_body_scroll, on_body_scroll_erased, on_body_scroll, GridBodyScrollFn, (scroll_x: f32, scroll_y: f32, tx: &mut Tx));
    cfg_cb_pair!(on_column_visible, on_column_visible_erased, on_column_visible, GridColumnVisibleFn, (col_id: &str, visible: bool, tx: &mut Tx));
    cfg_cb_pair!(on_column_group_opened, on_column_group_opened_erased, on_column_group_opened, GridGroupOpenedFn, (group_id: &str, opened: bool, tx: &mut Tx));
    cfg_cb_pair!(on_row_group_opened, on_row_group_opened_erased, on_row_group_opened, GridGroupOpenedFn, (group_key: &str, opened: bool, tx: &mut Tx));
    cfg_cb_pair!(on_pinned_rows_changed, on_pinned_rows_changed_erased, on_pinned_rows_changed, GridPinnedRowChangeFn, (row_id: &str, pin: Option<GridRowPin>, tx: &mut Tx));
    cfg_cb_pair!(on_chart_event, on_chart_event_erased, on_chart_event, GridChartEventFn, (ev: &GridChartEvent, tx: &mut Tx));
    cfg_cb_pair!(on_store_refreshed, on_store_refreshed_erased, on_store_refreshed, GridStoreRefreshedFn, (route: Option<&[String]>, tx: &mut Tx));
    cfg_cb_pair!(on_batch_editing_started, on_batch_editing_started_erased, on_batch_editing_started, GridBatchLifecycleFn, (tx: &mut Tx));
    cfg_cb_pair!(on_batch_editing_stopped, on_batch_editing_stopped_erased, on_batch_editing_stopped, GridBatchLifecycleFn, (tx: &mut Tx));
    cfg_cb_pair!(on_async_transactions_flushed, on_async_transactions_flushed_erased, on_async_transactions_flushed, GridAsyncFlushedFn, (result: &GridTransactionResult, tx: &mut Tx));
}
