//! AG Grid Community Full Row Editing (`editType = "fullRow"`), strict `Date` (`YYYY-MM-DD`)
//! validator, `Number` stepper helpers, and `LargeText` multiline popup editor.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{
    Align, El, Key, KeyHandler, Side, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text,
    text_input,
};

use antd_primitives::context::UiCtx;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::locale::DataGridLocale;

use super::column::{GridCellEditorKind, GridDateEditorSpec, GridLargeTextEditorSpec};
use super::editing::{edit_input_key, scroll_row_into_view, validate_draft};
use super::range_selection;
use super::state::ActiveCellEdit;
use super::undo_redo::{self, GridUndoAction};
use super::{GridShared, GridStoreState, ResolvedColumn, grid_focus_key};

/// Editing granularity (`editType` parity with AG Grid).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridEditType {
    #[default]
    Cell,
    FullRow,
}

/// Active full-row editing session holding independent drafts for every editable column in a row.
#[derive(Clone, Debug)]
pub struct ActiveRowEdit {
    pub display_row: usize,
    pub orig_idx: usize,
    pub focused_col: String,
    pub cells: HashMap<String, ActiveCellEdit>,
}

/// Returns the focusable input key for an inline cell editor (`LargeText` focuses its popup input).
pub(super) fn editor_focus_key(
    grid_key: &str,
    row_id: &str,
    col_id: &str,
    kind: GridCellEditorKind,
) -> String {
    if kind == GridCellEditorKind::LargeText {
        format!("{grid_key}-largetext-input-{row_id}-{col_id}")
    } else {
        edit_input_key(grid_key, row_id, col_id)
    }
}

/// Keeps `state.row_editing.focused_col` synced when a cell input inside an active row edit gains focus.
pub(super) fn attach_row_edit_focus<T: 'static>(
    field: El,
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    col_idx: usize,
) -> El {
    let sh_p = Rc::clone(shared);
    let cid_p = col_id.to_owned();
    let sh_f = Rc::clone(shared);
    let cid_f = col_id.to_owned();
    field
        .on_input_press_handler(rune::InputPressHandler::any(move |_, tx| {
            let _ = focus_col_in_row_edit(&sh_p, &cid_p, tx);
            true
        }))
        .on_focus_change_any(move |focused, _tx| {
        if focused {
            sh_f.update(|st| {
                if let Some(re) = st.row_editing.as_mut() {
                    re.focused_col = cid_f.clone();
                    for (cid, ed) in &mut re.cells {
                        ed.draft.focused = cid == &cid_f;
                    }
                    st.active_cell = Some((re.display_row, col_idx));
                    st.col_window.pinned_col = Some(cid_f.clone());
                }
            });
        }
    })
}

/// Validates an ISO calendar date string (`YYYY-MM-DD`) with leap-year and optional bounds checks.
pub(crate) fn validate_date_str(
    raw: &str,
    spec: &GridDateEditorSpec,
    invalid_msg: &str,
) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Some(invalid_msg.to_owned());
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        s[0..4].parse::<u32>(),
        s[5..7].parse::<u32>(),
        s[8..10].parse::<u32>(),
    ) else {
        return Some(invalid_msg.to_owned());
    };
    if !(1..=12).contains(&month) || day == 0 {
        return Some(invalid_msg.to_owned());
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Some(invalid_msg.to_owned()),
    };
    if day > max_day {
        return Some(invalid_msg.to_owned());
    }
    if let Some(min) = &spec.min
        && s < min.as_str()
    {
        return Some(invalid_msg.to_owned());
    }
    if let Some(max) = &spec.max
        && s > max.as_str()
    {
        return Some(invalid_msg.to_owned());
    }
    None
}

/// Steps a numeric editor draft by `delta_sign * spec.step`, clamping to `[min, max]` and
/// formatting with `spec.precision`.
pub(crate) fn step_number_draft(
    current: &str,
    spec: &super::column::GridNumberEditorSpec,
    delta_sign: f64,
) -> String {
    let base = current.trim().parse::<f64>().unwrap_or(0.0);
    let step = if spec.step.is_finite() && spec.step > 0.0 {
        spec.step
    } else {
        1.0
    };
    let mut next = base + delta_sign * step;
    if let Some(min) = spec.min {
        next = next.max(min);
    }
    if let Some(max) = spec.max {
        next = next.min(max);
    }
    if let Some(prec) = spec.precision {
        format!("{next:.prec$}")
    } else if (next - next.round()).abs() < 1e-9 {
        format!("{}", next.round() as i64)
    } else {
        format!("{next}")
    }
}

/// Starts full-row editing on `display_idx`, seeding drafts for every editable column.
pub(super) fn start_row_edit<T: 'static>(
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    focus_col_idx: usize,
    replace_with: Option<&str>,
    tx: &mut Tx,
) {
    if shared.is_display_row_disabled(display_idx) {
        return;
    }
    let Some(orig_idx) = shared.display.data_orig_index(display_idx)
    else {
        return;
    };
    let Some(target_col) = shared.columns.get(focus_col_idx) else {
        return;
    };
    if !target_col.def.is_editable() {
        return;
    }
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_default();
    let focused_col_id = target_col.def.id.clone();
    let mut cells: HashMap<String, ActiveCellEdit> = HashMap::new();
    for col_res in &shared.columns {
        if !col_res.def.is_editable() {
            continue;
        }
        let cid = col_res.def.id.clone();
        let source_text = shared
            .rows
            .with_row(orig_idx, |item| col_res.def.extract_text(item, orig_idx))
            .unwrap_or_default();
        let initial_text = shared
            .batch_edits
            .borrow()
            .get(&orig_idx)
            .and_then(|cols| cols.get(&cid))
            .map_or(source_text, |edit| edit.text.clone());
        let is_rich = col_res.def.editor == GridCellEditorKind::RichSelect;
        let is_target = cid == focused_col_id;
        let text = if is_rich {
            String::new()
        } else if is_target {
            replace_with
                .map(str::to_owned)
                .unwrap_or_else(|| initial_text.clone())
        } else {
            initial_text.clone()
        };
        let mut draft = TextEdit::new(&text);
        draft.anchor = text.len();
        draft.focus = text.len();
        draft.focused = is_target;
        let error = if is_rich {
            None
        } else {
            validate_draft(shared, &cid, &text)
        };
        cells.insert(
            cid.clone(),
            ActiveCellEdit {
                display_row: display_idx,
                orig_idx,
                column_id: cid,
                visual_col: col_res.visual_col,
                initial_text,
                draft,
                error,
                rich_highlight: 0,
            },
        );
    }
    shared.update(|st| {
        st.editing = None;
        st.active_cell = Some((display_idx, focus_col_idx));
        if shared.cell_selection {
            st.set_single_cell_range((display_idx, focus_col_idx), (display_idx, focus_col_idx));
        }
        st.selection.set_cursor(Some(display_idx));
        st.col_window.pinned_col = Some(focused_col_id.clone());
        st.row_editing = Some(ActiveRowEdit {
            display_row: display_idx,
            orig_idx,
            focused_col: focused_col_id.clone(),
            cells,
        });
    });
    let focus_kind = target_col.def.editor;
    tx.focus(editor_focus_key(&shared.key, &row_id, &focused_col_id, focus_kind), false);
    scroll_row_into_view(shared, display_idx, tx);
    tx.instant();
}

/// Switches focus to another editable column within the active full-row edit session.
pub(super) fn focus_col_in_row_edit<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    tx: &mut Tx,
) -> bool {
    let info = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
        let re = st.row_editing.as_ref()?;
        let cell = re.cells.get(col_id)?;
        Some((re.orig_idx, re.display_row, cell.visual_col))
    }).flatten();
    let Some((orig_idx, display_row, visual_col)) = info else {
        return false;
    };
    let row_id = shared.row_key_at(orig_idx, None).unwrap_or_default();
    shared.update(|st| {
        if let Some(re) = st.row_editing.as_mut() {
            re.focused_col = col_id.to_owned();
            for (cid, ed) in &mut re.cells {
                ed.draft.focused = cid == col_id;
            }
            st.active_cell = Some((display_row, visual_col));
            st.col_window.pinned_col = Some(col_id.to_owned());
        }
    });
    let focus_kind = shared
        .columns
        .get(visual_col)
        .map_or(GridCellEditorKind::Text, |c| c.def.editor);
    tx.focus(editor_focus_key(&shared.key, &row_id, col_id, focus_kind), false);
    tx.instant();
    true
}

/// Cancels active full-row editing and discards all unsaved drafts.
pub(super) fn cancel_row_edit<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) {
    shared.update(|st| {
        st.row_editing = None;
        st.pending_edit_scroll = None;
        st.col_window.pinned_col = None;
    });
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

/// Validates every draft in the active full-row edit session and commits all changed cells in ONE
/// atomic undo transaction (or stages them into `batch_edits`). Returns `true` if committed.
pub(super) fn commit_row_edit<T: 'static>(
    shared: &Rc<GridShared<T>>,
    move_row_delta: isize,
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
) -> bool {
    let Some(re) = shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)
        .and_then(|st| st.row_editing)
    else {
        return true;
    };
    let mut ordered_cols: Vec<String> = shared
        .columns
        .iter()
        .filter(|c| re.cells.contains_key(&c.def.id))
        .map(|c| c.def.id.clone())
        .collect();
    if ordered_cols.is_empty() {
        ordered_cols.extend(re.cells.keys().cloned());
    }
    let mut errors: HashMap<String, String> = HashMap::new();
    let mut first_invalid: Option<String> = None;
    for cid in &ordered_cols {
        if let Some(cell) = re.cells.get(cid)
            && let Some(err) = validate_draft(shared, cid, &cell.draft.text)
        {
            if first_invalid.is_none() {
                first_invalid = Some(cid.clone());
            }
            errors.insert(cid.clone(), err);
        }
    }
    if let Some(bad_col) = first_invalid {
        let row_id = shared.row_key_at(re.orig_idx, None).unwrap_or_default();
        shared.update(|st| {
            if let Some(active) = st.row_editing.as_mut() {
                active.focused_col = bad_col.clone();
                for (cid, ed) in &mut active.cells {
                    ed.error = errors.get(cid).cloned();
                    ed.draft.focused = cid == &bad_col;
                }
            }
        });
        let focus_kind = shared
            .columns
            .iter()
            .find(|c| c.def.id == bad_col)
            .map_or(GridCellEditorKind::Text, |c| c.def.editor);
        tx.focus(editor_focus_key(&shared.key, &row_id, &bad_col, focus_kind), false);
        tx.instant();
        return false;
    }

    let (init_range, init_active) = undo_redo::snapshot_selection(shared);
    let mut changes_to_emit: Vec<(usize, String, String)> = Vec::new();
    let mut undo_changes = Vec::new();
    for cid in &ordered_cols {
        let Some(cell) = re.cells.get(cid) else {
            continue;
        };
        let next_text = cell.draft.text.clone();
        if next_text != cell.initial_text {
            if let Some(ch) =
                undo_redo::snapshot_cell_change(shared, re.display_row, cell.visual_col, &next_text)
            {
                undo_changes.push(ch);
            }
            changes_to_emit.push((cell.visual_col, cid.clone(), next_text));
        }
    }

    let next_row = if move_row_delta != 0 {
        let mut r = re.display_row as isize;
        let max_r = shared.display.len() as isize;
        loop {
            r += move_row_delta;
            if r < 0 || r >= max_r {
                break None;
            }
            let ru = r as usize;
            if shared.display.is_data_row(ru)
                && !shared.is_display_row_disabled(ru)
            {
                break Some(ru);
            }
        }
    } else {
        None
    };

    let focus_vc = re
        .cells
        .get(&re.focused_col)
        .map_or(0, |c| c.visual_col);
    shared.update(|st| {
        st.row_editing = None;
        st.pending_edit_scroll = None;
        st.col_window.pinned_col = None;
        if let Some(nr) = next_row {
            st.active_cell = Some((nr, focus_vc));
            if shared.cell_selection {
                st.set_single_cell_range((nr, focus_vc), (nr, focus_vc));
            }
            st.selection.set_cursor(Some(nr));
        }
    });

    for (vc, _, val) in changes_to_emit {
        range_selection::emit_cell_change(shared, re.display_row, vc, &val, sa.reborrow(), tx);
    }
    if !undo_changes.is_empty() {
        let (final_range, final_active) = undo_redo::snapshot_selection(shared);
        undo_redo::record_action(
            shared,
            GridUndoAction {
                changes: undo_changes,
                initial_range: init_range,
                final_range,
                initial_active: init_active,
                final_active,
            },
        );
    }
    tx.focus(grid_focus_key(&shared.key), false);
    if let Some(nr) = next_row {
        scroll_row_into_view(shared, nr, tx);
    }
    tx.instant();
    true
}

/// Key handler installed on each inline editor inside a full-row edit session.
pub(super) fn row_edit_key_handler<T: 'static>(
    shared: Rc<GridShared<T>>,
    col_id: String,
    editor_kind: GridCellEditorKind,
    number_spec: super::column::GridNumberEditorSpec,
) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| match ev.key {
        Key::Escape => {
            cancel_row_edit(&shared, tx);
            true
        }
        Key::Enter => {
            let delta = if ev.mods.shift { -1 } else { 1 };
            let _ = commit_row_edit(&shared, delta, sa, tx);
            true
        }
        Key::Tab => {
            let editable_ids: Vec<String> = shared
                .columns
                .iter()
                .filter(|c| c.def.is_editable())
                .map(|c| c.def.id.clone())
                .collect();
            if let Some(pos) = editable_ids.iter().position(|id| id == &col_id) {
                if ev.mods.shift {
                    if pos > 0 {
                        return focus_col_in_row_edit(&shared, &editable_ids[pos - 1], tx);
                    }
                    let _ = commit_row_edit(&shared, -1, sa, tx);
                    return true;
                } else if pos + 1 < editable_ids.len() {
                    return focus_col_in_row_edit(&shared, &editable_ids[pos + 1], tx);
                } else {
                    let _ = commit_row_edit(&shared, 1, sa, tx);
                    return true;
                }
            }
            false
        }
        Key::Up | Key::Down if editor_kind == GridCellEditorKind::Number => {
            let sign = if ev.key == Key::Up { 1.0 } else { -1.0 };
            shared.update(|st| {
                if let Some(re) = st.row_editing.as_mut()
                    && let Some(ed) = re.cells.get_mut(&col_id)
                {
                    let next = step_number_draft(&ed.draft.text, &number_spec, sign);
                    ed.draft = TextEdit::new(&next);
                    ed.draft.anchor = next.len();
                    ed.draft.focus = next.len();
                    ed.draft.focused = true;
                    ed.error = validate_draft(&shared, &col_id, &next);
                }
            });
            tx.instant();
            true
        }
        _ => {
            let mut handled = false;
            shared.update(|st| {
                if let Some(re) = st.row_editing.as_mut()
                    && let Some(ed) = re.cells.get_mut(&col_id)
                {
                    let prev = ed.draft.text.clone();
                    ed.draft.focused = true;
                    ed.draft.set_return_inserts_newline(false);
                    let outcome = ed.draft.key(&ev, None);
                    if ed.draft.text != prev {
                        ed.error = validate_draft(&shared, &col_id, &ed.draft.text);
                        handled = true;
                    } else if outcome.copy.is_some()
                        || matches!(
                            ev.key,
                            Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete
                        )
                    {
                        handled = true;
                    }
                }
            });
            if handled {
                tx.instant();
            }
            handled
        }
    })
}

/// Renders the compact anchor preview shown inside a `LargeText` cell while its popup is open.
pub(super) fn build_large_text_anchor<T: 'static>(
    cx: &UiCtx,
    shared: &GridShared<T>,
    col_res: &ResolvedColumn<T>,
    row_id: &str,
    edit: &ActiveCellEdit,
    editor_h: f32,
) -> El {
    let theme = cx.theme();
    let preview = edit.draft.text.replace('\n', " ");
    row()
        .key(format!("{}-largetext-anchor-{row_id}-{}", shared.key, col_res.def.id))
        .w_full()
        .h(editor_h)
        .px(6.0)
        .items_center()
        .radius(theme.border_radius_xs)
        .border(1.0, theme.primary.base)
        .fill(theme.color_bg_container)
        .child(
            text(preview)
                .font(theme.font_sm())
                .color(theme.color_text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
}

/// Pushes an anchored multiline popup editor when the active cell uses `GridCellEditorKind::LargeText`.
pub(crate) fn push_large_text_popup_if_editing<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) {
    let (edit, is_row_edit) = if let Some(ed) = state.editing.as_ref() {
        (ed.clone(), false)
    } else if let Some(re) = state.row_editing.as_ref()
        && let Some(ed) = re.cells.get(&re.focused_col)
    {
        (ed.clone(), true)
    } else {
        return;
    };
    let Some(col_res) = shared.columns.iter().find(|c| c.def.id == edit.column_id) else {
        return;
    };
    if col_res.def.editor != GridCellEditorKind::LargeText {
        return;
    }
    let spec: GridLargeTextEditorSpec = col_res.def.large_text_editor;
    let theme = cx.theme();
    let row_id = shared.row_key_at(edit.orig_idx, None).unwrap_or_default();
    let anchor_key = format!(
        "{}-largetext-anchor-{row_id}-{}",
        shared.key, col_res.def.id
    );
    let input_key = format!("{}-largetext-input-{row_id}-{}", shared.key, col_res.def.id);
    let col_id = col_res.def.id.clone();
    let max_len = spec.max_length;
    let editor_h = (spec.rows.max(3) as f32 * 20.0).clamp(64.0, 220.0);

    let sh_key = Rc::clone(shared);
    let cid_key = col_id.clone();
    let on_key = KeyHandler::from_erased(move |sa, ev, tx| {
        if ev.key == Key::Escape {
            if is_row_edit {
                cancel_row_edit(&sh_key, tx);
            } else {
                super::editing::cancel_edit_now(&sh_key, tx);
            }
            return true;
        }
        if ev.key == Key::Enter && (ev.mods.ctrl || ev.mods.cmd) {
            if is_row_edit {
                let _ = commit_row_edit(&sh_key, 0, sa, tx);
            } else {
                let txt = sh_key
                    .store
                    .read_with::<GridStoreState, _>(&sh_key.scope, &sh_key.key, |st| {
                        st.editing.as_ref().map(|e| e.draft.text.clone())
                    })
                    .flatten()
                    .unwrap_or_default();
                super::editing::commit_explicit_value(&sh_key, &txt, sa, tx);
            }
            return true;
        }
        let mut changed = false;
        sh_key.update(|st| {
            let target = if is_row_edit {
                st.row_editing.as_mut().and_then(|r| r.cells.get_mut(&cid_key))
            } else {
                st.editing.as_mut()
            };
            if let Some(ed) = target {
                let prev = ed.draft.text.clone();
                ed.draft.focused = true;
                ed.draft.set_return_inserts_newline(true);
                let _ = ed.draft.key(&ev, None);
                if let Some(limit) = max_len
                    && ed.draft.text.chars().count() > limit
                {
                    let truncated: String = ed.draft.text.chars().take(limit).collect();
                    ed.draft = TextEdit::new(&truncated);
                    ed.draft.anchor = truncated.len();
                    ed.draft.focus = truncated.len();
                    ed.draft.focused = true;
                }
                if ed.draft.text != prev {
                    ed.error = validate_draft(&sh_key, &cid_key, &ed.draft.text);
                    changed = true;
                }
            }
        });
        if changed {
            tx.instant();
        }
        true
    });

    let sh_save = Rc::clone(shared);
    let sh_cancel = Rc::clone(shared);
    let sh_scrim = Rc::clone(shared);
    let sh_esc = Rc::clone(shared);

    let char_count = edit.draft.text.chars().count();
    let counter_text = match max_len {
        Some(limit) => format!("{char_count} / {limit}"),
        None => format!("{char_count}"),
    };

    let popup = col()
        .key(format!("{}-largetext-popup", shared.key))
        .w(320.0)
        .px(8.0)
        .py(8.0)
        .gap(6.0)
        .radius(theme.border_radius)
        .fill(theme.color_bg_elevated)
        .border(1.0, theme.color_border_secondary)
        .anchored_fit(anchor_key.clone(), Side::Bottom, Align::Start, 2.0)
        .focus_return(grid_focus_key(&shared.key))
        .on_escape_handler(TxHandler::from_erased(move |_, tx| {
            if is_row_edit {
                cancel_row_edit(&sh_esc, tx);
            } else {
                super::editing::cancel_edit_now(&sh_esc, tx);
            }
        }))
        .child(
            el().w_full()
                .h(editor_h)
                .px(6.0)
                .py(6.0)
                .radius(theme.border_radius_xs)
                .fill(theme.color_bg_container)
                .border(1.0, theme.color_border)
                .child(
                    text_input(&edit.draft, theme.font_sm())
                        .key(input_key)
                        .label(col_id)
                        .w_full()
                        .h(editor_h - 12.0)
                        .color(theme.color_text)
                        .caret(theme.primary.base, theme.primary.bg)
                        .focusable(true)
                        .on_input_key_handler(on_key),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(counter_text)
                        .font(theme.font_tabular(theme.font_size_sm))
                        .color(theme.color_text_tertiary)
                        .grow(1.0),
                )
                .child(
                    DesktopActionButton::new(dl.large_text_cancel.clone())
                        .key(format!("{}-largetext-cancel", shared.key))
                        .size(ComponentSize::Small)
                        .on_press_handler(TxHandler::from_erased(move |_, tx| {
                            if is_row_edit {
                                cancel_row_edit(&sh_cancel, tx);
                            } else {
                                super::editing::cancel_edit_now(&sh_cancel, tx);
                            }
                        }))
                        .build(cx)
                        .preserve_focus_on_press(true),
                )
                .child(
                    DesktopActionButton::new(dl.large_text_save.clone())
                        .key(format!("{}-largetext-save", shared.key))
                        .size(ComponentSize::Small)
                        .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                            if is_row_edit {
                                let _ = commit_row_edit(&sh_save, 0, sa, tx);
                            } else {
                                let txt = sh_save
                                    .store
                                    .read_with::<GridStoreState, _>(
                                        &sh_save.scope,
                                        &sh_save.key,
                                        |st| st.editing.as_ref().map(|e| e.draft.text.clone()),
                                    )
                                    .flatten()
                                    .unwrap_or_default();
                                super::editing::commit_explicit_value(&sh_save, &txt, sa, tx);
                            }
                        }))
                        .build(cx)
                        .preserve_focus_on_press(true),
                ),
        );

    let scrim = rune_headless::scrim_handler(
        format!("{}-largetext-scrim", shared.key),
        TxHandler::from_erased(move |sa, tx| {
            if is_row_edit {
                let _ = commit_row_edit(&sh_scrim, 0, sa, tx);
            } else {
                let txt = sh_scrim
                    .store
                    .read_with::<GridStoreState, _>(
                        &sh_scrim.scope,
                        &sh_scrim.key,
                        |st| st.editing.as_ref().map(|e| e.draft.text.clone()),
                    )
                    .flatten()
                    .unwrap_or_default();
                let Some(ed) = super::editing::editing_cell_snapshot(&sh_scrim) else {
                    super::editing::cancel_edit_now(&sh_scrim, tx);
                    return;
                };
                if let Some(err) = validate_draft(&sh_scrim, &ed.column_id, &txt) {
                    super::editing::mark_edit_error(&sh_scrim, &err, tx);
                    return;
                }
                super::editing::commit_explicit_value(&sh_scrim, &txt, sa, tx);
            }
        }),
    );
    cx.push_popup(scrim);
    cx.push_popup(popup);
}
