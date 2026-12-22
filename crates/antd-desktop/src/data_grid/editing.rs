//! Inline cell editor rendering (`Text`, `Number`, `Select`, `Switch`), cell click/range/fill
//! pointer handling, validation-aware commit with directional traversal, and frame-level
//! keyboard handling (`Mod+C/X/V/A`, `Delete`, arrows, tree rows, edit wake-up).

use std::rc::Rc;

use rune::{
    Drag, El, Key, KeyHandler, Phase, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text,
    text_input,
};

use antd_tokens::types::ValidateStatus;

use crate::inline_controls::{
    InlineChromeSpec, InlineSwitchSpec, build_inline_chrome, build_inline_switch,
    build_inline_text_input,
};

use super::cell_render::RowCellCtx;
use super::range_selection;
use super::state::{ActiveCellEdit, RangeDragState};
use super::{
    GridCellEditorKind, GridShared, GridStoreState, ResolvedColumn, grid_focus_key,
    grid_row_element_key, selected_indices_after_sync,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditMove {
    Down,
    Up,
    Right,
    Left,
}

pub(super) fn edit_input_key(grid_key: &str, row_id: &str, col_id: &str) -> String {
    format!("{grid_key}-edit-{row_id}-{col_id}")
}

pub(super) fn validate_draft<T: 'static>(shared: &GridShared<T>, col_id: &str, text: &str) -> Option<String> {
    let col = shared.columns.iter().find(|c| c.def.id == col_id)?;
    if let Some(v) = &col.def.validator
        && let Some(msg) = v(text)
    {
        return Some(msg);
    }
    if col.def.editor == GridCellEditorKind::Number {
        let t = text.trim();
        let Ok(n) = t.parse::<f64>() else {
            return Some(shared.invalid_number_msg.clone());
        };
        if !n.is_finite() {
            return Some(shared.invalid_number_msg.clone());
        }
        let sp = &col.def.number_editor;
        if sp.min.is_some_and(|lo| n < lo) || sp.max.is_some_and(|hi| n > hi) {
            return Some(
                shared
                    .number_range_msg
                    .replace("{min}", &sp.min.map_or("-∞".into(), |v| format!("{v}")))
                    .replace("{max}", &sp.max.map_or("∞".into(), |v| format!("{v}"))),
            );
        }
    }
    if col.def.editor == GridCellEditorKind::Date {
        return super::row_edit::validate_date_str(
            text,
            &col.def.date_editor,
            &shared.invalid_date_msg,
        );
    }
    None
}

pub(super) fn is_editable_cell<T: 'static>(shared: &GridShared<T>, row: usize, col: usize) -> bool {
    if shared.is_display_row_disabled(row) {
        return false;
    }
    if !shared.display.is_data_row(row) {
        return false;
    }
    shared.columns.get(col).is_some_and(|c| c.def.is_editable())
}

fn next_cell<T: 'static>(
    shared: &GridShared<T>,
    row: usize,
    col: usize,
    dir: EditMove,
) -> Option<(usize, usize)> {
    let rows = shared.display.len();
    let cols = shared.columns.len();
    if rows == 0 || cols == 0 {
        return None;
    }
    match dir {
        EditMove::Right | EditMove::Left => {
            let step: isize = if dir == EditMove::Right { 1 } else { -1 };
            let mut c = col as isize;
            for _ in 0..cols {
                c += step;
                if c < 0 || c >= cols as isize {
                    return None;
                }
                let cu = c as usize;
                if is_editable_cell(shared, row, cu) {
                    return Some((row, cu));
                }
            }
            None
        }
        EditMove::Down | EditMove::Up => {
            let step: isize = if dir == EditMove::Down { 1 } else { -1 };
            let mut r = row as isize;
            for _ in 0..rows {
                r += step;
                if r < 0 || r >= rows as isize {
                    return None;
                }
                let ru = r as usize;
                if is_editable_cell(shared, ru, col) {
                    return Some((ru, col));
                }
            }
            None
        }
    }
}

pub(super) fn scroll_row_into_view<T: 'static>(shared: &GridShared<T>, display_row: usize, tx: &mut Tx) {
    let Some(orig) = shared.display.orig_index(display_row) else { return };
    if let Some(row_id) = shared.row_key_at(orig, None) {
        tx.scroll_into_view(grid_row_element_key(&shared.key, &row_id));
    }
}

pub(super) fn start_edit_cell<T: 'static>(
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    col_idx: usize,
    replace_with: Option<&str>,
    _sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    if shared.edit_type == super::row_edit::GridEditType::FullRow {
        super::row_edit::start_row_edit(shared, display_idx, col_idx, replace_with, tx);
        return;
    }
    if shared.is_display_row_disabled(display_idx) {
        return;
    }
    let Some(orig_idx) = shared.display.data_orig_index(display_idx) else {
        return;
    };
    let Some(col_res) = shared.columns.get(col_idx) else { return };
    if !col_res.def.is_editable() {
        return;
    }
    let column_id = col_res.def.id.clone();
    let source_text = shared
        .rows
        .with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx))
        .unwrap_or_default();
    // In batch mode an existing pending value is the starting draft (editing it back to the
    // source value removes the pending entry on commit).
    let initial_text = shared
        .batch_edits
        .borrow()
        .get(&orig_idx)
        .and_then(|cols| cols.get(&column_id))
        .map_or(source_text, |edit| edit.text.clone());
    let is_rich = col_res.def.editor == GridCellEditorKind::RichSelect;
    // Rich Select starts with an empty search query (current value is shown as placeholder and the
    // full option list opens); other editors seed the draft with the current cell text.
    let text = if is_rich {
        String::new()
    } else {
        replace_with.map(str::to_owned).unwrap_or_else(|| initial_text.clone())
    };
    let mut draft = TextEdit::new(&text);
    draft.anchor = text.len();
    draft.focus = text.len();
    draft.focused = true;
    let error = if is_rich { None } else { validate_draft(shared, &column_id, &text) };
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_default();
    shared.update(|st| {
    st.active_cell = Some((display_idx, col_idx));
    if shared.cell_selection && !st.cell_in_any_range(display_idx, col_idx) {
        st.set_single_cell_range((display_idx, col_idx), (display_idx, col_idx));
    }
    st.selection.set_cursor(Some(display_idx));
    st.col_window.pinned_col = Some(column_id.clone());
    st.editing = Some(ActiveCellEdit {
        display_row: display_idx,
        orig_idx,
        column_id: column_id.clone(),
        visual_col: col_idx,
        initial_text,
        draft,
        error,
        rich_highlight: 0,
    });
});
    tx.focus(super::row_edit::editor_focus_key(&shared.key, &row_id, &column_id, col_res.def.editor), false);
    scroll_row_into_view(shared, display_idx, tx);
    tx.instant();
}

pub(super) fn cancel_edit_now<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) {
    shared.update(|st| {
    st.editing = None;
    st.pending_edit_scroll = None;
    st.col_window.pinned_col = None;
});
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

pub(super) fn mark_edit_error<T: 'static>(shared: &Rc<GridShared<T>>, err: &str, tx: &mut Tx) {
    shared.update(|st| {
    if let Some(ed) = st.editing.as_mut() {
        ed.error = Some(err.to_owned());
    }
});
    tx.instant();
}

pub(super) fn commit_explicit_value<T: 'static>(
    shared: &Rc<GridShared<T>>,
    new_text: &str,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let Some(edit) = editing_cell_snapshot(shared) else {
        return;
    };
    if let Some(err) = validate_draft(shared, &edit.column_id, new_text) {
        mark_edit_error(shared, &err, tx);
        return;
    }
    let changed = new_text != edit.initial_text;
    let display_row = edit.display_row;
    let col = edit.visual_col;
    shared.update(|st| {
    st.editing = None;
    st.col_window.pinned_col = None;
});
    if changed {
        let ch = super::undo_redo::snapshot_cell_change(shared, display_row, col, new_text);
        let (range, active) = super::undo_redo::snapshot_selection(shared);
        range_selection::emit_cell_change(shared, display_row, col, new_text, sa.reborrow(), tx);
        if let Some(c) = ch {
            super::undo_redo::record_action(shared, super::undo_redo::GridUndoAction {
                changes: vec![c], initial_range: range, final_range: range,
                initial_active: active, final_active: active,
            });
        }
    }
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

fn commit_edit_move<T: 'static>(
    shared: &Rc<GridShared<T>>,
    dir: EditMove,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(edit) = editing_cell_snapshot(shared) else {
        return true;
    };
    let new_text = edit.draft.text.clone();
    if let Some(err) = validate_draft(shared, &edit.column_id, &new_text) {
        mark_edit_error(shared, &err, tx);
        return false;
    }
    let changed = new_text != edit.initial_text;
    let display_row = edit.display_row;
    let col = edit.visual_col;
    let next = next_cell(shared, display_row, col, dir);
    shared.update(|st| {
    st.editing = None;
    st.pending_edit_scroll = None;
    st.col_window.pinned_col = None;
    if let Some((nr, nc)) = next {
        st.active_cell = Some((nr, nc));
        if shared.cell_selection {
            st.set_single_cell_range((nr, nc), (nr, nc));
        }
        st.selection.set_cursor(Some(nr));
    } else if shared.cell_selection {
        st.set_single_cell_range((display_row, col), (display_row, col));
    }
});
    if changed {
        let ch = super::undo_redo::snapshot_cell_change(shared, display_row, col, &new_text);
        let (range, active) = super::undo_redo::snapshot_selection(shared);
        range_selection::emit_cell_change(shared, display_row, col, &new_text, sa.reborrow(), tx);
        if let Some(c) = ch {
            super::undo_redo::record_action(shared, super::undo_redo::GridUndoAction {
                changes: vec![c], initial_range: range, final_range: range,
                initial_active: active, final_active: active,
            });
        }
    }
    tx.focus(grid_focus_key(&shared.key), false);
    if let Some((nr, nc)) = next {
        super::excel_keys::scroll_cell_into_view(shared, nr, nc, tx);
    }
    tx.instant();
    true
}

pub(super) fn editing_cell_snapshot<T: 'static>(shared: &GridShared<T>) -> Option<ActiveCellEdit> {
    shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)
        .and_then(|s| s.editing)
}

fn edit_key_handler<T: 'static>(shared: Rc<GridShared<T>>) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| {
        match ev.key {
            Key::Escape => {
                cancel_edit_now(&shared, tx);
                return true;
            }
            Key::Enter if (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt => {
                let _ = super::excel_keys::commit_edit_fill_range(&shared, sa, tx);
                return true;
            }
            Key::Enter => {
                let dir = if ev.mods.shift { EditMove::Up } else { EditMove::Down };
                let _ = commit_edit_move(&shared, dir, sa, tx);
                return true;
            }
            Key::Tab => {
                let dir = if ev.mods.shift { EditMove::Left } else { EditMove::Right };
                let _ = commit_edit_move(&shared, dir, sa, tx);
                return true;
            }
            Key::Up | Key::Down => {
                let step = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
                    let ed = st.editing.as_ref()?;
                    let col = shared.columns.iter().find(|c| c.def.id == ed.column_id)?;
                    (col.def.editor == GridCellEditorKind::Number).then_some((ed.column_id.clone(), col.def.number_editor))
                }).flatten();
                if let Some((cid, spec)) = step {
                    let sign = if ev.key == Key::Up { 1.0 } else { -1.0 };
                    shared.update(|st| {
                        if let Some(ed) = st.editing.as_mut() {
                            let next = super::row_edit::step_number_draft(&ed.draft.text, &spec, sign);
                            ed.draft = TextEdit::new(&next);
                            ed.draft.anchor = next.len();
                            ed.draft.focus = next.len();
                            ed.draft.focused = true;
                            ed.error = validate_draft(&shared, &cid, &next);
                        }
                    });
                    tx.instant();
                    return true;
                }
                if !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && !ev.mods.shift {
                    let dir = if ev.key == Key::Up { EditMove::Up } else { EditMove::Down };
                    let _ = commit_edit_move(&shared, dir, sa, tx);
                    return true;
                }
            }
            _ => {}
        }
        let handled = super::types::apply_editing_key(&shared, &ev, |ed| {
            ed.error = validate_draft(&shared, &ed.column_id, &ed.draft.text);
        });
        if handled {
            tx.instant();
        }
        handled
    })
}

pub(super) fn build_inline_cell_editor<T: 'static>(
    ctx: &RowCellCtx<'_, T>,
    col_res: &ResolvedColumn<T>,
) -> El {
    let cx = ctx.cx;
    let shared = ctx.shared;
    let theme = cx.theme();
    let (edit, in_row_edit) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        if let Some(re) = st.row_editing.as_ref()
            && re.display_row == ctx.display_idx
            && let Some(cell) = re.cells.get(&col_res.def.id)
        {
            return Some((cell.clone(), true));
        }
        st.editing.as_ref().filter(|e| e.column_id == col_res.def.id).map(|e| (e.clone(), false))
    }).flatten().unzip();
    let (Some(edit), Some(in_row_edit)) = (edit, in_row_edit) else {
        return el();
    };
    let editor_h = (ctx.row_h - 6.0).max(20.0);
    let input_key = edit_input_key(&shared.key, ctx.row_id, &col_res.def.id);
    let status = edit.error.as_ref().map(|_| ValidateStatus::Error);
    let key_handler = if in_row_edit {
        super::row_edit::row_edit_key_handler(
            Rc::clone(shared), col_res.def.id.clone(), col_res.def.editor, col_res.def.number_editor,
        )
    } else {
        edit_key_handler(Rc::clone(shared))
    };
    let chrome = |key: String, child: El| {
        build_inline_chrome(
            cx,
            InlineChromeSpec {
                key,
                height: editor_h,
                disabled: false,
                read_only: false,
                status,
                focused: Some(true),
            },
            child,
        )
    };
    let editor_el = match col_res.def.editor {
        GridCellEditorKind::Switch => {
            let checked = edit.draft.text.eq_ignore_ascii_case("true");
            let sh_s = Rc::clone(shared);
            let on_press = TxHandler::from_erased(move |sa, tx| {
                let next = if checked { "false" } else { "true" };
                commit_explicit_value(&sh_s, next, sa, tx);
            });
            build_inline_switch(
                cx,
                InlineSwitchSpec {
                    key: format!("{}-edit-{}-{}", shared.key, ctx.row_id, col_res.def.id),
                    aria_label: col_res.def.id.clone(),
                    text_label: Some(if checked { "true" } else { "false" }.into()),
                    checked,
                    disabled: false,
                    read_only: false,
                    dense: true,
                    on_press: Some(on_press),
                },
            )
        }
        GridCellEditorKind::Select if !col_res.def.editor_options.is_empty() => {
            let options = col_res.def.editor_options.clone();
            let cur = edit.draft.text.clone();
            let idx = options.iter().position(|o| o.value == cur || o.label == cur).unwrap_or(0);
            let next_val = options[(idx + 1) % options.len()].value.clone();
            let display = options[idx].label.clone();
            let sh_sel = Rc::clone(shared);
            let on_press = TxHandler::from_erased(move |sa, tx| {
                commit_explicit_value(&sh_sel, &next_val, sa, tx);
            });
            chrome(
                format!("{}-edit-chrome-{}-{}", shared.key, ctx.row_id, col_res.def.id),
                text(display).font(theme.font_sm()).color(theme.color_text),
            )
            .on_press(on_press)
        }
        GridCellEditorKind::LargeText => super::row_edit::build_large_text_anchor(
            cx, shared, col_res, ctx.row_id, &edit, editor_h,
        ),
        GridCellEditorKind::RichSelect => super::rich_select::build_rich_select_editor(
            cx,
            shared,
            col_res,
            ctx.row_id,
            &edit,
            editor_h,
            status,
            input_key.clone(),
        ),
        GridCellEditorKind::Custom => {
            let draft_text = edit.draft.text.clone();
            let inner = col_res
                .def
                .custom_editor
                .as_ref()
                .map(|f| f(&draft_text, cx))
                .unwrap_or_else(|| text(draft_text.clone()).font(theme.font_sm()).color(theme.color_text));
            let input = text_input(&edit.draft, theme.font_sm())
                .key(input_key.clone())
                .label(col_res.def.id.clone())
                .single_line()
                .color(rune::Color::TRANSPARENT)
                .caret(rune::Color::TRANSPARENT, rune::Color::TRANSPARENT)
                .absolute(0.0, 0.0)
                .w_full()
                .h(editor_h)
                .focusable(true)
                .on_input_key_handler(key_handler.clone());
            let field = row()
                .w_full()
                .h(editor_h)
                .child(input)
                .child(inner);
            chrome(
                format!("{}-edit-chrome-{}-{}", shared.key, ctx.row_id, col_res.def.id),
                field,
            )
        }
        _ => {
            let font = if col_res.def.numeric {
                theme.font_tabular(theme.font_size_sm)
            } else {
                theme.font_sm()
            };
            let field = build_inline_text_input(
                cx,
                input_key.clone(),
                col_res.def.id.clone(),
                &edit.draft,
                font,
                None,
                false,
                false,
            );
            let mut field = field.on_input_key_handler(key_handler);
            if in_row_edit {
                field = super::row_edit::attach_row_edit_focus(field, shared, &col_res.def.id, col_res.visual_col);
            }
            chrome(
                format!("{}-edit-chrome-{}-{}", shared.key, ctx.row_id, col_res.def.id),
                field,
            )
        }
    };
    if let Some(err) = edit.error.clone() {
        col()
            .key(format!("{}-edit-wrap-{}-{}", shared.key, ctx.row_id, col_res.def.id))
            .w_full()
            .gap(0.0)
            .child(editor_el.help(err.clone()))
            .child(
                text(err)
                    .key(format!("{}-edit-error-{}-{}", shared.key, ctx.row_id, col_res.def.id))
                    .font(theme.font_sm())
                    .color(theme.error.base),
            )
    } else {
        editor_el
    }
}

pub(super) fn update_cell_selection(
    st: &mut GridStoreState,
    row: usize,
    col: usize,
    shift: bool,
    collapse: bool,
) {
    if shift {
        let anchor = st
            .cell_ranges
            .last()
            .map(|(a, _)| *a)
            .or_else(|| st.cell_range.map(|(a, _)| a))
            .or(st.active_cell)
            .unwrap_or((row, col));
        st.active_cell = Some((row, col));
        if st.cell_ranges.is_empty() {
            st.set_single_cell_range(anchor, (row, col));
        } else {
            st.set_latest_cell_range_disjoint(anchor, (row, col));
        }
    } else {
        st.active_cell = Some((row, col));
        if collapse {
            st.set_single_cell_range((row, col), (row, col));
        } else {
            st.clear_cell_ranges();
        }
    }
}

pub(super) fn handle_cell_click<T: 'static>(
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    visual_col: usize,
    mods: rune::Mods,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let total = shared.display.len();
    if display_idx >= total || shared.is_display_row_disabled(display_idx) {
        return;
    }
    let active_edits = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        (
            st.editing.as_ref().map(|e| (e.display_row, e.visual_col)),
            st.row_editing.as_ref().map(|r| r.display_row),
        )
    }).unwrap_or((None, None));
    if let Some((er, ec)) = active_edits.0
        && (er != display_idx || ec != visual_col)
    {
        let txt = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            st.editing.as_ref().map(|e| e.draft.text.clone())
        }).flatten().unwrap_or_default();
        let Some(ed) = editing_cell_snapshot(shared) else { return };
        if let Some(err) = validate_draft(shared, &ed.column_id, &txt) {
            mark_edit_error(shared, &err, tx);
            return;
        }
        commit_explicit_value(shared, &txt, sa.reborrow(), tx);
    }
    if let Some(rr) = active_edits.1 {
        if rr == display_idx {
            if let Some(col) = shared.columns.get(visual_col) {
                let _ = super::row_edit::focus_col_in_row_edit(shared, &col.def.id, tx);
            }
            return;
        }
        if !super::row_edit::commit_row_edit(shared, 0, sa.reborrow(), tx) {
            return;
        }
    }
    let primary = mods.cmd || mods.ctrl;
    let mut next_selected = None;
    shared.update(|st| {
    let sel_changed = shared.selectable
        && shared.display.orig_index(display_idx).is_some()
        && st.selection.click(display_idx, mods, |i| shared.is_display_row_disabled(i));
    if shared.cell_selection {
        if mods.shift {
            update_cell_selection(st, display_idx, visual_col, true, true);
        } else if primary {
            // Ctrl/Cmd+click appends a new 1x1 range (AG Grid Multi-Range Selection parity).
            st.append_cell_range((display_idx, visual_col), (display_idx, visual_col));
        } else {
            update_cell_selection(st, display_idx, visual_col, false, true);
        }
    }
    st.active_cell = Some((display_idx, visual_col));
    super::excel_keys::note_cell_click(st, display_idx, visual_col, mods);
    if sel_changed {
        next_selected = Some(selected_indices_after_sync(shared, st.selection.selected()));
    }
});
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
    if let (Some(sel), Some(cb)) = (next_selected, &shared.callbacks.on_selection_change) {
        cb(sa, &sel, tx);
    }
}

/// Handles pointer-drag 2D range selection across cells. Ctrl/Cmd+drag appends a new disjoint
/// range, Shift+drag extends the newest range from its anchor, plain drag replaces all ranges,
/// and Escape restores the pre-drag ranges/active cell.
pub(super) fn handle_cell_range_drag<T: 'static>(
    shared: &Rc<GridShared<T>>,
    start_row: usize,
    start_col: usize,
    d: &mut Drag,
    tx: &mut Tx,
) {
    match d.phase {
        Phase::Down => {
            d.set_data_xy([start_row as f32, start_col as f32]);
            let mods = d.press_mods();
            let primary = mods.cmd || mods.ctrl;
            shared.update(|st| {
            let saved: Vec<((usize, usize), (usize, usize))> = if st.cell_ranges.is_empty() {
                st.cell_range.into_iter().collect()
            } else {
                st.cell_ranges.clone()
            };
            let existing_anchor = st
                .cell_ranges
                .last()
                .map(|(a, _)| *a)
                .or_else(|| st.cell_range.map(|(a, _)| a));
            let drag_anchor = if mods.shift {
                existing_anchor.unwrap_or((start_row, start_col))
            } else {
                (start_row, start_col)
            };
            st.range_drag = RangeDragState {
                active: true,
                anchor: Some((start_row, start_col)),
                focus: Some((start_row, start_col)),
                drag_multi: primary,
                drag_shift: mods.shift,
                drag_anchor: Some(drag_anchor),
                saved_ranges: Some(saved),
                saved_active_cell: st.active_cell,
                ..Default::default()
            };
        });
            tx.focus(grid_focus_key(&shared.key), false);
            tx.live_only();
        }
        Phase::Move => {
            if d.dx.abs() < 3.0 && d.dy.abs() < 3.0 {
                tx.live_only();
                return;
            }
            let rows = shared.display.len();
            let cols = shared.columns.len();
            if rows == 0 || cols == 0 {
                return;
            }
            let mut dy = d.dy;
            let mut tr = start_row;
            if dy > 0.0 {
                while tr + 1 < rows && dy > shared.row_height_at(tr) * 0.5 {
                    dy -= shared.row_height_at(tr) * 0.5 + shared.row_height_at(tr + 1) * 0.5;
                    tr += 1;
                }
            } else if dy < 0.0 {
                let mut ady = -dy;
                while tr > 0 && ady > shared.row_height_at(tr) * 0.5 {
                    ady -= shared.row_height_at(tr) * 0.5 + shared.row_height_at(tr - 1) * 0.5;
                    tr -= 1;
                }
            }
            let mut dx = d.dx;
            let mut tc = start_col;
            if dx > 0.0 {
                while tc + 1 < cols && dx > shared.columns[tc].width * 0.5 {
                    dx -= shared.columns[tc].width * 0.5 + shared.columns[tc + 1].width * 0.5;
                    tc += 1;
                }
            } else if dx < 0.0 {
                let mut adx = -dx;
                while tc > 0 && adx > shared.columns[tc].width * 0.5 {
                    adx -= shared.columns[tc].width * 0.5 + shared.columns[tc - 1].width * 0.5;
                    tc -= 1;
                }
            }
            shared.update(|st| {
            let drag = st.range_drag.clone();
            let anchor = drag.drag_anchor.unwrap_or((start_row, start_col));
            let saved = drag.saved_ranges.clone().unwrap_or_default();
            st.active_cell = Some((tr, tc));
            st.range_drag.moved = true;
            st.last_click_cell = None;
            st.range_drag.focus = Some((tr, tc));
            if drag.drag_shift {
                let mut ranges = saved;
                if let Some(last) = ranges.last_mut() {
                    *last = (anchor, (tr, tc));
                } else {
                    ranges.push((anchor, (tr, tc)));
                }
                st.cell_ranges = ranges;
                st.cell_range = Some((anchor, (tr, tc)));
            } else if drag.drag_multi {
                let mut ranges = saved;
                ranges.push((anchor, (tr, tc)));
                st.cell_ranges = ranges;
                st.cell_range = Some((anchor, (tr, tc)));
            } else {
                st.cell_ranges = vec![(anchor, (tr, tc))];
                st.cell_range = Some((anchor, (tr, tc)));
            }
        });
            tx.instant();
        }
        Phase::Up => {
            if d.cancelled() {
                shared.update(|st| {
                let saved = st.range_drag.saved_ranges.clone();
                let saved_active = st.range_drag.saved_active_cell;
                if let Some(saved) = saved {
                    st.cell_ranges = saved;
                    st.cell_range = st.cell_ranges.last().copied();
                } else {
                    st.set_single_cell_range((start_row, start_col), (start_row, start_col));
                }
                st.active_cell = saved_active.or(Some((start_row, start_col)));
                st.range_drag = RangeDragState::default();
            });
                tx.instant();
            } else {
                let mut changed_multi = false;
                shared.update(|st| {
                let drag = st.range_drag.clone();
                if drag.moved {
                    if drag.drag_multi || drag.drag_shift {
                        st.commit_latest_cell_range_disjoint();
                        changed_multi = true;
                    } else {
                        st.cell_range = st.cell_ranges.last().copied();
                    }
                }
                st.range_drag.active = false;
                st.range_drag.moved = false;
                st.range_drag.saved_ranges = None;
                st.range_drag.saved_active_cell = None;
            });
                tx.focus(grid_focus_key(&shared.key), false);
                if changed_multi { tx.instant(); } else { tx.live_only(); }
            }
        }
    }
}

/// Handles fill-handle drag preview and commit (`Escape` cancels without callbacks).
pub(super) fn handle_fill_drag<T: 'static>(
    shared: &Rc<GridShared<T>>,
    start_row: usize,
    start_col: usize,
    d: &mut Drag,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    super::fill_series::handle_fill_drag_2d(shared, start_row, start_col, d, sa, tx);
}

