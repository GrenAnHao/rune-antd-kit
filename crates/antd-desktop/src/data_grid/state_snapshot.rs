//! Full-grid serializable state snapshot (`GridState`): extends column layout & sorting with
//! filters, floating/multi/advanced/quick filters, row groups, live pivot mode, expansion sets,
//! stable `selected_row_ids`, pagination, and active chart.

use std::collections::{BTreeSet, HashMap, HashSet};
use serde::{Deserialize, Serialize};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use rune::Tx;
use crate::data_grid::model::column::GridColumnStateEntry;
use crate::data_grid::model::row_model::GridAggregation;
use crate::data_grid::query::filter_expr::GridMultiFilter;
use crate::data_grid::state::{apply_column_state_entries, update_grid_state};
use crate::data_grid::types::GridSortState;
use crate::data_grid::view::charts::GridChartKind;
use crate::data_grid::view::range_chart::GridActiveChart;
use crate::data_grid::GridStoreState;

/// Unified serializable snapshot covering layout, analysis, filtering, expansion, pagination,
/// selection, and chart state for a [`VirtualDataGrid`](crate::data_grid::VirtualDataGrid).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GridState {
    #[serde(default)] pub columns: Vec<GridColumnStateEntry>,
    #[serde(default)] pub sorts: Vec<GridSortState>,
    #[serde(default)] pub filters: HashMap<String, Vec<String>>,
    #[serde(default)] pub floating_filters: HashMap<String, String>,
    #[serde(default)] pub multi_filters: HashMap<String, GridMultiFilter>,
    #[serde(default)] pub advanced_filter: String,
    #[serde(default)] pub quick_filter: String,
    #[serde(default)] pub row_groups: Vec<String>,
    #[serde(default)] pub pivot_mode: bool,
    #[serde(default)] pub pivot_columns: Vec<String>,
    #[serde(default)] pub value_columns: Vec<GridAggregation>,
    #[serde(default)] pub expanded_groups: BTreeSet<String>,
    #[serde(default)] pub expanded_tree: BTreeSet<String>,
    #[serde(default)] pub collapsed_tree: BTreeSet<String>,
    #[serde(default)] pub expanded_detail: BTreeSet<String>,
    #[serde(default)] pub selected_row_ids: Vec<String>,
    #[serde(default)] pub pagination_page: usize,
    #[serde(default)] pub pagination_page_size: Option<usize>,
    #[serde(default)] pub active_chart: Option<GridChartKind>,
}

impl GridState {
    pub fn to_json(&self) -> Result<String, serde_json::Error> { serde_json::to_string(self) }
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> { serde_json::from_str(json) }
}

/// Captures the full persistent state of `grid_key`.
pub fn snapshot_grid_state(cx: &UiCtx, grid_key: &str) -> GridState {
    let Some(st) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) else { return GridState::default(); };
    snapshot_from_state(&st)
}

pub(crate) fn snapshot_from_state(st: &GridStoreState) -> GridState {
    GridState {
        columns: (*st.column_meta).clone(), sorts: st.sorts.clone(), filters: st.filters.clone(),
        floating_filters: st.floating_filters.clone(), multi_filters: st.multi_filters.clone(),
        advanced_filter: st.advanced_filter.clone(), quick_filter: st.quick_filter.clone(),
        row_groups: st.row_group_columns.clone().unwrap_or_default(), pivot_mode: st.pivot_mode,
        pivot_columns: st.pivot_columns.clone(), value_columns: st.value_columns.clone(),
        expanded_groups: st.expanded_groups.iter().cloned().collect(),
        expanded_tree: st.expanded_tree.iter().cloned().collect(),
        collapsed_tree: st.collapsed_tree.iter().cloned().collect(),
        expanded_detail: st.expanded_detail.iter().cloned().collect(),
        selected_row_ids: st.row_selection.selected_ids().iter().cloned().collect(),
        pagination_page: st.pagination_page, pagination_page_size: st.pagination_page_size,
        active_chart: st.active_chart.as_ref().map(|c| c.kind),
    }
}

/// Applies a [`GridState`] snapshot onto `grid_key`'s store entry and schedules an instant redraw.
pub fn apply_grid_state(cx: &UiCtx, grid_key: &str, snapshot: &GridState, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        apply_grid_state_to_store(st, snapshot);
    });
    tx.instant();
}

pub(crate) fn apply_grid_state_to_store(st: &mut GridStoreState, snapshot: &GridState) {
    if !snapshot.columns.is_empty() { apply_column_state_entries(st, &snapshot.columns); }
    st.sorts = snapshot.sorts.clone();
    st.filters = snapshot.filters.clone();
    st.floating_filters = snapshot.floating_filters.clone();
    st.multi_filters = snapshot.multi_filters.clone();
    st.advanced_filter = snapshot.advanced_filter.clone();
    st.quick_filter = snapshot.quick_filter.clone();
    st.row_group_columns = (!snapshot.row_groups.is_empty()).then(|| snapshot.row_groups.clone());
    st.pivot_mode = snapshot.pivot_mode;
    st.pivot_columns = snapshot.pivot_columns.clone();
    st.value_columns = snapshot.value_columns.clone();
    st.expanded_groups = snapshot.expanded_groups.iter().cloned().collect::<HashSet<_>>();
    st.expanded_tree = snapshot.expanded_tree.iter().cloned().collect::<HashSet<_>>();
    st.collapsed_tree = snapshot.collapsed_tree.iter().cloned().collect::<HashSet<_>>();
    st.expanded_detail = snapshot.expanded_detail.iter().cloned().collect::<HashSet<_>>();
    st.row_selection.set_selected_ids(snapshot.selected_row_ids.iter().cloned());
    st.pagination_page = snapshot.pagination_page;
    st.pagination_page_size = snapshot.pagination_page_size;
    st.active_chart = snapshot.active_chart.map(|kind| GridActiveChart { kind, source_range: None, title: String::new() });
    st.cached_projection = None;
    st.agg_cache = None;
    st.invalidate_find();
}
