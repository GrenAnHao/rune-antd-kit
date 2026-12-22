//! AG Grid Enterprise Batch Edit subset: stage multiple cell/range edits while batch mode is active,
//! render pending values as dirty cells, then commit all staged edits through `on_cell_change`
//! callbacks or discard them with cancel.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{StateAccess, Tx};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use super::state::update_grid_state;
use super::{GridStoreState, grid_focus_key};

/// One staged cell edit captured during batch editing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridBatchEdit {
    pub row_id: String,
    pub orig_idx: usize,
    pub column_id: String,
    pub text: String,
}

/// Enables batch edit mode for `grid_key` (AG Grid `startBatchEdit` API parity).
pub fn start_batch_edit(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> bool {
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            st.batch_editing = true;
        },
    );
    tx.instant();
    true
}

/// Returns whether batch edit mode is currently active for `grid_key` (`isBatchEditing` parity).
pub fn is_batch_editing(cx: &UiCtx, grid_key: &str) -> bool {
    cx.store()
        .get::<GridStoreState>(cx.scope(), grid_key)
        .is_some_and(|st| st.batch_editing)
}

fn sorted_batch_edits(state: &GridStoreState) -> Vec<GridBatchEdit> {
    let mut edits: Vec<GridBatchEdit> = state.batch_edits.borrow().values()
        .flat_map(|cols| cols.values().cloned()).collect();
    edits.sort_by(|a, b| (a.orig_idx, &a.column_id).cmp(&(b.orig_idx, &b.column_id)));
    edits
}

/// Returns a deterministic snapshot of staged batch edits (sorted by row/column).
pub fn batch_edits(cx: &UiCtx, grid_key: &str) -> Vec<GridBatchEdit> {
    let Some(st) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) else {
        return Vec::new();
    };
    sorted_batch_edits(&st)
}

/// Clears staged edits/editing overlays and invalidates dependent caches; returns whether batch
/// editing was active or had pending edits.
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

/// Discards all staged edits and exits batch edit mode (`cancelBatchEdit` parity).
pub fn cancel_batch_edit(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> bool {
    let mut had = false;
    update_grid_state(
        cx.store(),
        cx.scope(),
        grid_key,
        SelectionMode::Multiple,
        |st| {
            had = reset_batch_state(st);
        },
    );
    tx.focus(grid_focus_key(grid_key), false);
    tx.instant();
    had
}

/// Commits all staged edits through `on_cell_change` and exits batch edit mode
/// (`commitBatchEdit` parity). Requires the active handler state handle for state-erased callbacks.
pub fn commit_batch_edit(
    cx: &UiCtx,
    grid_key: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    commit_batch_store(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, sa, tx)
}

pub(crate) fn commit_batch_store(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    mode: SelectionMode,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(state) = store.get::<GridStoreState>(scope, grid_key) else {
        return false;
    };
    let edits = sorted_batch_edits(&state);
    let was_batch = state.batch_editing;
    let callback = state.batch_on_change.as_ref().map(|c| Rc::clone(&c.cb));
    let originals = state.batch_originals.borrow().clone();
    let undo_changes: Vec<super::undo_redo::GridCellChange> = edits
        .iter()
        .filter_map(|edit| {
            let old_value = originals
                .get(&(edit.orig_idx, edit.column_id.clone()))
                .cloned()
                .unwrap_or_default();
            (old_value != edit.text).then(|| super::undo_redo::GridCellChange {
                orig_idx: edit.orig_idx,
                row_id: edit.row_id.clone(),
                column_id: edit.column_id.clone(),
                old_value,
                new_value: edit.text.clone(),
            })
        })
        .collect();

    update_grid_state(store, scope, grid_key, mode, |st| {
        reset_batch_state(st);
    });
    super::undo_redo::record_batch_commit(store, scope, grid_key, undo_changes);
    if let Some(cb) = callback {
        for edit in &edits {
            cb(sa.reborrow(), edit.orig_idx, &edit.column_id, &edit.text, tx);
        }
    }
    tx.focus(grid_focus_key(grid_key), false);
    tx.instant();
    was_batch || !edits.is_empty()
}

/// Internal helper used by the footer batch bar (clears and commits using already-held state).
#[allow(clippy::too_many_arguments)]
pub(crate) fn batch_pending_count(
    edits: &Rc<std::cell::RefCell<HashMap<usize, HashMap<String, GridBatchEdit>>>>,
) -> usize {
    edits.borrow().values().map(HashMap::len).sum()
}
