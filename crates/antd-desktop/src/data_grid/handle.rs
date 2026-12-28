//! Unified [`GridHandle`] runtime control API, read-only inspection objects (`GridRowNode`,
//! `GridColumnInfo`, `GridColumnGroupInfo`, `GridDetailGridInfo`), structured [`GridSchema`],
//! `WidgetStore`-backed master-detail parent marker, and cross-grid [`GridRowDropZone`] registry.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use rune::{StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::data_grid::interact::batch::{
    GridBatchEdit, batch_edits, cancel_batch_edit, commit_batch_edit, is_batch_editing,
    revert_batch_edit, start_batch_edit,
};
use crate::data_grid::interact::notes::{GridNote, get_note, refresh_notes, set_note};
use crate::data_grid::interact::ranges::{
    GridCellRange, add_cell_range, cell_ranges, clear_range_selection,
};
use crate::data_grid::interact::selection::GridSelectAllScope;
use crate::data_grid::interact::undo_redo::{
    clear_undo_redo_stacks, redo_cell_editing, redo_stack_size, undo_cell_editing, undo_stack_size,
};
use crate::data_grid::model::column::GridColumnState;
use crate::data_grid::model::infinite::{
    GridInfiniteStats, infinite_stats, refresh_server_side, retry_server_side_loads,
};
use crate::data_grid::model::pivot::{
    is_pivot_mode, set_pivot_columns, set_pivot_mode, set_value_columns,
};
use crate::data_grid::model::row_heights::{
    GridScrollAlign, GridScrollTarget, ensure_column_visible, ensure_row_visible,
};
use crate::data_grid::model::row_model::{GridAggFunc, GridAggregation};
use crate::data_grid::model::value::{GridCellDataType, GridRowPin};
use crate::data_grid::query::filter_expr::GridMultiFilter;
use crate::data_grid::query::find::{
    GridFindState, find_clear_active, find_go_to, find_next, find_previous, find_set_search_value,
    find_state,
};
use crate::data_grid::state::{GridStoreState, snapshot_column_state, update_grid_state};
use crate::data_grid::state_snapshot::{GridState, apply_grid_state, snapshot_grid_state};
use crate::data_grid::types::{
    GridAsyncFlushedFn, GridBatchLifecycleFn, GridChartEventFn, GridColumnVisibleFn,
    GridFindChangeFn, GridGroupOpenedFn, GridPanelTab, GridPin, GridPinnedRow,
    GridPinnedRowChangeFn, GridRowDropZone, GridSortOrder, GridSortState, GridStateUpdatedFn,
    GridStoreRefreshedFn,
};
use crate::data_grid::view::charts::GridChartKind;
use crate::data_grid::view::group_headers::{is_column_group_opened, set_column_group_opened};
use crate::data_grid::view::pagination::{
    pagination_current_page, pagination_go_to_next_page, pagination_go_to_page,
    pagination_go_to_previous_page, pagination_set_page_size, pagination_total_pages,
};
use crate::data_grid::view::range_chart::{close_grid_chart, create_range_chart};
use crate::data_grid::view::row_group_panel::{row_group_columns, set_row_group_columns};
use crate::data_grid::view::virtual_body::get_or_init_sync;

const DETAIL_PARENT_STORE_KEY: &str = "__antd_grid_active_detail_parent__";
const DROP_ZONES_STORE_KEY: &str = "__antd_grid_drop_zones__";
const INTERNAL_SCOPE: &str = "__antd_grid_internal__";

/// Read-only runtime snapshot of a single displayed grid row node.
#[derive(Clone, Debug, PartialEq)]
pub struct GridRowNode {
    pub id: String,
    pub orig_index: Option<usize>,
    pub display_index: usize,
    pub row_top: f32,
    pub row_height: f32,
    pub level: usize,
    pub is_group: bool,
    pub is_detail: bool,
    pub is_pinned: Option<GridRowPin>,
    pub expanded: bool,
    pub selected: bool,
    pub selectable: bool,
    pub group_key: Option<String>,
    pub child_count: usize,
}

/// Read-only runtime snapshot of a grid column definition and current state.
#[derive(Clone, Debug, PartialEq)]
pub struct GridColumnInfo {
    pub id: String,
    pub title: String,
    pub width: f32,
    pub visible: bool,
    pub pinned: GridPin,
    pub sort: Option<GridSortOrder>,
    pub sort_index: Option<usize>,
    pub locked_visible: bool,
    pub locked_pinned: bool,
    pub lock_position: Option<GridPin>,
    pub data_type: GridCellDataType,
    pub filterable: bool,
    pub editable: bool,
    pub row_group: bool,
    pub pivot: bool,
    pub agg_func: Option<GridAggFunc>,
}

/// Read-only runtime snapshot of a column header group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridColumnGroupInfo {
    pub group_id: String,
    pub title: String,
    pub expanded: bool,
    pub children: Vec<String>,
    pub visible_children: Vec<String>,
}

/// Reference to a mounted child detail grid inside a master-detail row.
#[derive(Clone, Debug)]
pub struct GridDetailGridInfo {
    pub id: String,
    pub master_row_id: String,
    pub handle: GridHandle,
}

/// Serializable column schema descriptor for structured introspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridColumnSchema {
    pub id: String,
    pub title: String,
    pub data_type: String,
    pub visible: bool,
    pub pinned: GridPin,
    pub sortable: bool,
    pub filterable: bool,
    pub editable: bool,
    pub locked_visible: bool,
    pub locked_pinned: bool,
}

/// Serializable grid schema descriptor for structured / AI introspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSchema {
    pub scope: String,
    pub key: String,
    pub row_count: usize,
    pub columns: Vec<GridColumnSchema>,
    pub sort_model: Vec<GridSortState>,
    pub row_group_columns: Vec<String>,
    pub pivot_mode: bool,
    pub detail_row_ids: Vec<String>,
}

impl GridSchema {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_owned())
    }
}

type BridgeRowNodeAt = Rc<dyn Fn(usize, &GridStoreState) -> Option<GridRowNode>>;
type BridgeRowNodeById = Rc<dyn Fn(&str, &GridStoreState) -> Option<GridRowNode>>;
type BridgeCellValueAt = Rc<dyn Fn(usize, &str) -> Option<String>>;
type BridgeColumnsInfo = Rc<dyn Fn(&GridStoreState) -> Vec<GridColumnInfo>>;
type BridgeColumnGroupsInfo = Rc<dyn Fn(&GridStoreState) -> Vec<GridColumnGroupInfo>>;
type BridgeSelectableRowIds = Rc<dyn Fn(GridSelectAllScope, &GridStoreState) -> Vec<String>>;
type BridgeAutoSizeCols = Rc<dyn Fn(&[String], bool) -> Vec<(String, f32)>>;
type BridgeStartEdit = Rc<dyn Fn(usize, &str, Option<&str>, StateAccess<'_>, &mut Tx) -> bool>;
type BridgeStopEdit = Rc<dyn Fn(bool, StateAccess<'_>, &mut Tx) -> bool>;

/// Type-erased `O(1)` lazy bridge installed in `GridStoreState` during `VirtualDataGrid::build`.
/// Avoids eagerly materializing `Vec<GridRowNode>` on 100k-row grids.
#[derive(Clone)]
pub(crate) struct StoredRuntimeBridge {
    pub displayed_row_count: Rc<dyn Fn() -> usize>,
    pub row_node_at: BridgeRowNodeAt,
    pub row_node_by_id: BridgeRowNodeById,
    pub cell_value_at: BridgeCellValueAt,
    pub columns_info: BridgeColumnsInfo,
    pub column_groups_info: BridgeColumnGroupsInfo,
    pub all_selectable_row_ids: BridgeSelectableRowIds,
    pub auto_size_cols: BridgeAutoSizeCols,
    pub size_to_fit: Rc<dyn Fn(f32) -> Vec<(String, f32)>>,
    pub start_edit: BridgeStartEdit,
    pub stop_edit: BridgeStopEdit,
    pub fire_store_refreshed: Option<GridStoreRefreshedFn>,
    pub fire_state_updated: Option<GridStateUpdatedFn>,
    pub fire_chart_event: Option<GridChartEventFn>,
    pub fire_batch_started: Option<GridBatchLifecycleFn>,
    pub fire_batch_stopped: Option<GridBatchLifecycleFn>,
    pub fire_column_visible: Option<GridColumnVisibleFn>,
    pub fire_column_group_opened: Option<GridGroupOpenedFn>,
    pub fire_row_group_opened: Option<GridGroupOpenedFn>,
    pub fire_pinned_rows_changed: Option<GridPinnedRowChangeFn>,
    pub fire_find_changed: Option<GridFindChangeFn>,
    pub fire_async_flushed: Option<GridAsyncFlushedFn>,
    pub locked_visible_cols: Rc<HashSet<String>>,
    pub locked_pinned_cols: Rc<HashSet<String>>,
    pub side_bar_default_visible: bool,
    pub collect_group_keys: Rc<dyn Fn() -> Vec<String>>,
}

impl std::fmt::Debug for StoredRuntimeBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoredRuntimeBridge(..)")
    }
}

#[derive(Clone, Default)]
struct ActiveDetailParentSlot(Option<(String, String, String)>);

#[derive(Clone, Default)]
struct DropZoneRegistry(HashMap<String, Vec<GridRowDropZone>>);

pub(crate) fn push_active_detail_parent(
    store: &WidgetStore,
    parent_scope: String,
    parent_key: String,
    master_row_id: String,
) -> Option<(String, String, String)> {
    let prev = store
        .read_with::<ActiveDetailParentSlot, _>(INTERNAL_SCOPE, DETAIL_PARENT_STORE_KEY, |s| s.0.clone())
        .flatten();
    store.update_in_place_silent(INTERNAL_SCOPE, DETAIL_PARENT_STORE_KEY, ActiveDetailParentSlot::default, |s| {
        s.0 = Some((parent_scope, parent_key, master_row_id));
    });
    prev
}

pub(crate) fn restore_active_detail_parent(store: &WidgetStore, prev: Option<(String, String, String)>) {
    store.update_in_place_silent(INTERNAL_SCOPE, DETAIL_PARENT_STORE_KEY, ActiveDetailParentSlot::default, |s| {
        s.0 = prev;
    });
}

pub(crate) fn current_active_detail_parent(store: &WidgetStore) -> Option<(String, String, String)> {
    store
        .read_with::<ActiveDetailParentSlot, _>(INTERNAL_SCOPE, DETAIL_PARENT_STORE_KEY, |s| s.0.clone())
        .flatten()
}

pub(crate) fn register_detail_grid(
    store: &WidgetStore,
    parent_scope: &str,
    parent_key: &str,
    master_row_id: &str,
    child_scope: &str,
    child_key: &str,
) {
    store.update_in_place_silent(
        parent_scope,
        parent_key,
        || GridStoreState::new(SelectionMode::Multiple),
        |st| {
            st.detail_grids.insert(master_row_id.to_owned(), (child_scope.to_owned(), child_key.to_owned()));
        },
    );
}

pub(crate) fn register_drop_zone_in_store(store: &WidgetStore, source_grid_key: &str, zone: GridRowDropZone) {
    store.update_in_place_silent(INTERNAL_SCOPE, DROP_ZONES_STORE_KEY, DropZoneRegistry::default, |reg| {
        let list = reg.0.entry(source_grid_key.to_owned()).or_default();
        if let Some(existing) = list.iter_mut().find(|z| z.target_grid_key == zone.target_grid_key) {
            *existing = zone;
        } else {
            list.push(zone);
        }
    });
}

pub(crate) fn unregister_drop_zone_in_store(store: &WidgetStore, source_grid_key: &str, target_grid_key: &str) {
    store.update_in_place_silent(INTERNAL_SCOPE, DROP_ZONES_STORE_KEY, DropZoneRegistry::default, |reg| {
        if let Some(list) = reg.0.get_mut(source_grid_key) {
            list.retain(|z| z.target_grid_key != target_grid_key);
        }
    });
}

/// Dispatches a cross-grid row drop event to a registered [`GridRowDropZone`].
pub fn dispatch_row_drop_to_zone(
    store: &WidgetStore,
    source_grid_key: &str,
    target_grid_key: &str,
    row_ids: &[String],
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let cb = store
        .read_with::<DropZoneRegistry, _>(INTERNAL_SCOPE, DROP_ZONES_STORE_KEY, |reg| {
            reg.0
                .get(source_grid_key)?
                .iter()
                .find(|z| z.target_grid_key == target_grid_key)
                .map(|z| Rc::clone(&z.on_drop))
        })
        .flatten();
    if let Some(on_drop) = cb {
        on_drop(sa, row_ids, tx);
        true
    } else {
        false
    }
}

pub(crate) fn fire_state_updated_if_bound(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let (cb, snap) = store
        .read_with::<GridStoreState, _>(scope, key, |st| {
            let cb = st.runtime_bridge.as_ref().and_then(|b| b.fire_state_updated.clone());
            let snap = cb.as_ref().map(|_| crate::data_grid::state_snapshot::snapshot_from_state(st));
            (cb, snap)
        })
        .unwrap_or((None, None));
    if let (Some(cb), Some(snap)) = (cb, snap) {
        cb(sa, &snap, tx);
    }
}

pub(crate) fn fire_find_changed_if_bound(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let (cb, fstate) = store
        .read_with::<GridStoreState, _>(scope, key, |st| {
            let cb = st.runtime_bridge.as_ref().and_then(|b| b.fire_find_changed.clone());
            let fs = cb.as_ref().map(|_| {
                let (active, total) = st.find_cache.borrow().match_counts();
                GridFindState {
                    search_value: st.find_search.clone(),
                    case_sensitive: st.find_options.case_sensitive,
                    total_matches: total,
                    active_match: (active > 0).then_some(active),
                }
            });
            (cb, fs)
        })
        .unwrap_or((None, None));
    if let (Some(cb), Some(fs)) = (cb, fstate) {
        cb(sa, &fs, tx);
    }
}

pub(crate) fn fire_chart_event_if_bound(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    ev: &crate::data_grid::types::GridChartEvent,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let cb = store
        .read_with::<GridStoreState, _>(scope, key, |st| {
            st.runtime_bridge.as_ref().and_then(|b| b.fire_chart_event.clone())
        })
        .flatten();
    if let Some(cb) = cb {
        cb(sa, ev, tx);
    }
}

fn data_type_label(dt: &GridCellDataType) -> String {
    match dt {
        GridCellDataType::Auto => "auto".to_owned(),
        GridCellDataType::Text => "text".to_owned(),
        GridCellDataType::Number => "number".to_owned(),
        GridCellDataType::Boolean => "boolean".to_owned(),
        GridCellDataType::Date => "date".to_owned(),
        GridCellDataType::Object => "object".to_owned(),
        GridCellDataType::Custom(s) => s.clone(),
    }
}

/// Unified runtime handle for controlling and inspecting a [`VirtualDataGrid`](super::VirtualDataGrid).
/// Lightweight and `Clone`; backed strictly by [`WidgetStore`] with zero `thread_local!`.
#[derive(Clone)]
pub struct GridHandle {
    store: WidgetStore,
    scope: String,
    key: String,
}

impl std::fmt::Debug for GridHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GridHandle")
            .field("scope", &self.scope)
            .field("key", &self.key)
            .finish()
    }
}

impl GridHandle {
    pub fn new(cx: &UiCtx, key: impl Into<String>) -> Self {
        Self { store: cx.store().clone(), scope: cx.scope().to_owned(), key: key.into() }
    }

    pub fn from_store(store: WidgetStore, scope: impl Into<String>, key: impl Into<String>) -> Self {
        Self { store, scope: scope.into(), key: key.into() }
    }

    pub fn scope(&self) -> &str { &self.scope }
    pub fn key(&self) -> &str { &self.key }

    fn read_state<R>(&self, f: impl FnOnce(&GridStoreState) -> R) -> Option<R> {
        self.store.read_with::<GridStoreState, R>(&self.scope, &self.key, f)
    }

    fn mutate_state(&self, tx: &mut Tx, f: impl FnOnce(&mut GridStoreState)) {
        update_grid_state(&self.store, &self.scope, &self.key, SelectionMode::Multiple, f);
        tx.instant();
    }

    // ------------------------------------------------------------------
    // Row inspection & lazy iteration (O(1) per row, never eagerly built)
    // ------------------------------------------------------------------

    pub fn displayed_row_count(&self) -> usize {
        self.read_state(|st| {
            st.runtime_bridge
                .as_ref()
                .map_or(st.last_display_len, |b| (b.displayed_row_count)())
        })
        .unwrap_or(0)
    }

    pub fn displayed_row_at(&self, display_idx: usize) -> Option<GridRowNode> {
        self.read_state(|st| (st.runtime_bridge.as_ref()?.row_node_at)(display_idx, st)).flatten()
    }

    pub fn row_node(&self, row_id: &str) -> Option<GridRowNode> {
        self.read_state(|st| (st.runtime_bridge.as_ref()?.row_node_by_id)(row_id, st)).flatten()
    }

    pub fn rendered_nodes(&self) -> Vec<GridRowNode> {
        let sync = get_or_init_sync(&self.store, &self.scope, &format!("{}/scroll-sync", self.key));
        let (start, end) = sync.rendered_range();
        let total = self.displayed_row_count();
        if total == 0 || end <= start {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(end.min(total).saturating_sub(start));
        let _ = self.read_state(|st| {
            let Some(bridge) = st.runtime_bridge.as_ref() else { return };
            for idx in start..end.min(total) {
                if let Some(node) = (bridge.row_node_at)(idx, st) {
                    out.push(node);
                }
            }
        });
        out
    }

    pub fn for_each_node_after_filter_and_sort(&self, mut f: impl FnMut(&GridRowNode)) {
        let total = self.displayed_row_count();
        let _ = self.read_state(|st| {
            let Some(bridge) = st.runtime_bridge.as_ref() else { return };
            for idx in 0..total {
                if let Some(node) = (bridge.row_node_at)(idx, st) {
                    f(&node);
                }
            }
        });
    }

    pub fn for_each_leaf_node(&self, mut f: impl FnMut(&GridRowNode)) {
        self.for_each_node_after_filter_and_sort(|node| {
            if !node.is_group && !node.is_detail {
                f(node);
            }
        });
    }

    pub fn cell_value(&self, display_row: usize, col_id: &str) -> Option<String> {
        self.read_state(|st| (st.runtime_bridge.as_ref()?.cell_value_at)(display_row, col_id)).flatten()
    }

    // ------------------------------------------------------------------
    // Selection
    // ------------------------------------------------------------------

    pub fn selected_row_ids(&self) -> Vec<String> {
        self.read_state(|st| st.row_selection.selected_ids().iter().cloned().collect()).unwrap_or_default()
    }

    pub fn selected_nodes(&self) -> Vec<GridRowNode> {
        self.read_state(|st| {
            let Some(bridge) = st.runtime_bridge.as_ref() else { return Vec::new() };
            st.row_selection
                .selected_ids()
                .iter()
                .filter_map(|id| (bridge.row_node_by_id)(id, st))
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn select_all(&self, scope: GridSelectAllScope, tx: &mut Tx) {
        let ids = self
            .read_state(|st| {
                st.runtime_bridge
                    .as_ref()
                    .map_or_else(Vec::new, |b| (b.all_selectable_row_ids)(scope, st))
            })
            .unwrap_or_default();
        self.mutate_state(tx, |st| {
            st.row_selection.set_selected_ids(ids);
        });
    }

    pub fn deselect_all(&self, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.row_selection.clear());
    }

    pub fn set_row_selected(&self, row_id: &str, selected: bool, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            let mut next: Vec<String> = st.row_selection.selected_ids().iter().cloned().collect();
            if selected {
                if !next.iter().any(|id| id == row_id) {
                    next.push(row_id.to_owned());
                }
            } else {
                next.retain(|id| id != row_id);
            }
            st.row_selection.set_selected_ids(next);
        });
    }

    // ------------------------------------------------------------------
    // Expansion & row pinning
    // ------------------------------------------------------------------

    pub fn set_row_expanded(&self, row_id: &str, expanded: bool, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            if expanded {
                st.expanded_groups.insert(row_id.to_owned());
                st.expanded_tree.insert(row_id.to_owned());
                st.collapsed_tree.remove(row_id);
                st.expanded_detail.insert(row_id.to_owned());
            } else {
                st.expanded_groups.remove(row_id);
                st.expanded_tree.remove(row_id);
                st.collapsed_tree.insert(row_id.to_owned());
                st.expanded_detail.remove(row_id);
            }
            st.cached_projection = None;
        });
    }

    pub fn set_row_expanded_with_sa(&self, row_id: &str, expanded: bool, sa: StateAccess<'_>, tx: &mut Tx) {
        self.set_row_expanded(row_id, expanded, tx);
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_row_group_opened.clone())).flatten();
        if let Some(cb) = cb { cb(sa, row_id, expanded, tx); }
    }

    pub fn expand_all(&self, tx: &mut Tx) {
        let keys = self
            .read_state(|st| st.runtime_bridge.as_ref().map(|b| (b.collect_group_keys)()))
            .flatten()
            .unwrap_or_default();
        self.mutate_state(tx, |st| {
            st.collapsed_tree.clear();
            for k in keys {
                st.expanded_groups.insert(k.clone());
                st.expanded_tree.insert(k);
            }
            st.cached_projection = None;
        });
    }

    pub fn collapse_all(&self, tx: &mut Tx) {
        let keys = self
            .read_state(|st| st.runtime_bridge.as_ref().map(|b| (b.collect_group_keys)()))
            .flatten()
            .unwrap_or_default();
        self.mutate_state(tx, |st| {
            st.expanded_groups.clear();
            st.expanded_tree.clear();
            st.expanded_detail.clear();
            for k in keys {
                st.collapsed_tree.insert(k);
            }
            st.cached_projection = None;
        });
    }

    pub fn set_row_pinned(&self, row_id: &str, pin: Option<GridRowPin>, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            match pin {
                Some(p) => { st.pinned_data_rows.insert(row_id.to_owned(), p); }
                None => { st.pinned_data_rows.remove(row_id); }
            }
            st.cached_projection = None;
        });
    }

    pub fn set_row_pinned_with_sa(&self, row_id: &str, pin: Option<GridRowPin>, sa: StateAccess<'_>, tx: &mut Tx) {
        self.set_row_pinned(row_id, pin, tx);
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_pinned_rows_changed.clone())).flatten();
        if let Some(cb) = cb { cb(sa, row_id, pin, tx); }
    }

    pub fn set_pinned_top_rows(&self, rows: Vec<GridPinnedRow>, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.pinned_top_rows_override = Some(rows));
    }

    pub fn set_pinned_bottom_rows(&self, rows: Vec<GridPinnedRow>, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.pinned_bottom_rows_override = Some(rows));
    }

    // ------------------------------------------------------------------
    // Columns & column groups
    // ------------------------------------------------------------------

    pub fn columns(&self) -> Vec<GridColumnInfo> {
        self.read_state(|st| {
            st.runtime_bridge.as_ref().map_or_else(Vec::new, |b| (b.columns_info)(st))
        })
        .unwrap_or_default()
    }

    pub fn column(&self, col_id: &str) -> Option<GridColumnInfo> {
        self.columns().into_iter().find(|c| c.id == col_id)
    }

    pub fn displayed_columns(&self) -> Vec<GridColumnInfo> {
        self.columns().into_iter().filter(|c| c.visible).collect()
    }

    pub fn displayed_left_columns(&self) -> Vec<GridColumnInfo> {
        self.displayed_columns().into_iter().filter(|c| c.pinned == GridPin::Left).collect()
    }

    pub fn displayed_center_columns(&self) -> Vec<GridColumnInfo> {
        self.displayed_columns().into_iter().filter(|c| c.pinned == GridPin::None).collect()
    }

    pub fn displayed_right_columns(&self) -> Vec<GridColumnInfo> {
        self.displayed_columns().into_iter().filter(|c| c.pinned == GridPin::Right).collect()
    }

    pub fn column_groups(&self) -> Vec<GridColumnGroupInfo> {
        self.read_state(|st| {
            st.runtime_bridge.as_ref().map_or_else(Vec::new, |b| (b.column_groups_info)(st))
        })
        .unwrap_or_default()
    }

    pub fn set_column_visible(&self, col_id: &str, visible: bool, tx: &mut Tx) -> bool {
        if !visible {
            let locked = self
                .read_state(|st| st.runtime_bridge.as_ref().is_some_and(|b| b.locked_visible_cols.contains(col_id)))
                .unwrap_or(false);
            if locked {
                return false;
            }
        }
        self.mutate_state(tx, |st| {
            if visible {
                st.hidden_columns.remove(col_id);
            } else {
                st.hidden_columns.insert(col_id.to_owned());
            }
            st.cached_projection = None;
        });
        true
    }

    pub fn set_column_visible_with_sa(&self, col_id: &str, visible: bool, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        if !self.set_column_visible(col_id, visible, tx) { return false; }
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_column_visible.clone())).flatten();
        if let Some(cb) = cb { cb(sa, col_id, visible, tx); }
        true
    }

    pub fn set_column_pinned(&self, col_id: &str, pin: GridPin, tx: &mut Tx) -> bool {
        let locked = self
            .read_state(|st| st.runtime_bridge.as_ref().is_some_and(|b| b.locked_pinned_cols.contains(col_id)))
            .unwrap_or(false);
        if locked {
            return false;
        }
        self.mutate_state(tx, |st| {
            st.pins.insert(col_id.to_owned(), pin);
        });
        true
    }

    pub fn set_column_width(&self, col_id: &str, width: f32, tx: &mut Tx) {
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        self.mutate_state(tx, |st| {
            st.column_widths.insert(col_id.to_owned(), width);
        });
    }

    pub fn move_columns(&self, col_ids: &[String], to_index: usize, tx: &mut Tx) {
        if col_ids.is_empty() {
            return;
        }
        let current_ids: Vec<String> = self.columns().into_iter().map(|c| c.id).collect();
        self.mutate_state(tx, |st| {
            let mut order = st.column_order.clone().unwrap_or_else(|| current_ids.clone());
            let moving: HashSet<&str> = col_ids.iter().map(String::as_str).collect();
            let extracted: Vec<String> = order.iter().filter(|id| moving.contains(id.as_str())).cloned().collect();
            order.retain(|id| !moving.contains(id.as_str()));
            let at = to_index.min(order.len());
            order.splice(at..at, extracted);
            st.column_order = Some(order);
        });
    }

    pub fn size_columns_to_fit(&self, tx: &mut Tx) {
        let widths = self
            .read_state(|st| {
                let vp = st.col_window.viewport_w.max(120.0);
                st.runtime_bridge.as_ref().map_or_else(Vec::new, |b| (b.size_to_fit)(vp))
            })
            .unwrap_or_default();
        if !widths.is_empty() {
            self.mutate_state(tx, |st| {
                for (cid, w) in widths {
                    st.column_widths.insert(cid, w);
                }
            });
        }
    }

    pub fn auto_size_columns(&self, col_ids: &[String], skip_header: bool, tx: &mut Tx) {
        let widths = self
            .read_state(|st| {
                st.runtime_bridge.as_ref().map_or_else(Vec::new, |b| (b.auto_size_cols)(col_ids, skip_header))
            })
            .unwrap_or_default();
        if !widths.is_empty() {
            self.mutate_state(tx, |st| {
                for (cid, w) in widths {
                    st.column_widths.insert(cid, w);
                }
            });
        }
    }

    pub fn auto_size_all_columns(&self, skip_header: bool, tx: &mut Tx) {
        let ids: Vec<String> = self.columns().into_iter().map(|c| c.id).collect();
        self.auto_size_columns(&ids, skip_header, tx);
    }

    pub fn set_column_group_opened(&self, cx: &UiCtx, group_id: &str, opened: bool, tx: &mut Tx) {
        set_column_group_opened(cx, &self.key, group_id, opened, tx);
    }

    pub fn set_column_group_opened_with_sa(&self, cx: &UiCtx, group_id: &str, opened: bool, sa: StateAccess<'_>, tx: &mut Tx) {
        set_column_group_opened(cx, &self.key, group_id, opened, tx);
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_column_group_opened.clone())).flatten();
        if let Some(cb) = cb { cb(sa, group_id, opened, tx); }
    }

    pub fn is_column_group_opened(&self, cx: &UiCtx, group_id: &str) -> bool {
        is_column_group_opened(cx, &self.key, group_id)
    }

    // ------------------------------------------------------------------
    // Editing & focus
    // ------------------------------------------------------------------

    pub fn start_editing_cell(
        &self,
        display_row: usize,
        col_id: &str,
        initial_override: Option<&str>,
        sa: StateAccess<'_>,
        tx: &mut Tx,
    ) -> bool {
        let starter = self
            .read_state(|st| st.runtime_bridge.as_ref().map(|b| Rc::clone(&b.start_edit)))
            .flatten();
        starter.is_some_and(|f| f(display_row, col_id, initial_override, sa, tx))
    }

    pub fn stop_editing(&self, cancel: bool, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        let stopper = self
            .read_state(|st| st.runtime_bridge.as_ref().map(|b| Rc::clone(&b.stop_edit)))
            .flatten();
        stopper.is_some_and(|f| f(cancel, sa, tx))
    }

    pub fn editing_cells(&self) -> Vec<(usize, String)> {
        self.read_state(|st| {
            let mut out = Vec::new();
            if let Some(ed) = &st.editing {
                out.push((ed.display_row, ed.column_id.clone()));
            }
            if let Some(re) = &st.row_editing {
                let mut cols: Vec<String> = re.cells.keys().cloned().collect();
                cols.sort();
                for c in cols {
                    out.push((re.display_row, c));
                }
            }
            out
        })
        .unwrap_or_default()
    }

    pub fn is_editing(&self) -> bool {
        self.read_state(|st| st.editing.is_some() || st.row_editing.is_some()).unwrap_or(false)
    }

    pub fn focused_cell(&self) -> Option<(usize, String)> {
        self.read_state(|st| {
            let (r, vc) = st.active_cell?;
            let cid = st.column_meta.get(vc).map(|m| m.id.clone()).or_else(|| {
                st.runtime_bridge
                    .as_ref()
                    .and_then(|b| (b.columns_info)(st).into_iter().filter(|c| c.visible).nth(vc).map(|c| c.id))
            })?;
            Some((r, cid))
        })
        .flatten()
    }

    pub fn set_focused_cell(&self, display_row: usize, col_id: &str, tx: &mut Tx) {
        let visual_col = self
            .displayed_columns()
            .iter()
            .position(|c| c.id == col_id)
            .or_else(|| self.columns().iter().position(|c| c.id == col_id));
        if let Some(vc) = visual_col {
            self.mutate_state(tx, |st| st.active_cell = Some((display_row, vc)));
        }
    }

    pub fn clear_focused_cell(&self, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.active_cell = None);
    }

    // ------------------------------------------------------------------
    // Refresh / flash / heights
    // ------------------------------------------------------------------

    pub fn flash_cells(&self, row_ids: &[String], col_ids: &[String], tx: &mut Tx) {
        if row_ids.is_empty() || col_ids.is_empty() || self.read_state(|_| ()).is_none() {
            return;
        }
        self.mutate_state(tx, |st| {
            let mut tracker = st.cell_changes.borrow_mut();
            for rid in row_ids {
                for cid in col_ids {
                    if !st.flash_disabled_cols.contains(cid) {
                        tracker.mark_flash(rid, cid);
                    }
                }
            }
        });
    }

    pub fn refresh_cells(&self, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            st.cached_projection = None;
            st.agg_cache = None;
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        });
    }

    pub fn reset_row_heights(&self, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            st.row_height_cache = None;
            st.row_heights_rev = st.row_heights_rev.wrapping_add(1).max(1);
        });
    }

    // ------------------------------------------------------------------
    // Filter & sort models
    // ------------------------------------------------------------------

    pub fn filter_model(&self) -> HashMap<String, GridMultiFilter> {
        self.read_state(|st| st.multi_filters.clone()).unwrap_or_default()
    }

    pub fn set_filter_model(&self, model: HashMap<String, GridMultiFilter>, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            st.multi_filters = model;
            st.cached_projection = None;
            st.invalidate_find();
        });
    }

    pub fn sort_model(&self) -> Vec<GridSortState> {
        self.read_state(|st| st.sorts.clone()).unwrap_or_default()
    }

    pub fn set_sort_model(&self, sorts: Vec<GridSortState>, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            st.sorts = sorts;
            st.cached_projection = None;
            st.invalidate_find();
        });
    }

    // ------------------------------------------------------------------
    // Scroll & side bar / tool panels
    // ------------------------------------------------------------------

    pub fn ensure_row_visible(&self, cx: &UiCtx, target: GridScrollTarget, align: GridScrollAlign, tx: &mut Tx) -> bool {
        ensure_row_visible(cx, &self.key, target, align, tx)
    }

    pub fn ensure_column_visible(&self, cx: &UiCtx, col_id: &str, tx: &mut Tx) -> bool {
        ensure_column_visible(cx, &self.key, col_id, tx)
    }

    pub fn vertical_pixel_range(&self) -> (f32, f32) {
        let sync = get_or_init_sync(&self.store, &self.scope, &format!("{}/scroll-sync", self.key));
        sync.vertical_pixel_range()
    }

    pub fn set_side_bar_visible(&self, visible: bool, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.side_bar_visible_override = Some(visible));
    }

    pub fn is_side_bar_visible(&self) -> bool {
        self.read_state(|st| {
            st.side_bar_visible_override
                .unwrap_or_else(|| st.runtime_bridge.as_ref().is_some_and(|b| b.side_bar_default_visible))
        })
        .unwrap_or(false)
    }

    pub fn open_tool_panel(&self, tab: GridPanelTab, tx: &mut Tx) {
        self.mutate_state(tx, |st| {
            st.panel_tab = tab;
            st.column_panel_open = true;
        });
    }

    pub fn close_tool_panel(&self, tx: &mut Tx) {
        self.mutate_state(tx, |st| st.column_panel_open = false);
    }

    pub fn is_tool_panel_open(&self, tab: &GridPanelTab) -> bool {
        self.read_state(|st| st.column_panel_open && &st.panel_tab == tab).unwrap_or(false)
    }

    // ------------------------------------------------------------------
    // Master-detail registry
    // ------------------------------------------------------------------

    pub fn detail_grid_info(&self, master_row_id: &str) -> Option<GridDetailGridInfo> {
        let (child_scope, child_key) = self.read_state(|st| st.detail_grids.get(master_row_id).cloned()).flatten()?;
        Some(GridDetailGridInfo {
            id: format!("detail_{master_row_id}"),
            master_row_id: master_row_id.to_owned(),
            handle: GridHandle::from_store(self.store.clone(), child_scope, child_key),
        })
    }

    pub fn for_each_detail_grid_info(&self, mut f: impl FnMut(&GridDetailGridInfo)) {
        let entries: Vec<(String, String, String)> = self
            .read_state(|st| {
                let mut v: Vec<_> = st
                    .detail_grids
                    .iter()
                    .map(|(rid, (cs, ck))| (rid.clone(), cs.clone(), ck.clone()))
                    .collect();
                v.sort_by(|a, b| a.0.cmp(&b.0));
                v
            })
            .unwrap_or_default();
        for (master_row_id, child_scope, child_key) in entries {
            let info = GridDetailGridInfo {
                id: format!("detail_{master_row_id}"),
                master_row_id,
                handle: GridHandle::from_store(self.store.clone(), child_scope, child_key),
            };
            f(&info);
        }
    }

    // ------------------------------------------------------------------
    // SSRM helpers
    // ------------------------------------------------------------------

    pub fn refresh_server_side(&self, cx: &UiCtx, route: Option<&[String]>, purge: bool, sa: StateAccess<'_>, tx: &mut Tx) {
        refresh_server_side(cx, &self.key, route, purge, sa, tx);
    }

    pub fn retry_server_side_loads(&self, cx: &UiCtx, tx: &mut Tx) -> usize {
        retry_server_side_loads(cx, &self.key, tx)
    }

    pub fn server_side_stats(&self, cx: &UiCtx) -> GridInfiniteStats {
        infinite_stats(cx, &self.key)
    }

    // ------------------------------------------------------------------
    // Structured schema introspection
    // ------------------------------------------------------------------

    pub fn schema(&self) -> GridSchema {
        let cols = self.columns();
        let (sort_model, rg, pivot_mode, detail_row_ids) = self
            .read_state(|st| {
                let mut dr: Vec<String> = st.detail_grids.keys().cloned().collect();
                dr.sort();
                (
                    st.sorts.clone(),
                    st.row_group_columns.clone().unwrap_or_default(),
                    st.pivot_mode,
                    dr,
                )
            })
            .unwrap_or_default();
        GridSchema {
            scope: self.scope.clone(),
            key: self.key.clone(),
            row_count: self.displayed_row_count(),
            columns: cols
                .into_iter()
                .map(|c| GridColumnSchema {
                    id: c.id,
                    title: c.title,
                    data_type: data_type_label(&c.data_type),
                    visible: c.visible,
                    pinned: c.pinned,
                    sortable: true,
                    filterable: c.filterable,
                    editable: c.editable,
                    locked_visible: c.locked_visible,
                    locked_pinned: c.locked_pinned,
                })
                .collect(),
            sort_model,
            row_group_columns: rg,
            pivot_mode,
            detail_row_ids,
        }
    }

    // ------------------------------------------------------------------
    // Delegation wrappers for existing free functions
    // ------------------------------------------------------------------

    pub fn pagination_go_to_page(&self, cx: &UiCtx, page: usize, tx: &mut Tx) { pagination_go_to_page(cx, &self.key, page, tx); }
    pub fn pagination_next_page(&self, cx: &UiCtx, tx: &mut Tx) { pagination_go_to_next_page(cx, &self.key, tx); }
    pub fn pagination_prev_page(&self, cx: &UiCtx, tx: &mut Tx) { pagination_go_to_previous_page(cx, &self.key, tx); }
    pub fn pagination_set_page_size(&self, cx: &UiCtx, size: usize, tx: &mut Tx) { pagination_set_page_size(cx, &self.key, size, tx); }
    pub fn pagination_current_page(&self, cx: &UiCtx) -> usize { pagination_current_page(cx, &self.key) }
    pub fn pagination_total_pages(&self, cx: &UiCtx) -> usize { pagination_total_pages(cx, &self.key) }

    pub fn find_set_query(&self, cx: &UiCtx, q: &str, tx: &mut Tx) { find_set_search_value(cx, &self.key, q, tx); }
    pub fn find_set_query_with_sa(&self, cx: &UiCtx, q: &str, sa: StateAccess<'_>, tx: &mut Tx) {
        find_set_search_value(cx, &self.key, q, tx);
        fire_find_changed_if_bound(&self.store, &self.scope, &self.key, sa, tx);
    }
    pub fn find_clear(&self, cx: &UiCtx, tx: &mut Tx) { find_clear_active(cx, &self.key, tx); }
    pub fn find_next(&self, cx: &UiCtx, tx: &mut Tx) -> Option<usize> {
        find_next(cx, &self.key, tx);
        find_state(cx, &self.key).active_match
    }
    pub fn find_previous(&self, cx: &UiCtx, tx: &mut Tx) -> Option<usize> {
        find_previous(cx, &self.key, tx);
        find_state(cx, &self.key).active_match
    }
    pub fn find_go_to(&self, cx: &UiCtx, idx: usize, tx: &mut Tx) -> bool { find_go_to(cx, &self.key, idx, tx) }
    pub fn find_state(&self, cx: &UiCtx) -> GridFindState { find_state(cx, &self.key) }

    pub fn start_batch_edit(&self, cx: &UiCtx, tx: &mut Tx) -> bool { start_batch_edit(cx, &self.key, tx) }
    pub fn start_batch_edit_with_sa(&self, cx: &UiCtx, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        crate::data_grid::interact::batch::start_batch_edit_with_sa(cx, &self.key, sa, tx)
    }
    pub fn is_batch_editing(&self, cx: &UiCtx) -> bool { is_batch_editing(cx, &self.key) }
    pub fn batch_edits(&self, cx: &UiCtx) -> Vec<GridBatchEdit> { batch_edits(cx, &self.key) }
    pub fn revert_batch_edit(&self, cx: &UiCtx, orig_idx: usize, col_id: &str, tx: &mut Tx) -> bool {
        revert_batch_edit(cx, &self.key, orig_idx, col_id, tx)
    }
    pub fn cancel_batch_edit(&self, cx: &UiCtx, tx: &mut Tx) -> bool { cancel_batch_edit(cx, &self.key, tx) }
    pub fn cancel_batch_edit_with_sa(&self, cx: &UiCtx, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        let had = cancel_batch_edit(cx, &self.key, tx);
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_batch_stopped.clone())).flatten();
        if let Some(cb) = cb { cb(sa, tx); }
        had
    }
    pub fn commit_batch_edit(&self, cx: &UiCtx, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        commit_batch_edit(cx, &self.key, sa, tx)
    }
    pub fn notify_async_flushed(
        &self,
        res: &crate::data_grid::model::transaction::GridTransactionResult,
        sa: StateAccess<'_>,
        tx: &mut Tx,
    ) {
        let cb = self.read_state(|st| st.runtime_bridge.as_ref().and_then(|b| b.fire_async_flushed.clone())).flatten();
        if let Some(cb) = cb { cb(sa, res, tx); }
    }

    pub fn undo(&self, cx: &UiCtx, sa: StateAccess<'_>, tx: &mut Tx) -> bool { undo_cell_editing(cx, &self.key, sa, tx) }
    pub fn redo(&self, cx: &UiCtx, sa: StateAccess<'_>, tx: &mut Tx) -> bool { redo_cell_editing(cx, &self.key, sa, tx) }
    pub fn can_undo(&self, cx: &UiCtx) -> bool { undo_stack_size(cx, &self.key) > 0 }
    pub fn can_redo(&self, cx: &UiCtx) -> bool { redo_stack_size(cx, &self.key) > 0 }
    pub fn clear_undo_stack(&self, cx: &UiCtx) { clear_undo_redo_stacks(cx, &self.key); }

    pub fn cell_ranges(&self, cx: &UiCtx) -> Vec<GridCellRange> { cell_ranges(cx, &self.key) }
    pub fn add_cell_range(&self, cx: &UiCtx, range: GridCellRange, tx: &mut Tx) { add_cell_range(cx, &self.key, range, tx); }
    pub fn clear_range_selection(&self, cx: &UiCtx, tx: &mut Tx) { clear_range_selection(cx, &self.key, tx); }

    pub fn snapshot_state(&self, cx: &UiCtx) -> GridState { snapshot_grid_state(cx, &self.key) }
    pub fn apply_state(&self, cx: &UiCtx, state: &GridState, tx: &mut Tx) { apply_grid_state(cx, &self.key, state, tx); }
    pub fn apply_state_with_sa(&self, cx: &UiCtx, state: &GridState, sa: StateAccess<'_>, tx: &mut Tx) {
        apply_grid_state(cx, &self.key, state, tx);
        fire_state_updated_if_bound(&self.store, &self.scope, &self.key, sa, tx);
    }
    pub fn snapshot_column_state(&self, cx: &UiCtx) -> GridColumnState { snapshot_column_state(cx, &self.key) }

    pub fn row_group_columns(&self, cx: &UiCtx) -> Vec<String> { row_group_columns(cx, &self.key) }
    pub fn set_row_group_columns(&self, cx: &UiCtx, cols: Vec<String>, tx: &mut Tx) { set_row_group_columns(cx, &self.key, cols, tx); }
    pub fn is_pivot_mode(&self, cx: &UiCtx) -> bool { is_pivot_mode(cx, &self.key) }
    pub fn set_pivot_mode(&self, cx: &UiCtx, enabled: bool, tx: &mut Tx) { set_pivot_mode(cx, &self.key, enabled, tx); }
    pub fn set_pivot_columns(&self, cx: &UiCtx, cols: Vec<String>, tx: &mut Tx) { set_pivot_columns(cx, &self.key, cols, tx); }
    pub fn set_value_columns(&self, cx: &UiCtx, vals: Vec<GridAggregation>, tx: &mut Tx) { set_value_columns(cx, &self.key, vals, tx); }

    pub fn get_note(&self, cx: &UiCtx, row_id: &str, col_id: &str) -> Option<GridNote> { get_note(cx, &self.key, row_id, col_id) }
    pub fn set_note(&self, cx: &UiCtx, row_id: &str, col_id: &str, note: Option<GridNote>, tx: &mut Tx) {
        set_note(cx, &self.key, row_id, col_id, note, tx);
    }
    pub fn refresh_notes(&self, cx: &UiCtx, tx: &mut Tx) { refresh_notes(cx, &self.key, tx); }

    pub fn create_range_chart(&self, cx: &UiCtx, kind: GridChartKind, tx: &mut Tx) -> bool {
        create_range_chart(cx, &self.key, kind, tx)
    }
    pub fn create_range_chart_with_sa(&self, cx: &UiCtx, kind: GridChartKind, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
        let ok = create_range_chart(cx, &self.key, kind, tx);
        let src = self.read_state(|st| st.active_chart.as_ref().and_then(|c| c.source_range)).flatten();
        fire_chart_event_if_bound(
            &self.store, &self.scope, &self.key,
            &crate::data_grid::types::GridChartEvent {
                kind: crate::data_grid::types::GridChartEventKind::Created,
                chart_kind: kind,
                source_range: src,
            },
            sa, tx,
        );
        ok
    }
    pub fn close_chart(&self, cx: &UiCtx, tx: &mut Tx) { close_grid_chart(cx, &self.key, tx); }

    pub fn register_row_drop_zone(&self, zone: GridRowDropZone) {
        register_drop_zone_in_store(&self.store, &self.key, zone);
    }
    pub fn unregister_row_drop_zone(&self, target_grid_key: &str) {
        unregister_drop_zone_in_store(&self.store, &self.key, target_grid_key);
    }
}
