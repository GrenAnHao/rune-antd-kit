//! AG Grid Community Undo/Redo cell editing stack (`undoRedoCellEditing` /
//! `undoRedoCellEditingLimit` parity): captures atomic single-cell, full-row, paste, cut, clear,
//! fill, and batch-commit operations and replays them through `on_cell_change` without recording
//! recursive undo entries.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use rune::{StateAccess, Tx, TxHandler};

use antd_primitives::context::UiCtx;
use antd_primitives::icons;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::context_menu::ContextMenuItem;
use crate::locale::DataGridLocale;

use super::state::update_grid_state;
use super::{GridShared, GridStoreState};

/// Default maximum undo/redo history depth (`undoRedoCellEditingLimit`).
pub(crate) const DEFAULT_UNDO_REDO_LIMIT: usize = 20;

/// One reversible cell mutation stored in a [`GridUndoAction`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridCellChange {
    pub orig_idx: usize,
    pub row_id: String,
    pub column_id: String,
    pub old_value: String,
    pub new_value: String,
}

/// Atomic undo/redo transaction covering one or more cell mutations and the selection range.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridUndoAction {
    pub changes: Vec<GridCellChange>,
    pub initial_range: Option<((usize, usize), (usize, usize))>,
    pub final_range: Option<((usize, usize), (usize, usize))>,
    pub initial_active: Option<(usize, usize)>,
    pub final_active: Option<(usize, usize)>,
}

impl GridUndoAction {
    /// Returns `true` when the action contains no effective changes.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

/// Reverts the most recent undoable editing action for `grid_key`.
pub fn undo_cell_editing(
    cx: &UiCtx,
    grid_key: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    apply_undo_redo_store(cx.store(), cx.scope(), grid_key, false, sa, tx)
}

/// Re-applies the most recently undone editing action for `grid_key`.
pub fn redo_cell_editing(
    cx: &UiCtx,
    grid_key: &str,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    apply_undo_redo_store(cx.store(), cx.scope(), grid_key, true, sa, tx)
}

/// Returns the current number of entries on the undo stack for `grid_key`.
pub fn undo_stack_size(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store()
        .read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.undo_stack.borrow().len())
        .unwrap_or(0)
}

/// Returns the current number of entries on the redo stack for `grid_key`.
pub fn redo_stack_size(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store()
        .read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.redo_stack.borrow().len())
        .unwrap_or(0)
}

/// Clears both undo and redo stacks for `grid_key`.
pub fn clear_undo_redo_stacks(cx: &UiCtx, grid_key: &str) {
    let _ = cx.store().update(
        cx.scope(),
        grid_key,
        || GridStoreState::new(SelectionMode::Multiple),
        |st| {
            st.undo_stack.borrow_mut().clear();
            st.redo_stack.borrow_mut().clear();
        },
    );
}

/// Pushes an atomic action onto `undo_stack`, clearing `redo_stack` and evicting the oldest
/// entry when `undo_redo_limit` is exceeded.
pub(crate) fn push_action(st: &GridStoreState, mut action: GridUndoAction) {
    if !st.undo_redo_enabled || st.batch_editing {
        return;
    }
    action.changes.retain(|c| c.old_value != c.new_value);
    if action.changes.is_empty() {
        return;
    }
    let limit = st.undo_redo_limit.max(1);
    let mut undo = st.undo_stack.borrow_mut();
    while undo.len() >= limit {
        undo.pop_front();
    }
    undo.push_back(action);
    st.redo_stack.borrow_mut().clear();
}

/// Records an atomic action for `shared` (no-op when disabled, empty, or in batch mode).
pub(crate) fn record_action<T: 'static>(shared: &GridShared<T>, action: GridUndoAction) {
    if !shared.undo_redo_enabled || action.changes.is_empty() {
        return;
    }
    let _ = shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            push_action(st, action);
        });
}

/// Records a batch-commit transaction after `batch_editing` has been cleared.
pub(crate) fn record_batch_commit(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    changes: Vec<GridCellChange>,
) {
    if changes.is_empty() {
        return;
    }
    let _ = store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
        if !st.undo_redo_enabled {
            return;
        }
        let action = GridUndoAction {
            changes,
            initial_range: st.cell_range,
            final_range: st.cell_range,
            initial_active: st.active_cell,
            final_active: st.active_cell,
        };
        push_action(st, action);
    });
}

/// Captures pre-edit cell snapshot for a `(display_row, visual_col)` pair before emitting changes.
pub(crate) fn snapshot_cell_change<T: 'static>(
    shared: &GridShared<T>,
    display_idx: usize,
    col_idx: usize,
    new_value: &str,
) -> Option<GridCellChange> {
    if !shared.undo_redo_enabled {
        return None;
    }
    let orig_idx = shared.display.orig_index(display_idx)?;
    let col_res = shared.columns.get(col_idx)?;
    let old_value = shared
        .rows
        .with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx))
        .unwrap_or_default();
    if old_value == new_value {
        return None;
    }
    let row_id = shared
        .row_key_at(orig_idx, None)
        .unwrap_or_else(|| orig_idx.to_string());
    Some(GridCellChange {
        orig_idx,
        row_id,
        column_id: col_res.def.id.clone(),
        old_value,
        new_value: new_value.to_owned(),
    })
}

/// Snapshots current selection `(cell_range, active_cell)` for undo/redo restoration.
pub(crate) fn snapshot_selection<T: 'static>(
    shared: &GridShared<T>,
) -> (Option<((usize, usize), (usize, usize))>, Option<(usize, usize)>) {
    shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            (st.cell_range, st.active_cell)
        })
        .unwrap_or((None, None))
}

pub(crate) fn apply_undo_shared<T: 'static>(
    shared: &GridShared<T>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    if !shared.undo_redo_enabled {
        return false;
    }
    apply_undo_redo_store(&shared.store, &shared.scope, &shared.key, false, sa, tx)
}

pub(crate) fn apply_redo_shared<T: 'static>(
    shared: &GridShared<T>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    if !shared.undo_redo_enabled {
        return false;
    }
    apply_undo_redo_store(&shared.store, &shared.scope, &shared.key, true, sa, tx)
}

pub(crate) fn apply_undo_redo_store(
    store: &WidgetStore,
    scope: &str,
    grid_key: &str,
    is_redo: bool,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let popped = store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
        if !st.undo_redo_enabled {
            return None;
        }
        let action = if is_redo {
            st.redo_stack.borrow_mut().pop_back()
        } else {
            st.undo_stack.borrow_mut().pop_back()
        }?;
        let callback = st.batch_on_change.as_ref().map(|c| Rc::clone(&c.cb));
        let flash_disabled: HashSet<String> = st.flash_disabled_cols.clone();
        let cell_changes = Rc::clone(&st.cell_changes);
        if is_redo {
            st.undo_stack.borrow_mut().push_back(action.clone());
        } else {
            st.redo_stack.borrow_mut().push_back(action.clone());
        }
        Some((action, callback, flash_disabled, cell_changes))
    });
    let Some(Some((action, callback, flash_disabled, cell_changes))) = popped else {
        return false;
    };

    let target_range = if is_redo {
        action.final_range
    } else {
        action.initial_range
    };
    let target_active = if is_redo {
        action.final_active
    } else {
        action.initial_active
    };

    update_grid_state(store, scope, grid_key, SelectionMode::Multiple, |st| {
        st.editing = None;
        st.row_editing = None;
        st.col_window.pinned_col = None;
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
        st.cached_projection = None;
        st.agg_cache = None;
        if let Some((a, b)) = target_range {
            st.set_single_cell_range(a, b);
        }
        if let Some(active) = target_active {
            st.active_cell = Some(active);
        }
    });

    let iter: Box<dyn Iterator<Item = &GridCellChange>> = if is_redo {
        Box::new(action.changes.iter())
    } else {
        Box::new(action.changes.iter().rev())
    };
    for change in iter {
        let value = if is_redo {
            change.new_value.as_str()
        } else {
            change.old_value.as_str()
        };
        if !flash_disabled.contains(&change.column_id) {
            cell_changes
                .borrow_mut()
                .mark_flash(&change.row_id, &change.column_id);
        }
        if let Some(cb) = &callback {
            cb(sa.reborrow(), change.orig_idx, &change.column_id, value, tx);
        }
    }
    tx.instant();
    true
}

/// Builds Undo/Redo context menu items when `shared.undo_redo_enabled` is `true`.
pub(super) fn build_context_menu_items<T: 'static>(
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
    undo_hint: String,
    redo_hint: String,
) -> Vec<ContextMenuItem> {
    if !shared.undo_redo_enabled {
        return Vec::new();
    }
    let can_undo = !state.undo_stack.borrow().is_empty();
    let can_redo = !state.redo_stack.borrow().is_empty();
    let sh_u = Rc::clone(shared);
    let sh_r = Rc::clone(shared);
    vec![
        ContextMenuItem::new("ctx-undo", dl.undo.clone())
            .icon(&icons::UNDO)
            .shortcut(undo_hint)
            .disabled(!can_undo)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                let _ = apply_undo_shared(&sh_u, sa, tx);
            })),
        ContextMenuItem::new("ctx-redo", dl.redo.clone())
            .icon(&icons::REDO)
            .shortcut(redo_hint)
            .disabled(!can_redo)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                let _ = apply_redo_shared(&sh_r, sa, tx);
            })),
    ]
}

#[allow(dead_code)]
fn _stack_type_check(_: VecDeque<GridUndoAction>) {}
