//! Builder methods for [`VirtualDataGrid`](super::VirtualDataGrid): column/state configuration,
//! callbacks, pinned summary rows, grouping/tree/detail, conditional styles, and part modifiers.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{El, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PartModifiers, SelectionMode};
use antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility;
use antd_tokens::theme::AntTheme;

use super::column::{
    GridCellStyle, GridColumn, GridColumnGroup, GridColumnState,
};
use super::column_dnd::GridColumnReorderFn;
use super::row_model::{GridGroupConfig, GridRows};
use super::{
    DataGridPart, GridCellChangeFn, GridColumnResizeFn, GridCopyFn, GridExportCsvFn, GridPin,
    GridPinnedRow, GridRowReorderFn, GridSelectionChangeFn, GridSortChangeFn, GridSortState,
    VirtualDataGrid,
};

macro_rules! callback_pair {
    ($setter:ident, $erased:ident, $field:ident, $erased_ty:ty, ($($arg:ident : $ty:ty),* $(,)?)) => {
        pub fn $setter<S: 'static>(
            mut self,
            f: impl Fn(&mut S, $($ty),*) + 'static,
        ) -> Self {
            self.$field = Some(Rc::new(move |s, $($arg),*| f(s.downcast::<S>(), $($arg),*)));
            self
        }
        pub fn $erased(mut self, f: $erased_ty) -> Self {
            self.$field = Some(f);
            self
        }
    };
}

impl<T: 'static> VirtualDataGrid<T> {
    fn defaults() -> Self {
        macro_rules! default_fields {
            ($($field:ident),* $(,)?) => {
                Self {
                    row_key: Rc::new(|_| String::new()),
                    $($field: Default::default(),)*
                }
            };
        }
        default_fields!(
            key, columns, column_groups, rows, is_row_disabled, selection_mode,
            selectable, cell_selection, selected_indices, sort_state, sorts, column_widths,
            column_order, hidden_columns, draggable_columns, draggable_rows, pinned_columns,
            filters, multi_filters, advanced_filter, floating_filters, floating_filter_values,
            quick_filter, find_search, find_options, find_bar, find_loaded_only,
            copy_group_headers, notes_enabled, note_author, column_state, width, height,
            fill_height, row_height, header_height, bordered, cell_borders, striped, show_header, show_footer,
            show_row_numbers, show_checkbox_col, show_scroll_bar, virtual_columns, loading,
            copy_enabled, builtin_context_menu, empty_text, copy_label, reset_widths_label,
            rows_version, pinned_top_rows, pinned_bottom_rows, group_config,
            default_expanded_depth, tree_parent, detail_render, detail_height, row_style,
            cell_style, parts, on_selection_change, on_sort, on_column_resize,
            on_column_reorder, on_pin_change, on_filter_change, on_copy, on_cell_change,
            on_row_reorder, on_export_csv, on_export_excel, on_export_pdf, on_note_change,
            infinite, infinite_initial_count, infinite_datasource_id, infinite_grouped,
            infinite_group_lookup, toolbar, toolbar_alignment, formula_columns,
            undo_redo_cell_editing, undo_redo_limit, edit_type, fill_handle_direction,
            fill_handle_smart_series, row_group_panel, grand_total_row, on_row_group_change,
            pagination, pagination_page_size, pagination_page_size_selector, pagination_page,
            suppress_pagination_panel, on_pagination_change, enable_charts, show_side_bar,
        )
    }

    /// Creates a new [`VirtualDataGrid`] keyed by `key`.
    pub fn new(
        key: impl Into<String>,
        columns: Vec<GridColumn<T>>,
        rows: impl Into<GridRows<T>>,
        row_key: impl Fn(&T) -> String + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            columns,
            rows: rows.into(),
            row_key: Rc::new(row_key),
            selection_mode: SelectionMode::Multiple,
            selectable: true,
            find_loaded_only: true,
            bordered: true,
            show_header: true,
            show_scroll_bar: ScrollBarVisibility::Always,
            copy_enabled: true,
            builtin_context_menu: true,
            detail_height: 120.0,
            undo_redo_limit: super::undo_redo::DEFAULT_UNDO_REDO_LIMIT,
            fill_handle_smart_series: false,
            pagination_page_size: super::pagination::DEFAULT_PAGE_SIZE,
            pagination_page_size_selector: super::pagination::DEFAULT_PAGE_SIZE_SELECTOR.to_vec(),
            ..Self::defaults()
        }
    }

    bool_setters!(
        selectable, cell_selection, draggable_columns, draggable_rows, floating_filters,
        fill_height, bordered, cell_borders, striped, show_header, show_row_numbers, show_checkbox_col,
        virtual_columns, loading, copy_enabled,
    );
    into_option_setters!(
        advanced_filter: String, quick_filter: String, empty_text: String, copy_label: String,
        reset_widths_label: String,
    );
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self { self.selection_mode = mode; self.selectable = true; self }
    pub fn selected_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.selected_indices = Some(indices.into_iter().collect());
        self
    }
    option_setters!(
        sort_state: Option<GridSortState>,
        column_widths: HashMap<String, f32>,
        column_order: Vec<String>,
        column_state: GridColumnState,
        pinned_columns: HashMap<String, GridPin>,
        filters: HashMap<String, Vec<String>>,
        multi_filters: HashMap<String, super::GridMultiFilter>,
        floating_filter_values: HashMap<String, String>,
        find_options: crate::data_grid::GridFindOptions,
        rows_version: u64,
    );
    pub fn sorts(mut self, sorts: impl IntoIterator<Item = GridSortState>) -> Self {
        self.sorts = Some(sorts.into_iter().collect());
        self
    }
    pub fn hidden_columns(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.hidden_columns = Some(ids.into_iter().map(Into::into).collect());
        self
    }
    pub fn column_groups(mut self, groups: Vec<GridColumnGroup>) -> Self { self.column_groups = groups; self }
    /// Sets the controlled AG Grid `findSearchValue` query for [`find`](super::find).
    pub fn find_search_value(mut self, query: impl Into<String>) -> Self { self.find_search = Some(query.into()); self }
    pub fn find_case_sensitive(mut self, enabled: bool) -> Self {
        let mut options = self.find_options.unwrap_or_default();
        options.case_sensitive = enabled;
        self.find_options = Some(options);
        self
    }
    /// Fetches only rows in loaded server-side blocks instead of loading the entire dataset.
    pub fn find_loaded_only(mut self, enabled: bool) -> Self {
        self.find_loaded_only = enabled;
        self
    }
    /// Shows the built-in Find bar initially (it remains reachable with `Ctrl+F`).
    pub fn show_find_bar(mut self, show: bool) -> Self { self.find_bar = show; self }
    /// Includes column-group header rows in clipboard/CSV copies that include headers
    /// (AG Grid `copyGroupHeadersToClipboard` parity).
    pub fn copy_group_headers(mut self, include: bool) -> Self { self.copy_group_headers = include; self }
    /// Enables AG Grid Enterprise cell notes (corner indicator, Shift+F2 / context menu editor).
    pub fn notes_enabled(mut self, enabled: bool) -> Self { self.notes_enabled = enabled; self }
    /// Sets the default author recorded on newly created notes.
    pub fn note_author(mut self, author: impl Into<String>) -> Self { self.note_author = Some(author.into()); self }
    // Registers a state-erased cell note change callback.
    callback_pair!(on_note_change, on_note_change_erased, on_note_change, super::notes::GridNoteChangeFn, (row_id: &str, col_id: &str, note: Option<&super::notes::GridNote>, tx: &mut Tx));
    pub fn is_row_disabled(mut self, f: impl Fn(&T, usize) -> bool + 'static) -> Self {
        self.is_row_disabled = Some(Rc::new(f));
        self
    }
    pub fn width(mut self, width: f32) -> Self { if width.is_finite() && width > 0.0 { self.width = Some(width); } self }
    pub fn height(mut self, height: f32) -> Self { if height.is_finite() && height > 0.0 { self.height = Some(height); } self }
    pub fn row_height(mut self, row_height: f32) -> Self {
        if row_height.is_finite() && row_height >= 16.0 { self.row_height = Some(row_height); }
        self
    }
    pub fn header_height(mut self, header_height: f32) -> Self {
        if header_height.is_finite() && header_height >= 20.0 { self.header_height = Some(header_height); }
        self
    }
    pub fn show_footer(mut self, show: bool) -> Self { self.show_footer = Some(show); self }
    pub fn show_scroll_bar(mut self, vis: impl Into<ScrollBarVisibility>) -> Self {
        self.show_scroll_bar = vis.into();
        self
    }
    /// Enables the built-in right-click grid context menu (default `true`). Disable when the
    /// grid is wrapped in an external [`ContextMenuArea`](crate::context_menu::ContextMenuArea).
    pub fn builtin_context_menu(mut self, enabled: bool) -> Self { self.builtin_context_menu = enabled; self }
    /// Renders the AG Grid Enterprise Quick Access Toolbar above the grid header.
    pub fn toolbar(mut self, items: impl IntoIterator<Item = super::GridToolbarItem>) -> Self {
        self.toolbar = items.into_iter().collect();
        self
    }
    pub fn toolbar_alignment(mut self, alignment: super::GridToolbarAlign) -> Self {
        self.toolbar_alignment = alignment;
        self
    }
    /// Appends a computed formula column (AG Grid Enterprise Formula / Calculated Columns subset).
    pub fn formula_column(mut self, column: super::GridFormulaColumn) -> Self {
        self.formula_columns.push(column);
        self
    }
    pub fn formula_columns(
        mut self,
        columns: impl IntoIterator<Item = super::GridFormulaColumn>,
    ) -> Self {
        self.formula_columns.extend(columns);
        self
    }
    pub fn pinned_top_rows(mut self, rows: impl IntoIterator<Item = GridPinnedRow>) -> Self {
        self.pinned_top_rows = rows.into_iter().collect();
        self
    }
    pub fn pinned_bottom_rows(mut self, rows: impl IntoIterator<Item = GridPinnedRow>) -> Self {
        self.pinned_bottom_rows = rows.into_iter().collect();
        self
    }
    pub fn group_by(mut self, config: GridGroupConfig) -> Self {
        self.group_config = config;
        self
    }
    pub fn default_expanded_depth(mut self, depth: u32) -> Self {
        self.default_expanded_depth = depth;
        self
    }
    pub fn tree_parent(mut self, f: impl Fn(&T, usize) -> Option<(usize, bool)> + 'static) -> Self {
        self.tree_parent = Some(Rc::new(f));
        self
    }
    pub fn detail_render(mut self, f: impl Fn(&T, usize, &UiCtx) -> El + 'static) -> Self {
        self.detail_render = Some(Rc::new(f));
        self
    }
    pub fn detail_height(mut self, h: f32) -> Self {
        if h.is_finite() && h >= 40.0 { self.detail_height = h; }
        self
    }
    pub fn row_style(mut self, f: impl Fn(&T, usize) -> Option<GridCellStyle> + 'static) -> Self {
        self.row_style = Some(Rc::new(f));
        self
    }
    pub fn cell_style(mut self, f: impl Fn(&T, usize, &str) -> Option<GridCellStyle> + 'static) -> Self {
        self.cell_style = Some(Rc::new(f));
        self
    }
    pub fn parts(mut self, parts: PartModifiers<DataGridPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }
    pub fn map_part(mut self, part: DataGridPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f);
        self
    }

    callback_pair!(on_selection_change, on_selection_change_erased, on_selection_change, GridSelectionChangeFn, (indices: &[usize], tx: &mut Tx));
    callback_pair!(on_sort, on_sort_erased, on_sort, GridSortChangeFn, (sort: Option<&GridSortState>, tx: &mut Tx));
    callback_pair!(on_column_resize, on_column_resize_erased, on_column_resize, GridColumnResizeFn, (id: &str, width: f32, tx: &mut Tx));
    callback_pair!(on_column_reorder, on_column_reorder_erased, on_column_reorder, GridColumnReorderFn, (ids: &[String], tx: &mut Tx));
    callback_pair!(on_pin_change, on_pin_change_erased, on_pin_change, super::types::GridPinChangeFn, (id: &str, pin: GridPin, tx: &mut Tx));
    callback_pair!(on_filter_change, on_filter_change_erased, on_filter_change, super::types::GridFilterChangeFn, (id: &str, vals: &[String], tx: &mut Tx));
    callback_pair!(on_copy, on_copy_erased, on_copy, GridCopyFn, (tsv: &str, tx: &mut Tx));
    callback_pair!(on_cell_change, on_cell_change_erased, on_cell_change, GridCellChangeFn, (row: usize, col: &str, val: &str, tx: &mut Tx));
    callback_pair!(on_row_reorder, on_row_reorder_erased, on_row_reorder, GridRowReorderFn, (order: &[usize], tx: &mut Tx));
    callback_pair!(on_export_csv, on_export_csv_erased, on_export_csv, GridExportCsvFn, (csv: &str, tx: &mut Tx));
    // Registers a state-erased Excel `.xlsx` export callback.
    callback_pair!(on_export_excel, on_export_excel_erased, on_export_excel, super::types::GridExportExcelFn, (bytes: &[u8], tx: &mut Tx));
    // Registers a state-erased PDF export callback.
    callback_pair!(on_export_pdf, on_export_pdf_erased, on_export_pdf, super::types::GridExportPdfFn, (bytes: &[u8], tx: &mut Tx));
    /// Enables AG Grid-style cell editing Undo/Redo (`Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z`).
    pub fn undo_redo_cell_editing(mut self, enabled: bool) -> Self { self.undo_redo_cell_editing = enabled; self }
    /// Sets the maximum undo/redo stack depth (minimum `1`, default `20`).
    pub fn undo_redo_limit(mut self, limit: usize) -> Self { self.undo_redo_limit = limit.max(1); self }
    /// Selects cell vs full-row inline editing (`GridEditType`).
    pub fn edit_type(mut self, edit_type: super::row_edit::GridEditType) -> Self { self.edit_type = edit_type; self }
    /// Configures allowed 2D fill-handle drag directions.
    pub fn fill_handle_direction(mut self, dir: super::fill_series::GridFillHandleDirection) -> Self {
        self.fill_handle_direction = dir;
        self
    }
    /// Toggles least-squares smart numeric series extrapolation on the fill handle (default `false`).
    pub fn fill_handle_smart_series(mut self, enabled: bool) -> Self {
        self.fill_handle_smart_series = enabled;
        self
    }
    /// Controls visibility of the top dynamic row-group chip panel (`rowGroupPanelShow`).
    pub fn row_group_panel(mut self, show: super::row_group_panel::GridRowGroupPanelShow) -> Self {
        self.row_group_panel = show;
        self
    }
    /// Configures automatic grand-total row placement (`grandTotalRow`).
    pub fn grand_total_row(mut self, pos: super::row_group_panel::GridGrandTotalPosition) -> Self {
        self.grand_total_row = pos;
        self
    }
    callback_pair!(on_row_group_change, on_row_group_change_erased, on_row_group_change, super::row_group_panel::GridRowGroupChangeFn, (cols: &[String], tx: &mut Tx));
    /// Enables AG Grid-style client pagination slicing and paging panel.
    pub fn pagination(mut self, enabled: bool) -> Self { self.pagination = enabled; self }
    /// Sets the pagination page size (clamped to `>= 1`, default `100`).
    pub fn pagination_page_size(mut self, size: usize) -> Self { self.pagination_page_size = size.max(1); self }
    /// Sets page-size selector options (empty disables the selector UI).
    pub fn pagination_page_size_selector(mut self, sizes: impl IntoIterator<Item = usize>) -> Self {
        self.pagination_page_size_selector = sizes.into_iter().filter(|&n| n > 0).collect();
        self
    }
    /// Sets the controlled 0-based active pagination page.
    pub fn pagination_page(mut self, page: usize) -> Self { self.pagination_page = Some(page); self }
    /// Hides the built-in paging panel while keeping pagination slicing active.
    pub fn suppress_pagination_panel(mut self, suppress: bool) -> Self { self.suppress_pagination_panel = suppress; self }
    callback_pair!(on_pagination_change, on_pagination_change_erased, on_pagination_change, super::pagination::GridPaginationChangeFn, (page: usize, page_size: usize, tx: &mut Tx));
    /// Enables the integrated `"Chart Range"` context menu submenu (`enableCharts`).
    pub fn enable_charts(mut self, enabled: bool) -> Self { self.enable_charts = enabled; self }
    /// Shows the vertical right-edge Side Bar tab strip (`Columns` / `Filters`).
    pub fn show_side_bar(mut self, show: bool) -> Self { self.show_side_bar = show; self }
}
