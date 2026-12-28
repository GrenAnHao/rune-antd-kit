//! Grid persistent store state (`GridStoreState`), selection/edit state, flash trackers, and update helpers.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use rune::TextEdit;
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;
use crate::data_grid::formula::dag::A1Coord;
use crate::data_grid::interact::batch::GridBatchEdit;
use crate::data_grid::interact::notes::{NoteEditorState, NotesMap};
use crate::data_grid::interact::row_edit::ActiveRowEdit;
use crate::data_grid::interact::selection::GridRowSelection;
use crate::data_grid::interact::undo_redo::GridUndoAction;
use crate::data_grid::model::column::{ColumnWindow, GridColumnState, GridColumnStateEntry, GridFilterOption};
use crate::data_grid::model::infinite::InfiniteCache;
use crate::data_grid::model::pivot::CachedLivePivot;
use crate::data_grid::model::row_group::GroupRowCache;
use crate::data_grid::model::row_heights::RowHeightLayout;
use crate::data_grid::model::row_model::{GridAggFunc, GridAggregation, ProjectedRows};
use crate::data_grid::model::value::GridRowPin;
use crate::data_grid::query::filter_expr::GridMultiFilter;
use crate::data_grid::query::find::{FindCache, GridFindOptions};
use crate::data_grid::query::search_cache::SearchTextCache;
use crate::data_grid::view::range_chart::GridActiveChart;
use crate::data_grid::view::status_bar::SelectionAgg;
use super::types::{CellRange, FormulaEvalMap, GridCellChangeFn, GridRowReorderFn};
use super::{GridPanelTab, GridPin, GridSortState};

macro_rules! debug_wrapper {
    ($name:ident, $($field:tt)+) => {
        #[derive(Clone)] pub(crate) struct $name { $($field)+ }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(concat!(stringify!($name), "(..)")) }
        }
    };
}
debug_wrapper!(StoredCellChange, pub(crate) cb: GridCellChangeFn,);
impl StoredCellChange { pub(crate) fn new(cb: GridCellChangeFn) -> Self { Self { cb } } }
type ApplyManagedReorderFn = Rc<dyn Fn(&[usize]) -> bool>;
type RowValueSetterFn = Rc<dyn Fn(usize, &str, &str) -> bool>;
type RowIdLookupFn = Rc<dyn Fn(&str) -> Option<usize>>;
type SetFilterOptionsCacheMap = HashMap<(String, u64, u64), Rc<Vec<GridFilterOption>>>;
type TreeDescendantsCache = (u64, Rc<HashMap<usize, Vec<usize>>>);
type GroupIntervalsCache = (u64, Rc<Vec<(usize, usize, u32)>>);

debug_wrapper!(StoredRowReorder, pub(crate) apply_managed: Option<ApplyManagedReorderFn>, pub(crate) cb: Option<GridRowReorderFn>,);

#[derive(Clone)] pub(crate) struct StoredValueSetter(pub(crate) RowValueSetterFn);
impl std::fmt::Debug for StoredValueSetter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("StoredValueSetter(..)") }
}
#[derive(Clone)] pub(crate) struct StoredRowIdLookup(pub(crate) RowIdLookupFn);
impl std::fmt::Debug for StoredRowIdLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("StoredRowIdLookup(..)") }
}

/// Active inline cell edit draft inside `GridStoreState`.
#[derive(Clone, Debug)]
pub struct ActiveCellEdit {
    pub display_row: usize,
    pub orig_idx: usize,
    pub column_id: String,
    pub visual_col: usize,
    pub initial_text: String,
    pub draft: TextEdit,
    pub error: Option<String>,
    pub rich_highlight: usize,
}

/// Pending range-drag or fill-handle preview state.
#[derive(Clone, Debug, Default)]
pub struct RangeDragState {
    pub active: bool,
    pub anchor: Option<(usize, usize)>,
    pub focus: Option<(usize, usize)>,
    pub fill_active: bool,
    pub fill_anchor: Option<(usize, usize)>,
    pub fill_target: Option<(usize, usize)>,
    pub fill_initial_range: Option<((usize, usize), (usize, usize))>,
    pub drag_multi: bool,
    pub drag_shift: bool,
    pub drag_anchor: Option<(usize, usize)>,
    pub saved_ranges: Option<Vec<CellRange>>,
    pub saved_active_cell: Option<(usize, usize)>,
    pub moved: bool,
    pub fill_axis: Option<crate::data_grid::interact::fill_series::FillAxis>,
    pub fill_alt: bool,
}

/// Bounded flat-hash value-change tracker for directional cell flashes.
#[derive(Debug, Default)]
pub struct CellChangeTracker {
    last_values: HashMap<u128, (usize, u128)>,
    flashes: HashMap<String, HashMap<String, u64>>,
    seq: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CopyFlashStage { #[default] Idle, Armed, ActiveInBuild }

/// One-shot copy acknowledgement: flashes copied cells on the single build/layout pass after copy.
#[derive(Debug, Default)]
pub struct CopyFlashTracker {
    nonce: u64,
    stage: CopyFlashStage,
    taken: HashSet<(String, String)>,
}

const MAX_TRACKED_CELLS: usize = 65_536;
const MAX_FLASH_ROWS: usize = 512;
const MAX_COPY_FLASH_CELLS: usize = 4_096;

impl CopyFlashTracker {
    pub fn fire(&mut self) { self.nonce = self.nonce.wrapping_add(1).max(1); self.stage = CopyFlashStage::Armed; self.taken.clear(); }
    #[inline] pub(crate) fn is_active(&self) -> bool { self.stage == CopyFlashStage::ActiveInBuild }
    pub(crate) fn take(&mut self, cell: (String, String)) -> Option<u64> {
        if self.stage != CopyFlashStage::ActiveInBuild || self.taken.len() >= MAX_COPY_FLASH_CELLS || !self.taken.insert(cell) { return None; }
        Some(self.nonce)
    }
    pub(crate) fn begin_build(&mut self) {
        self.stage = match self.stage {
            CopyFlashStage::Idle => CopyFlashStage::Idle,
            CopyFlashStage::Armed => CopyFlashStage::ActiveInBuild,
            CopyFlashStage::ActiveInBuild => { self.taken.clear(); CopyFlashStage::Idle }
        };
    }
}

#[inline]
fn hash_bytes_128(a: &[u8], b: Option<&[u8]>) -> u128 {
    let (mut h1, mut h2): (u64, u64) = (0xcbf2_9ce4_8422_2325, 0x9e37_79b9_7f4a_7c15);
    let mix = |h1: &mut u64, h2: &mut u64, byte: u8| {
        *h1 = (*h1 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        *h2 = (h2.rotate_left(5) ^ u64::from(byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
    };
    for &byte in a { mix(&mut h1, &mut h2, byte); }
    if let Some(second) = b { mix(&mut h1, &mut h2, 0xff); for &byte in second { mix(&mut h1, &mut h2, byte); } }
    (u128::from(h1) << 64) | u128::from(h2)
}

impl CellChangeTracker {
    #[inline]
    fn take_flash(&mut self, row_id: &str, col_id: &str) -> Option<u64> {
        if self.flashes.is_empty() { return None; }
        let row_flashes = self.flashes.get_mut(row_id)?;
        let nonce = row_flashes.remove(col_id);
        if row_flashes.is_empty() { self.flashes.remove(row_id); }
        nonce
    }
    #[inline]
    fn clear_flash(&mut self, row_id: &str, col_id: &str) {
        if !self.flashes.is_empty() { let _ = self.take_flash(row_id, col_id); }
    }
    pub fn observe(&mut self, row_id: &str, col_id: &str, value: &str, flash_enabled: bool) -> Option<u64> {
        let cell_key = hash_bytes_128(row_id.as_bytes(), Some(col_id.as_bytes()));
        let val_fp = (value.len(), hash_bytes_128(value.as_bytes(), None));
        let changed = match self.last_values.get_mut(&cell_key) {
            Some(prev) if *prev == val_fp => return if flash_enabled { self.take_flash(row_id, col_id) } else { self.clear_flash(row_id, col_id); None },
            Some(prev) => { *prev = val_fp; true }
            None => {
                if self.last_values.len() >= MAX_TRACKED_CELLS { self.last_values.clear(); self.flashes.clear(); }
                self.last_values.insert(cell_key, val_fp);
                false
            }
        };
        if changed && flash_enabled { self.mark_flash(row_id, col_id); }
        if flash_enabled { self.take_flash(row_id, col_id) } else { self.clear_flash(row_id, col_id); None }
    }
    pub fn mark_flash(&mut self, row_id: &str, col_id: &str) -> u64 {
        self.seq = self.seq.wrapping_add(1).max(1);
        let nonce = self.seq;
        if !self.flashes.contains_key(row_id) && self.flashes.len() >= MAX_FLASH_ROWS { self.flashes.clear(); }
        self.flashes.entry(row_id.to_owned()).or_default().insert(col_id.to_owned(), nonce);
        nonce
    }
    pub fn nonce(&self, row_id: &str, col_id: &str) -> Option<u64> {
        (!self.flashes.is_empty()).then(|| self.flashes.get(row_id).and_then(|m| m.get(col_id)).copied()).flatten()
    }
}

/// Durable per-grid state held in `WidgetStore` at `(scope, grid_key)`.
#[derive(Clone, Debug)]
pub struct GridStoreState {
    pub column_widths: HashMap<String, f32>,
    pub column_order: Option<Vec<String>>,
    pub column_sig: u64,
    pub hidden_columns: HashSet<String>,
    pub sorts: Vec<GridSortState>,
    pub pins: HashMap<String, GridPin>,
    pub filters: HashMap<String, Vec<String>>,
    pub multi_filters: HashMap<String, GridMultiFilter>,
    pub advanced_filter: String,
    pub floating_filters: HashMap<String, String>,
    pub quick_filter: String,
    pub filter_builder_open: bool,
    pub set_filter_search: HashMap<String, String>,
    pub last_prop_filters: Option<Option<HashMap<String, Vec<String>>>>,
    pub last_prop_multi_filters: Option<Option<HashMap<String, GridMultiFilter>>>,
    pub last_prop_advanced_filter: Option<Option<String>>,
    pub last_prop_floating: Option<Option<HashMap<String, String>>>,
    pub last_prop_quick: Option<Option<String>>,
    pub last_prop_widths: Option<HashMap<String, f32>>,
    pub last_prop_hidden: Option<HashSet<String>>,
    pub last_prop_pins: Option<HashMap<String, GridPin>>,
    pub last_prop_column_state: Option<GridColumnState>,
    pub last_prop_grid_state: Option<crate::data_grid::state_snapshot::GridState>,
    pub find_search: String,
    pub find_options: GridFindOptions,
    pub find_bar_open: bool,
    pub find_bar_seen: bool,
    pub last_prop_find_search: Option<Option<String>>,
    pub last_prop_find_options: Option<Option<GridFindOptions>>,
    pub find_cache_version: u64,
    pub(crate) find_cache: Rc<RefCell<FindCache>>,
    pub(crate) search_cache: Rc<RefCell<SearchTextCache>>,
    pub(crate) group_row_cache: Rc<RefCell<GroupRowCache>>,
    pub(crate) infinite_cache: Option<Rc<RefCell<InfiniteCache>>>,
    pub open_column_menu: Option<String>,
    pub open_context_menu: Option<(usize, usize, String, f32, f32)>,
    pub context_cell: Option<(usize, usize)>,
    pub column_panel_open: bool,
    pub column_panel_search: String,
    pub panel_tab: GridPanelTab,
    pub row_selection: GridRowSelection,
    pub last_prop_selected_ids: Option<Rc<[String]>>,
    pub id_to_orig_cache: Option<(u64, Rc<HashMap<String, usize>>)>,
    pub(crate) row_height_cache: Option<(u64, Rc<RowHeightLayout>)>,
    pub(crate) formula_eval_cache: Option<((u64, u64, u64), Rc<FormulaEvalMap>)>,
    pub(crate) set_filter_options_cache: Option<Rc<RefCell<SetFilterOptionsCacheMap>>>,
    pub(crate) tree_descendants_cache: Option<TreeDescendantsCache>,
    pub(crate) group_intervals_cache: Option<GroupIntervalsCache>,
    pub active_cell: Option<(usize, usize)>,
    pub cell_range: Option<CellRange>,
    pub cell_ranges: Vec<CellRange>,
    pub range_drag: RangeDragState,
    pub expanded_groups: HashSet<String>,
    pub expanded_tree: HashSet<String>,
    pub collapsed_tree: HashSet<String>,
    pub expanded_detail: HashSet<String>,
    pub pinned_data_rows: HashMap<String, GridRowPin>,
    pub sticky_group_rows: Vec<usize>,
    pub editing: Option<ActiveCellEdit>,
    pub pending_edit_scroll: Option<(usize, usize)>,
    pub cell_formulas: HashMap<(usize, String), String>,
    pub cell_formulas_rev: u64,
    pub enable_cell_formulas: bool,
    pub(crate) formula_col_ids: HashSet<String>,
    pub active_formula_refs: Vec<(A1Coord, A1Coord)>,
    pub batch_editing: bool,
    pub(crate) batch_edits: Rc<RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>,
    pub(crate) batch_on_change: Option<StoredCellChange>,
    pub(crate) stored_value_setter: Option<StoredValueSetter>,
    pub(crate) row_id_lookup: Option<StoredRowIdLookup>,
    pub(crate) stored_row_reorder: Option<StoredRowReorder>,
    pub notes: Rc<RefCell<NotesMap>>,
    pub server_group_keys: Vec<String>,
    pub note_open: Option<NoteEditorState>,
    pub cell_changes: Rc<RefCell<CellChangeTracker>>,
    pub copy_flash: Rc<RefCell<CopyFlashTracker>>,
    pub cached_projection: Option<ProjectedRows>,
    pub cached_selectable_count: Option<(u64, usize)>,
    pub(crate) selected_count_cache: Option<(u64, u64, u64, usize)>,
    pub(crate) selected_rows_cache: Option<(u64, u64, u64, Rc<[usize]>)>,
    pub agg_cache: Option<(u64, u64, Option<SelectionAgg>)>,
    pub column_meta: Rc<Vec<GridColumnStateEntry>>,
    pub col_window: ColumnWindow,
    pub viewport_h: f32,
    pub h_scroll_split: bool,
    pub live_scroll_y: Rc<Cell<f32>>,
    pub(crate) scroll_metrics: Rc<Cell<crate::data_grid::interact::drag_scroll::GridScrollMetrics>>,
    pub(crate) drag_scroll: Rc<Cell<Option<crate::data_grid::interact::drag_scroll::DragScrollSession>>>,
    pub last_display_len: usize,
    pub last_row_height: f32,
    pub last_center_col_bounds: Rc<HashMap<String, (f32, f32)>>,
    pub row_id_to_display: HashMap<String, usize>,
    pub undo_redo_enabled: bool,
    pub undo_redo_limit: usize,
    pub(crate) undo_stack: Rc<RefCell<VecDeque<GridUndoAction>>>,
    pub(crate) redo_stack: Rc<RefCell<VecDeque<GridUndoAction>>>,
    pub(crate) flash_disabled_cols: HashSet<String>,
    pub(crate) batch_originals: Rc<RefCell<HashMap<(usize, String), String>>>,
    pub row_editing: Option<ActiveRowEdit>,
    pub pagination_page: usize,
    pub pagination_page_size: Option<usize>,
    pub pagination_total_pages: usize,
    pub pagination_total_rows: usize,
    pub last_prop_pagination_page: Option<Option<usize>>,
    pub last_prop_pagination_page_size: Option<usize>,
    pub row_group_columns: Option<Vec<String>>,
    pub pivot_mode: bool,
    pub pivot_columns: Vec<String>,
    pub value_columns: Vec<GridAggregation>,
    pub(crate) pivot_cache: Rc<RefCell<Option<CachedLivePivot>>>,
    pub column_agg_funcs: HashMap<String, GridAggFunc>,
    pub column_group_opened: HashMap<String, bool>,
    pub active_chart: Option<GridActiveChart>,
    pub(crate) last_click_cell: Option<(usize, usize)>,
    pub(crate) double_click_eligible: bool,
    pub(crate) runtime_bridge: Option<crate::data_grid::handle::StoredRuntimeBridge>,
    pub(crate) detail_grids: HashMap<String, (String, String)>,
    pub(crate) pinned_top_rows_override: Option<Vec<crate::data_grid::types::GridPinnedRow>>,
    pub(crate) pinned_bottom_rows_override: Option<Vec<crate::data_grid::types::GridPinnedRow>>,
    pub(crate) side_bar_visible_override: Option<bool>,
    pub(crate) row_heights_rev: u64,
    pub revision: u64,
}

impl GridStoreState {
    pub fn new(mode: SelectionMode) -> Self {
        macro_rules! def { ($($f:ident),* $(,)?) => { Self { row_selection: GridRowSelection::new(mode), $($f: Default::default(),)* } }; }
        def!(
            column_widths, column_order, column_sig, hidden_columns, sorts, pins, filters,
            multi_filters, advanced_filter, floating_filters, quick_filter, filter_builder_open,
            set_filter_search, last_prop_filters, last_prop_multi_filters, last_prop_advanced_filter,
            last_prop_floating, last_prop_quick, last_prop_widths, last_prop_hidden, last_prop_pins,
            last_prop_column_state, last_prop_grid_state, find_search, find_options, find_bar_open,
            find_bar_seen, last_prop_find_search, last_prop_find_options, find_cache_version,
            find_cache, search_cache, group_row_cache, infinite_cache, open_column_menu,
            open_context_menu, context_cell, column_panel_open, column_panel_search, panel_tab,
            last_prop_selected_ids, id_to_orig_cache, row_height_cache, formula_eval_cache,
            set_filter_options_cache, tree_descendants_cache, group_intervals_cache, active_cell,
            cell_range, cell_ranges, range_drag, expanded_groups, expanded_tree, collapsed_tree,
            expanded_detail, pinned_data_rows, sticky_group_rows, editing, pending_edit_scroll,
            cell_formulas, cell_formulas_rev, enable_cell_formulas, formula_col_ids,
            active_formula_refs, batch_editing, batch_edits, batch_on_change, stored_value_setter,
            row_id_lookup, stored_row_reorder, notes, server_group_keys, note_open, cell_changes,
            copy_flash, cached_projection, cached_selectable_count, selected_count_cache,
            selected_rows_cache, agg_cache, column_meta, col_window, viewport_h, h_scroll_split,
            live_scroll_y, scroll_metrics, drag_scroll, last_display_len, last_row_height,
            last_center_col_bounds, row_id_to_display, undo_redo_enabled, undo_redo_limit,
            undo_stack, redo_stack, flash_disabled_cols, batch_originals, row_editing,
            pagination_page, pagination_page_size, pagination_total_pages, pagination_total_rows,
            last_prop_pagination_page, last_prop_pagination_page_size, row_group_columns, pivot_mode,
            pivot_columns, value_columns, pivot_cache, column_agg_funcs, column_group_opened,
            active_chart, last_click_cell, double_click_eligible, runtime_bridge, detail_grids,
            pinned_top_rows_override, pinned_bottom_rows_override, side_bar_visible_override,
            row_heights_rev, revision,
        )
    }

    pub(crate) fn bump_cell_formulas_rev(&mut self) { self.cell_formulas_rev = self.cell_formulas_rev.wrapping_add(1).max(1); }

    pub(crate) fn sync_cell_formula(&mut self, orig_idx: usize, col_id: &str, new_text: &str) {
        if !self.enable_cell_formulas { return; }
        let allow = self.formula_col_ids.is_empty() || self.formula_col_ids.contains(col_id);
        if allow && crate::data_grid::formula::dag::is_formula_text(new_text) {
            self.cell_formulas.insert((orig_idx, col_id.to_owned()), new_text.to_owned());
        } else {
            self.cell_formulas.remove(&(orig_idx, col_id.to_owned()));
        }
        self.bump_cell_formulas_rev();
    }

    pub(crate) fn invalidate_find(&mut self) {
        self.find_cache_version = self.find_cache_version.wrapping_add(1);
        self.find_cache.borrow_mut().active = None;
    }
}

pub fn snapshot_column_state(cx: &UiCtx, grid_key: &str) -> GridColumnState {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).map_or_else(
        GridColumnState::default,
        |st| GridColumnState { columns: (*st.column_meta).clone(), sort: st.sorts },
    )
}

pub(crate) fn toggle_filter_value(st: &mut GridStoreState, cid: &str, val: &str) {
    let entry = st.filters.entry(cid.to_owned()).or_default();
    if let Some(pos) = entry.iter().position(|x| x == val) { entry.remove(pos); } else { entry.push(val.to_owned()); }
    st.cached_projection = None;
}

pub(crate) fn sync_opt_prop<V: Clone + PartialEq>(
    last_prop: &mut Option<Option<V>>, current: &mut V, prop: &Option<V>,
) -> bool {
    let Some(next) = prop else { return false };
    let wrapper = Some(next.clone());
    if last_prop.as_ref() == Some(&wrapper) { return false; }
    *last_prop = Some(wrapper);
    if *current != *next { *current = next.clone(); true } else { false }
}

pub(crate) fn apply_column_state_entries(st: &mut GridStoreState, entries: &[GridColumnStateEntry]) {
    st.column_widths.clear();
    st.hidden_columns.clear();
    st.pins.clear();
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.order);
    st.column_order = Some(sorted.iter().map(|e| e.id.clone()).collect());
    for e in &sorted {
        if let Some(w) = e.width { st.column_widths.insert(e.id.clone(), w); }
        if e.hidden { st.hidden_columns.insert(e.id.clone()); }
        st.pins.insert(e.id.clone(), e.pin);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_column_props(
    st: &mut GridStoreState, column_order: &Option<Vec<String>>, hidden: &Option<HashSet<String>>,
    widths: &Option<HashMap<String, f32>>, column_state: &Option<GridColumnState>,
    pins: &Option<HashMap<String, GridPin>>,
) {
    if let Some(order) = column_order { st.column_order = Some(order.clone()); }
    if let Some(h) = hidden && st.last_prop_hidden.as_ref() != Some(h) {
        st.last_prop_hidden = Some(h.clone());
        if &st.hidden_columns != h { st.hidden_columns = h.clone(); }
    }
    if let Some(w) = widths && st.last_prop_widths.as_ref() != Some(w) {
        st.last_prop_widths = Some(w.clone());
        if &st.column_widths != w { st.column_widths = w.clone(); }
    }
    if let Some(cs) = column_state && st.last_prop_column_state.as_ref() != Some(cs) {
        st.last_prop_column_state = Some(cs.clone());
        apply_column_state_entries(st, &cs.columns);
        if st.sorts != cs.sort { st.sorts = cs.sort.clone(); st.cached_projection = None; }
    }
    if let Some(p) = pins && st.last_prop_pins.as_ref() != Some(p) {
        st.last_prop_pins = Some(p.clone());
        if &st.pins != p { st.pins = p.clone(); }
    }
}

pub(crate) fn update_grid_state(store: &WidgetStore, scope: &str, grid_key: &str, mode: SelectionMode, f: impl FnOnce(&mut GridStoreState)) -> GridStoreState {
    store.update(scope, grid_key, || GridStoreState::new(mode), |st| { st.revision = st.revision.wrapping_add(1); f(st); })
}
pub(crate) fn update_grid_state_in_place(store: &WidgetStore, scope: &str, grid_key: &str, mode: SelectionMode, f: impl FnOnce(&mut GridStoreState)) {
    store.update_in_place(scope, grid_key, || GridStoreState::new(mode), |st| { st.revision = st.revision.wrapping_add(1); f(st); });
}
pub(crate) fn update_grid_state_silent(store: &WidgetStore, scope: &str, grid_key: &str, mode: SelectionMode, f: impl FnOnce(&mut GridStoreState)) {
    store.update_in_place_silent(scope, grid_key, || GridStoreState::new(mode), f);
}

/// Returns `true` when sorting, row grouping, or filtering is active on `(scope, grid_key)`.
pub fn data_grid_has_active_projection(store: &WidgetStore, scope: &str, grid_key: &str) -> bool {
    store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
        !st.sorts.is_empty()
            || st.row_group_columns.as_ref().is_some_and(|g| !g.is_empty())
            || st.filters.values().any(|v| !v.is_empty())
            || st.floating_filters.values().any(|v| !v.trim().is_empty())
            || st.multi_filters.values().any(|g| !g.conditions.is_empty())
            || !st.advanced_filter.trim().is_empty()
            || !st.quick_filter.trim().is_empty()
    }).unwrap_or(false)
}
