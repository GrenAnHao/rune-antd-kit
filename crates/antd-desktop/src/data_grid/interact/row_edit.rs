//! Full Row Editing (`editType = "fullRow"`), strict ISO `Date` validator, `Number` stepper,
//! and `LargeText` multiline popup editor.

use std::collections::HashMap;
use std::rc::Rc;
use rune::{Align, El, InputPressHandler, Key, KeyHandler, Side, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text, text_input};
use antd_primitives::context::UiCtx;
use antd_tokens::types::ComponentSize;
use crate::action_button::DesktopActionButton;
use crate::data_grid::interact::editing::{
    cancel_edit_now, commit_explicit_value, edit_input_key, editing_cell_snapshot, focused_draft,
    is_editable_cell, mark_edit_error, scroll_row_into_view, validate_draft,
};
use crate::data_grid::interact::undo_redo::{self, GridUndoAction};
use crate::data_grid::model::column::{GridCellEditorKind, GridDateEditorSpec, GridNumberEditorSpec};
use crate::data_grid::range_selection;
use crate::data_grid::state::ActiveCellEdit;
use crate::data_grid::types::{GridCellEditEvent, GridEditSource};
use crate::data_grid::{GridShared, GridStoreState, ResolvedColumn, grid_focus_key};
use crate::locale::DataGridLocale;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridEditType { #[default] Cell, FullRow }

#[derive(Clone, Debug)]
pub struct ActiveRowEdit { pub display_row: usize, pub orig_idx: usize, pub focused_col: String, pub cells: HashMap<String, ActiveCellEdit> }

pub(in crate::data_grid) fn editor_focus_key(grid_key: &str, row_id: &str, col_id: &str, kind: GridCellEditorKind) -> String {
    if kind == GridCellEditorKind::LargeText { format!("{grid_key}-largetext-input-{row_id}-{col_id}") } else { edit_input_key(grid_key, row_id, col_id) }
}

pub(in crate::data_grid) fn set_row_edit_cell_value<T: 'static>(shared: &Rc<GridShared<T>>, col_id: &str, next_text: &str, tx: &mut Tx) {
    shared.update(|st| if let Some(ed) = st.row_editing.as_mut().and_then(|re| re.cells.get_mut(col_id)) {
        ed.draft = focused_draft(next_text, ed.draft.focused);
        ed.error = validate_draft(shared, col_id, next_text);
    });
    tx.instant();
}

pub(in crate::data_grid) fn attach_row_edit_focus<T: 'static>(field: El, shared: &Rc<GridShared<T>>, col_id: &str, col_idx: usize) -> El {
    let (sh_p, cid_p, sh_f, cid_f) = (Rc::clone(shared), col_id.to_owned(), Rc::clone(shared), col_id.to_owned());
    field.on_input_press_handler(InputPressHandler::any(move |_, tx| { let _ = focus_col_in_row_edit(&sh_p, &cid_p, tx); true }))
        .on_focus_change_any(move |focused, _| if focused {
            sh_f.update(|st| if let Some(re) = st.row_editing.as_mut() {
                re.focused_col = cid_f.clone();
                for (cid, ed) in &mut re.cells { ed.draft.focused = cid == &cid_f; }
                st.active_cell = Some((re.display_row, col_idx));
                st.col_window.pinned_col = Some(cid_f.clone());
            });
        })
}

pub(crate) fn validate_date_str(raw: &str, spec: &GridDateEditorSpec, invalid_msg: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() { return None; }
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' { return Some(invalid_msg.to_owned()); }
    let (Ok(year), Ok(month), Ok(day)) = (s[0..4].parse::<u32>(), s[5..7].parse::<u32>(), s[8..10].parse::<u32>()) else { return Some(invalid_msg.to_owned()); };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 if leap => 29, 2 => 28, _ => return Some(invalid_msg.to_owned()) };
    (day == 0 || day > max_day || spec.min.as_deref().is_some_and(|m| s < m) || spec.max.as_deref().is_some_and(|m| s > m)).then(|| invalid_msg.to_owned())
}

pub(crate) fn step_number_draft(current: &str, spec: &GridNumberEditorSpec, delta_sign: f64) -> String {
    let base = current.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0);
    let mut next = base + delta_sign * if spec.step.is_finite() && spec.step > 0.0 { spec.step } else { 1.0 };
    if !next.is_finite() { return String::new(); }
    if let Some(min) = spec.min { next = next.max(min); }
    if let Some(max) = spec.max { next = next.min(max); }
    if let Some(p) = spec.precision { format!("{next:.p$}") }
    else if next.abs() <= 1e15 && (next - next.round()).abs() < 1e-9 { format!("{}", next.round() as i64) }
    else { format!("{next}") }
}

pub(in crate::data_grid) fn start_row_edit<T: 'static>(
    shared: &Rc<GridShared<T>>, display_idx: usize, focus_col_idx: usize, replace_with: Option<&str>, sa: StateAccess<'_>, tx: &mut Tx,
) {
    if shared.is_display_row_disabled(display_idx) { return; }
    let (Some(orig_idx), Some(target_col)) = (shared.display.data_orig_index(display_idx), shared.columns.get(focus_col_idx)) else { return };
    if !target_col.def.is_editable() { return; }
    let (row_id, focused_col_id, mut cells) = (shared.row_key_at(orig_idx, None).unwrap_or_default(), target_col.def.id.clone(), HashMap::new());
    let target_editor = shared.rows.with_row(orig_idx, |it| target_col.def.effective_editor_for(it, orig_idx)).unwrap_or(target_col.def.editor);
    for col_res in &shared.columns {
        if !shared.rows.with_row(orig_idx, |it| col_res.def.is_editable_at(it, orig_idx)).unwrap_or_else(|| col_res.def.is_editable()) { continue; }
        let cid = col_res.def.id.clone();
        let src = shared.rows.with_row(orig_idx, |it| col_res.def.extract_text(it, orig_idx)).unwrap_or_default();
        let eff_ed = shared.rows.with_row(orig_idx, |it| col_res.def.effective_editor_for(it, orig_idx)).unwrap_or(col_res.def.editor);
        let initial_text = shared.batch_edits.borrow().get(&orig_idx).and_then(|c| c.get(&cid)).map_or(src, |e| e.text.clone());
        let (is_rich, is_target) = (eff_ed == GridCellEditorKind::RichSelect, cid == focused_col_id);
        let text = if !is_rich && is_target { replace_with.map(str::to_owned).unwrap_or_else(|| initial_text.clone()) } else { initial_text.clone() };
        let error = (!is_rich).then(|| validate_draft(shared, &cid, &text)).flatten();
        cells.insert(cid.clone(), ActiveCellEdit {
            display_row: display_idx, orig_idx, column_id: cid, visual_col: col_res.visual_col,
            initial_text, draft: focused_draft(&text, is_target), error, rich_highlight: 0,
        });
    }
    let init_val = cells.get(&focused_col_id).map(|c| c.initial_text.clone()).unwrap_or_default();
    shared.update(|st| {
        st.editing = None; st.active_cell = Some((display_idx, focus_col_idx));
        if shared.cell_selection { st.set_single_cell_range((display_idx, focus_col_idx), (display_idx, focus_col_idx)); }
        st.row_selection.set_cursor(Some(row_id.clone())); st.col_window.pinned_col = Some(focused_col_id.clone());
        st.row_editing = Some(ActiveRowEdit { display_row: display_idx, orig_idx, focused_col: focused_col_id.clone(), cells });
    });
    if let Some(cb) = &shared.callbacks.on_row_editing_started {
        cb(sa, &GridCellEditEvent { orig_idx, display_row: display_idx, row_id: row_id.clone(), column_id: focused_col_id.clone(), value: init_val, cancelled: false }, tx);
    }
    tx.focus(editor_focus_key(&shared.key, &row_id, &focused_col_id, target_editor), false);
    scroll_row_into_view(shared, display_idx, tx); tx.instant();
}

pub(in crate::data_grid) fn focus_col_in_row_edit<T: 'static>(shared: &Rc<GridShared<T>>, col_id: &str, tx: &mut Tx) -> bool {
    let Some((orig_idx, display_row, visual_col)) = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        let re = st.row_editing.as_ref()?;
        Some((re.orig_idx, re.display_row, re.cells.get(col_id)?.visual_col))
    }).flatten() else { return false };
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_default();
    shared.update(|st| if let Some(re) = st.row_editing.as_mut() {
        re.focused_col = col_id.to_owned();
        for (cid, ed) in &mut re.cells { ed.draft.focused = cid == col_id; }
        st.active_cell = Some((display_row, visual_col)); st.col_window.pinned_col = Some(col_id.to_owned());
    });
    tx.focus(editor_focus_key(&shared.key, &row_id, col_id, shared.columns.get(visual_col).map_or(GridCellEditorKind::Text, |c| c.def.editor)), false);
    tx.instant(); true
}

pub(in crate::data_grid) fn cancel_row_edit<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) {
    shared.update(|st| { st.row_editing = None; st.pending_edit_scroll = None; st.col_window.pinned_col = None; st.active_formula_refs.clear(); });
    tx.focus(grid_focus_key(&shared.key), false); tx.instant();
}

pub(in crate::data_grid) fn cancel_row_edit_with_sa<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) {
    let re = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.row_editing.clone()).flatten();
    cancel_row_edit(shared, tx);
    if let Some(re) = re && let Some(cb) = &shared.callbacks.on_row_editing_stopped {
        let row_id = shared.row_key_at(re.orig_idx, None).unwrap_or_default();
        cb(sa, &GridCellEditEvent { orig_idx: re.orig_idx, display_row: re.display_row, row_id, column_id: re.focused_col, value: String::new(), cancelled: true }, tx);
    }
}

pub(in crate::data_grid) fn commit_row_edit<T: 'static>(shared: &Rc<GridShared<T>>, move_row_delta: isize, mut sa: StateAccess<'_>, tx: &mut Tx) -> bool {
    let Some(re) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).and_then(|st| st.row_editing) else { return true };
    let mut ordered: Vec<String> = shared.columns.iter().filter(|c| re.cells.contains_key(&c.def.id)).map(|c| c.def.id.clone()).collect();
    if ordered.is_empty() { ordered.extend(re.cells.keys().cloned()); }
    let (mut errors, mut first_invalid) = (HashMap::new(), None);
    for cid in &ordered {
        if let Some(cell) = re.cells.get(cid) && cell.draft.text != cell.initial_text && let Some(err) = validate_draft(shared, cid, &cell.draft.text) {
            first_invalid.get_or_insert_with(|| cid.clone()); errors.insert(cid.clone(), err);
        }
    }
    if let Some(bad_col) = first_invalid {
        let row_id = shared.row_key_at(re.orig_idx, None).unwrap_or_default();
        shared.update(|st| if let Some(active) = st.row_editing.as_mut() {
            active.focused_col = bad_col.clone();
            for (cid, ed) in &mut active.cells { ed.error = errors.get(cid).cloned(); ed.draft.focused = cid == &bad_col; }
        });
        let kind = shared.columns.iter().find(|c| c.def.id == bad_col).map_or(GridCellEditorKind::Text, |c| c.def.editor);
        tx.focus(editor_focus_key(&shared.key, &row_id, &bad_col, kind), false); tx.instant(); return false;
    }
    let (init_range, init_active) = undo_redo::snapshot_selection(shared);
    let (mut to_emit, mut undo_changes) = (Vec::new(), Vec::new());
    for cid in &ordered {
        let Some(cell) = re.cells.get(cid) else { continue };
        if !is_editable_cell(shared, re.display_row, cell.visual_col) || cell.draft.text == cell.initial_text { continue; }
        if let Some(ch) = undo_redo::snapshot_cell_change(shared, re.display_row, cell.visual_col, &cell.draft.text) { undo_changes.push(ch); }
        to_emit.push((cell.visual_col, cell.draft.text.clone()));
    }
    let next_row = (move_row_delta != 0).then(|| {
        let (mut r, max_r) = (re.display_row as isize, shared.display.len() as isize);
        loop { r += move_row_delta; if r < 0 || r >= max_r { break None; } let ru = r as usize; if shared.display.is_data_row(ru) && !shared.is_display_row_disabled(ru) { break Some(ru); } }
    }).flatten();
    let focus_vc = re.cells.get(&re.focused_col).map_or(0, |c| c.visual_col);
    shared.update(|st| {
        st.row_editing = None; st.pending_edit_scroll = None; st.col_window.pinned_col = None; st.active_formula_refs.clear();
        if let Some(nr) = next_row {
            st.active_cell = Some((nr, focus_vc));
            if shared.cell_selection { st.set_single_cell_range((nr, focus_vc), (nr, focus_vc)); }
            st.row_selection.set_cursor(shared.display_row_id(nr));
        }
    });
    for (vc, val) in to_emit { range_selection::emit_cell_change_with_source(shared, re.display_row, vc, &val, GridEditSource::FullRow, sa.reborrow(), tx); }
    if !undo_changes.is_empty() && !shared.read_only_edit {
        let (final_range, final_active) = undo_redo::snapshot_selection(shared);
        undo_redo::record_action(shared, GridUndoAction { changes: undo_changes, initial_range: init_range, final_range, initial_active: init_active, final_active, ..Default::default() });
    }
    if let Some(cb) = &shared.callbacks.on_row_editing_stopped {
        let row_id = shared.row_key_at(re.orig_idx, None).unwrap_or_default();
        let val = re.cells.get(&re.focused_col).map(|c| c.draft.text.clone()).unwrap_or_default();
        cb(sa.reborrow(), &GridCellEditEvent { orig_idx: re.orig_idx, display_row: re.display_row, row_id, column_id: re.focused_col, value: val, cancelled: false }, tx);
    }
    tx.focus(grid_focus_key(&shared.key), false);
    if let Some(nr) = next_row { scroll_row_into_view(shared, nr, tx); }
    tx.instant(); true
}

pub(in crate::data_grid) fn row_edit_key_handler<T: 'static>(
    shared: Rc<GridShared<T>>, col_id: String, editor_kind: GridCellEditorKind, number_spec: GridNumberEditorSpec,
) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| match ev.key {
        Key::Escape => { cancel_row_edit_with_sa(&shared, sa, tx); true }
        Key::Enter => { let _ = commit_row_edit(&shared, if ev.mods.shift { -1 } else { 1 }, sa, tx); true }
        Key::Tab => {
            let ids: Vec<String> = shared.columns.iter().filter(|c| c.def.is_editable()).map(|c| c.def.id.clone()).collect();
            let Some(pos) = ids.iter().position(|id| id == &col_id) else { return false };
            if ev.mods.shift { if pos > 0 { focus_col_in_row_edit(&shared, &ids[pos - 1], tx) } else { let _ = commit_row_edit(&shared, -1, sa, tx); true } }
            else if pos + 1 < ids.len() { focus_col_in_row_edit(&shared, &ids[pos + 1], tx) }
            else { let _ = commit_row_edit(&shared, 1, sa, tx); true }
        }
        Key::Up | Key::Down if editor_kind == GridCellEditorKind::Number => {
            let sign = if ev.key == Key::Up { 1.0 } else { -1.0 };
            shared.update(|st| if let Some(ed) = st.row_editing.as_mut().and_then(|re| re.cells.get_mut(&col_id)) {
                let next = step_number_draft(&ed.draft.text, &number_spec, sign);
                ed.draft = focused_draft(&next, true); ed.error = validate_draft(&shared, &col_id, &next);
            });
            tx.instant(); true
        }
        _ => {
            let mut handled = false;
            shared.update(|st| if let Some(ed) = st.row_editing.as_mut().and_then(|re| re.cells.get_mut(&col_id)) {
                let prev = ed.draft.text.clone();
                ed.draft.focused = true; ed.draft.set_return_inserts_newline(false);
                let out = ed.draft.key(&ev, None);
                if ed.draft.text != prev { ed.error = validate_draft(&shared, &col_id, &ed.draft.text); handled = true; }
                else if out.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete) { handled = true; }
            });
            if handled { tx.instant(); }
            handled
        }
    })
}

pub(in crate::data_grid) fn build_large_text_anchor<T: 'static>(cx: &UiCtx, shared: &GridShared<T>, col_res: &ResolvedColumn<T>, row_id: &str, edit: &ActiveCellEdit, editor_h: f32) -> El {
    let theme = cx.theme();
    row().key(format!("{}-largetext-anchor-{row_id}-{}", shared.key, col_res.def.id)).w_full().h(editor_h).px(6.0).items_center()
        .radius(theme.border_radius_xs).border(1.0, theme.primary.base).fill(theme.color_bg_container)
        .child(text(edit.draft.text.replace('\n', " ")).font(theme.font_sm()).color(theme.color_text).truncate().grow(1.0).min_w(0.0))
}

fn commit_active_large_text<T: 'static>(shared: &Rc<GridShared<T>>, is_row_edit: bool, validate_first: bool, sa: StateAccess<'_>, tx: &mut Tx) {
    if is_row_edit { let _ = commit_row_edit(shared, 0, sa, tx); }
    else if let Some(ed) = editing_cell_snapshot(shared) {
        if validate_first && let Some(err) = validate_draft(shared, &ed.column_id, &ed.draft.text) { mark_edit_error(shared, &err, tx); return; }
        commit_explicit_value(shared, &ed.draft.text, sa, tx);
    } else if validate_first { cancel_edit_now(shared, tx); }
}

pub(crate) fn push_large_text_popup_if_editing<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale) {
    let Some((edit, is_row_edit)) = state.editing.as_ref().map(|ed| (ed.clone(), false))
        .or_else(|| state.row_editing.as_ref().and_then(|re| re.cells.get(&re.focused_col)).map(|ed| (ed.clone(), true))) else { return };
    let Some(col_res) = shared.columns.iter().find(|c| c.def.id == edit.column_id && c.def.editor == GridCellEditorKind::LargeText) else { return };
    let (spec, theme) = (col_res.def.large_text_editor, cx.theme());
    let row_id = shared.row_key_at(edit.orig_idx, None).unwrap_or_default();
    let (anchor_key, input_key) = (format!("{}-largetext-anchor-{row_id}-{}", shared.key, col_res.def.id), format!("{}-largetext-input-{row_id}-{}", shared.key, col_res.def.id));
    let (col_id, max_len, editor_h) = (col_res.def.id.clone(), spec.max_length, (spec.rows.max(3) as f32 * 20.0).clamp(64.0, 220.0));
    let cancel_fn = move |sh: &Rc<GridShared<T>>, tx: &mut Tx| { if is_row_edit { cancel_row_edit(sh, tx); } else { cancel_edit_now(sh, tx); } };
    let (sh_key, cid_key) = (Rc::clone(shared), col_id.clone());
    let on_key = KeyHandler::from_erased(move |sa, ev, tx| {
        if ev.key == Key::Escape { cancel_fn(&sh_key, tx); return true; }
        if ev.key == Key::Enter && (ev.mods.ctrl || ev.mods.cmd) { commit_active_large_text(&sh_key, is_row_edit, false, sa, tx); return true; }
        let mut changed = false;
        sh_key.update(|st| {
            let target = if is_row_edit { st.row_editing.as_mut().and_then(|r| r.cells.get_mut(&cid_key)) } else { st.editing.as_mut() };
            if let Some(ed) = target {
                let prev = ed.draft.text.clone();
                ed.draft.focused = true; ed.draft.set_return_inserts_newline(true); let _ = ed.draft.key(&ev, None);
                if let Some(limit) = max_len && let Some((cut, _)) = ed.draft.text.char_indices().nth(limit) {
                    let (a, f, trunc) = (ed.draft.anchor.min(cut), ed.draft.focus.min(cut), ed.draft.text[..cut].to_owned());
                    ed.draft = TextEdit::new(&trunc); ed.draft.anchor = a; ed.draft.focus = f; ed.draft.focused = true;
                }
                if ed.draft.text != prev { ed.error = validate_draft(&sh_key, &cid_key, &ed.draft.text); changed = true; }
            }
        });
        if changed { tx.instant(); }
        true
    });
    let (sh_save, sh_cancel, sh_scrim, sh_esc) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared), Rc::clone(shared));
    let char_count = edit.draft.text.chars().count();
    let counter_text = max_len.map_or_else(|| format!("{char_count}"), |l| format!("{char_count} / {l}"));
    let popup = col().key(format!("{}-largetext-popup", shared.key)).w(320.0).px(8.0).py(8.0).gap(6.0)
        .radius(theme.border_radius).fill(theme.color_bg_elevated).border(1.0, theme.color_border_secondary)
        .anchored_fit(anchor_key, Side::Bottom, Align::Start, 2.0).focus_return(grid_focus_key(&shared.key))
        .on_escape_handler(TxHandler::from_erased(move |_, tx| cancel_fn(&sh_esc, tx)))
        .child(el().w_full().h(editor_h).px(6.0).py(6.0).radius(theme.border_radius_xs).fill(theme.color_bg_container).border(1.0, theme.color_border)
            .child(text_input(&edit.draft, theme.font_sm()).key(input_key).label(col_id).w_full().h(editor_h - 12.0).color(theme.color_text).caret(theme.primary.base, theme.primary.bg).focusable(true).on_input_key_handler(on_key)))
        .child(row().w_full().gap(6.0).center_y()
            .child(text(counter_text).font(theme.font_tabular(theme.font_size_sm)).color(theme.color_text_tertiary).grow(1.0))
            .child(DesktopActionButton::new(dl.large_text_cancel.clone()).key(format!("{}-largetext-cancel", shared.key)).size(ComponentSize::Small).on_press_handler(TxHandler::from_erased(move |_, tx| cancel_fn(&sh_cancel, tx))).build(cx).preserve_focus_on_press(true))
            .child(DesktopActionButton::new(dl.large_text_save.clone()).key(format!("{}-largetext-save", shared.key)).size(ComponentSize::Small).on_press_handler(TxHandler::from_erased(move |sa, tx| commit_active_large_text(&sh_save, is_row_edit, false, sa, tx))).build(cx).preserve_focus_on_press(true)));
    cx.push_popup(rune_headless::scrim_handler(format!("{}-largetext-scrim", shared.key), TxHandler::from_erased(move |sa, tx| commit_active_large_text(&sh_scrim, is_row_edit, true, sa, tx))));
    cx.push_popup(popup);
}
