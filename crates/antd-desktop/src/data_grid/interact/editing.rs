//! Inline cell editor rendering, validation-aware commit (data / pinned / group-agg),
//! cell click/range/fill pointer handling, and formula autocomplete popup.

use std::collections::HashSet;
use std::rc::Rc;
use rune::{Color, Cursor, Drag, El, Key, KeyHandler, Mods, Phase, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text, text_input};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PopupFrame, PopupWidthMode};
use antd_tokens::types::{Placement, ValidateStatus};
use crate::data_grid::formula::autocomplete::suggest_formula_completions;
use crate::data_grid::formula::dag::{extract_referenced_ranges, is_formula_text};
use crate::data_grid::interact::drag_scroll::{begin_drag_scroll_session, clear_drag_scroll_session, step_drag_scroll};
use crate::data_grid::interact::sheet_keys::{commit_edit_fill_range, note_cell_click, scroll_cell_into_view};
use crate::data_grid::interact::row_edit::{
    GridEditType, attach_row_edit_focus, build_large_text_anchor, commit_row_edit, editor_focus_key,
    focus_col_in_row_edit, row_edit_key_handler, set_row_edit_cell_value, start_row_edit,
    step_number_draft, validate_date_str,
};
use crate::data_grid::interact::undo_redo::{GridCellChange, GridUndoAction, record_action, snapshot_cell_change, snapshot_selection};
use crate::data_grid::model::row_group::distribute_agg_edit;
use crate::data_grid::model::row_model::{DisplayRowRef, format_number};
use crate::data_grid::model::value::{GridAggEditStrategy, default_parse_value};
use crate::data_grid::range_selection;
use crate::data_grid::state::{ActiveCellEdit, RangeDragState};
use crate::data_grid::view::cell_render::RowCellCtx;
use crate::data_grid::types::{GridCellEditEvent, GridEditSource};
use crate::data_grid::{
    GridCellEditorKind, GridLoseFocusPolicy, GridShared, GridStoreState, ResolvedColumn,
    grid_cell_key, grid_focus_key, grid_row_element_key,
};
use crate::inline_controls::{InlineChromeSpec, InlineSwitchSpec, build_inline_chrome, build_inline_switch, build_inline_text_input};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditMove { Down, Up, Right, Left }

pub(in crate::data_grid) fn edit_input_key(grid_key: &str, row_id: &str, col_id: &str) -> String { format!("{grid_key}-edit-{row_id}-{col_id}") }

pub(in crate::data_grid) fn focused_draft(text: &str, focused: bool) -> TextEdit {
    let mut d = TextEdit::new(text);
    d.anchor = text.len(); d.focus = text.len(); d.focused = focused;
    d
}

pub(in crate::data_grid) fn validate_draft<T: 'static>(shared: &GridShared<T>, col_id: &str, text: &str) -> Option<String> {
    let col = shared.columns.iter().find(|c| c.def.id == col_id)?;
    if shared.enable_cell_formulas && col.def.allow_formula && is_formula_text(text) { return None; }
    if let Some(parser) = &col.def.value_parser && let Err(msg) = parser(text) { return Some(msg); }
    if let Some(v) = &col.def.validator && let Some(msg) = v(text) { return Some(msg); }
    if col.def.editor == GridCellEditorKind::Number {
        let Ok(n) = text.trim().parse::<f64>() else { return Some(shared.invalid_number_msg.clone()); };
        if !n.is_finite() { return Some(shared.invalid_number_msg.clone()); }
        let sp = &col.def.number_editor;
        if sp.min.is_some_and(|lo| n < lo) || sp.max.is_some_and(|hi| n > hi) {
            return Some(shared.number_range_msg.replace("{min}", &sp.min.map_or("-∞".into(), |v| format!("{v}")))
                .replace("{max}", &sp.max.map_or("∞".into(), |v| format!("{v}"))));
        }
    }
    if col.def.editor == GridCellEditorKind::Date { return validate_date_str(text, &col.def.date_editor, &shared.invalid_date_msg); }
    None
}

pub(in crate::data_grid) fn is_editable_cell<T: 'static>(shared: &GridShared<T>, row: usize, col: usize) -> bool {
    if shared.is_display_row_disabled(row) { return false; }
    let Some(col_res) = shared.columns.get(col) else { return false };
    if let Some(DisplayRowRef::Group(g)) = shared.display.node_at(row) {
        return col > 0 && !matches!(shared.agg_edit_strategy, GridAggEditStrategy::None) && g.agg_values.contains_key(&col_res.def.id);
    }
    let Some(orig_idx) = shared.display.data_orig_index(row) else { return false };
    shared.rows.with_row(orig_idx, |item| col_res.def.is_editable_at(item, orig_idx)).unwrap_or_else(|| col_res.def.is_editable())
}

fn next_cell<T: 'static>(shared: &GridShared<T>, row: usize, col: usize, dir: EditMove) -> Option<(usize, usize)> {
    let (rows, cols) = (shared.display.len(), shared.columns.len());
    if rows == 0 || cols == 0 { return None; }
    let (step, horiz) = match dir { EditMove::Right => (1, true), EditMove::Left => (-1, true), EditMove::Down => (1, false), EditMove::Up => (-1, false) };
    let (mut r, mut c) = (row as isize, col as isize);
    for _ in 0..(if horiz { cols } else { rows }) {
        if horiz { c += step; } else { r += step; }
        if r < 0 || r >= rows as isize || c < 0 || c >= cols as isize { return None; }
        if is_editable_cell(shared, r as usize, c as usize) { return Some((r as usize, c as usize)); }
    }
    None
}

pub(in crate::data_grid) fn scroll_row_into_view<T: 'static>(shared: &GridShared<T>, display_row: usize, tx: &mut Tx) {
    if let Some(orig) = shared.display.orig_index(display_row) && let Some(row_id) = shared.row_key_at(orig, None) {
        tx.scroll_into_view(grid_row_element_key(&shared.key, &row_id));
    }
}

pub(in crate::data_grid) fn start_edit_cell<T: 'static>(
    shared: &Rc<GridShared<T>>, display_idx: usize, col_idx: usize, replace_with: Option<&str>, sa: StateAccess<'_>, tx: &mut Tx,
) {
    if shared.is_display_row_disabled(display_idx) { return; }
    if let Some(DisplayRowRef::Group(g)) = shared.display.node_at(display_idx) {
        if !is_editable_cell(shared, display_idx, col_idx) { return; }
        let Some(col_res) = shared.columns.get(col_idx) else { return };
        let (column_id, initial_text) = (col_res.def.id.clone(), g.agg_values.get(&col_res.def.id).cloned().unwrap_or_default());
        let text = replace_with.map(str::to_owned).unwrap_or_else(|| initial_text.clone());
        shared.update(|st| {
            st.active_cell = Some((display_idx, col_idx));
            st.col_window.pinned_col = Some(column_id.clone());
            st.editing = Some(ActiveCellEdit { display_row: display_idx, orig_idx: usize::MAX, column_id: column_id.clone(), visual_col: col_idx, initial_text, draft: focused_draft(&text, true), error: None, rich_highlight: 0 });
        });
        tx.focus(format!("{}-grp-edit-{}-{}", shared.key, g.group_key, column_id), false); tx.instant();
        return;
    }
    let Some(orig_idx) = shared.display.data_orig_index(display_idx) else { return };
    if shared.edit_type == GridEditType::FullRow { start_row_edit(shared, display_idx, col_idx, replace_with, sa, tx); return; }
    let Some(col_res) = shared.columns.get(col_idx) else { return };
    if !is_editable_cell(shared, display_idx, col_idx) { return; }
    let column_id = col_res.def.id.clone();
    let effective_editor = shared.rows.with_row(orig_idx, |item| col_res.def.effective_editor_for(item, orig_idx)).unwrap_or(col_res.def.editor);
    let source_text = shared.rows.with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx)).unwrap_or_default();
    let initial_text = shared.batch_edits.borrow().get(&orig_idx).and_then(|c| c.get(&column_id)).map_or(source_text, |e| e.text.clone());
    let is_rich = effective_editor == GridCellEditorKind::RichSelect;
    let text = if is_rich { String::new() } else { replace_with.map(str::to_owned).unwrap_or_else(|| initial_text.clone()) };
    let error = (!is_rich).then(|| validate_draft(shared, &column_id, &text)).flatten();
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_default();
    shared.update(|st| {
        st.active_cell = Some((display_idx, col_idx));
        if shared.cell_selection && !st.cell_in_any_range(display_idx, col_idx) { st.set_single_cell_range((display_idx, col_idx), (display_idx, col_idx)); }
        st.row_selection.set_cursor(Some(row_id.clone()));
        st.col_window.pinned_col = Some(column_id.clone());
        st.editing = Some(ActiveCellEdit { display_row: display_idx, orig_idx, column_id: column_id.clone(), visual_col: col_idx, initial_text: initial_text.clone(), draft: focused_draft(&text, true), error, rich_highlight: 0 });
    });
    if let Some(cb) = &shared.callbacks.on_cell_editing_started {
        cb(sa, &GridCellEditEvent { orig_idx, display_row: display_idx, row_id: row_id.clone(), column_id: column_id.clone(), value: initial_text, cancelled: false }, tx);
    }
    tx.focus(editor_focus_key(&shared.key, &row_id, &column_id, effective_editor), false);
    scroll_row_into_view(shared, display_idx, tx);
    tx.instant();
}

pub(in crate::data_grid) fn start_edit_pinned_cell<T: 'static>(
    shared: &Rc<GridShared<T>>, orig_idx: usize, col_idx: usize, _sa: StateAccess<'_>, tx: &mut Tx,
) {
    let Some(col_res) = shared.columns.get(col_idx) else { return };
    if !shared.rows.with_row(orig_idx, |item| col_res.def.is_editable_at(item, orig_idx)).unwrap_or_else(|| col_res.def.is_editable()) { return; }
    let column_id = col_res.def.id.clone();
    let initial_text = shared.rows.with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx)).unwrap_or_default();
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
    shared.update(|st| {
        st.editing = Some(ActiveCellEdit { display_row: usize::MAX, orig_idx, column_id: column_id.clone(), visual_col: col_idx, draft: focused_draft(&initial_text, true), initial_text, error: None, rich_highlight: 0 });
    });
    tx.focus(edit_input_key(&shared.key, &row_id, &column_id), false);
    tx.instant();
}

fn write_parsed_to_row<T: 'static>(shared: &GridShared<T>, orig: usize, col_res: &ResolvedColumn<T>, new_text: &str) {
    if let Some(m) = shared.rows.mutable_handle() && let Some(setter) = &col_res.def.value_setter {
        let parsed = col_res.def.value_parser.as_ref().map_or_else(|| default_parse_value(&col_res.def.cell_data_type, new_text).ok(), |p| p(new_text).ok());
        if let Some(val) = parsed { let _ = m.with_row_mut(orig, |item| setter(item, &val)); }
    }
}

// Private helper committing a pinned-row inline edit with full cell coordinates and undo context.
#[allow(clippy::too_many_arguments)]
fn commit_pinned_cell_change<T: 'static>(
    shared: &Rc<GridShared<T>>, orig_idx: usize, col_idx: usize, col_id: String, old_value: String, new_text: &str, mut sa: StateAccess<'_>, tx: &mut Tx,
) {
    let rid = shared.row_key_at(orig_idx, None).unwrap_or_else(|| orig_idx.to_string());
    if shared.read_only_edit {
        if let Some(cb) = &shared.callbacks.on_cell_edit_request {
            let req = crate::data_grid::types::GridCellEditRequest {
                orig_idx,
                display_row: usize::MAX,
                row_id: rid,
                column_id: col_id,
                old_value,
                new_value: new_text.to_owned(),
                source: GridEditSource::Inline,
            };
            cb(sa, &req, tx);
        }
        return;
    }
    if let Some(col_res) = shared.columns.get(col_idx) { write_parsed_to_row(shared, orig_idx, col_res, new_text); }
    if let Some(cb) = &shared.callbacks.on_cell_change { cb(sa.reborrow(), orig_idx, &col_id, new_text, tx); }
    record_action(shared, GridUndoAction { changes: vec![GridCellChange { orig_idx, row_id: rid, column_id: col_id, old_value, new_value: new_text.to_owned() }], ..Default::default() });
}

fn collect_group_leaf_origs<T: 'static>(shared: &GridShared<T>, group_display_idx: usize) -> Vec<usize> {
    let Some(DisplayRowRef::Group(g)) = shared.display.node_at(group_display_idx) else { return Vec::new() };
    let (g_depth, g_key, mut leaves) = (g.depth, g.group_key.clone(), Vec::new());
    if g.expanded {
        for r in (group_display_idx + 1)..shared.display.len() {
            match shared.display.node_at(r) {
                Some(DisplayRowRef::Group(o)) if o.depth <= g_depth => break,
                Some(DisplayRowRef::GroupFooter(o)) if o.depth <= g_depth => break,
                Some(DisplayRowRef::GrandTotal(_)) => break,
                Some(DisplayRowRef::Data { orig_idx, .. }) => leaves.push(orig_idx),
                _ => {}
            }
        }
    }
    if leaves.is_empty() && !shared.effective_group_columns.is_empty() {
        let gcols: Vec<_> = shared.effective_group_columns.iter().filter_map(|id| shared.columns.iter().find(|c| c.def.id == *id)).collect();
        let parts: Vec<&str> = g_key.split('/').collect();
        if parts.len() <= gcols.len() {
            for orig in 0..shared.rows.len() {
                if shared.rows.with_row(orig, |item| parts.iter().enumerate().all(|(i, p)| gcols[i].def.extract_text(item, orig) == *p)).unwrap_or(false) {
                    leaves.push(orig);
                }
            }
        }
    }
    leaves
}

fn commit_group_agg_edit<T: 'static>(
    shared: &Rc<GridShared<T>>, display_row: usize, col_idx: usize, col_id: &str, new_text: &str, mut sa: StateAccess<'_>, tx: &mut Tx,
) -> bool {
    if display_row == usize::MAX || !matches!(shared.display.node_at(display_row), Some(DisplayRowRef::Group(_)))
        || matches!(shared.agg_edit_strategy, GridAggEditStrategy::None) { return false; }
    let Ok(target) = new_text.trim().parse::<f64>() else { mark_edit_error(shared, &shared.invalid_number_msg, tx); return true; };
    if !target.is_finite() { mark_edit_error(shared, &shared.invalid_number_msg, tx); return true; }
    let leaves = collect_group_leaf_origs(shared, display_row);
    let Some(col_res) = shared.columns.get(col_idx) else { return true };
    let current_vals: Vec<f64> = leaves.iter().map(|&o| shared.rows.with_row(o, |it| col_res.def.extract_numeric(it, o).unwrap_or(0.0)).unwrap_or(0.0)).collect();
    let distributed = distribute_agg_edit(&shared.agg_edit_strategy, &leaves, col_id, target, &current_vals);
    let (range, active) = snapshot_selection(shared);
    shared.update(|st| {
        st.editing = None; st.pending_edit_scroll = None; st.col_window.pinned_col = None;
        st.active_formula_refs.clear(); st.cached_projection = None; st.agg_cache = None;
    });
    let mut changes = Vec::new();
    for (i, &orig) in leaves.iter().enumerate() {
        let Some(&next_v) = distributed.get(i) else { continue };
        let next_s = format_number(next_v, 1e-6, 2);
        let old_s = shared.rows.with_row(orig, |it| col_res.def.extract_text(it, orig)).unwrap_or_default();
        if old_s == next_s { continue; }
        write_parsed_to_row(shared, orig, col_res, &next_s);
        if let Some(cb) = &shared.callbacks.on_cell_change { cb(sa.reborrow(), orig, col_id, &next_s, tx); }
        changes.push(GridCellChange { orig_idx: orig, row_id: shared.row_key_at(orig, None).unwrap_or_else(|| orig.to_string()), column_id: col_id.to_owned(), old_value: old_s, new_value: next_s });
    }
    if !changes.is_empty() {
        record_action(shared, GridUndoAction { changes, initial_range: range, final_range: range, initial_active: active, final_active: active, ..Default::default() });
    }
    tx.focus(grid_focus_key(&shared.key), false); tx.instant();
    true
}

pub(in crate::data_grid) fn cancel_edit_now<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) {
    shared.update(|st| { st.editing = None; st.pending_edit_scroll = None; st.col_window.pinned_col = None; st.active_formula_refs.clear(); });
    tx.focus(grid_focus_key(&shared.key), false); tx.instant();
}

pub(in crate::data_grid) fn cancel_edit_with_sa<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) {
    let snap = editing_cell_snapshot(shared);
    cancel_edit_now(shared, tx);
    if let Some(ed) = snap && let Some(cb) = &shared.callbacks.on_cell_editing_stopped {
        let row_id = shared.row_key_at(ed.orig_idx, None).unwrap_or_default();
        cb(sa, &GridCellEditEvent { orig_idx: ed.orig_idx, display_row: ed.display_row, row_id, column_id: ed.column_id, value: ed.initial_text, cancelled: true }, tx);
    }
}

pub(in crate::data_grid) fn stop_edit_any<T: 'static>(shared: &Rc<GridShared<T>>, cancel: bool, sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let (ed, re) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        (st.editing.clone(), st.row_editing.clone())
    }).unwrap_or((None, None));
    if re.is_some() {
        if cancel {
            crate::data_grid::interact::row_edit::cancel_row_edit_with_sa(shared, sa, tx);
            true
        } else {
            commit_row_edit(shared, 0, sa, tx)
        }
    } else if let Some(ed) = ed {
        if cancel {
            cancel_edit_with_sa(shared, sa, tx);
            true
        } else {
            commit_edit_inner(shared, &ed.draft.text, None, sa, tx)
        }
    } else {
        false
    }
}

pub(in crate::data_grid) fn mark_edit_error<T: 'static>(shared: &Rc<GridShared<T>>, err: &str, tx: &mut Tx) {
    shared.update(|st| { if let Some(ed) = st.editing.as_mut() { ed.error = Some(err.to_owned()); } });
    tx.instant();
}

fn commit_edit_inner<T: 'static>(shared: &Rc<GridShared<T>>, new_text: &str, dir: Option<EditMove>, mut sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(edit) = editing_cell_snapshot(shared) else { return true };
    if commit_group_agg_edit(shared, edit.display_row, edit.visual_col, &edit.column_id, new_text, sa.reborrow(), tx) { return true; }
    if let Some(err) = validate_draft(shared, &edit.column_id, new_text) { mark_edit_error(shared, &err, tx); return false; }
    let (changed, display_row, col, orig_f, col_id_f) = (new_text != edit.initial_text, edit.display_row, edit.visual_col, edit.orig_idx, edit.column_id);
    // Snapshot selection BEFORE updating active_cell/cell_range for undo fidelity.
    let (init_range, init_active) = snapshot_selection(shared);
    let next = dir.filter(|_| display_row != usize::MAX).and_then(|d| next_cell(shared, display_row, col, d));
    shared.update(|st| {
        st.editing = None;
        if dir.is_some() { st.pending_edit_scroll = None; }
        st.col_window.pinned_col = None;
        st.active_formula_refs.clear();
        if !shared.read_only_edit && shared.enable_cell_formulas { st.sync_cell_formula(orig_f, &col_id_f, new_text); }
        if dir.is_some() {
            if let Some((nr, nc)) = next {
                st.active_cell = Some((nr, nc));
                if shared.cell_selection { st.set_single_cell_range((nr, nc), (nr, nc)); }
                st.row_selection.set_cursor(shared.display_row_id(nr));
            } else if display_row != usize::MAX && shared.cell_selection {
                st.set_single_cell_range((display_row, col), (display_row, col));
            }
        }
    });
    let row_id_ev = shared.row_key_at(orig_f, None).unwrap_or_default();
    if changed {
        if display_row == usize::MAX {
            commit_pinned_cell_change(shared, orig_f, col, col_id_f.clone(), edit.initial_text, new_text, sa.reborrow(), tx);
        } else {
            let ch = if shared.read_only_edit { None } else { snapshot_cell_change(shared, display_row, col, new_text) };
            range_selection::emit_cell_change_with_source(shared, display_row, col, new_text, GridEditSource::Inline, sa.reborrow(), tx);
            if let Some(c) = ch {
                let (final_range, final_active) = snapshot_selection(shared);
                record_action(shared, GridUndoAction { changes: vec![c], initial_range: init_range, final_range, initial_active: init_active, final_active, ..Default::default() });
            }
        }
    }
    if let Some(cb) = &shared.callbacks.on_cell_editing_stopped {
        cb(sa.reborrow(), &GridCellEditEvent { orig_idx: orig_f, display_row, row_id: row_id_ev, column_id: col_id_f, value: new_text.to_owned(), cancelled: false }, tx);
    }
    tx.focus(grid_focus_key(&shared.key), false);
    if let Some((nr, nc)) = next { scroll_cell_into_view(shared, nr, nc, tx); }
    tx.instant();
    true
}

pub(in crate::data_grid) fn commit_explicit_value<T: 'static>(shared: &Rc<GridShared<T>>, new_text: &str, sa: StateAccess<'_>, tx: &mut Tx) {
    let _ = commit_edit_inner(shared, new_text, None, sa, tx);
}

pub(in crate::data_grid) fn editing_cell_snapshot<T: 'static>(shared: &GridShared<T>) -> Option<ActiveCellEdit> {
    shared.store.get::<GridStoreState>(&shared.scope, &shared.key).and_then(|s| s.editing)
}

pub(in crate::data_grid) fn edit_key_handler<T: 'static>(shared: Rc<GridShared<T>>) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| {
        let commit_dir = |dir, sa, tx| {
            let txt = editing_cell_snapshot(&shared).map(|e| e.draft.text.clone()).unwrap_or_default();
            let _ = commit_edit_inner(&shared, &txt, Some(dir), sa, tx); true
        };
        match ev.key {
            Key::Escape => { cancel_edit_with_sa(&shared, sa, tx); return true; }
            Key::Enter if (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt => { let _ = commit_edit_fill_range(&shared, sa, tx); return true; }
            Key::Enter => return commit_dir(if ev.mods.shift { EditMove::Up } else { EditMove::Down }, sa, tx),
            Key::Tab => {
                if let Some(tab_hook) = &shared.tab_to_next_cell
                    && let Some(ed) = editing_cell_snapshot(&shared)
                {
                    let params = crate::data_grid::types::GridNavigateCellParams {
                        key: ev.key.clone(),
                        previous_cell: (ed.display_row, ed.visual_col),
                        next_cell: next_cell(&shared, ed.display_row, ed.visual_col, if ev.mods.shift { EditMove::Left } else { EditMove::Right }),
                        backwards: ev.mods.shift,
                        editing: true,
                    };
                    match tab_hook(&params) {
                        crate::data_grid::types::GridNavDecision::Suppress => return true,
                        crate::data_grid::types::GridNavDecision::Redirect(r, c) => {
                            let txt = ed.draft.text.clone();
                            let _ = commit_edit_inner(&shared, &txt, None, sa, tx);
                            shared.update(|st| st.active_cell = Some((r.min(shared.display.len().saturating_sub(1)), c.min(shared.columns.len().saturating_sub(1)))));
                            tx.instant();
                            return true;
                        }
                        crate::data_grid::types::GridNavDecision::Default => {}
                    }
                }
                return commit_dir(if ev.mods.shift { EditMove::Left } else { EditMove::Right }, sa, tx);
            }
            Key::Up | Key::Down => {
                let step = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                    let ed = st.editing.as_ref()?;
                    let col = shared.columns.iter().find(|c| c.def.id == ed.column_id)?;
                    (col.def.editor == GridCellEditorKind::Number).then_some((ed.column_id.clone(), col.def.number_editor))
                }).flatten();
                if let Some((cid, spec)) = step {
                    let sign = if ev.key == Key::Up { 1.0 } else { -1.0 };
                    shared.update(|st| if let Some(ed) = st.editing.as_mut() {
                        let next = step_number_draft(&ed.draft.text, &spec, sign);
                        ed.draft = focused_draft(&next, true);
                        ed.error = validate_draft(&shared, &cid, &next);
                    });
                    tx.instant(); return true;
                }
                if !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift {
                    return commit_dir(if ev.key == Key::Up { EditMove::Up } else { EditMove::Down }, sa, tx);
                }
            }
            _ => {}
        }
        let handled = crate::data_grid::types::apply_editing_key(&shared, ev, |ed| { ed.error = validate_draft(&shared, &ed.column_id, &ed.draft.text); });
        if handled {
            if shared.enable_cell_formulas {
                let refs = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.editing.as_ref().map(|e| e.draft.text.clone()))
                    .flatten().filter(|t| is_formula_text(t)).map(|t| extract_referenced_ranges(&t)).unwrap_or_default();
                shared.update(|st| st.active_formula_refs = refs.clone());
            }
            tx.instant();
        }
        handled
    })
}

pub(in crate::data_grid) fn push_formula_autocomplete_if_editing<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState) {
    if !shared.enable_cell_formulas { return; }
    let Some(edit) = &state.editing else { return };
    if !shared.columns.iter().any(|c| c.def.id == edit.column_id && c.def.allow_formula) || !edit.draft.text.trim_start().starts_with('=') { return; }
    let col_ids: Vec<String> = shared.columns.iter().map(|c| c.def.id.clone()).collect();
    let suggestions = suggest_formula_completions(&edit.draft.text, &col_ids);
    if suggestions.is_empty() { return; }
    let (theme, mut list) = (cx.theme(), col().w_full().gap(1.0));
    for (i, sug) in suggestions.into_iter().take(6).enumerate() {
        let (sh, insert, label) = (Rc::clone(shared), sug.insert, sug.label);
        list = list.child(row().key(format!("{}-formula-sug-{i}", shared.key)).role("option").label(label.clone())
            .w_full().h(24.0).px(8.0).center_y().radius(theme.border_radius_xs).hover_fill(theme.color_bg_text_hover)
            .cursor(Cursor::Pointer).preserve_focus_on_press(true)
            .child(text(label).font(theme.font_sm()).color(theme.color_text).truncate())
            .on_press(TxHandler::from_erased(move |_, tx| {
                sh.update(|st| if let Some(ed) = st.editing.as_mut() {
                    let split = ed.draft.text.rfind(['=', '(', ')', ',', '+', '-', '*', '/', ':', ' ', '&', '<', '>']).map_or(0, |idx| idx + 1);
                    let next = format!("{}{insert}", &ed.draft.text[..split]);
                    ed.draft = focused_draft(&next, true);
                    st.active_formula_refs = extract_referenced_ranges(&next);
                });
                tx.instant();
            })));
    }
    let row_id = shared.row_key_at(edit.orig_idx, None).unwrap_or_default();
    PopupFrame::new(format!("{}-formula-popup", shared.key), grid_cell_key(&shared.key, &row_id, &edit.column_id))
        .placement(Placement::BottomLeft).gap(2.0).width_mode(PopupWidthMode::Fixed(188.0))
        .max_height(168.0).padding(4.0).child_gap(0.0).label("Formula suggestions".to_owned()).child(list).push(cx);
}

pub(in crate::data_grid) fn build_inline_cell_editor<T: 'static>(ctx: &RowCellCtx<'_, T>, col_res: &ResolvedColumn<T>) -> El {
    let (cx, shared, theme) = (ctx.cx, ctx.shared, ctx.cx.theme());
    let Some((edit, in_row_edit)) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        if let Some(re) = st.row_editing.as_ref() && re.display_row == ctx.display_idx && let Some(c) = re.cells.get(&col_res.def.id) {
            return Some((c.clone(), true));
        }
        st.editing.as_ref().filter(|e| e.column_id == col_res.def.id).map(|e| (e.clone(), false))
    }).flatten() else { return el() };
    let (editor_h, input_key, status) = ((ctx.row_h - 6.0).max(20.0), edit_input_key(&shared.key, ctx.row_id, &col_res.def.id), edit.error.as_ref().map(|_| ValidateStatus::Error));
    let key_handler = if in_row_edit { row_edit_key_handler(Rc::clone(shared), col_res.def.id.clone(), col_res.def.editor, col_res.def.number_editor) } else { edit_key_handler(Rc::clone(shared)) };
    let chrome_key = format!("{}-edit-chrome-{}-{}", shared.key, ctx.row_id, col_res.def.id);
    let chrome = |key: String, child: El| build_inline_chrome(cx, InlineChromeSpec { key, height: editor_h, disabled: false, read_only: false, status, focused: Some(true) }, child);
    let effective_editor = col_res.def.effective_editor_for(ctx.row_item, ctx.orig_idx);
    let editor_el = match effective_editor {
        GridCellEditorKind::Switch => {
            let checked = edit.draft.text.eq_ignore_ascii_case("true");
            let (sh_s, cid_s, next) = (Rc::clone(shared), col_res.def.id.clone(), if checked { "false" } else { "true" });
            build_inline_switch(cx, InlineSwitchSpec {
                key: format!("{}-edit-{}-{}", shared.key, ctx.row_id, col_res.def.id), aria_label: col_res.def.id.clone(),
                text_label: Some(if checked { "true" } else { "false" }.into()), checked, disabled: false, read_only: false, dense: true,
                on_press: Some(TxHandler::from_erased(move |sa, tx| {
                    if in_row_edit { set_row_edit_cell_value(&sh_s, &cid_s, next, tx); } else { commit_explicit_value(&sh_s, next, sa, tx); }
                })),
            })
        }
        GridCellEditorKind::Select if !col_res.def.editor_options.is_empty() => {
            let opts = &col_res.def.editor_options;
            let idx = opts.iter().position(|o| o.value == edit.draft.text || o.label == edit.draft.text).unwrap_or(0);
            let (sh_sel, cid_sel, next_val) = (Rc::clone(shared), col_res.def.id.clone(), opts[(idx + 1) % opts.len()].value.clone());
            chrome(chrome_key, text(opts[idx].label.clone()).font(theme.font_sm()).color(theme.color_text))
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    if in_row_edit { set_row_edit_cell_value(&sh_sel, &cid_sel, &next_val, tx); } else { commit_explicit_value(&sh_sel, &next_val, sa, tx); }
                }))
        }
        GridCellEditorKind::LargeText => build_large_text_anchor(cx, shared, col_res, ctx.row_id, &edit, editor_h),
        GridCellEditorKind::RichSelect => crate::data_grid::interact::rich_select::build_rich_select_editor(cx, shared, col_res, ctx.row_id, &edit, editor_h, status, input_key),
        GridCellEditorKind::Custom => {
            let inner = col_res.def.custom_editor.as_ref().map_or_else(|| text(edit.draft.text.clone()).font(theme.font_sm()).color(theme.color_text), |f| f(&edit.draft.text, cx));
            let input = text_input(&edit.draft, theme.font_sm()).key(input_key).label(col_res.def.id.clone()).single_line()
                .color(Color::TRANSPARENT).caret(Color::TRANSPARENT, Color::TRANSPARENT).absolute(0.0, 0.0).w_full().h(editor_h).focusable(true).on_input_key_handler(key_handler);
            chrome(chrome_key, row().w_full().h(editor_h).child(input).child(inner))
        }
        _ => {
            let font = if col_res.def.numeric { theme.font_tabular(theme.font_size_sm) } else { theme.font_sm() };
            let mut field = build_inline_text_input(cx, input_key, col_res.def.id.clone(), &edit.draft, font, None, false, false).on_input_key_handler(key_handler);
            if in_row_edit { field = attach_row_edit_focus(field, shared, &col_res.def.id, col_res.visual_col); }
            chrome(chrome_key, field)
        }
    };
    match edit.error {
        Some(err) => col().key(format!("{}-edit-wrap-{}-{}", shared.key, ctx.row_id, col_res.def.id)).w_full().gap(0.0)
            .child(editor_el.help(err.clone()))
            .child(text(err).key(format!("{}-edit-error-{}-{}", shared.key, ctx.row_id, col_res.def.id)).font(theme.font_sm()).color(theme.error.base)),
        None => editor_el,
    }
}

pub(in crate::data_grid) fn update_cell_selection(st: &mut GridStoreState, row: usize, col: usize, shift: bool, collapse: bool) {
    if shift {
        let anchor = st.cell_ranges.last().map(|(a, _)| *a).or_else(|| st.cell_range.map(|(a, _)| a)).or(st.active_cell).unwrap_or((row, col));
        st.active_cell = Some((row, col));
        if st.cell_ranges.is_empty() { st.set_single_cell_range(anchor, (row, col)); } else { st.set_latest_cell_range_disjoint(anchor, (row, col)); }
    } else {
        st.active_cell = Some((row, col));
        if collapse { st.set_single_cell_range((row, col), (row, col)); } else { st.clear_cell_ranges(); }
    }
}

pub(in crate::data_grid) fn handle_cell_click<T: 'static>(
    shared: &Rc<GridShared<T>>, display_idx: usize, visual_col: usize, mods: Mods, mut sa: StateAccess<'_>, tx: &mut Tx,
) {
    if display_idx >= shared.display.len() || shared.is_display_row_disabled(display_idx) { return; }
    let (ed_pos, rr) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        (st.editing.as_ref().map(|e| (e.display_row, e.visual_col)), st.row_editing.as_ref().map(|r| r.display_row))
    }).unwrap_or((None, None));
    if let Some((er, ec)) = ed_pos && (er != display_idx || ec != visual_col) {
        match shared.stop_editing_when_cells_lose_focus {
            GridLoseFocusPolicy::Ignore => {}
            GridLoseFocusPolicy::Cancel => cancel_edit_now(shared, tx),
            GridLoseFocusPolicy::Commit => {
                let Some(ed) = editing_cell_snapshot(shared) else { return };
                if !commit_edit_inner(shared, &ed.draft.text, None, sa.reborrow(), tx) { return; }
            }
        }
    }
    if let Some(row_idx) = rr {
        if row_idx == display_idx {
            if let Some(col) = shared.columns.get(visual_col) { let _ = focus_col_in_row_edit(shared, &col.def.id, tx); }
            return;
        }
        if !commit_row_edit(shared, 0, sa.reborrow(), tx) { return; }
    }
    let (primary, clicked_id) = (mods.cmd || mods.ctrl, shared.display_row_id(display_idx));
    let ordered_ids = if mods.shift { shared.ordered_visible_row_ids() } else { Vec::new() };
    let disabled_ids = if shared.selectable && mods.shift && clicked_id.is_some() { shared.disabled_row_ids() } else { HashSet::new() };
    let mut sel_changed = false;
    let next_state = shared.update_clone(|st| {
        sel_changed = shared.selectable && clicked_id.as_deref().is_some_and(|id| st.row_selection.click(id, primary, mods.shift, &ordered_ids, &disabled_ids));
        if shared.cell_selection {
            if mods.shift { update_cell_selection(st, display_idx, visual_col, true, true); }
            else if primary { st.append_cell_range((display_idx, visual_col), (display_idx, visual_col)); }
            else { update_cell_selection(st, display_idx, visual_col, false, true); }
        }
        st.active_cell = Some((display_idx, visual_col));
        note_cell_click(st, display_idx, visual_col, mods);
    });
    tx.focus(grid_focus_key(&shared.key), false); tx.instant();
    if sel_changed && let Some(cb) = &shared.callbacks.on_selection_change { cb(sa.reborrow(), &shared.resolve_selection_snapshot(&next_state), tx); }
    if shared.cell_selection && let Some(cb) = &shared.callbacks.on_cell_selection_changed {
        let ranges = next_state.normalized_cell_ranges();
        cb(sa.reborrow(), &ranges, tx);
    }
    if shared.single_click_edit && !mods.shift && !primary && is_editable_cell(shared, display_idx, visual_col) {
        start_edit_cell(shared, display_idx, visual_col, None, sa, tx);
    }
}

pub(in crate::data_grid) fn step_axis(mut idx: usize, mut pos: f32, count: usize, size: impl Fn(usize) -> f32) -> usize {
    if count == 0 { return 0; }
    idx = idx.min(count - 1);
    let mut cur = size(idx).max(1.0);
    if pos >= cur {
        while idx + 1 < count && pos >= cur {
            pos -= cur;
            idx += 1;
            cur = size(idx).max(1.0);
        }
    } else {
        while idx > 0 && pos < 0.0 {
            idx -= 1;
            pos += size(idx).max(1.0);
        }
    }
    idx
}

pub(in crate::data_grid) fn handle_cell_range_drag<T: 'static>(
    shared: &Rc<GridShared<T>>, start_row: usize, start_col: usize, cell_local_x: f32, cell_local_y: f32, d: &mut Drag, tx: &mut Tx,
) {
    match d.phase {
        Phase::Down => {
            d.set_data_xy([start_row as f32, start_col as f32]);
            begin_drag_scroll_session(shared, start_row, start_col, cell_local_x, cell_local_y, d.window);
            let mods = d.press_mods();
            shared.update(|st| {
                let saved = if st.cell_ranges.is_empty() { st.cell_range.into_iter().collect() } else { st.cell_ranges.clone() };
                let existing = st.cell_ranges.last().map(|(a, _)| *a).or_else(|| st.cell_range.map(|(a, _)| a));
                st.range_drag = RangeDragState {
                    active: true, anchor: Some((start_row, start_col)), focus: Some((start_row, start_col)),
                    drag_multi: mods.cmd || mods.ctrl, drag_shift: mods.shift,
                    drag_anchor: Some(if mods.shift { existing.unwrap_or((start_row, start_col)) } else { (start_row, start_col) }),
                    saved_ranges: Some(saved), saved_active_cell: st.active_cell, ..Default::default()
                };
            });
            tx.focus(grid_focus_key(&shared.key), false); tx.live_only();
        }
        Phase::Move => {
            let (already_moved, prev_focus) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                (st.range_drag.moved, st.range_drag.focus)
            }).unwrap_or((false, None));
            if !already_moved && !tx.drag_repeat() && d.dx.abs() < 3.0 && d.dy.abs() < 3.0 { tx.live_only(); return; }
            let (rows, cols) = (shared.display.len(), shared.columns.len());
            if rows == 0 || cols == 0 { return; }
            let out = step_drag_scroll(shared, start_row, start_col, cell_local_x, cell_local_y, d, true, true, tx);
            let (tr, tc) = (out.target_row, out.target_col);
            if already_moved && prev_focus == Some((tr, tc)) { tx.live_only(); return; }
            shared.update(|st| {
                let (anchor, drag_shift, drag_multi) = (st.range_drag.drag_anchor.unwrap_or((start_row, start_col)), st.range_drag.drag_shift, st.range_drag.drag_multi);
                let mut ranges = st.range_drag.saved_ranges.clone().unwrap_or_default();
                st.active_cell = Some((tr, tc)); st.range_drag.moved = true; st.last_click_cell = None; st.range_drag.focus = Some((tr, tc));
                if drag_shift { if let Some(last) = ranges.last_mut() { *last = (anchor, (tr, tc)); } else { ranges.push((anchor, (tr, tc))); } st.cell_ranges = ranges; }
                else if drag_multi { ranges.push((anchor, (tr, tc))); st.cell_ranges = ranges; }
                else { st.cell_ranges = vec![(anchor, (tr, tc))]; }
                st.cell_range = Some((anchor, (tr, tc)));
            });
            tx.instant();
        }
        Phase::Up if d.cancelled() => {
            clear_drag_scroll_session(shared);
            shared.update(|st| {
                let saved_active = st.range_drag.saved_active_cell;
                if let Some(saved) = st.range_drag.saved_ranges.take() { st.cell_ranges = saved; st.cell_range = st.cell_ranges.last().copied(); }
                else { st.set_single_cell_range((start_row, start_col), (start_row, start_col)); }
                st.active_cell = saved_active.or(Some((start_row, start_col)));
                st.range_drag = RangeDragState::default();
            });
            tx.instant();
        }
        Phase::Up => {
            clear_drag_scroll_session(shared);
            let mut changed_multi = false;
            shared.update(|st| {
                if st.range_drag.moved {
                    if st.range_drag.drag_multi || st.range_drag.drag_shift { st.commit_latest_cell_range_disjoint(); changed_multi = true; }
                    else { st.cell_range = st.cell_ranges.last().copied(); }
                }
                st.range_drag.active = false; st.range_drag.moved = false; st.range_drag.saved_ranges = None; st.range_drag.saved_active_cell = None;
            });
            tx.focus(grid_focus_key(&shared.key), false);
            if changed_multi { tx.instant(); } else { tx.live_only(); }
        }
    }
}

pub(in crate::data_grid) fn handle_fill_drag<T: 'static>(
    shared: &Rc<GridShared<T>>, start_row: usize, start_col: usize, d: &mut Drag, sa: StateAccess<'_>, tx: &mut Tx,
) {
    crate::data_grid::interact::fill_series::handle_fill_drag_2d(shared, start_row, start_col, d, sa, tx);
}
