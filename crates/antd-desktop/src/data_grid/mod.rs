//! High-density virtualized desktop data grid ([`VirtualDataGrid`]) supporting 100,000+ rows,
//! 3-pane zero-sticky pinned columns, column resizing/DnD, dual-axis `OverlayScrollBar`,
//! column virtualization, JSON state snapshots, sorting/filtering, grouping/pivot/tree/detail,
//! formulas, inline editing, clipboard/undo-redo, and localized desktop copy.

#[macro_use] mod macros;
mod builder;
pub mod handle;
mod layout_sync;
pub mod state;
pub mod state_snapshot;
pub mod model;
pub mod query;
pub mod interact;
pub mod formula;
pub mod export;
pub mod view;

pub use interact::{
    batch, clipboard, column_dnd, editing, fill_series, keyboard, notes, range_selection, ranges,
    rich_select, row_edit, selection, undo_redo,
};
pub use model::{column, infinite, pivot, row_heights, row_model, rows, transaction, value};
pub use query::{filter_builder, find, floating_filter};
pub use query::filter_builder::{FilterBuilderNode, FilterBuilderOp};
pub use view::{
    cell_render, charts, column_actions, group_headers, header, header_resize, pagination,
    range_chart, row_group_panel, status_bar, tool_panel_menu, toolbar, virtual_body, visual_cells,
};
pub use clipboard::{copy_selection_to_host, is_copy_shortcut, serialize_selection_tsv};
pub use find::{
    GridFindMatch, GridFindOptions, GridFindState, find_active_match, find_clear_active,
    find_go_to, find_next, find_previous, find_refresh, find_set_options, find_set_search_value,
    find_state, find_total_matches,
};
pub use handle::{
    GridColumnGroupInfo, GridColumnInfo, GridColumnSchema, GridDetailGridInfo, GridHandle,
    GridRowNode, GridSchema, dispatch_row_drop_to_zone,
};
pub use column::{
    GridAutoGroupColumnDef, GridAutoSizeStrategy, GridCellEditorKind, GridCellRender,
    GridCellStyle, GridCellStyleFn, GridCellValidator, GridColumn, GridColumnEditorSelector,
    GridColumnGroup, GridColumnGroupShow, GridColumnState, GridColumnStateEntry,
    GridDateEditorSpec, GridDefaultColGroupDef, GridEditorOption, GridFilterFn, GridFilterOption,
    GridHeaderValueGetter, GridLargeTextEditorSpec, GridNumberEditorSpec, GridNumericFn,
    GridRowDisabledFn, GridRowStyleFn, GridSorter, GridTextFn, GridVisualCell,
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
pub use model::value::{
    GridAggEditDistributeFn, GridAggEditStrategy, GridBlankFilterPolicy, GridCellDataType,
    GridCellValue, GridClipboardCellHook, GridColSpanFn, GridCustomAggFn, GridCustomSortFn,
    GridDataTypeDef, GridDefaultColDef, GridDetailHeightFn, GridEditableFn,
    GridExternalFilterPassFn, GridExternalFilterPresentFn, GridFilterType, GridFullWidthPredicate,
    GridKeyCreator, GridNullsOrder, GridPostSortFn, GridQuickFilterTextFn, GridRowHeightFn,
    GridRowMasterFn, GridRowPin, GridRowPinFn, GridRowSpanFn, GridValueEquals, GridValueFormatter,
    GridValueGetter, GridValueParser, GridValueSetter, default_parse_value, infer_data_type,
    parse_iso_date,
};
pub use model::row_heights::{
    GridScrollAlign, GridScrollTarget, ensure_column_visible, ensure_row_visible,
    estimate_wrapped_row_height,
};
pub use model::transaction::{
    GridMutableRows, GridTransaction, GridTransactionResult, GridViewportFeed,
    flash_transaction_cells, notify_rows_changed,
};
pub use interact::selection::{
    CheckTriState, GridGroupSelects, GridRowSelection, GridSelectAllScope, GridSelectionSnapshot,
};
pub use row_model::{
    GridAggFunc, GridAggregation, GridDetailRenderFn, GridFilterCondition, GridGroupConfig,
    GridRowKeyFn, GridRows, GridSelectionUpdate, GridTreeParentFn,
};
pub use ranges::{GridCellRange, add_cell_range, cell_ranges, clear_range_selection, set_cell_ranges};
pub use notes::{GridNote, GridNoteChangeFn, get_note, refresh_notes, set_note};
pub use infinite::{
    GridInfiniteEntry, GridInfiniteFetchFn, GridInfiniteFilterModel, GridInfiniteGroup,
    GridInfiniteGroupedFetchFn, GridInfiniteGroupedResponse, GridInfiniteRequest,
    GridInfiniteResponse, GridInfiniteStats, apply_server_side_transaction, infinite_refresh,
    infinite_stats, refresh_server_side, retry_server_side_loads, server_group_keys,
    set_server_group_keys,
};
pub use toolbar::{GridToolbarAlign, GridToolbarBuiltin, GridToolbarButton, GridToolbarItem};
pub use formula::{GridFormula, GridFormulaValue, evaluate_formula, validate_formula};
pub use crate::data_grid::formula::column::GridFormulaColumn;
pub use batch::{
    GridBatchEdit, batch_edits, cancel_batch_edit, commit_batch_edit, is_batch_editing,
    revert_batch_edit, start_batch_edit,
};
pub use formula::dag::{
    A1Coord, FormulaError, evaluate_formula_dag, extract_referenced_ranges, is_formula_text,
};
pub use formula::autocomplete::{FormulaSuggestion, suggest_formula_completions};
pub use query::regex_lite::SafeRegex;
pub use model::tree_model::{GridTreeFilterMode, GridTreeMode, flatten_nested_tree};
pub use model::pivot::{
    GridPivotField, GridPivotResult, GridPivotRow, GridPivotSpec, GridPivotValue, build_pivot,
    is_pivot_mode, set_pivot_columns, set_pivot_mode, set_value_columns,
};
pub use charts::{GridChartKind, GridChartModel, GridChartSeries, render_grid_chart};
pub use visual_cells::{build_sparkline_bars_live, build_sparkline_bars_shader};
pub use crate::data_grid::query::filter_expr::{
    GridFilterLogic, GridMultiFilter, advanced_filter_matches, get_advanced_filter,
    set_advanced_filter, validate_advanced_filter,
};
pub use state::{GridStoreState, data_grid_has_active_projection, snapshot_column_state};
pub use export::pdf_font::{GridPdfExportOptions, GridPdfExportResult, GridPdfFont};
pub use export::xlsx::{GridXlsxExportOptions, GridXlsxSheet, export_xlsx_multi_sheet};
pub use state_snapshot::{GridState, apply_grid_state, snapshot_grid_state};
pub use status_bar::SelectionAgg;

mod types;
pub use types::{
    DataGridPart, GridAlign, GridAsyncFlushedFn, GridBatchLifecycleFn, GridBodyScrollFn,
    GridCellChangeFn, GridCellClickEvent, GridCellClickFn, GridCellEditEvent, GridCellEditEventFn,
    GridCellEditRequest, GridCellEditRequestFn, GridCellSelectionChangeFn, GridChartEvent,
    GridChartEventKind, GridChartEventFn, GridColumnResizeFn, GridColumnVisibleFn,
    GridContextMenuItemsFn, GridCopyFn, GridEditSource, GridExportCsvFn, GridExportXlsxFn,
    GridExportPdfFn, GridFilterChangeFn, GridFindChangeFn, GridFindTextFn, GridGroupOpenedFn,
    GridLoseFocusPolicy, GridMainMenuItemsFn, GridNavDecision, GridNavigateCellFn,
    GridNavigateCellParams, GridNoteTrigger, GridPanelTab, GridPasteError, GridPasteErrorsFn,
    GridPin, GridPinChangeFn, GridPinnedRow, GridPinnedRowChangeFn, GridRowClickEvent,
    GridRowClickFn, GridRowDropZone, GridRowEditEventFn, GridRowReorderFn, GridSelectionChangeFn,
    GridServerFindFn, GridSideBarPanel, GridSortChangeFn, GridSortOrder, GridSortState,
    GridStateUpdatedFn, GridStatusBarItem, GridStoreRefreshedFn, GridSuppressKeyboardFn,
    GridTreeMoveFn, grid_row_element_key, grid_row_key_prefix,
};
pub(crate) use types::{
    GridConfig, GridPalette, GridShared, ResolvedColumn, grid_cell_key,
    grid_cell_pair_key, grid_focus_key, grid_viewport_key,
    is_select_all_shortcut, normalized_cell_range, selected_cell_count,
};
pub(in crate::data_grid) use state::update_grid_state;

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use rune::{El, OverlayTarget, col, el, row};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use row_model::{ProjectedRows, compute_projection_hash, resolve_projection};

/// High-density virtualized desktop data grid component.
pub struct VirtualDataGrid<T: 'static> {
    key: String,
    columns: Vec<GridColumn<T>>,
    default_col_def: Option<GridDefaultColDef<T>>,
    column_types: Option<HashMap<String, GridDefaultColDef<T>>>,
    data_type_definitions: Option<HashMap<String, GridDataTypeDef<T>>>,
    default_col_group_def: Option<GridDefaultColGroupDef>,
    parent_master_grid: Option<(String, String, String)>,
    rows: GridRows<T>,
    row_key: Rc<dyn Fn(&T) -> String>,
    cfg: GridConfig<T>,
    selected_row_ids: Option<Rc<[String]>>,
    sort_state: Option<Option<GridSortState>>,
    sorts: Option<Vec<GridSortState>>,
    column_widths: Option<HashMap<String, f32>>,
    column_order: Option<Vec<String>>,
    hidden_columns: Option<HashSet<String>>,
    draggable_columns: bool,
    row_drag_managed: bool,
    row_drag_multi_row: bool,
    pinned_columns: Option<HashMap<String, GridPin>>,
    filters: Option<HashMap<String, Vec<String>>>,
    multi_filters: Option<HashMap<String, GridMultiFilter>>,
    advanced_filter: Option<String>,
    floating_filter_values: Option<HashMap<String, String>>,
    quick_filter: Option<String>,
    find_search: Option<String>,
    find_options: Option<GridFindOptions>,
    find_bar: bool,
    column_state: Option<GridColumnState>,
    grid_state: Option<GridState>,
    width: Option<f32>,
    height: Option<f32>,
    fill_height: bool,
    row_height: Option<f32>,
    header_height: Option<f32>,
    show_header: bool,
    show_footer: Option<bool>,
    copy_enabled: bool,
    copy_label: Option<String>,
    reset_widths_label: Option<String>,
    rows_version: Option<u64>,
    pinned_top_rows: Vec<GridPinnedRow>,
    pinned_bottom_rows: Vec<GridPinnedRow>,
    tree_mode: Option<GridTreeMode<T>>,
    on_tree_move: Option<GridTreeMoveFn>,
    on_row_reorder: Option<GridRowReorderFn>,
    parts: PartModifiers<DataGridPart>,
    infinite: Option<infinite::GridInfiniteConfig<T>>,
    infinite_initial_count: Option<usize>,
    infinite_datasource_id: u64,
    infinite_grouped: bool,
    toolbar: Vec<toolbar::GridToolbarItem>,
    toolbar_alignment: toolbar::GridToolbarAlign,
    formula_columns: Vec<GridFormulaColumn>,
    undo_redo_limit: usize,
    pagination_page: Option<usize>,
    pagination_page_size: usize,
    suppress_pagination_panel: bool,
}

impl<T: 'static> VirtualDataGrid<T> {
    fn build_stored_value_setter(&self) -> Option<state::StoredValueSetter> {
        let mutable = self.rows.mutable_handle().cloned()?;
        let col_specs: Vec<_> = self.columns.iter().filter_map(|c| {
            c.value_setter.as_ref().map(|s| (c.id.clone(), c.cell_data_type.clone(), c.value_parser.clone(), Rc::clone(s)))
        }).collect();
        Some(state::StoredValueSetter(Rc::new(move |orig_idx, col_id, raw_text| {
            let Some((_, cdt, parser, setter)) = col_specs.iter().find(|(id, ..)| id == col_id) else { return false };
            let parsed = parser.as_ref().map_or_else(|| default_parse_value(cdt, raw_text).ok(), |p| p(raw_text).ok());
            parsed.and_then(|val| mutable.with_row_mut(orig_idx, |item| setter(item, &val))).unwrap_or(false)
        })))
    }

    fn sync_store_state(
        &self, store: &antd_primitives::store::WidgetStore, scope: &str, grid_key: &str, col_sig: u64,
    ) -> GridStoreState {
        let flash_disabled_cols = self.columns.iter().filter(|c| !c.enable_cell_change_flash).map(|c| c.id.clone()).collect();
        let formula_col_ids = self.columns.iter().filter(|c| c.allow_formula).map(|c| c.id.clone()).collect();
        let stored_value_setter = self.build_stored_value_setter();
        let stored_row_reorder = {
            let apply_managed = self.row_drag_managed.then(|| self.rows.mutable_handle().cloned()).flatten()
                .map(|m| Rc::new(move |order: &[usize]| m.reorder_by_indices(order)) as Rc<dyn Fn(&[usize]) -> bool>);
            let cb = self.on_row_reorder.clone();
            (apply_managed.is_some() || cb.is_some()).then_some(state::StoredRowReorder { apply_managed, cb })
        };
        store.update_silent(scope, grid_key, || GridStoreState::new(self.cfg.selection_mode), |st| {
            st.row_selection.set_mode(self.cfg.selection_mode);
            st.batch_on_change = self.cfg.callbacks.on_cell_change.clone().map(state::StoredCellChange::new);
            st.stored_value_setter = stored_value_setter;
            st.enable_cell_formulas = self.cfg.enable_cell_formulas;
            st.formula_col_ids = formula_col_ids;
            st.stored_row_reorder = stored_row_reorder;
            st.undo_redo_enabled = self.cfg.undo_redo_enabled;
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
            if st.column_sig != col_sig { st.column_sig = col_sig; st.column_order = None; }
            state::sync_column_props(st, &self.column_order, &self.hidden_columns, &self.column_widths, &self.column_state, &self.pinned_columns);
            if let Some(gs) = &self.grid_state && st.last_prop_grid_state.as_ref() != Some(gs) {
                st.last_prop_grid_state = Some(gs.clone());
                state_snapshot::apply_grid_state_to_store(st, gs);
            }
            if let Some(sorts) = &self.sorts {
                if st.sorts != *sorts { st.sorts = sorts.clone(); st.cached_projection = None; }
            } else if let Some(sort_opt) = &self.sort_state {
                let next_sorts: Vec<GridSortState> = sort_opt.iter().cloned().collect();
                if st.sorts != next_sorts { st.sorts = next_sorts; st.cached_projection = None; }
            }
            let inv = state::sync_opt_prop(&mut st.last_prop_filters, &mut st.filters, &self.filters)
                | state::sync_opt_prop(&mut st.last_prop_floating, &mut st.floating_filters, &self.floating_filter_values)
                | state::sync_opt_prop(&mut st.last_prop_multi_filters, &mut st.multi_filters, &self.multi_filters)
                | state::sync_opt_prop(&mut st.last_prop_advanced_filter, &mut st.advanced_filter, &self.advanced_filter)
                | state::sync_opt_prop(&mut st.last_prop_quick, &mut st.quick_filter, &self.quick_filter);
            if inv { st.cached_projection = None; }
            if state::sync_opt_prop(&mut st.last_prop_find_search, &mut st.find_search, &self.find_search) { st.invalidate_find(); }
            if let Some(opts) = self.find_options {
                let prop = Some(opts);
                if st.last_prop_find_options.as_ref() != Some(&prop) {
                    st.last_prop_find_options = Some(prop);
                    if st.find_options != opts { st.find_options = opts; st.invalidate_find(); }
                }
            }
            if self.find_bar && !st.find_bar_seen { st.find_bar_seen = true; st.find_bar_open = true; }
            if let Some(selected_ids) = &self.selected_row_ids {
                let same = st.last_prop_selected_ids.as_ref().is_some_and(|p| Rc::ptr_eq(p, selected_ids) || p.as_ref() == selected_ids.as_ref());
                if !same { st.last_prop_selected_ids = Some(Rc::clone(selected_ids)); st.row_selection.sync_controlled_ids(selected_ids); }
            }
        })
    }

    /// Builds the virtual data grid subtree against `cx`.
    pub fn build(mut self, cx: &UiCtx) -> El {
        self.apply_formula_columns();
        column::apply_column_composition(
            &mut self.columns,
            self.default_col_def.as_ref(),
            self.column_types.as_ref(),
            self.data_type_definitions.as_ref(),
            &self.rows,
        );
        if let Some(ref gdef) = self.default_col_group_def {
            column::apply_default_col_group_def(&mut self.cfg.column_groups, gdef);
        }
        let has_auto_height_cols = self.columns.iter().any(|c| c.auto_height);
        let theme = cx.theme();
        let desktop_locale = cx.locale_ext::<crate::locale::DesktopLocale>();
        let dl = &desktop_locale.data_grid;
        let palette = GridPalette::from_theme(theme);
        let header_h = self.header_height.unwrap_or_else(|| theme.control_height.max(30.0));
        let row_h = self.row_height.unwrap_or(28.0);
        let cell_pad_x = theme.padding_sm.max(6.0);
        let (scope, store, grid_key) = (cx.scope().to_owned(), cx.store().clone(), self.key.clone());
        if let Some(mutable) = self.rows.mutable_handle() {
            mutable.set_async_wait_ms(self.cfg.async_transaction_wait_ms);
            if mutable.has_pending_async() {
                let rk = Rc::clone(&self.row_key);
                let now_ms = transaction::monotonic_now_ms();
                if let Some(_res) = mutable.flush_async_if_due(now_ms, &*rk) {
                    store.update_in_place_silent(&scope, &grid_key, || GridStoreState::new(self.cfg.selection_mode), |st| {
                        st.cached_projection = None;
                        st.agg_cache = None;
                        st.invalidate_find();
                    });
                }
            }
        }
        for zone in &self.cfg.row_drop_zones {
            handle::register_drop_zone_in_store(&store, &grid_key, zone.clone());
        }
        if let Some((ps, pk, mid)) = self.parent_master_grid.clone().or_else(|| handle::current_active_detail_parent(&store)) {
            handle::register_detail_grid(&store, &ps, &pk, &mid, &scope, &grid_key);
        }
        let mut group_row_height = self.cfg.group_config.group_row_height.unwrap_or((row_h + 4.0).max(30.0));
        let col_sig = column_dnd::column_ids_signature(&self.columns);

        let state = self.sync_store_state(&store, &scope, &grid_key, col_sig);
        if let Some(top_ovr) = &state.pinned_top_rows_override {
            self.pinned_top_rows = top_ovr.clone();
        }
        if let Some(bot_ovr) = &state.pinned_bottom_rows_override {
            self.pinned_bottom_rows = bot_ovr.clone();
        }
        state.copy_flash.borrow_mut().begin_build();
        let is_infinite = self.prepare_infinite(&store, &scope, &grid_key, &state);
        if is_infinite && self.infinite_grouped { group_row_height = row_h; }
        let effective_group_columns = row_group_panel::effective_group_columns(&self.cfg.group_config.columns, &state);
        let live_pivot_active = state.pivot_mode && !is_infinite && (!state.pivot_columns.is_empty() || !effective_group_columns.is_empty());
        let effective_aggregations = row_group_panel::effective_aggregations(&self.cfg.group_config.aggregations, &self.columns, &state);

        let data_identity_hash = self.rows.identity_hash(self.rows_version);
        let rows_hash = layout_sync::mix_projection_config_hash(
            data_identity_hash, col_sig, self.cfg.default_expanded_depth, self.cfg.detail_height,
            self.cfg.tree_parent.is_some() || self.tree_mode.is_some(), self.cfg.detail_render.is_some(),
            &self.cfg.group_config, &effective_group_columns, &effective_aggregations,
            self.cfg.grand_total_row, &state.server_group_keys,
        );
        let external_filter_active = self.cfg.is_external_filter_present.as_ref().is_some_and(|f| f());
        let mut proj_hash = compute_projection_hash(
            rows_hash, &state.sorts, &state.filters, &state.floating_filters, &state.multi_filters,
            &state.advanced_filter, &state.quick_filter, &self.cfg.group_config.columns,
            &state.expanded_groups, &state.expanded_tree, &state.collapsed_tree, &state.expanded_detail,
            external_filter_active,
        );
        if !state.pinned_data_rows.is_empty() || self.cfg.is_row_pinned.is_some() || self.cfg.is_full_width_row.is_some() || live_pivot_active {
            let mut h = DefaultHasher::new();
            proj_hash.hash(&mut h);
            self.cfg.is_full_width_row.is_some().hash(&mut h);
            self.cfg.is_row_pinned.is_some().hash(&mut h);
            live_pivot_active.hash(&mut h);
            let mut pk: Vec<(&String, &GridRowPin)> = state.pinned_data_rows.iter().collect();
            pk.sort_by_key(|(k, _)| *k);
            pk.hash(&mut h);
            proj_hash = h.finish();
        }

        let mut group_hidden = group_headers::hidden_by_column_groups(&self.cfg.column_groups, &self.columns, &state);
        if matches!(self.cfg.group_config.display_type, row_group_panel::GridGroupDisplayType::SingleColumn | row_group_panel::GridGroupDisplayType::MultipleColumns) {
            for gid in &effective_group_columns { group_hidden.insert(gid.clone()); }
        }
        if !effective_group_columns.is_empty()
            && self.cfg.group_config.display_type == row_group_panel::GridGroupDisplayType::AlignedColumns
            && let Some(ref agd) = self.cfg.auto_group_column_def
            && let Some(first) = self.columns.first_mut()
        {
            if let Some(ref name) = agd.header_name { first.title = antd_primitives::primitives::Slot::from(name.clone()); }
            if let Some(w) = agd.width && w.is_finite() && w > 0.0 { first.width = w; }
            if let Some(mw) = agd.min_width && mw.is_finite() && mw > 0.0 { first.min_width = mw; }
            if let Some(pin) = agd.pinned { first.fixed = pin; }
        }
        let (mut resolved_cols, left_count, center_count, right_count) =
            column_dnd::resolve_columns_with_hidden(&self.columns, &state, &group_hidden);
        let sys_w = header::system_col_width(self.cfg.show_row_numbers, self.cfg.show_checkbox_col, self.cfg.draggable_rows);
        let est_vp_w = self.width.unwrap_or(if state.col_window.viewport_w > 1.0 { state.col_window.viewport_w } else { 900.0 });
        column::resolve_flex_widths(&mut resolved_cols, &state, (est_vp_w - sys_w).max(120.0));
        match self.cfg.auto_size_strategy {
            column::GridAutoSizeStrategy::None => {}
            column::GridAutoSizeStrategy::FitGridWidth => {
                let target = (est_vp_w - sys_w).max(120.0);
                let sum: f32 = resolved_cols.iter().map(|c| c.width).sum();
                if sum > 1.0 && (sum - target).abs() > 1.0 {
                    let scale = target / sum;
                    for c in &mut resolved_cols {
                        if !state.column_widths.contains_key(&c.def.id) {
                            c.width = (c.width * scale).clamp(c.def.min_width, c.def.max_width);
                        }
                    }
                }
            }
            column::GridAutoSizeStrategy::FitProvidedWidth(w) => {
                let target = (w - sys_w).max(120.0);
                let sum: f32 = resolved_cols.iter().map(|c| c.width).sum();
                if sum > 1.0 {
                    let scale = target / sum;
                    for c in &mut resolved_cols {
                        if !state.column_widths.contains_key(&c.def.id) {
                            c.width = (c.width * scale).clamp(c.def.min_width, c.def.max_width);
                        }
                    }
                }
            }
            column::GridAutoSizeStrategy::FitCellContents { skip_header, continuous } => {
                for c in &mut resolved_cols {
                    if continuous || !state.column_widths.contains_key(&c.def.id) {
                        c.width = header_resize::compute_auto_fit_width_ex(&c.def, &self.rows, theme.font_size, cell_pad_x, skip_header);
                    }
                }
            }
        }
        let total_width = (sys_w + resolved_cols.iter().map(|c| c.width).sum::<f32>()).max(120.0);
        let left_pinned_width = sys_w + resolved_cols[..left_count].iter().map(|c| c.width).sum::<f32>();
        let right_pinned_width = resolved_cols[left_count + center_count..].iter().map(|c| c.width).sum();

        let col_dnd = (self.draggable_columns && resolved_cols.len() > 1).then(|| {
            let all_col_ids = self.columns.iter().map(|c| c.id.clone()).collect();
            column_dnd::open_grid_column_dnd(
                cx, &grid_key, &store, &scope, self.cfg.selection_mode, &resolved_cols,
                all_col_ids, self.column_order.is_some(), self.cfg.callbacks.on_column_reorder.clone(),
            )
        });
        let overlay_target = OverlayTarget::owned(cx.scoped_key(&format!("{grid_key}-cell-overlays")));
        if self.cfg.tree_parent.is_none() && let Some(ref mode) = self.tree_mode {
            self.cfg.tree_parent = Some(model::tree_model::resolve_tree_mode(&self.rows, &self.row_key, mode));
        }
        let row_dnd = (self.cfg.draggable_rows && effective_group_columns.is_empty() && (self.cfg.tree_parent.is_none() || self.on_tree_move.is_some()))
            .then(|| column_dnd::open_row_dnd(
                cx, &grid_key, &store, &scope, self.cfg.selection_mode, &self.rows, &self.row_key,
                &self.cfg.tree_parent, self.row_drag_managed, self.row_drag_multi_row,
                self.on_row_reorder.clone(), self.on_tree_move.clone(),
            ));

        let pinned_bottom_h = self.pinned_bottom_rows.len() as f32 * row_h;
        let search_cache_key = if is_infinite { 0 } else { data_identity_hash ^ crate::data_grid::query::search_cache::column_layout_key(&resolved_cols).rotate_left(23) };
        let sel_mode = self.cfg.selection_mode;
        let mut shared_val = GridShared {
            cfg: self.cfg,
            key: grid_key.clone(), scope: scope.clone(), store: store.clone(), host: Rc::clone(cx.host()),
            overlay_target: overlay_target.clone(), rows: self.rows, data_identity_hash,
            display: ProjectedRows::identity(proj_hash, 0), projection_hash: proj_hash, row_key: self.row_key,
            columns: resolved_cols, all_columns: self.columns, left_count, center_count, right_count,
            left_pinned_width, right_pinned_width, resolved_total_width: total_width, col_dnd,
            row_height: row_h, header_height: header_h, font_size: theme.font_size, font_size_sm: theme.font_size_sm,
            cell_pad_x, allow_h: total_width > est_vp_w.max(1.0) + 1.0, sys_w, has_render_cols: false,
            row_render_snap: RefCell::new(None), center_lead_w: 0.0, center_trail_w: 0.0,
            center_visible_start: 0, center_visible_end: center_count,
            col_window_anchor_x: state.col_window.anchor_x, pinned_active_column: state.col_window.pinned_col.clone(),
            pinned_top_rows: self.pinned_top_rows, pinned_bottom_rows: self.pinned_bottom_rows, pinned_bottom_h,
            group_row_height, has_auto_height_cols, pinned_top_data_orig: Vec::new(), pinned_bottom_data_orig: Vec::new(),
            invalid_number_msg: dl.invalid_number_message.clone(), invalid_date_msg: dl.invalid_date_message.clone(),
            number_range_msg: dl.number_range_message.clone(), cell_changes: state.cell_changes.clone(),
            copy_flash: state.copy_flash.clone(), batch_edits: state.batch_edits.clone(),
            search_cache: state.search_cache.clone(), search_cache_key, is_infinite,
            infinite_cache: state.infinite_cache.clone(), find: None, notes: state.notes.clone(),
            formula_eval: None, effective_group_columns, effective_aggregations,
            pagination_page_offset: 0, pagination_data_offset: 0, pagination_total_nodes: 0, pagination_current_page: 0, pagination_total_pages: 1,
            pagination_page_size: state.pagination_page_size.unwrap_or(self.pagination_page_size).max(1),
            parts: self.parts, row_dnd,
        };

        let win = layout_sync::compute_center_window(&shared_val, &state, est_vp_w);
        shared_val.center_lead_w = win.lead_w;
        shared_val.center_trail_w = win.trail_w;
        shared_val.center_visible_start = win.vis_start;
        shared_val.center_visible_end = win.vis_end;
        shared_val.has_render_cols = shared_val.left_columns().iter()
            .chain(shared_val.visible_center_columns().iter())
            .chain(shared_val.right_columns().iter()).any(|c| c.def.render.is_some());

        let proj = if is_infinite {
            if let Some(cached) = &state.cached_projection && cached.hash == proj_hash { cached.clone() } else {
                let projected = ProjectedRows::identity(proj_hash, shared_val.rows.len());
                let cached = projected.clone();
                shared_val.update_silent(|st| st.cached_projection = Some(cached));
                projected
            }
        } else {
            resolve_projection(&store, &scope, &grid_key, proj_hash, &shared_val.rows, &state, &shared_val)
        };
        layout_sync::collect_pinned_data_rows(&mut shared_val, &state);
        let pivot_source_proj = proj.clone();
        let final_proj = layout_sync::attach_totals_and_paginate(&mut shared_val, proj, &state, &dl.grand_total_label, row_h, is_infinite);
        shared_val.projection_hash = final_proj.hash;
        shared_val.display = final_proj;
        shared_val.formula_eval = layout_sync::resolve_formula_eval(&shared_val, &state, data_identity_hash, col_sig);
        shared_val.find = find::sync_find(&shared_val, &state);
        let shared = Rc::new(shared_val);

        let (disp_lk, rows_lk, key_lk) = (shared.display.clone(), shared.rows.clone(), Rc::clone(&shared.row_key));
        let row_id_lookup = state::StoredRowIdLookup(Rc::new(move |target_id| {
            (0..disp_lk.len()).find(|&i| disp_lk.data_orig_index(i).and_then(|o| rows_lk.key_at(o, |r| key_lk(r))).as_deref() == Some(target_id))
        }));
        let meta = layout_sync::build_column_meta(&shared, &state);
        let display_len = shared.display.len();
        let meta_changed = *state.column_meta != meta || state.last_display_len != display_len || (state.last_row_height - row_h).abs() > 0.01;
        let runtime_bridge = {
            let sh_cnt = Rc::clone(&shared);
            let sh_row = Rc::clone(&shared);
            let sh_by_id = Rc::clone(&shared);
            let sh_val = Rc::clone(&shared);
            let sh_cols = Rc::clone(&shared);
            let sh_grps = Rc::clone(&shared);
            let sh_sel = Rc::clone(&shared);
            let sh_auto = Rc::clone(&shared);
            let sh_fit = Rc::clone(&shared);
            let sh_ed = Rc::clone(&shared);
            let sh_stop = Rc::clone(&shared);
            let build_node = move |sh: &GridShared<T>, di: usize, st: &GridStoreState| -> Option<handle::GridRowNode> {
                let node = sh.display.node_at(di)?;
                let rh = row_heights::row_height_at(sh, di);
                let row_top = st.row_height_cache.as_ref().map_or(di as f32 * sh.row_height, |(_, lay)| lay.row_top(di));
                match node {
                    row_model::DisplayRowRef::Data { orig_idx, depth, has_children, expanded, .. } => {
                        let id = sh.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
                        let selectable = !sh.is_display_row_disabled(di);
                        let selected = st.row_selection.is_selected(&id);
                        let is_pinned = st.pinned_data_rows.get(&id).copied();
                        Some(handle::GridRowNode {
                            id, orig_index: Some(orig_idx), display_index: di, row_top, row_height: rh,
                            level: depth as usize, is_group: false, is_detail: false, is_pinned,
                            expanded, selected, selectable, group_key: None, child_count: usize::from(has_children),
                        })
                    }
                    row_model::DisplayRowRef::Group(g) => Some(handle::GridRowNode {
                        id: g.group_key.clone(), orig_index: None, display_index: di, row_top, row_height: rh,
                        level: g.depth as usize, is_group: true, is_detail: false, is_pinned: None,
                        expanded: g.expanded, selected: false, selectable: false,
                        group_key: Some(g.group_key.clone()), child_count: g.child_count,
                    }),
                    row_model::DisplayRowRef::Detail { orig_idx, height } => Some(handle::GridRowNode {
                        id: format!("detail-{orig_idx}"), orig_index: Some(orig_idx), display_index: di,
                        row_top, row_height: height, level: 1, is_group: false, is_detail: true, is_pinned: None,
                        expanded: true, selected: false, selectable: false, group_key: None, child_count: 0,
                    }),
                    row_model::DisplayRowRef::GroupFooter(f) => Some(handle::GridRowNode {
                        id: format!("grp-total-{}", f.group_key), orig_index: None, display_index: di,
                        row_top, row_height: rh, level: f.depth as usize, is_group: true, is_detail: false, is_pinned: None,
                        expanded: false, selected: false, selectable: false, group_key: Some(f.group_key.clone()), child_count: 0,
                    }),
                    row_model::DisplayRowRef::GrandTotal(_) => Some(handle::GridRowNode {
                        id: "grand-total".to_owned(), orig_index: None, display_index: di,
                        row_top, row_height: rh, level: 0, is_group: true, is_detail: false, is_pinned: None,
                        expanded: false, selected: false, selectable: false, group_key: None, child_count: 0,
                    }),
                    row_model::DisplayRowRef::FullWidth { orig_idx } => {
                        let id = sh.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
                        Some(handle::GridRowNode {
                            id, orig_index: Some(orig_idx), display_index: di, row_top, row_height: rh,
                            level: 0, is_group: false, is_detail: false, is_pinned: None,
                            expanded: false, selected: false, selectable: false, group_key: None, child_count: 0,
                        })
                    }
                }
            };
            let locked_visible_cols = Rc::new(shared.all_columns.iter().filter(|c| c.lock_visible).map(|c| c.id.clone()).collect::<HashSet<_>>());
            let locked_pinned_cols = Rc::new(shared.all_columns.iter().filter(|c| c.lock_pinned || c.lock_position.is_some()).map(|c| c.id.clone()).collect::<HashSet<_>>());
            let sh_grp = Rc::clone(&shared);
            let collect_group_keys = Rc::new(move || -> Vec<String> {
                match &sh_grp.display.backing {
                    row_model::ProjectedBacking::Identity { .. } | row_model::ProjectedBacking::FlatIndices(_) => Vec::new(),
                    row_model::ProjectedBacking::Nodes(nodes) => {
                        let mut keys = Vec::new();
                        for node in nodes.iter() {
                            match node {
                                row_model::DisplayRowNode::Group(g) => keys.push(g.group_key.clone()),
                                row_model::DisplayRowNode::Data { orig_idx, has_children: true, .. } => {
                                    if let Some(id) = sh_grp.row_key_at(*orig_idx, None) { keys.push(id); }
                                }
                                _ => {}
                            }
                        }
                        keys
                    }
                }
            });
            handle::StoredRuntimeBridge {
                displayed_row_count: Rc::new(move || sh_cnt.display.len()),
                row_node_at: Rc::new(move |di, st| build_node(&sh_row, di, st)),
                row_node_by_id: Rc::new(move |rid, st| {
                    let di = sh_by_id.display_index_of_row_id(rid)?;
                    build_node(&sh_by_id, di, st)
                }),
                cell_value_at: Rc::new(move |di, cid| {
                    let orig = sh_val.display.data_orig_index(di)?;
                    let col = sh_val.all_columns.iter().find(|c| c.id == cid)?;
                    sh_val.rows.with_row(orig, |it| col.extract_display_text(it, orig))
                }),
                columns_info: Rc::new(move |st| {
                    sh_cols.all_columns.iter().map(|c| {
                        let sidx = st.sorts.iter().position(|s| s.column_id == c.id);
                        let pinned = st.pins.get(&c.id).copied().unwrap_or(c.fixed);
                        handle::GridColumnInfo {
                            id: c.id.clone(),
                            title: c.resolved_header_text(),
                            width: st.column_widths.get(&c.id).copied().unwrap_or(c.width),
                            visible: !st.hidden_columns.contains(&c.id),
                            pinned,
                            sort: sidx.map(|i| st.sorts[i].order),
                            sort_index: sidx,
                            locked_visible: c.lock_visible,
                            locked_pinned: c.lock_pinned || c.lock_position.is_some(),
                            lock_position: c.lock_position,
                            data_type: c.cell_data_type.clone(),
                            filterable: c.filterable,
                            editable: c.is_editable(),
                            row_group: sh_cols.effective_group_columns.contains(&c.id),
                            pivot: st.pivot_columns.contains(&c.id),
                            agg_func: st.column_agg_funcs.get(&c.id).cloned().or_else(|| c.agg_func.clone()),
                        }
                    }).collect()
                }),
                column_groups_info: Rc::new(move |st| {
                    let mut out = Vec::new();
                    fn walk(gs: &[GridColumnGroup], st: &GridStoreState, out: &mut Vec<handle::GridColumnGroupInfo>) {
                        for g in gs {
                            let mut children = Vec::new();
                            g.collect_leaf_ids(&mut children);
                            let visible_children = children.iter().filter(|id| !st.hidden_columns.contains(*id)).cloned().collect();
                            out.push(handle::GridColumnGroupInfo {
                                group_id: g.id.clone(),
                                title: g.title.search_text().unwrap_or(&g.id).to_owned(),
                                expanded: group_headers::group_is_open(g, st),
                                children,
                                visible_children,
                            });
                            walk(&g.children, st, out);
                        }
                    }
                    walk(&sh_grps.column_groups, st, &mut out);
                    out
                }),
                all_selectable_row_ids: Rc::new(move |scope, _st| sh_sel.selectable_candidate_ids(scope)),
                auto_size_cols: Rc::new(move |col_ids, skip_header| {
                    let mut res = Vec::new();
                    for cid in col_ids {
                        if let Some(c) = sh_auto.columns.iter().find(|c| &c.def.id == cid) {
                            let w = header_resize::compute_auto_fit_width_ex(&c.def, &sh_auto.rows, sh_auto.font_size, sh_auto.cell_pad_x, skip_header);
                            res.push((cid.clone(), w));
                        }
                    }
                    res
                }),
                size_to_fit: Rc::new(move |vp_w| {
                    let avail = (vp_w - sh_fit.sys_w).max(120.0);
                    let sum: f32 = sh_fit.columns.iter().map(|c| c.width).sum();
                    if sum <= 1.0 { return Vec::new(); }
                    let scale = avail / sum;
                    sh_fit.columns.iter().map(|c| (c.def.id.clone(), (c.width * scale).clamp(c.def.min_width, c.def.max_width))).collect()
                }),
                start_edit: Rc::new(move |di, cid, init_ovr, sa, tx| {
                    let Some(vc) = sh_ed.columns.iter().position(|c| c.def.id == cid) else { return false };
                    editing::start_edit_cell(&sh_ed, di, vc, init_ovr, sa, tx);
                    true
                }),
                stop_edit: Rc::new(move |cancel, sa, tx| editing::stop_edit_any(&sh_stop, cancel, sa, tx)),
                fire_store_refreshed: shared.callbacks.on_store_refreshed.clone(),
                fire_state_updated: shared.callbacks.on_state_updated.clone(),
                fire_chart_event: shared.callbacks.on_chart_event.clone(),
                fire_batch_started: shared.callbacks.on_batch_editing_started.clone(),
                fire_batch_stopped: shared.callbacks.on_batch_editing_stopped.clone(),
                fire_column_visible: shared.callbacks.on_column_visible.clone(),
                fire_column_group_opened: shared.callbacks.on_column_group_opened.clone(),
                fire_row_group_opened: shared.callbacks.on_row_group_opened.clone(),
                fire_pinned_rows_changed: shared.callbacks.on_pinned_rows_changed.clone(),
                fire_find_changed: shared.callbacks.on_find_changed.clone(),
                fire_async_flushed: shared.callbacks.on_async_transactions_flushed.clone(),
                locked_visible_cols,
                locked_pinned_cols,
                side_bar_default_visible: shared.show_side_bar,
                collect_group_keys,
            }
        };
        store.update_in_place_silent(&scope, &grid_key, || GridStoreState::new(sel_mode), |st| {
            st.row_id_lookup = Some(row_id_lookup);
            st.runtime_bridge = Some(runtime_bridge);
            if meta_changed { st.column_meta = Rc::new(meta); st.last_display_len = display_len; st.last_row_height = row_h; }
        });

        let show_footer = self.show_footer.unwrap_or(shared.selectable);
        let footer_h = if show_footer { (theme.control_height_sm + 8.0).max(28.0) } else { 0.0 };
        let sync = virtual_body::get_or_init_sync(&store, &scope, &format!("{}/scroll-sync", shared.key));
        sync.begin_frame((shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0));
        let header_stack = if self.show_header && !live_pivot_active {
            let (stack, _) = header::build_header_stack(cx, &shared, &state, &palette, &sync, dl);
            shared.parts.apply_part(DataGridPart::Header, stack, theme)
        } else { el() };
        let body_el = if live_pivot_active {
            pivot::build_live_pivot_view(cx, &shared, &state, &pivot_source_proj, dl)
        } else {
            virtual_body::build_virtual_body(cx, &shared, &state, &palette, header_stack, &sync, dl)
        };
        let footer_el = show_footer.then(|| {
            let f = clipboard::build_grid_footer(cx, &shared, &state, &palette, footer_h, self.copy_enabled, self.copy_label.as_deref(), self.reset_widths_label.as_deref(), dl);
            shared.parts.apply_part(DataGridPart::Footer, f, theme)
        });
        let toolbar_el = (!self.toolbar.is_empty()).then(|| toolbar::build_toolbar(cx, &shared, &state, &palette, std::mem::take(&mut self.toolbar), self.toolbar_alignment, dl));
        let row_group_panel_el = row_group_panel::build_row_group_panel(cx, &shared, &palette, dl);
        let chart_panel_el = state.active_chart.as_ref().map(|c| range_chart::build_chart_panel(cx, &shared, &state, c, &palette, dl));
        let pagination_el = (shared.pagination && !self.suppress_pagination_panel).then(|| shared.parts.apply_part(DataGridPart::Pagination, pagination::build_pagination_bar(cx, &shared, &palette, dl), theme));
        let find_bar_el = state.find_bar_open.then(|| shared.parts.apply_part(DataGridPart::FindBar, find::build_find_bar(cx, &shared, &state, &palette, dl), theme));

        let inner_r = if shared.bordered { (theme.border_radius - 1.0).max(0.0) } else { theme.border_radius };
        let mut frame = col().key(grid_focus_key(&grid_key)).fill(palette.surface_bg).radius(theme.border_radius)
            .role("grid").row_count(shared.display.len()).column_count(shared.columns.len())
            .focusable(shared.selectable || self.copy_enabled).keyboard_focus_only()
            .on_key_handler(virtual_body::build_grid_key_handler(Rc::clone(&shared), self.copy_enabled))
            .grow(1.0).min_w(0.0);
        if shared.bordered { frame = frame.border(1.0, palette.border_color); }
        let mut bands = Vec::with_capacity(7);
        for b in [toolbar_el, row_group_panel_el, find_bar_el].into_iter().flatten() { bands.push(b); }
        bands.push(body_el);
        for b in [chart_panel_el, pagination_el, footer_el].into_iter().flatten() { bands.push(b); }
        let last_band = bands.len().saturating_sub(1);
        for (bi, mut b) in bands.into_iter().enumerate() {
            if inner_r > 0.0 && (bi == 0 || bi == last_band) {
                let (top, bot) = (if bi == 0 { inner_r } else { 0.0 }, if bi == last_band { inner_r } else { 0.0 });
                b = b.corners([top, top, bot, bot]);
            }
            frame = frame.child(b);
        }
        frame = shared.parts.apply_part(DataGridPart::Root, frame, theme);

        let mut composed = row().key(format!("{grid_key}-body-row")).w_full().grow(1.0).min_h(0.0).child(frame.grow(1.0).min_h(0.0));
        if state.column_panel_open {
            composed = composed.child(shared.parts.apply_part(DataGridPart::ColumnPanel, tool_panel_menu::build_column_panel(cx, &shared, &state, dl), theme));
        }
        let show_side_bar = state.side_bar_visible_override.unwrap_or(shared.show_side_bar);
        if show_side_bar { composed = composed.child(range_chart::build_side_bar_strip(cx, &shared, &state, &palette, dl)); }
        if shared.builtin_context_menu { composed = tool_panel_menu::attach_grid_context_menu(cx, &shared, &state, composed, &grid_focus_key(&grid_key)); }

        let outer = match self.width { Some(w) => col().key(grid_key.clone()).w(w), None => col().key(grid_key.clone()).w_full() };
        let outer = if self.fill_height { outer.grow(1.0).min_h(0.0) } else { outer.h(self.height.unwrap_or(400.0)) };
        let mut shell = col().key(format!("{grid_key}-shell")).w_full().min_w(0.0).min_h(0.0);
        if self.fill_height { shell = shell.grow(1.0); }
        let root = shell.child(
            outer.child(composed).child(el().key(format!("{grid_key}-overlay-host")).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).overlay_target(overlay_target)),
        );
        if state.note_open.is_some() { notes::push_note_popup(cx, &shared, &state, dl); }
        rich_select::push_popup_if_editing(cx, &shared, &state, dl);
        row_edit::push_large_text_popup_if_editing(cx, &shared, &state, dl);
        editing::push_formula_autocomplete_if_editing(cx, &shared, &state);
        root
    }
}

#[cfg(test)]
mod unit_tests;
