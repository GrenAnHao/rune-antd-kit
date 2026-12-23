//! Column-group expansion queries and export header-row layout.

use std::collections::HashSet;

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use crate::data_grid::model::column::{GridColumn, GridColumnGroupShow};
use crate::data_grid::state::update_grid_state;
use crate::data_grid::{GridColumnGroup, GridShared, GridStoreState};

pub fn is_column_group_opened(cx: &UiCtx, grid_key: &str, group_id: &str) -> bool {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| {
        st.column_group_opened.get(group_id).copied().unwrap_or(true)
    }).unwrap_or(true)
}

pub fn set_column_group_opened(cx: &UiCtx, grid_key: &str, group_id: &str, opened: bool, tx: &mut Tx) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.column_group_opened.insert(group_id.to_owned(), opened);
    });
    tx.instant();
}

pub(in crate::data_grid) fn is_group_expandable<T: 'static>(group: &GridColumnGroup, all_columns: &[GridColumn<T>]) -> bool {
    let mut leaves = Vec::new();
    group.collect_leaf_ids(&mut leaves);
    leaves.iter().any(|id| all_columns.iter().find(|c| &c.id == id).is_some_and(|c| c.column_group_show != GridColumnGroupShow::Always))
}

pub(in crate::data_grid) fn group_is_open(group: &GridColumnGroup, state: &GridStoreState) -> bool {
    state.column_group_opened.get(&group.id).copied().unwrap_or(group.open_by_default)
}

pub(in crate::data_grid) fn hidden_by_column_groups<T: 'static>(
    groups: &[GridColumnGroup], all_columns: &[GridColumn<T>], state: &GridStoreState,
) -> HashSet<String> {
    fn walk<T: 'static>(g: &GridColumnGroup, all: &[GridColumn<T>], st: &GridStoreState, out: &mut HashSet<String>) {
        let open = group_is_open(g, st);
        for id in &g.column_ids {
            if let Some(col) = all.iter().find(|c| &c.id == id) {
                match col.column_group_show {
                    GridColumnGroupShow::Open if !open => { out.insert(id.clone()); }
                    GridColumnGroupShow::Closed if open => { out.insert(id.clone()); }
                    _ => {}
                }
            }
        }
        for child in &g.children { walk(child, all, st, out); }
    }
    let mut hidden = HashSet::new();
    for g in groups { walk(g, all_columns, state, &mut hidden); }
    hidden
}

pub(crate) fn build_group_header_rows<T: 'static>(shared: &GridShared<T>, col_indices: &[usize]) -> Vec<Vec<String>> {
    if col_indices.is_empty() || shared.column_groups.is_empty() { return Vec::new(); }
    let exported_ids: Vec<&str> = col_indices.iter().filter_map(|&ci| shared.columns.get(ci)).map(|c| c.def.id.as_str()).collect();
    if exported_ids.len() != col_indices.len() { return Vec::new(); }
    fn collect<'a>(gs: &'a [GridColumnGroup], level: usize, ids: &[&str], out: &mut Vec<(&'a GridColumnGroup, usize)>) {
        for g in gs {
            let mut leaves = Vec::new();
            g.collect_leaf_ids(&mut leaves);
            if !leaves.iter().any(|id| ids.contains(&id.as_str())) { continue; }
            out.push((g, level));
            collect(&g.children, level + 1, ids, out);
        }
    }
    let mut groups = Vec::new();
    collect(&shared.column_groups, 0, &exported_ids, &mut groups);
    let Some(max_level) = groups.iter().map(|(_, l)| *l).max() else { return Vec::new(); };
    let mut rows = vec![vec![String::new(); col_indices.len()]; max_level + 1];
    for (group, level) in groups {
        let mut leaves = Vec::new();
        group.collect_leaf_ids(&mut leaves);
        let positions: Vec<usize> = exported_ids.iter().enumerate()
            .filter(|(_, id)| leaves.iter().any(|leaf| leaf == **id)).map(|(pos, _)| pos).collect();
        let label = group.title.search_text().unwrap_or(group.id.as_str()).to_owned();
        let mut i = 0;
        while i < positions.len() {
            let start = positions[i];
            let mut j = i;
            while j + 1 < positions.len() && positions[j + 1] == positions[j] + 1 { j += 1; }
            if let Some(cell) = rows[level].get_mut(start) { *cell = label.clone(); }
            i = j + 1;
        }
    }
    rows
}
