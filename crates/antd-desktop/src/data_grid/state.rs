//! Grid persistent store state (`GridStoreState`), selection range/cell state, inline editing
//! state, flash highlight timers, and update helpers.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use rune::TextEdit;

use antd_primitives::primitives::{SelectionMode, SelectionModel};
use antd_primitives::store::WidgetStore;

use super::column::{ColumnWindow, GridColumnState, GridColumnStateEntry};
use super::filter_expr::GridMultiFilter;
use super::find::{FindCache, GridFindOptions};
use super::row_model::ProjectedRows;
use super::{GridPanelTab, GridSortState};
use antd_primitives::context::UiCtx;
use super::batch::GridBatchEdit;
use super::types::GridCellChangeFn;

/// Cloneable, `Debug` wrapper for the state-erased cell-change callback needed by batch commit API.
#[derive(Clone)]
pub(crate) struct StoredCellChange {
    pub(crate) cb: GridCellChangeFn,
}

impl StoredCellChange {
    pub(crate) fn new(cb: GridCellChangeFn) -> Self {
        Self { cb }
    }
}

impl std::fmt::Debug for StoredCellChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoredCellChange(..)")
    }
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
    /// Highlighted option index inside the filtered option list for `RichSelect` editors.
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
    /// True when the drag started with Ctrl/Cmd held (AG Grid multi-range append drag).
    pub drag_multi: bool,
    /// True when the drag started with Shift held (extend newest range from its anchor).
    pub drag_shift: bool,
    /// Anchor preserved across drag moves (latest range start for extend, pressed cell for new).
    pub drag_anchor: Option<(usize, usize)>,
    /// Ranges snapshot before the drag for Escape rollback.
    pub saved_ranges: Option<Vec<((usize, usize), (usize, usize))>>,
    /// Active cell snapshot before the drag for Escape rollback.
    pub saved_active_cell: Option<(usize, usize)>,
    /// Whether the pointer actually moved into drag mode.
    pub moved: bool,
    /// Active 2D fill axis (`Vertical` | `Horizontal`).
    pub fill_axis: Option<super::fill_series::FillAxis>,
    /// True when Alt was held during fill drag to disable smart series extrapolation.
    pub fill_alt: bool,
}

/// Persistent per-row/cell value-change tracker for AG Grid-style data-change flashes.
/// Stored behind `Rc<RefCell<_>>` so cell renders can observe updated values without bumping store
/// epochs or forcing extra view rebuilds. Uses flat 128-bit hashed keys/values so scrolling over
/// unseen rows allocates zero `String`s and performs a single hash-map probe per cell.
#[derive(Debug, Default)]
pub struct CellChangeTracker {
    last_values: HashMap<u128, (usize, u128)>,
    flashes: HashMap<String, HashMap<String, u64>>,
    seq: u64,
}

/// One-shot copy acknowledgement (AG Grid copy flash): every copied cell flashes once per copy.
#[derive(Debug, Default)]
pub struct CopyFlashTracker {
    nonce: u64,
    taken: HashSet<(String, String)>,
}

impl CopyFlashTracker {
    /// Starts a new copy flash; each copied cell renders its overlay exactly once.
    pub fn fire(&mut self) {
        self.nonce = self.nonce.wrapping_add(1).max(1);
        self.taken.clear();
    }

    #[inline]
    pub(crate) fn is_active(&self) -> bool {
        self.nonce != 0
    }

    /// Returns the current flash nonce the first time `cell` renders after the latest copy.
    pub(crate) fn take(&mut self, cell: (String, String)) -> Option<u64> {
        if self.nonce == 0 || !self.taken.insert(cell) {
            return None;
        }
        Some(self.nonce)
    }
}

/// Bounded tracker capacity so scrolling huge datasets never grows memory unbounded.
const MAX_TRACKED_CELLS: usize = 65_536;
const MAX_FLASH_ROWS: usize = 512;

#[inline]
fn hash_bytes_128(a: &[u8], b: Option<&[u8]>) -> u128 {
    // Two independent 64-bit hashes (FNV-1a and splitmix-mixed FX hash) with domain separator.
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x9e37_79b9_7f4a_7c15;
    for &byte in a {
        h1 ^= u64::from(byte);
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
        h2 = (h2.rotate_left(5) ^ u64::from(byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    if let Some(second) = b {
        h1 ^= 0xff;
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
        h2 = (h2.rotate_left(5) ^ 0xff).wrapping_mul(0x517c_c1b7_2722_0a95);
        for &byte in second {
            h1 ^= u64::from(byte);
            h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
            h2 = (h2.rotate_left(5) ^ u64::from(byte)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    (u128::from(h1) << 64) | u128::from(h2)
}

impl CellChangeTracker {
    #[inline]
    fn take_flash(&mut self, row_id: &str, col_id: &str) -> Option<u64> {
        if self.flashes.is_empty() {
            return None;
        }
        let row_flashes = self.flashes.get_mut(row_id)?;
        let nonce = row_flashes.remove(col_id);
        if row_flashes.is_empty() {
            self.flashes.remove(row_id);
        }
        nonce
    }

    #[inline]
    fn clear_flash(&mut self, row_id: &str, col_id: &str) {
        if !self.flashes.is_empty() {
            let _ = self.take_flash(row_id, col_id);
        }
    }

    /// Observes the rendered cell value. The first value for a cell only seeds the baseline; a
    /// later different value schedules a fresh flash when `flash_enabled` is true. A scheduled
    /// flash is consumed once so remounting/rebuilding a cell later never replays a stale flash.
    pub fn observe(&mut self, row_id: &str, col_id: &str, value: &str, flash_enabled: bool) -> Option<u64> {
        let cell_key = hash_bytes_128(row_id.as_bytes(), Some(col_id.as_bytes()));
        let val_fp = (value.len(), hash_bytes_128(value.as_bytes(), None));
        let changed = match self.last_values.get_mut(&cell_key) {
            Some(prev) => {
                if *prev == val_fp {
                    return if flash_enabled {
                        self.take_flash(row_id, col_id)
                    } else {
                        self.clear_flash(row_id, col_id);
                        None
                    };
                }
                *prev = val_fp;
                true
            }
            None => {
                if self.last_values.len() >= MAX_TRACKED_CELLS {
                    self.last_values.clear();
                    self.flashes.clear();
                }
                self.last_values.insert(cell_key, val_fp);
                false
            }
        };
        if changed && flash_enabled {
            self.seq = self.seq.wrapping_add(1).max(1);
            let nonce = self.seq;
            match self.flashes.get_mut(row_id) {
                Some(row_flashes) => {
                    row_flashes.insert(col_id.to_owned(), nonce);
                }
                None => {
                    if self.flashes.len() >= MAX_FLASH_ROWS {
                        self.flashes.clear();
                    }
                    let mut row_flashes = HashMap::new();
                    row_flashes.insert(col_id.to_owned(), nonce);
                    self.flashes.insert(row_id.to_owned(), row_flashes);
                }
            }
        }
        if flash_enabled {
            self.take_flash(row_id, col_id)
        } else {
            self.clear_flash(row_id, col_id);
            None
        }
    }

    /// Schedules an explicit flash (used by inline editing, paste, cut and clear).
    pub fn mark_flash(&mut self, row_id: &str, col_id: &str) -> u64 {
        self.seq = self.seq.wrapping_add(1).max(1);
        let nonce = self.seq;
        if !self.flashes.contains_key(row_id) && self.flashes.len() >= MAX_FLASH_ROWS {
            self.flashes.clear();
        }
        match self.flashes.get_mut(row_id) {
            Some(row_flashes) => {
                row_flashes.insert(col_id.to_owned(), nonce);
            }
            None => {
                let mut row_flashes = HashMap::new();
                row_flashes.insert(col_id.to_owned(), nonce);
                self.flashes.insert(row_id.to_owned(), row_flashes);
            }
        }
        nonce
    }

    /// Returns the active flash nonce for a cell, if any.
    pub fn nonce(&self, row_id: &str, col_id: &str) -> Option<u64> {
        if self.flashes.is_empty() {
            return None;
        }
        self.flashes.get(row_id).and_then(|m| m.get(col_id)).copied()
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
    pub last_prop_filters: Option<Option<HashMap<String, Vec<String>>>>,
    pub last_prop_multi_filters: Option<Option<HashMap<String, GridMultiFilter>>>,
    pub last_prop_advanced_filter: Option<Option<String>>,
    pub last_prop_floating: Option<Option<HashMap<String, String>>>,
    pub last_prop_quick: Option<Option<String>>,
    pub last_prop_widths: Option<HashMap<String, f32>>,
    pub last_prop_hidden: Option<HashSet<String>>,
    pub last_prop_pins: Option<HashMap<String, super::GridPin>>,
    pub last_prop_column_state: Option<GridColumnState>,
    pub find_search: String,
    pub find_case_sensitive: bool,
    pub find_bar_open: bool,
    pub find_bar_seen: bool,
    pub last_prop_find_search: Option<Option<String>>,
    pub last_prop_find_options: Option<Option<GridFindOptions>>,
    pub find_cache_version: u64,
    pub(crate) find_cache: Rc<RefCell<FindCache>>,
    /// Shared lazy search text cache for quick-filter/find.
    pub(crate) search_cache: Rc<RefCell<super::search_cache::SearchTextCache>>,
    /// Per-row extracted group labels / aggregation values reused across sorts and refreshes.
    pub(crate) group_row_cache: Rc<RefCell<super::row_group::GroupRowCache>>,
    /// Type-erased block cache for the infinite / server-side row model.
    pub(crate) infinite_cache: Option<Rc<RefCell<super::infinite::InfiniteCache>>>,
    pub open_column_menu: Option<String>,
    pub open_context_menu: Option<(usize, usize, String, f32, f32)>,
    pub context_cell: Option<(usize, usize)>,
    pub column_panel_open: bool,
    pub column_panel_search: String,
    pub panel_tab: GridPanelTab,
    pub selection: SelectionModel,
    pub active_cell: Option<(usize, usize)>,
    pub cell_range: Option<((usize, usize), (usize, usize))>,
    /// All committed 2D cell ranges in order; the last entry mirrors `cell_range`.
    pub cell_ranges: Vec<((usize, usize), (usize, usize))>,
    pub range_drag: RangeDragState,
    pub expanded_groups: HashSet<String>,
    pub expanded_tree: HashSet<String>,
    pub collapsed_tree: HashSet<String>,
    pub expanded_detail: HashSet<String>,
    pub editing: Option<ActiveCellEdit>,
    pub pending_edit_scroll: Option<(usize, usize)>,
    /// AG Grid Enterprise batch edit mode flag.
    pub batch_editing: bool,
    /// Staged pending edits keyed by `orig_idx -> column_id -> edit`.
    pub(crate) batch_edits: Rc<RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>,
    /// Callback captured at build time for programmatic batch commit.
    pub(crate) batch_on_change: Option<StoredCellChange>,
    pub notes: Rc<RefCell<super::notes::NotesMap>>,
    /// Expanded server-side group path values (`groupKeys`).
    pub server_group_keys: Vec<String>,
    pub note_open: Option<super::notes::NoteEditorState>,
    pub cell_changes: Rc<RefCell<CellChangeTracker>>,
    pub copy_flash: Rc<RefCell<CopyFlashTracker>>,
    pub cached_projection: Option<ProjectedRows>,
    pub cached_selectable_count: Option<(u64, usize)>,
    pub agg_cache: Option<(u64, u64, Option<super::status_bar::SelectionAgg>)>,
    pub column_meta: Vec<GridColumnStateEntry>,
    pub col_window: ColumnWindow,
    pub viewport_h: f32,
    pub undo_redo_enabled: bool,
    pub undo_redo_limit: usize,
    pub(crate) undo_stack: Rc<RefCell<std::collections::VecDeque<super::undo_redo::GridUndoAction>>>,
    pub(crate) redo_stack: Rc<RefCell<std::collections::VecDeque<super::undo_redo::GridUndoAction>>>,
    pub(crate) flash_disabled_cols: HashSet<String>,
    pub(crate) batch_originals: Rc<RefCell<HashMap<(usize, String), String>>>,
    pub row_editing: Option<super::row_edit::ActiveRowEdit>,
    pub pagination_page: usize,
    pub pagination_page_size: Option<usize>,
    pub pagination_total_pages: usize,
    pub pagination_total_rows: usize,
    pub last_prop_pagination_page: Option<Option<usize>>,
    pub last_prop_pagination_page_size: Option<usize>,
    pub row_group_columns: Option<Vec<String>>,
    pub column_agg_funcs: HashMap<String, super::row_model::GridAggFunc>,
    pub column_group_opened: HashMap<String, bool>,
    pub active_chart: Option<super::range_chart::GridActiveChart>,
    pub(crate) last_click_cell: Option<(usize, usize)>,
    pub(crate) double_click_eligible: bool,
    pub revision: u64,
}

use super::GridPin;

impl GridStoreState {
    pub fn new(mode: SelectionMode) -> Self {
        macro_rules! default_fields {
            ($($field:ident),* $(,)?) => {
                Self {
                    selection: SelectionModel::new(mode),
                    $($field: Default::default(),)*
                }
            };
        }
        default_fields!(
            column_widths, column_order, column_sig, hidden_columns, sorts, pins, filters,
            multi_filters, advanced_filter, floating_filters, quick_filter, last_prop_filters,
            last_prop_multi_filters, last_prop_advanced_filter, last_prop_floating,
            last_prop_quick, last_prop_widths, last_prop_hidden, last_prop_pins,
            last_prop_column_state, find_search, find_case_sensitive, find_bar_open,
            find_bar_seen, last_prop_find_search, last_prop_find_options, find_cache_version,
            find_cache, search_cache, group_row_cache, infinite_cache, open_column_menu,
            open_context_menu, context_cell, column_panel_open, column_panel_search, panel_tab,
            active_cell, cell_range, cell_ranges, range_drag, expanded_groups, expanded_tree,
            collapsed_tree, expanded_detail, editing, pending_edit_scroll, batch_editing,
            batch_edits, batch_on_change, notes, server_group_keys, note_open, cell_changes,
            copy_flash, cached_projection, cached_selectable_count, agg_cache, column_meta, col_window, viewport_h,
            undo_redo_enabled, undo_redo_limit, undo_stack, redo_stack, flash_disabled_cols,
            batch_originals, row_editing, pagination_page, pagination_page_size,
            pagination_total_pages, pagination_total_rows, last_prop_pagination_page,
            last_prop_pagination_page_size, row_group_columns, column_agg_funcs,
            column_group_opened, active_chart, last_click_cell, double_click_eligible, revision,
        )
    }

    /// Invalidates the cached find index and clears the active match.
    pub(crate) fn invalidate_find(&mut self) {
        self.find_cache_version = self.find_cache_version.wrapping_add(1);
        self.find_cache.borrow_mut().active = None;
    }
}

/// Exports the persisted column widths, visibility, order, pinning, and sort state for `grid_key`.
pub fn snapshot_column_state(cx: &UiCtx, grid_key: &str) -> GridColumnState {
    let Some(st) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) else {
        return GridColumnState::default();
    };
    GridColumnState { columns: st.column_meta, sort: st.sorts }
}

/// Toggles `value` in the column's checked filter set and invalidates the projection cache.
pub(crate) fn toggle_filter_value(st: &mut GridStoreState, cid: &str, val: &str) {
    let entry = st.filters.entry(cid.to_owned()).or_default();
    if let Some(pos) = entry.iter().position(|x| x == val) {
        entry.remove(pos);
    } else {
        entry.push(val.to_owned());
    }
    st.cached_projection = None;
}

/// Synchronizes an optional controlled prop into state when the prop value changed since the
/// last build. Returns `true` when the state value was actually replaced.
pub(crate) fn sync_opt_prop<V: Clone + PartialEq>(
    last_prop: &mut Option<Option<V>>,
    current: &mut V,
    prop: &Option<V>,
) -> bool {
    let Some(next) = prop else {
        return false;
    };
    let wrapper = Some(next.clone());
    if last_prop.as_ref() == Some(&wrapper) {
        return false;
    }
    *last_prop = Some(wrapper);
    if *current != *next {
        *current = next.clone();
        true
    } else {
        false
    }
}

/// Synchronizes controlled column props (order/hidden/widths/column_state/pins) while allowing
/// internal column-panel, resize and reset actions to persist until the controlled prop changes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_column_props(
    st: &mut GridStoreState,
    column_order: &Option<Vec<String>>,
    hidden: &Option<HashSet<String>>,
    widths: &Option<HashMap<String, f32>>,
    column_state: &Option<GridColumnState>,
    pins: &Option<HashMap<String, super::GridPin>>,
) {
    if let Some(order) = column_order {
        st.column_order = Some(order.clone());
    }
    if let Some(hidden) = hidden
        && st.last_prop_hidden.as_ref() != Some(hidden)
    {
        st.last_prop_hidden = Some(hidden.clone());
        if &st.hidden_columns != hidden {
            st.hidden_columns = hidden.clone();
        }
    }
    if let Some(widths) = widths
        && st.last_prop_widths.as_ref() != Some(widths)
    {
        st.last_prop_widths = Some(widths.clone());
        if &st.column_widths != widths {
            st.column_widths = widths.clone();
        }
    }
    if let Some(cs) = column_state
        && st.last_prop_column_state.as_ref() != Some(cs)
    {
        st.last_prop_column_state = Some(cs.clone());
        st.column_widths.clear();
        st.hidden_columns.clear();
        st.pins.clear();
        let mut sorted_entries = cs.columns.clone();
        sorted_entries.sort_by_key(|e| e.order);
        st.column_order = Some(sorted_entries.iter().map(|e| e.id.clone()).collect());
        for e in &sorted_entries {
            if let Some(w) = e.width {
                st.column_widths.insert(e.id.clone(), w);
            }
            if e.hidden {
                st.hidden_columns.insert(e.id.clone());
            }
            st.pins.insert(e.id.clone(), e.pin);
        }
        if st.sorts != cs.sort {
            st.sorts = cs.sort.clone();
            st.cached_projection = None;
        }
    }
    if let Some(pins) = pins
        && st.last_prop_pins.as_ref() != Some(pins)
    {
        st.last_prop_pins = Some(pins.clone());
        if &st.pins != pins {
            st.pins = pins.clone();
        }
    }
}

/// Updates `(scope, grid_key)` `GridStoreState` in `store`.
pub(crate) fn update_grid_state(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    mode: SelectionMode,
    f: impl FnOnce(&mut GridStoreState),
) -> GridStoreState {
    store.update(scope, grid_key, || GridStoreState::new(mode), |st| {
        st.revision = st.revision.wrapping_add(1);
        f(st);
    })
}

/// Updates `(scope, grid_key)` `GridStoreState` in-place without cloning `GridStoreState`.
pub(crate) fn update_grid_state_in_place(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    mode: SelectionMode,
    f: impl FnOnce(&mut GridStoreState),
) {
    store.update_in_place(scope, grid_key, || GridStoreState::new(mode), |st| {
        st.revision = st.revision.wrapping_add(1);
        f(st);
    });
}

/// Updates read-through cache fields on `GridStoreState` in-place without cloning or bumping revisions.
pub(crate) fn update_grid_state_silent(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    mode: SelectionMode,
    f: impl FnOnce(&mut GridStoreState),
) {
    store.update_in_place_silent(scope, grid_key, || GridStoreState::new(mode), f);
}


