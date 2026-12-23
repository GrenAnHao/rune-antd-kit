//! AG Grid Enterprise Batch Edit staging, revert, cancel, and atomic commit.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::data_grid::interact::undo_redo::{GridCellChange, record_batch_commit};
use crate::data_grid::state::update_grid_state;
use crate::data_grid::{GridStoreState, grid_focus_key};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridBatchEdit {
    pub row_id: String,
    pub orig_idx: usize,
    pub column_id: String,
    pub text: String,
}

pub fn start_batch_edit(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> bool {
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| st.batch_editing = true);
    tx.instant();
    true
}

pub(in crate::data_grid) fn start_batch_edit_with_sa(cx: &UiCtx, grid_key: &str, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let cb = update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| st.batch_editing = true)
        .runtime_bridge.and_then(|b| b.fire_batch_started);
    if let Some(cb) = cb { cb(sa, tx); }
    tx.instant();
    true
}

pub fn is_batch_editing(cx: &UiCtx, grid_key: &str) -> bool {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).is_some_and(|st| st.batch_editing)
}

fn sorted_batch_edits(state: &GridStoreState) -> Vec<GridBatchEdit> {
    let mut edits: Vec<_> = state.batch_edits.borrow().values().flat_map(|cols| cols.values().cloned()).collect();
    edits.sort_by(|a, b| (a.orig_idx, &a.column_id).cmp(&(b.orig_idx, &b.column_id)));
    edits
}

pub fn batch_edits(cx: &UiCtx, grid_key: &str) -> Vec<GridBatchEdit> {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key).map_or_else(Vec::new, |st| sorted_batch_edits(&st))
}

pub(crate) fn reset_batch_state(st: &mut GridStoreState) -> bool {
    let had = st.batch_editing || st.batch_edits.borrow().values().any(|m| !m.is_empty());
    st.batch_editing = false;
    st.editing = None;
    st.row_editing = None;
    st.col_window.pinned_col = None;
    st.batch_edits.borrow_mut().clear();
    st.batch_originals.borrow_mut().clear();
    st.find_cache_version = st.find_cache_version.wrapping_add(1);
    st.cached_projection = None;
    st.agg_cache = None;
    had
}

pub fn revert_batch_edit(cx: &UiCtx, grid_key: &str, orig_idx: usize, col_id: &str, tx: &mut Tx) -> bool {
    let mut removed = false;
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        let mut map = st.batch_edits.borrow_mut();
        if let Some(cols) = map.get_mut(&orig_idx) && cols.remove(col_id).is_some() {
            removed = true;
            if cols.is_empty() { map.remove(&orig_idx); }
        }
        drop(map);
        if removed {
            st.batch_originals.borrow_mut().remove(&(orig_idx, col_id.to_owned()));
            st.find_cache_version = st.find_cache_version.wrapping_add(1);
        }
    });
    if removed { tx.instant(); }
    removed
}

pub fn cancel_batch_edit(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> bool {
    let mut had = false;
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| had = reset_batch_state(st));
    tx.focus(grid_focus_key(grid_key), false);
    tx.instant();
    had
}

pub fn commit_batch_edit(cx: &UiCtx, grid_key: &str, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    commit_batch_store(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, sa, tx)
}

pub(crate) fn commit_batch_store(
    store: &WidgetStore, scope: &str, grid_key: &str, mode: SelectionMode,
    mut sa: StateAccess<'_>, tx: &mut Tx,
) -> bool {
    let Some(state) = store.get::<GridStoreState>(scope, grid_key) else { return false };
    let edits = sorted_batch_edits(&state);
    let was_batch = state.batch_editing;
    let (callback, value_setter, stopped_cb) = (
        state.batch_on_change.as_ref().map(|c| Rc::clone(&c.cb)),
        state.stored_value_setter.as_ref().map(|s| Rc::clone(&s.0)),
        state.runtime_bridge.as_ref().and_then(|b| b.fire_batch_stopped.clone()),
    );
    let originals = state.batch_originals.borrow().clone();
    let undo_changes: Vec<GridCellChange> = edits.iter().filter_map(|edit| {
        let old_value = originals.get(&(edit.orig_idx, edit.column_id.clone())).cloned().unwrap_or_default();
        (old_value != edit.text).then(|| GridCellChange {
            orig_idx: edit.orig_idx, row_id: edit.row_id.clone(), column_id: edit.column_id.clone(),
            old_value, new_value: edit.text.clone(),
        })
    }).collect();
    update_grid_state(store, scope, grid_key, mode, |st| {
        if st.enable_cell_formulas {
            for e in &edits { st.sync_cell_formula(e.orig_idx, &e.column_id, &e.text); }
        }
        reset_batch_state(st);
    });
    record_batch_commit(store, scope, grid_key, undo_changes);
    for edit in &edits {
        if let Some(ref setter) = value_setter { let _ = setter(edit.orig_idx, &edit.column_id, &edit.text); }
        if let Some(ref cb) = callback { cb(sa.reborrow(), edit.orig_idx, &edit.column_id, &edit.text, tx); }
    }
    if let Some(cb) = stopped_cb { cb(sa, tx); }
    tx.focus(grid_focus_key(grid_key), false);
    tx.instant();
    was_batch || !edits.is_empty()
}

pub(crate) fn batch_pending_count(edits: &Rc<RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>) -> usize {
    edits.borrow().values().map(HashMap::len).sum()
}
