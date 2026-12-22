//! High-density virtualized desktop data grid ([`VirtualDataGrid`]) supporting 100,000+ rows,
//! sticky multi-level headers, left/right pinned columns, zero-drift column resizing with
//! `Escape` rollback, dual-axis `OverlayScrollBar`, horizontal column virtualization, flexible
//! `flex` columns, JSON column state snapshots, multi-column sorting, floating filter row,
//! global quick filter, grouping with aggregations, tree rows, master-detail expansion,
//! pinned top/bottom summary rows, typed inline editing, and localized desktop copy.

#[macro_use]
mod macros;
mod builder;
pub mod batch;
pub mod charts;
pub mod cell_render;
mod cell_rows;
pub mod clipboard;
pub mod column_actions;
pub mod column;
mod empty_view;
mod excel;
mod excel_keys;
mod export_data;
mod expr_lexer;
pub mod column_dnd;
pub mod editing;
pub mod fill_series;
mod filter_expr;
mod filter_panel;
pub mod find;
pub mod floating_filter;
mod formula;
mod formula_column;
mod group_headers;
pub mod header;
pub mod header_resize;
mod infinite;
pub mod keyboard;
mod layout_sync;
pub mod notes;
pub mod pagination;
mod pdf;
pub mod pivot;
pub mod range_chart;
pub mod range_selection;
pub mod ranges;
pub mod rich_select;
pub mod row_edit;
pub mod row_group_panel;
mod search_cache;
pub mod row_model;
mod row_group;
mod rows;
pub mod state;
pub mod status_bar;
mod system_cells;
pub mod tool_panel_menu;
pub mod toolbar;
mod tree_model;
pub mod undo_redo;
pub mod virtual_body;
pub mod visual_cells;

use std::cell::RefCell;

pub use clipboard::{copy_selection_to_host, is_copy_shortcut, serialize_selection_tsv};
pub use find::{
    GridFindMatch, GridFindOptions, GridFindState, find_active_match, find_clear_active,
    find_go_to, find_next, find_previous, find_refresh, find_set_options, find_set_search_value,
    find_state, find_total_matches,
};
pub use column::{
    GridCellEditorKind, GridCellRender, GridCellStyle, GridCellStyleFn, GridCellValidator,
    GridColumn, GridColumnGroup, GridColumnGroupShow, GridColumnState, GridColumnStateEntry,
    GridDateEditorSpec, GridEditorOption, GridFilterFn, GridFilterOption,
    GridLargeTextEditorSpec, GridNumericFn, GridNumberEditorSpec, GridRowDisabledFn,
    GridRowStyleFn, GridSorter, GridTextFn, GridVisualCell,
};
pub use fill_series::GridFillHandleDirection;
pub use group_headers::{is_column_group_opened, set_column_group_opened};
pub use pagination::{
    GridPaginationChangeFn, pagination_current_page, pagination_go_to_next_page,
    pagination_go_to_page, pagination_go_to_previous_page, pagination_page_size,
    pagination_set_page_size, pagination_total_pages,
};
pub use range_chart::{GridActiveChart, close_grid_chart, create_range_chart};
pub use row_edit::{ActiveRowEdit, GridEditType};
pub use row_group_panel::{
    GridGrandTotalPosition, GridGroupDisplayType, GridRowGroupChangeFn, GridRowGroupPanelShow,
    GridTotalRowPosition, row_group_columns, set_row_group_columns,
};
pub use undo_redo::{
    GridCellChange, GridUndoAction, clear_undo_redo_stacks, redo_cell_editing, redo_stack_size,
    undo_cell_editing, undo_stack_size,
};
pub use column_dnd::GridColumnReorderFn;
pub use header_resize::{compute_auto_fit_width, estimate_text_width};
pub use row_model::{
    GridAggFunc, GridAggregation, GridDetailRenderFn, GridFilterCondition, GridGroupConfig,
    GridRowKeyFn, GridRows, GridSelectionUpdate, GridTreeParentFn,
};
pub use ranges::{GridCellRange, add_cell_range, cell_ranges, clear_range_selection, set_cell_ranges};
pub use notes::{GridNote, GridNoteChangeFn, get_note, refresh_notes, set_note};
pub use infinite::{
    GridInfiniteFetchFn, GridInfiniteFilterModel, GridInfiniteGroup, GridInfiniteGroupedFetchFn,
    GridInfiniteGroupedResponse, GridInfiniteEntry, GridInfiniteRequest, GridInfiniteResponse,
    GridInfiniteStats, infinite_refresh, infinite_stats, server_group_keys,
    set_server_group_keys,
};
pub use toolbar::{GridToolbarAlign, GridToolbarBuiltin, GridToolbarButton, GridToolbarItem};
pub use formula::{GridFormula, GridFormulaValue, evaluate_formula, validate_formula};
pub use formula_column::GridFormulaColumn;
pub use batch::{
    GridBatchEdit, batch_edits, cancel_batch_edit, commit_batch_edit, is_batch_editing,
    start_batch_edit,
};
pub use pivot::{
    GridPivotField, GridPivotResult, GridPivotRow, GridPivotSpec, GridPivotValue, build_pivot,
};
pub use charts::{GridChartKind, GridChartModel, GridChartSeries, render_grid_chart};
pub use visual_cells::build_sparkline_bars_shader;
pub use filter_expr::{
    GridFilterLogic, GridMultiFilter, advanced_filter_matches, get_advanced_filter,
    set_advanced_filter, validate_advanced_filter,
};
pub use state::GridStoreState;
pub use status_bar::SelectionAgg;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::{El, OverlayTarget, col, el, row};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::overlay_scrollbar::ScrollBarVisibility;
use antd_primitives::primitives::{PartModifiers, SelectionMode};

use row_model::{ProjectedRows, compute_projection_hash, resolve_projection, sync_controlled_selection};

mod types;
pub use types::{
    DataGridPart, GridAlign, GridCellChangeFn, GridColumnResizeFn, GridCopyFn, GridExportCsvFn,
    GridExportExcelFn, GridExportPdfFn, GridFilterChangeFn, GridPanelTab, GridPin,
    GridPinChangeFn, GridPinnedRow, GridRowReorderFn, GridSelectionChangeFn, GridSortChangeFn,
    GridSortOrder, GridSortState,
};
pub(crate) use types::{
    GridCallbacks, GridPalette, GridShared, ResolvedColumn, grid_cell_key, grid_cell_pair_key,
    grid_focus_key, grid_row_element_key, grid_viewport_key, is_select_all_shortcut,
    normalized_cell_range, selected_cell_count, selected_indices_after_sync,
};

/// High-density virtualized desktop data grid component.
pub struct VirtualDataGrid<T: 'static> {
    key: String,
    columns: Vec<GridColumn<T>>,
    column_groups: Vec<GridColumnGroup>,
    rows: GridRows<T>,
    row_key: Rc<dyn Fn(&T) -> String>,
    is_row_disabled: Option<column::GridRowDisabledFn<T>>,
    selection_mode: SelectionMode,
    selectable: bool,
    cell_selection: bool,
    selected_indices: Option<Vec<usize>>,
    sort_state: Option<Option<GridSortState>>,
    sorts: Option<Vec<GridSortState>>,
    column_widths: Option<HashMap<String, f32>>,
    column_order: Option<Vec<String>>,
    hidden_columns: Option<HashSet<String>>,
    draggable_columns: bool,
    draggable_rows: bool,
    pinned_columns: Option<HashMap<String, GridPin>>,
    filters: Option<HashMap<String, Vec<String>>>,
    multi_filters: Option<HashMap<String, filter_expr::GridMultiFilter>>,
    advanced_filter: Option<String>,
    floating_filters: bool,
    floating_filter_values: Option<HashMap<String, String>>,
    quick_filter: Option<String>,
    find_search: Option<String>,
    find_options: Option<GridFindOptions>,
    find_bar: bool,
    find_loaded_only: bool,
    copy_group_headers: bool,
    notes_enabled: bool,
    note_author: Option<String>,
    column_state: Option<GridColumnState>,
    width: Option<f32>,
    height: Option<f32>,
    fill_height: bool,
    row_height: Option<f32>,
    header_height: Option<f32>,
    bordered: bool,
    /// Draws vertical separators between cells. Off by default (AG Grid shows only row
    /// separators); turn on for spreadsheet-style grid lines.
    cell_borders: bool,
    striped: bool,
    show_header: bool,
    show_footer: Option<bool>,
    show_row_numbers: bool,
    show_checkbox_col: bool,
    show_scroll_bar: ScrollBarVisibility,
    virtual_columns: bool,
    loading: bool,
    copy_enabled: bool,
    builtin_context_menu: bool,
    empty_text: Option<String>,
    copy_label: Option<String>,
    reset_widths_label: Option<String>,
    rows_version: Option<u64>,
    pinned_top_rows: Vec<GridPinnedRow>,
    pinned_bottom_rows: Vec<GridPinnedRow>,
    group_config: GridGroupConfig,
    default_expanded_depth: u32,
    tree_parent: Option<GridTreeParentFn<T>>,
    detail_render: Option<GridDetailRenderFn<T>>,
    detail_height: f32,
    row_style: Option<GridRowStyleFn<T>>,
    cell_style: Option<GridCellStyleFn<T>>,
    parts: PartModifiers<DataGridPart>,
    on_selection_change: Option<GridSelectionChangeFn>,
    on_sort: Option<GridSortChangeFn>,
    on_column_resize: Option<GridColumnResizeFn>,
    on_column_reorder: Option<GridColumnReorderFn>,
    on_pin_change: Option<GridPinChangeFn>,
    on_filter_change: Option<GridFilterChangeFn>,
    on_copy: Option<GridCopyFn>,
    on_cell_change: Option<GridCellChangeFn>,
    on_row_reorder: Option<GridRowReorderFn>,
    on_export_csv: Option<GridExportCsvFn>,
    on_export_excel: Option<types::GridExportExcelFn>,
    on_export_pdf: Option<types::GridExportPdfFn>,
    on_note_change: Option<notes::GridNoteChangeFn>,
    infinite: Option<infinite::GridInfiniteConfig<T>>,
    infinite_initial_count: Option<usize>,
    infinite_datasource_id: u64,
    infinite_grouped: bool,
    infinite_group_lookup: Option<Rc<dyn Fn(usize) -> Option<infinite::GridInfiniteGroup>>>,
    toolbar: Vec<toolbar::GridToolbarItem>,
    toolbar_alignment: toolbar::GridToolbarAlign,
    formula_columns: Vec<formula_column::GridFormulaColumn>,
    undo_redo_cell_editing: bool,
    undo_redo_limit: usize,
    edit_type: row_edit::GridEditType,
    fill_handle_direction: fill_series::GridFillHandleDirection,
    fill_handle_smart_series: bool,
    row_group_panel: row_group_panel::GridRowGroupPanelShow,
    grand_total_row: row_group_panel::GridGrandTotalPosition,
    on_row_group_change: Option<row_group_panel::GridRowGroupChangeFn>,
    pagination: bool,
    pagination_page_size: usize,
    pagination_page_size_selector: Vec<usize>,
    pagination_page: Option<usize>,
    suppress_pagination_panel: bool,
    on_pagination_change: Option<pagination::GridPaginationChangeFn>,
    enable_charts: bool,
    show_side_bar: bool,
}

impl<T: 'static> VirtualDataGrid<T> {
    /// Builds the virtual data grid subtree against `cx`.
    pub fn build(mut self, cx: &UiCtx) -> El {
        self.apply_formula_columns();
        let theme = cx.theme();
        let desktop_locale = cx.locale_ext::<crate::locale::DesktopLocale>();
        let dl = &desktop_locale.data_grid;
        let palette = GridPalette::from_theme(theme);

        let header_h = self.header_height.unwrap_or_else(|| theme.control_height.max(30.0));
        // Dense data-grid default (AG Grid-like); builder `row_height` overrides it.
        let row_h = self.row_height.unwrap_or(28.0);
        let cell_pad_x = theme.padding_sm.max(6.0);
        let scope = cx.scope().to_owned();
        let store = cx.store().clone();
        let grid_key = self.key.clone();
        let mut group_row_height = self.group_config.group_row_height.unwrap_or((row_h + 4.0).max(30.0));

        let col_sig = column_dnd::column_ids_signature(&self.columns);
        let flash_disabled_cols: HashSet<String> = self
            .columns
            .iter()
            .filter(|c| !c.enable_cell_change_flash)
            .map(|c| c.id.clone())
            .collect();
        let state = store.update_silent(&scope, &grid_key, || GridStoreState::new(self.selection_mode), |st| {
            st.selection.set_mode(self.selection_mode);
            st.batch_on_change = self.on_cell_change.clone().map(state::StoredCellChange::new);
            st.undo_redo_enabled = self.undo_redo_cell_editing;
            st.undo_redo_limit = self.undo_redo_limit.max(1);
            st.flash_disabled_cols = flash_disabled_cols;
            if state::sync_opt_prop(&mut st.last_prop_pagination_page, &mut st.pagination_page, &self.pagination_page) {
                st.editing = None;
                st.row_editing = None;
            }
            if st.last_prop_pagination_page_size != Some(self.pagination_page_size) {
                st.last_prop_pagination_page_size = Some(self.pagination_page_size);
                st.pagination_page_size = Some(self.pagination_page_size.max(1));
            }
            if st.column_sig != col_sig {
                st.column_sig = col_sig;
                st.column_order = None;
            }
            state::sync_column_props(
                st,
                &self.column_order,
                &self.hidden_columns,
                &self.column_widths,
                &self.column_state,
                &self.pinned_columns,
            );
            if let Some(sorts) = &self.sorts {
                if st.sorts != *sorts {
                    st.sorts = sorts.clone();
                    st.cached_projection = None;
                }
            } else if let Some(sort_opt) = &self.sort_state {
                let next_sorts: Vec<GridSortState> = sort_opt.iter().cloned().collect();
                if st.sorts != next_sorts {
                    st.sorts = next_sorts;
                    st.cached_projection = None;
                }
            }
            let mut invalidate_projection = false;
            invalidate_projection |= state::sync_opt_prop(&mut st.last_prop_filters, &mut st.filters, &self.filters);
            invalidate_projection |= state::sync_opt_prop(&mut st.last_prop_floating, &mut st.floating_filters, &self.floating_filter_values);
            invalidate_projection |= state::sync_opt_prop(&mut st.last_prop_multi_filters, &mut st.multi_filters, &self.multi_filters);
            invalidate_projection |= state::sync_opt_prop(&mut st.last_prop_advanced_filter, &mut st.advanced_filter, &self.advanced_filter);
            invalidate_projection |= state::sync_opt_prop(&mut st.last_prop_quick, &mut st.quick_filter, &self.quick_filter);
            if invalidate_projection {
                st.cached_projection = None;
            }
            if state::sync_opt_prop(&mut st.last_prop_find_search, &mut st.find_search, &self.find_search) {
                st.invalidate_find();
            }
            if let Some(opts) = self.find_options {
                let prop = Some(opts);
                if st.last_prop_find_options.as_ref() != Some(&prop) {
                    st.last_prop_find_options = Some(prop);
                    if st.find_case_sensitive != opts.case_sensitive {
                        st.find_case_sensitive = opts.case_sensitive;
                        st.invalidate_find();
                    }
                }
            }
            if self.find_bar && !st.find_bar_seen {
                st.find_bar_seen = true;
                st.find_bar_open = true;
            }
            if let Some(selected) = &self.selected_indices {
                sync_controlled_selection(&mut st.selection, selected);
            }
        });

        let is_infinite = self.prepare_infinite(&store, &scope, &grid_key, &state);
        if is_infinite && self.infinite_grouped {
            // Server-grouped entries share the fixed row height so lazy blocks keep exact layout.
            group_row_height = row_h;
        }
        let effective_group_columns =
            row_group_panel::effective_group_columns(&self.group_config.columns, &state);
        let effective_aggregations = row_group_panel::effective_aggregations(
            &self.group_config.aggregations,
            &self.columns,
            &state,
        );
        let mut rows_hash = self.rows.identity_hash(self.rows_version);
        let data_identity_hash = rows_hash;
        rows_hash = layout_sync::mix_projection_config_hash(
            rows_hash,
            col_sig,
            self.default_expanded_depth,
            self.detail_height,
            self.tree_parent.is_some(),
            self.detail_render.is_some(),
            &self.group_config,
            &effective_group_columns,
            &effective_aggregations,
            self.grand_total_row,
            &state.server_group_keys,
        );
        let proj_hash = compute_projection_hash(
            rows_hash,
            &state.sorts,
            &state.filters,
            &state.floating_filters,
            &state.multi_filters,
            &state.advanced_filter,
            &state.quick_filter,
            &self.group_config.columns,
            &state.expanded_groups,
            &state.expanded_tree,
            &state.collapsed_tree,
            &state.expanded_detail,
        );
        let group_hidden = group_headers::hidden_by_column_groups(
            &self.column_groups,
            &self.columns,
            &state,
        );
        let (mut resolved_cols, left_count, center_count, right_count) =
            column_dnd::resolve_columns_with_hidden(&self.columns, &state, &group_hidden);
        let sys_w = header::system_col_width(
            self.show_row_numbers,
            self.show_checkbox_col,
            self.draggable_rows,
        );

        // Estimate viewport width before layout so flex columns resolve cleanly on frame 0.
        let est_vp_w = self.width.unwrap_or(if state.col_window.viewport_w > 1.0 {
            state.col_window.viewport_w
        } else {
            900.0
        });
        column::resolve_flex_widths(&mut resolved_cols, &state, (est_vp_w - sys_w).max(120.0));

        let total_width: f32 = (sys_w + resolved_cols.iter().map(|c| c.width).sum::<f32>()).max(120.0);
        let left_pinned_width: f32 = sys_w + resolved_cols[..left_count].iter().map(|c| c.width).sum::<f32>();
        let right_pinned_width: f32 = resolved_cols[left_count + center_count..].iter().map(|c| c.width).sum();

        let col_dnd = (self.draggable_columns && resolved_cols.len() > 1).then(|| {
            column_dnd::open_grid_column_dnd(
                cx,
                &grid_key,
                &store,
                &scope,
                self.selection_mode,
                &resolved_cols,
                self.column_order.is_some(),
                self.on_column_reorder.clone(),
            )
        });
        let overlay_target = OverlayTarget::owned(cx.scoped_key(&format!("{grid_key}-cell-overlays")));

        let row_dnd = (self.draggable_rows
            && self.tree_parent.is_none()
            && effective_group_columns.is_empty())
        .then(|| {
            let row_ids: Vec<String> = (0..self.rows.len()).map(|i| i.to_string()).collect();
            let ids_end = row_ids.clone();
            let cb_r = self.on_row_reorder.clone();
            let dnd = antd_primitives::dnd::DndContext::new(format!("{grid_key}/row-dnd"))
                .activation_distance(6.0)
                .collision_detection(antd_primitives::dnd::CollisionDetection::ClosestCenterY)
                .modifier(antd_primitives::dnd::DragModifier::RestrictToVerticalAxis)
                .on_drag_end_erased(move |s, ev, tx| {
                    if let Some((from, to)) = ev.sortable_indices(&ids_end) {
                        let mut next = ids_end.clone();
                        antd_primitives::dnd::array_move(&mut next, from, to);
                        let next_idx: Vec<usize> = next.iter().filter_map(|x| x.parse().ok()).collect();
                        if let Some(cb) = &cb_r {
                            cb(s, &next_idx, tx);
                        }
                    }
                })
                .open(cx);
            let sortable = dnd
                .sortable(row_ids)
                .container_id("rows")
                .strategy(antd_primitives::dnd::SortingStrategy::Disabled);
            (dnd, sortable)
        });

        let pinned_bottom_h = self.pinned_bottom_rows.len() as f32 * row_h;
        let parts = self.parts.clone();
        let all_columns = self.columns.clone();
        let search_cache_key = if is_infinite {
            0
        } else {
            data_identity_hash ^ search_cache::column_layout_key(&resolved_cols).rotate_left(23)
        };
        let shared = Rc::new(GridShared {
            key: grid_key.clone(),
            scope: scope.clone(),
            store: store.clone(),
            host: Rc::clone(cx.host()),
            overlay_target: overlay_target.clone(),
            rows: self.rows,
            display: ProjectedRows::identity(proj_hash, 0),
            projection_hash: proj_hash,
            row_key: self.row_key,
            is_row_disabled: self.is_row_disabled,
            columns: resolved_cols,
            all_columns,
            left_count,
            center_count,
            right_count,
            left_pinned_width,
            right_pinned_width,
            resolved_total_width: total_width,
            col_dnd,
            selectable: self.selectable,
            selection_mode: self.selection_mode,
            cell_selection: self.cell_selection,
            bordered: self.bordered,
            cell_borders: self.cell_borders,
            striped: self.striped,
            row_height: row_h,
            header_height: header_h,
            font_size: theme.font_size,
            font_size_sm: theme.font_size_sm,
            cell_pad_x,
            show_row_numbers: self.show_row_numbers,
            show_checkbox_col: self.show_checkbox_col,
            draggable_rows: self.draggable_rows,
            floating_filters: self.floating_filters,
            loading: self.loading,
            scroll_bar_visibility: self.show_scroll_bar,
            virtual_columns: self.virtual_columns,
            allow_h: total_width > est_vp_w.max(1.0) + 1.0,
            sys_w: header::system_col_width(
                self.show_row_numbers,
                self.show_checkbox_col,
                self.draggable_rows,
            ),
            has_render_cols: false,
            row_render_snap: RefCell::new(None),
            builtin_context_menu: self.builtin_context_menu,
            column_groups: self.column_groups,
            center_lead_w: 0.0,
            center_trail_w: 0.0,
            center_visible_start: 0,
            center_visible_end: center_count,
            col_window_anchor_x: state.col_window.anchor_x,
            pinned_active_column: state.col_window.pinned_col.clone(),
            pinned_top_rows: self.pinned_top_rows,
            pinned_bottom_rows: self.pinned_bottom_rows,
            pinned_bottom_h,
            group_config: self.group_config,
            group_row_height,
            default_expanded_depth: self.default_expanded_depth,
            tree_parent: self.tree_parent,
            detail_render: self.detail_render,
            detail_height: self.detail_height,
            row_style: self.row_style,
            cell_style: self.cell_style,
            empty_text: self.empty_text.clone(),
            invalid_number_msg: dl.invalid_number_message.clone(),
            cell_changes: state.cell_changes.clone(),
            copy_flash: state.copy_flash.clone(),
            batch_edits: state.batch_edits.clone(),
            search_cache: state.search_cache.clone(),
            search_cache_key,
            is_infinite,
            find_loaded_only: self.find_loaded_only,
            infinite_cache: state.infinite_cache.clone(),
            infinite_group_lookup: self.infinite_group_lookup,
            find: None,
            copy_group_headers: self.copy_group_headers,
            notes_enabled: self.notes_enabled,
            note_author: self.note_author.clone(),
            notes: state.notes.clone(),
            undo_redo_enabled: self.undo_redo_cell_editing,
            edit_type: self.edit_type,
            fill_handle_direction: self.fill_handle_direction,
            fill_handle_smart_series: self.fill_handle_smart_series,
            row_group_panel: self.row_group_panel,
            grand_total_row: self.grand_total_row,
            effective_group_columns,
            effective_aggregations,
            pagination: self.pagination,
            pagination_page_offset: 0,
            pagination_total_nodes: 0,
            pagination_current_page: 0,
            pagination_total_pages: 1,
            pagination_page_size: state.pagination_page_size.unwrap_or(self.pagination_page_size).max(1),
            pagination_page_size_selector: self.pagination_page_size_selector.clone(),
            enable_charts: self.enable_charts,
            show_side_bar: self.show_side_bar,
            invalid_date_msg: dl.invalid_date_message.clone(),
            number_range_msg: dl.number_range_message.clone(),
            row_dnd,
            parts,
            callbacks: GridCallbacks {
                on_selection_change: self.on_selection_change,
                on_sort: self.on_sort,
                on_column_resize: self.on_column_resize,
                on_pin_change: self.on_pin_change,
                on_filter_change: self.on_filter_change,
                on_column_reorder: self.on_column_reorder,
                on_copy: self.on_copy,
                on_cell_change: self.on_cell_change,
                on_export_csv: self.on_export_csv,
                on_export_excel: self.on_export_excel,
                on_export_pdf: self.on_export_pdf,
                on_note_change: self.on_note_change,
                on_pagination_change: self.on_pagination_change,
                on_row_group_change: self.on_row_group_change,
            },
        });

        let win = layout_sync::compute_center_window(&shared, &state, est_vp_w);
        let base = Rc::try_unwrap(shared).ok().expect("unique GridShared before build");
        let has_render_cols = {
            let left = &base.columns[..base.left_count];
            let cs = base.left_count + win.vis_start.min(base.center_count);
            let ce = base.left_count + win.vis_end.min(base.center_count).max(win.vis_start.min(base.center_count));
            let center = &base.columns[cs..ce];
            let rs = base.left_count + base.center_count;
            let right = &base.columns[rs..rs + base.right_count];
            left.iter().chain(center.iter()).chain(right.iter()).any(|c| c.def.render.is_some())
        };
        let mut shared = Rc::new(GridShared {
            center_lead_w: win.lead_w,
            center_trail_w: win.trail_w,
            center_visible_start: win.vis_start,
            center_visible_end: win.vis_end,
            has_render_cols,
            ..base
        });
        let proj = if is_infinite {
            if let Some(cached) = &state.cached_projection
                && cached.hash == proj_hash
            {
                cached.clone()
            } else {
                let projected = ProjectedRows::identity(proj_hash, shared.rows.len());
                let cached = projected.clone();
                store.update_in_place_silent(&scope, &grid_key, || GridStoreState::new(self.selection_mode), |st| {
                    st.cached_projection = Some(cached);
                });
                projected
            }
        } else {
            resolve_projection(
                &store,
                &scope,
                &grid_key,
                proj_hash,
                &shared.rows,
                &state,
                &shared,
            )
        };
        let mut base = Rc::try_unwrap(shared).ok().expect("unique GridShared before projection attach");
        let final_proj = layout_sync::attach_totals_and_paginate(
            &mut base,
            proj,
            &state,
            &dl.grand_total_label,
            row_h,
            is_infinite,
            self.selection_mode,
        );
        shared = Rc::new(GridShared { display: final_proj, ..base });
        let find_render = find::sync_find(&shared, &state);
        let base = Rc::try_unwrap(shared).ok().expect("unique GridShared before find attach");
        shared = Rc::new(GridShared { find: find_render, ..base });

        let meta = layout_sync::build_column_meta(&shared, &state);
        if state.column_meta != meta {
            store.update_in_place_silent(&scope, &grid_key, || GridStoreState::new(self.selection_mode), |st| {
                st.column_meta = meta;
            });
        }

        let show_footer = self.show_footer.unwrap_or(self.selectable);
        let footer_h = if show_footer { (theme.control_height_sm + 8.0).max(28.0) } else { 0.0 };
        let sync = virtual_body::get_or_init_sync(&store, &scope, &format!("{}/scroll-sync", shared.key));
        let center_w = (shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0);
        sync.begin_frame(center_w);
        let (header_stack, _header_metrics) = if self.show_header {
            header::build_header_stack(cx, &shared, &state, &palette, &sync, dl)
        } else {
            (el(), header::HeaderMetrics::default())
        };
        let header_stack = self.parts.apply_part(DataGridPart::Header, header_stack, theme);

        let body_el = virtual_body::build_virtual_body(
            cx,
            &shared,
            &state,
            &palette,
            header_stack,
            &sync,
            dl,
        );
        let footer_el = show_footer.then(|| {
            let footer = clipboard::build_grid_footer(
                cx,
                &shared,
                &state,
                &palette,
                footer_h,
                self.copy_enabled,
                self.copy_label.as_deref(),
                self.reset_widths_label.as_deref(),
                dl,
            );
            self.parts.apply_part(DataGridPart::Footer, footer, theme)
        });
        let toolbar_el = if !self.toolbar.is_empty() {
            let items = std::mem::take(&mut self.toolbar);
            Some(toolbar::build_toolbar(
                cx, &shared, &state, &palette, items, self.toolbar_alignment, dl,
            ))
        } else {
            None
        };
        let row_group_panel_el = row_group_panel::build_row_group_panel(cx, &shared, &palette, dl);
        let chart_panel_el = state
            .active_chart
            .as_ref()
            .map(|c| range_chart::build_chart_panel(cx, &shared, &state, c, &palette, dl));
        let pagination_el = (shared.pagination && !self.suppress_pagination_panel)
            .then(|| {
                let bar = pagination::build_pagination_bar(cx, &shared, &palette, dl);
                self.parts.apply_part(DataGridPart::Pagination, bar, theme)
            });
        let find_bar_el = if state.find_bar_open {
            let bar = find::build_find_bar(cx, &shared, &state, &palette, dl);
            Some(self.parts.apply_part(DataGridPart::FindBar, bar, theme))
        } else {
            None
        };

        let mut frame = col()
            .key(grid_focus_key(&grid_key))
            .fill(palette.surface_bg)
            .radius(theme.border_radius)
            .clip_rounded(theme.border_radius)
            .role("grid")
            .row_count(shared.display.len())
            .column_count(shared.columns.len())
            .focusable(self.selectable || self.copy_enabled)
            .keyboard_focus_only()
            .on_key_handler(virtual_body::build_grid_key_handler(Rc::clone(&shared), self.copy_enabled));

        if self.bordered {
            frame = frame.border(1.0, palette.border_color);
        }
        frame = frame.grow(1.0).min_w(0.0);
        if let Some(toolbar) = toolbar_el {
            frame = frame.child(toolbar);
        }
        if let Some(rg_panel) = row_group_panel_el {
            frame = frame.child(rg_panel);
        }
        if let Some(find_bar) = find_bar_el {
            frame = frame.child(find_bar);
        }
        frame = frame.child(body_el);
        if let Some(chart_panel) = chart_panel_el {
            frame = frame.child(chart_panel);
        }
        if let Some(pagination_bar) = pagination_el {
            frame = frame.child(pagination_bar);
        }
        if let Some(footer) = footer_el {
            frame = frame.child(footer);
        }
        frame = self.parts.apply_part(DataGridPart::Root, frame, theme);

        let mut composed = row()
            .key(format!("{grid_key}-body-row"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(frame.grow(1.0).min_h(0.0));
        if state.column_panel_open {
            let panel = tool_panel_menu::build_column_panel(cx, &shared, &state, dl);
            let panel = self.parts.apply_part(DataGridPart::ColumnPanel, panel, theme);
            composed = composed.child(panel);
        }
        if shared.show_side_bar {
            composed = composed.child(range_chart::build_side_bar_strip(cx, &shared, &state, &palette, dl));
        }
        if self.builtin_context_menu {
            composed = tool_panel_menu::attach_grid_context_menu(
                cx,
                &shared,
                &state,
                composed,
                &grid_focus_key(&grid_key),
            );
        }

        let mut outer = col().key(grid_key.clone());
        outer = match self.width {
            Some(w) => outer.w(w),
            None => outer.w_full(),
        };
        if self.fill_height {
            outer = outer.grow(1.0).min_h(0.0);
        } else {
            outer = outer.h(self.height.unwrap_or(400.0));
        }

        let mut shell = col()
            .key(format!("{grid_key}-shell"))
            .w_full()
            .min_w(0.0)
            .min_h(0.0);
        if self.fill_height {
            shell = shell.grow(1.0);
        }
        let root = shell.child(
            outer
                .child(composed)
                .child(
                    el().key(format!("{grid_key}-overlay-host"))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .overlay_target(overlay_target),
                ),
        );
        if state.note_open.is_some() {
            notes::push_note_popup(cx, &shared, &state, dl);
        }
        rich_select::push_popup_if_editing(cx, &shared, &state, dl);
        row_edit::push_large_text_popup_if_editing(cx, &shared, &state, dl);
        root
    }
}

pub(in crate::data_grid) use state::update_grid_state;
pub use state::snapshot_column_state;

#[cfg(test)]
#[cfg(test)]
mod tests;
