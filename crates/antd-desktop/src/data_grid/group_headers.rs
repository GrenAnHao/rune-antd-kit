//! Column-group header row layout for clipboard and CSV exports (AG Grid
//! `createExportHeaderLayout` parity: one row per nested group level, group labels on the first
//! exported column of each contiguous leaf span, blank filler cells for spanned columns).

use std::collections::HashSet;

use rune::Tx;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use super::column::{GridColumn, GridColumnGroupShow};
use super::state::update_grid_state;
use super::{GridColumnGroup, GridShared, GridStoreState};

/// Returns whether the column group `group_id` is currently expanded in `grid_key`
/// (defaults to `true` when never toggled explicitly).
pub fn is_column_group_opened(cx: &UiCtx, grid_key: &str, group_id: &str) -> bool {
    cx.store()
        .read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| {
            st.column_group_opened.get(group_id).copied().unwrap_or(true)
        })
        .unwrap_or(true)
}

/// Sets the expanded/collapsed state of column group `group_id` in `grid_key`.
pub fn set_column_group_opened(
    cx: &UiCtx,
    grid_key: &str,
    group_id: &str,
    opened: bool,
    tx: &mut Tx,
) {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.column_group_opened.insert(group_id.to_owned(), opened);
    });
    tx.instant();
}

/// Returns `true` if `group` contains any descendant leaf marked `Open` or `Closed`.
pub(super) fn is_group_expandable<T: 'static>(
    group: &GridColumnGroup,
    all_columns: &[GridColumn<T>],
) -> bool {
    let mut leaves = Vec::new();
    group.collect_leaf_ids(&mut leaves);
    leaves.iter().any(|id| {
        all_columns
            .iter()
            .find(|c| &c.id == id)
            .is_some_and(|c| c.column_group_show != GridColumnGroupShow::Always)
    })
}

/// Computes the effective open state for `group` using `state.column_group_opened` or its default.
pub(super) fn group_is_open(group: &GridColumnGroup, state: &GridStoreState) -> bool {
    state
        .column_group_opened
        .get(&group.id)
        .copied()
        .unwrap_or(group.open_by_default)
}

/// Returns the set of column IDs currently hidden due to collapsed/expanded column groups.
pub(super) fn hidden_by_column_groups<T: 'static>(
    groups: &[GridColumnGroup],
    all_columns: &[GridColumn<T>],
    state: &GridStoreState,
) -> HashSet<String> {
    fn walk<T: 'static>(
        g: &GridColumnGroup,
        all_columns: &[GridColumn<T>],
        state: &GridStoreState,
        out: &mut HashSet<String>,
    ) {
        let open = group_is_open(g, state);
        for id in &g.column_ids {
            if let Some(col) = all_columns.iter().find(|c| &c.id == id) {
                match col.column_group_show {
                    GridColumnGroupShow::Open if !open => {
                        out.insert(id.clone());
                    }
                    GridColumnGroupShow::Closed if open => {
                        out.insert(id.clone());
                    }
                    _ => {}
                }
            }
        }
        for child in &g.children {
            walk(child, all_columns, state, out);
        }
    }
    let mut hidden = HashSet::new();
    for g in groups {
        walk(g, all_columns, state, &mut hidden);
    }
    hidden
}

struct LevelGroup<'a> {
    group: &'a GridColumnGroup,
    level: usize,
}

fn collect_level_groups<'a>(
    groups: &'a [GridColumnGroup],
    level: usize,
    exported_ids: &[&str],
    out: &mut Vec<LevelGroup<'a>>,
) {
    for group in groups {
        let mut leaves = Vec::new();
        group.collect_leaf_ids(&mut leaves);
        if !leaves.iter().any(|id| exported_ids.contains(&id.as_str())) {
            continue;
        }
        out.push(LevelGroup { group, level });
        collect_level_groups(&group.children, level + 1, exported_ids, out);
    }
}

/// Builds one row per used group level for the exported visual column indices `col_indices`.
/// Returns an empty vector when no group overlaps the exported columns.
pub(crate) fn build_group_header_rows<T: 'static>(
    shared: &GridShared<T>,
    col_indices: &[usize],
) -> Vec<Vec<String>> {
    if col_indices.is_empty() || shared.column_groups.is_empty() {
        return Vec::new();
    }
    let exported_ids: Vec<&str> = col_indices
        .iter()
        .filter_map(|&ci| shared.columns.get(ci))
        .map(|c| c.def.id.as_str())
        .collect();
    if exported_ids.len() != col_indices.len() {
        return Vec::new();
    }
    let mut groups = Vec::new();
    collect_level_groups(&shared.column_groups, 0, &exported_ids, &mut groups);
    let Some(max_level) = groups.iter().map(|g| g.level).max() else {
        return Vec::new();
    };
    let mut rows = vec![vec![String::new(); col_indices.len()]; max_level + 1];
    for entry in groups {
        let mut leaves = Vec::new();
        entry.group.collect_leaf_ids(&mut leaves);
        let positions: Vec<usize> = exported_ids
            .iter()
            .enumerate()
            .filter(|(_, id)| leaves.iter().any(|leaf| leaf == **id))
            .map(|(pos, _)| pos)
            .collect();
        if positions.is_empty() {
            continue;
        }
        let label = entry
            .group
            .title
            .search_text()
            .unwrap_or(entry.group.id.as_str())
            .to_owned();
        let mut i = 0;
        while i < positions.len() {
            let start = positions[i];
            let mut j = i;
            while j + 1 < positions.len() && positions[j + 1] == positions[j] + 1 {
                j += 1;
            }
            if let Some(cell) = rows[entry.level].get_mut(start) {
                *cell = label.clone();
            }
            i = j + 1;
        }
    }
    rows
}
