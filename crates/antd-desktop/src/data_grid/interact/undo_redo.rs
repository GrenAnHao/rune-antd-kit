//! Undo/Redo cell editing stack (`undoRedoCellEditing` / `undoRedoCellEditingLimit`).

use std::collections::HashSet;
use std::rc::Rc;

use rune::{StateAccess, Tx, TxHandler};

use antd_primitives::context::UiCtx;
use antd_primitives::icons;
use antd_primitives::primitives::SelectionMode;
use antd_primitives::store::WidgetStore;

use crate::context_menu::ContextMenuItem;
use crate::data_grid::interact::notes::GridNote;
use crate::data_grid::state::update_grid_state;
use crate::data_grid::{GridShared, GridStoreState};
use crate::locale::DataGridLocale;

pub(crate) const DEFAULT_UNDO_REDO_LIMIT: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridCellChange {
    pub orig_idx: usize,
    pub row_id: String,
    pub column_id: String,
    pub old_value: String,
    pub new_value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridUndoAction {
    pub changes: Vec<GridCellChange>,
    pub row_reorder: Option<(Vec<usize>, Vec<usize>)>,
    pub note_changes: Vec<(String, String, Option<GridNote>, Option<GridNote>)>,
    pub initial_range: Option<((usize, usize), (usize, usize))>,
    pub final_range: Option<((usize, usize), (usize, usize))>,
    pub initial_active: Option<(usize, usize)>,
    pub final_active: Option<(usize, usize)>,
}

impl GridUndoAction {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && self.row_reorder.is_none() && self.note_changes.is_empty()
    }
}

pub fn undo_cell_editing(cx: &UiCtx, grid_key: &str, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    apply_undo_redo_store(cx.store(), cx.scope(), grid_key, false, sa, tx)
}

pub fn redo_cell_editing(cx: &UiCtx, grid_key: &str, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    apply_undo_redo_store(cx.store(), cx.scope(), grid_key, true, sa, tx)
}

pub fn undo_stack_size(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.undo_stack.borrow().len()).unwrap_or(0)
}

pub fn redo_stack_size(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.redo_stack.borrow().len()).unwrap_or(0)
}

pub fn clear_undo_redo_stacks(cx: &UiCtx, grid_key: &str) {
    let _ = cx.store().update(cx.scope(), grid_key, || GridStoreState::new(SelectionMode::Multiple), |st| {
        st.undo_stack.borrow_mut().clear();
        st.redo_stack.borrow_mut().clear();
    });
}

pub(crate) fn push_action(st: &GridStoreState, mut action: GridUndoAction) {
    if !st.undo_redo_enabled || st.batch_editing {
        return;
    }
    action.changes.retain(|c| c.old_value != c.new_value);
    if action.is_empty() {
        return;
    }
    let limit = st.undo_redo_limit.max(1);
    let mut undo = st.undo_stack.borrow_mut();
    while undo.len() >= limit { undo.pop_front(); }
    undo.push_back(action);
    st.redo_stack.borrow_mut().clear();
}

pub(crate) fn record_action<T: 'static>(shared: &GridShared<T>, action: GridUndoAction) {
    if shared.undo_redo_enabled && !action.is_empty() {
        let _ = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| push_action(st, action));
    }
}

pub(crate) fn record_batch_commit(store: &WidgetStore, scope: &str, grid_key: &str, changes: Vec<GridCellChange>) {
    if changes.is_empty() { return; }
    let _ = store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
        if st.undo_redo_enabled {
            push_action(st, GridUndoAction {
                changes, initial_range: st.cell_range, final_range: st.cell_range,
                initial_active: st.active_cell, final_active: st.active_cell, ..Default::default()
            });
        }
    });
}

pub(crate) fn snapshot_cell_change<T: 'static>(
    shared: &GridShared<T>, display_idx: usize, col_idx: usize, new_value: &str,
) -> Option<GridCellChange> {
    if !shared.undo_redo_enabled { return None; }
    let (orig_idx, col_res) = (shared.display.orig_index(display_idx)?, shared.columns.get(col_idx)?);
    let old_value = shared.rows.with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx)).unwrap_or_default();
    if old_value == new_value { return None; }
    Some(GridCellChange {
        orig_idx,
        row_id: shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string()),
        column_id: col_res.def.id.clone(),
        old_value,
        new_value: new_value.to_owned(),
    })
}

pub(crate) fn snapshot_selection<T: 'static>(
    shared: &GridShared<T>,
) -> (Option<crate::data_grid::types::CellRange>, Option<(usize, usize)>) {
    shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| (st.cell_range, st.active_cell)).unwrap_or((None, None))
}

pub(crate) fn apply_undo_shared<T: 'static>(shared: &GridShared<T>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    shared.undo_redo_enabled && apply_undo_redo_store(&shared.store, &shared.scope, &shared.key, false, sa, tx)
}

pub(crate) fn apply_redo_shared<T: 'static>(shared: &GridShared<T>, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    shared.undo_redo_enabled && apply_undo_redo_store(&shared.store, &shared.scope, &shared.key, true, sa, tx)
}

pub(crate) fn apply_undo_redo_store(
    store: &WidgetStore, scope: &str, grid_key: &str, is_redo: bool, mut sa: StateAccess<'_>, tx: &mut Tx,
) -> bool {
    let popped = store.read_with::<GridStoreState, _>(scope, grid_key, |st| {
        if !st.undo_redo_enabled { return None; }
        let action = if is_redo { st.redo_stack.borrow_mut().pop_back() } else { st.undo_stack.borrow_mut().pop_back() }?;
        if is_redo { st.undo_stack.borrow_mut().push_back(action.clone()); } else { st.redo_stack.borrow_mut().push_back(action.clone()); }
        Some((
            action,
            st.batch_on_change.as_ref().map(|c| Rc::clone(&c.cb)),
            st.stored_value_setter.as_ref().map(|s| Rc::clone(&s.0)),
            st.stored_row_reorder.clone(),
            st.flash_disabled_cols.clone(),
            Rc::clone(&st.cell_changes),
        ))
    });
    let Some(Some((action, callback, value_setter, row_reorder_hook, flash_disabled, cell_changes))) = popped else {
        return false;
    };
    let (target_range, target_active) = if is_redo { (action.final_range, action.final_active) } else { (action.initial_range, action.initial_active) };

    update_grid_state(store, scope, grid_key, SelectionMode::Multiple, |st| {
        st.editing = None;
        st.row_editing = None;
        st.col_window.pinned_col = None;
        st.active_formula_refs.clear();
        st.find_cache_version = st.find_cache_version.wrapping_add(1);
        st.cached_projection = None;
        st.agg_cache = None;
        if st.enable_cell_formulas && !action.changes.is_empty() {
            let apply_formula = |c: &GridCellChange| st.sync_cell_formula(c.orig_idx, &c.column_id, if is_redo { &c.new_value } else { &c.old_value });
            if is_redo { action.changes.iter().for_each(apply_formula); } else { action.changes.iter().rev().for_each(apply_formula); }
        }
        if let Some((a, b)) = target_range { st.set_single_cell_range(a, b); }
        if let Some(active) = target_active { st.active_cell = Some(active); }
        if !action.note_changes.is_empty() {
            let mut notes = st.notes.borrow_mut();
            for (rid, cid, before, after) in &action.note_changes {
                match if is_redo { after } else { before } {
                    Some(n) => { notes.entry(rid.clone()).or_default().insert(cid.clone(), n.clone()); }
                    None => {
                        if let Some(row_map) = notes.get_mut(rid) {
                            row_map.remove(cid);
                            if row_map.is_empty() { notes.remove(rid); }
                        }
                    }
                }
            }
        }
    });
    if let Some((ref before_perm, ref after_perm)) = action.row_reorder && let Some(ref hook) = row_reorder_hook {
        let order = if is_redo { after_perm } else { before_perm };
        if let Some(ref apply_managed) = hook.apply_managed { let _ = apply_managed(order); }
        if let Some(ref cb) = hook.cb { cb(sa.reborrow(), order, tx); }
    }
    let replay = |change: &GridCellChange, sa: &mut StateAccess<'_>, tx: &mut Tx| {
        let value = if is_redo { change.new_value.as_str() } else { change.old_value.as_str() };
        if !flash_disabled.contains(&change.column_id) {
            cell_changes.borrow_mut().mark_flash(&change.row_id, &change.column_id);
        }
        if let Some(ref setter) = value_setter { let _ = setter(change.orig_idx, &change.column_id, value); }
        if let Some(cb) = &callback { cb(sa.reborrow(), change.orig_idx, &change.column_id, value, tx); }
    };
    if is_redo {
        for c in &action.changes { replay(c, &mut sa, tx); }
    } else {
        for c in action.changes.iter().rev() { replay(c, &mut sa, tx); }
    }
    let _: &HashSet<String> = &flash_disabled;
    tx.instant();
    true
}

pub(in crate::data_grid) fn build_context_menu_items<T: 'static>(
    shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale,
    undo_hint: String, redo_hint: String,
) -> Vec<ContextMenuItem> {
    if !shared.undo_redo_enabled { return Vec::new(); }
    let (sh_u, sh_r) = (Rc::clone(shared), Rc::clone(shared));
    vec![
        ContextMenuItem::new("ctx-undo", dl.undo.clone()).icon(&icons::UNDO).shortcut(undo_hint)
            .disabled(state.undo_stack.borrow().is_empty())
            .on_press_any(TxHandler::from_erased(move |sa, tx| { let _ = apply_undo_shared(&sh_u, sa, tx); })),
        ContextMenuItem::new("ctx-redo", dl.redo.clone()).icon(&icons::REDO).shortcut(redo_hint)
            .disabled(state.redo_stack.borrow().is_empty())
            .on_press_any(TxHandler::from_erased(move |sa, tx| { let _ = apply_redo_shared(&sh_r, sa, tx); })),
    ]
}
