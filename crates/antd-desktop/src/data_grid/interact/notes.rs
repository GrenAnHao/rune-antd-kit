//! AG Grid Enterprise Notes: per-cell notes keyed by `(row_id, column_id)`, top-right cell
//! indicator, anchored note editor popup, undo/redo recording, and `get_note`/`set_note` APIs.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{
    Cursor, El, Key, KeyHandler, StateAccess, TextEdit, Tx, TxHandler, el, row, text, text_input,
};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PopupFrame, PopupWidthMode, SelectionMode};
use antd_tokens::types::{ComponentSize, Placement};

use crate::action_button::DesktopActionButton;
use crate::data_grid::interact::editing::focused_draft;
use crate::data_grid::interact::undo_redo::{GridUndoAction, record_action, snapshot_selection};
use crate::data_grid::state::update_grid_state_in_place;
use crate::data_grid::{GridShared, GridStoreState, grid_cell_key, grid_focus_key, update_grid_state};
use crate::locale::DataGridLocale;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GridNote {
    pub text: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub read_only: bool,
}

impl GridNote {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }
    pub fn updated_at(mut self, updated_at: impl Into<String>) -> Self {
        self.updated_at = Some(updated_at.into());
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

pub type GridNoteChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, &str, Option<&GridNote>, &mut Tx)>;
pub(crate) type NotesMap = HashMap<String, HashMap<String, GridNote>>;

#[derive(Clone, Debug)]
pub struct NoteEditorState {
    pub row_id: String,
    pub col_id: String,
    pub draft: TextEdit,
    pub initial: String,
    pub read_only: bool,
}

fn input_key(grid_key: &str) -> String {
    format!("{grid_key}-note-input")
}

fn apply_note_map(map: &mut NotesMap, row_id: &str, col_id: &str, note: Option<GridNote>) -> Option<GridNote> {
    match note {
        Some(note) => map.entry(row_id.to_owned()).or_default().insert(col_id.to_owned(), note),
        None => {
            let prev = map.get_mut(row_id).and_then(|cols| cols.remove(col_id));
            if map.get(row_id).is_some_and(HashMap::is_empty) {
                map.remove(row_id);
            }
            prev
        }
    }
}

fn record_and_notify_note<T: 'static>(
    shared: &Rc<GridShared<T>>,
    row_id: &str,
    col_id: &str,
    previous: Option<GridNote>,
    next: Option<GridNote>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) {
    let (range, active) = snapshot_selection(shared);
    record_action(
        shared,
        GridUndoAction {
            note_changes: vec![(row_id.to_owned(), col_id.to_owned(), previous, next.clone())],
            initial_range: range,
            final_range: range,
            initial_active: active,
            final_active: active,
            ..Default::default()
        },
    );
    if let Some(cb) = &shared.callbacks.on_note_change {
        cb(sa, row_id, col_id, next.as_ref(), tx);
    }
}

pub(crate) fn open_note_editor<T: 'static>(shared: &Rc<GridShared<T>>, row_id: &str, col_id: &str, tx: &mut Tx) {
    let existing = shared.notes.borrow().get(row_id).and_then(|m| m.get(col_id)).cloned();
    let text = existing.as_ref().map(|n| n.text.clone()).unwrap_or_default();
    let read_only = existing.as_ref().is_some_and(|n| n.read_only);
    shared.update(|st| {
        st.open_context_menu = None;
        st.open_column_menu = None;
        st.note_open = Some(NoteEditorState {
            row_id: row_id.to_owned(),
            col_id: col_id.to_owned(),
            draft: focused_draft(&text, true),
            initial: text,
            read_only,
        });
    });
    tx.focus(input_key(&shared.key), false);
    tx.instant();
}

pub(crate) fn cancel_note_editor<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) {
    shared.update(|st| st.note_open = None);
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

pub(crate) fn open_note_for_active<T: 'static>(shared: &Rc<GridShared<T>>, tx: &mut Tx) -> bool {
    if !shared.notes_enabled {
        return false;
    }
    let Some(state) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) else {
        return false;
    };
    let Some((display_row, col_idx)) = state.active_cell.or_else(|| {
        state.row_selection.cursor_id().and_then(|id| shared.display_index_of_row_id(id)).map(|r| (r, 0))
    }) else {
        return false;
    };
    let (Some(orig_idx), Some(col_res)) = (shared.display.data_orig_index(display_row), shared.columns.get(col_idx)) else {
        return false;
    };
    let Some(row_id) = shared.row_key_at(orig_idx, None) else { return false };
    open_note_editor(shared, &row_id, &col_res.def.id, tx);
    true
}

pub(crate) fn commit_note_editor<T: 'static>(shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx) {
    let Some(edit) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).and_then(|st| st.note_open) else {
        return;
    };
    let previous = shared.notes.borrow().get(&edit.row_id).and_then(|m| m.get(&edit.col_id)).cloned();
    let trimmed = edit.draft.text.trim();
    let next = (!trimmed.is_empty()).then(|| {
        let mut note = previous.clone().unwrap_or_default();
        note.text = trimmed.to_owned();
        if note.author.is_none() {
            note.author = shared.note_author.clone();
        }
        note
    });
    let changed = previous != next;
    if changed {
        apply_note_map(&mut shared.notes.borrow_mut(), &edit.row_id, &edit.col_id, next.clone());
    }
    shared.update(|st| st.note_open = None);
    if changed {
        record_and_notify_note(shared, &edit.row_id, &edit.col_id, previous, next, sa, tx);
    }
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

pub(crate) fn remove_note_ui<T: 'static>(
    shared: &Rc<GridShared<T>>, row_id: &str, col_id: &str, sa: StateAccess<'_>, tx: &mut Tx,
) {
    let previous = shared.notes.borrow().get(row_id).and_then(|m| m.get(col_id)).cloned();
    let Some(previous) = previous.filter(|n| !n.read_only) else { return };
    apply_note_map(&mut shared.notes.borrow_mut(), row_id, col_id, None);
    shared.update(|st| st.note_open = None);
    record_and_notify_note(shared, row_id, col_id, Some(previous), None, sa, tx);
    tx.focus(grid_focus_key(&shared.key), false);
    tx.instant();
}

pub(crate) fn note_indicator<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, cell_key: &str, row_id: &str, col_id: &str,
) -> Option<El> {
    if !shared.notes_enabled || shared.notes.borrow().is_empty() {
        return None;
    }
    let note = shared.notes.borrow().get(row_id).and_then(|m| m.get(col_id)).cloned()?;
    let theme = cx.theme();
    let label = cx.locale_ext::<crate::locale::DesktopLocale>().data_grid.note_title.clone();
    let help = if note.text.is_empty() { label.clone() } else { note.text };
    let (sh, rid, cid) = (Rc::clone(shared), row_id.to_owned(), col_id.to_owned());
    let mut indicator = el()
        .key(format!("{cell_key}-note-indicator"))
        .role("button")
        .label(label)
        .help(help)
        .pin(None, Some(1.0), Some(1.0), None)
        .size(7.0, 7.0)
        .radius(1.5)
        .fill(if note.read_only { theme.color_text_tertiary } else { theme.warning.base })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return();
    if shared.note_trigger == crate::data_grid::types::GridNoteTrigger::Hover {
        let (sh_h, rid_h, cid_h) = (Rc::clone(&sh), rid.clone(), cid.clone());
        indicator = indicator.on_hover_change_any(move |hov, tx| {
            if hov { open_note_editor(&sh_h, &rid_h, &cid_h, tx); }
        });
    }
    Some(indicator.on_press(TxHandler::from_erased(move |_, tx| open_note_editor(&sh, &rid, &cid, tx))))
}

fn note_key_handler<T: 'static>(shared: Rc<GridShared<T>>) -> KeyHandler {
    KeyHandler::any(move |ev, tx| {
        match &ev.key {
            Key::Escape => {
                cancel_note_editor(&shared, tx);
                return true;
            }
            Key::Tab => return false,
            _ => {}
        }
        let mut handled = false;
        shared.update(|st| {
            let Some(ed) = st.note_open.as_mut().filter(|e| !e.read_only) else { return };
            let prev = ed.draft.text.clone();
            ed.draft.set_return_inserts_newline(true);
            let out = ed.draft.key(ev, None);
            handled = ed.draft.text != prev
                || out.copy.is_some()
                || matches!(
                    ev.key,
                    Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
                        | Key::Backspace | Key::Delete | Key::Enter
                );
        });
        if handled { tx.instant(); }
        handled
    })
}

pub(crate) fn push_note_popup<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale,
) {
    let Some(edit) = &state.note_open else { return };
    let theme = cx.theme();
    let sh_close = Rc::clone(shared);
    let close_btn = crate::data_grid::types::icon_button(
        el().key(format!("{}-note-popup-close", shared.key)).role("button").label(dl.note_cancel.clone()).help(dl.note_cancel.clone()),
        theme, 20.0,
    )
    .on_press(TxHandler::from_erased(move |_, tx| cancel_note_editor(&sh_close, tx)))
    .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));

    let mut header = row().key(format!("{}-note-header", shared.key)).w_full().gap(4.0).center_y()
        .child(text(dl.note_title.clone()).key(format!("{}-note-title", shared.key)).font(theme.font_strong()).color(theme.color_text).grow(1.0).min_w(0.0))
        .child(close_btn);
    if edit.read_only {
        header = header.child(text(dl.note_read_only.clone()).font(theme.font_sm()).color(theme.color_text_tertiary));
    }

    let input = text_input(&edit.draft, theme.font_sm())
        .key(input_key(&shared.key)).label(dl.note_title.clone())
        .placeholder(dl.note_placeholder.clone(), theme.color_text_placeholder)
        .w_full().h(92.0)
        .color(if edit.read_only { theme.color_text_secondary } else { theme.color_text })
        .caret(theme.color_text, theme.primary.base.alpha(0.22))
        .read_only(edit.read_only).focusable(!edit.read_only)
        .on_input_key_handler(note_key_handler(Rc::clone(shared)));
    let editor = if edit.read_only { input.inert() } else { input };

    let action = |label: String, suffix: &str, disabled: bool, on_press: TxHandler| {
        DesktopActionButton::new(label).key(format!("{}-note-{suffix}", shared.key))
            .size(ComponentSize::Small).disabled(disabled).on_press_handler(on_press).build(cx)
    };
    let (sh_save, sh_cancel, sh_esc) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared));
    let mut actions = row().w_full().gap(6.0).center_y().child(el().grow(1.0).min_w(0.0));
    if let Some(note) = state.notes.borrow().get(&edit.row_id).and_then(|m| m.get(&edit.col_id)).cloned()
        && !note.read_only
    {
        let (sh_remove, rid, cid) = (Rc::clone(shared), edit.row_id.clone(), edit.col_id.clone());
        actions = actions.child(action(
            dl.note_remove.clone(), "remove", false,
            TxHandler::from_erased(move |sa, tx| remove_note_ui(&sh_remove, &rid, &cid, sa, tx)),
        ));
    }
    actions = actions
        .child(action(dl.note_save.clone(), "save", edit.read_only, TxHandler::from_erased(move |sa, tx| commit_note_editor(&sh_save, sa, tx))))
        .child(action(dl.note_cancel.clone(), "cancel", false, TxHandler::from_erased(move |_, tx| cancel_note_editor(&sh_cancel, tx))));

    PopupFrame::new(format!("{}-note-popup", shared.key), grid_cell_key(&shared.key, &edit.row_id, &edit.col_id))
        .placement(Placement::BottomLeft)
        .gap(6.0)
        .width_mode(PopupWidthMode::Fixed(286.0))
        .max_height(240.0)
        .padding(10.0)
        .child_gap(8.0)
        .label(dl.note_title.clone())
        .on_close(TxHandler::from_erased(move |_, tx| cancel_note_editor(&sh_esc, tx)))
        .child(header)
        .child(editor)
        .child(actions)
        .push(cx);
}

pub fn get_note(cx: &UiCtx, grid_key: &str, row_id: &str, col_id: &str) -> Option<GridNote> {
    cx.store().get::<GridStoreState>(cx.scope(), grid_key)?.notes.borrow().get(row_id).and_then(|m| m.get(col_id)).cloned()
}

/// Sets or removes the note for `(row_id, col_id)` and records an undo entry when it changes.
pub fn set_note(cx: &UiCtx, grid_key: &str, row_id: &str, col_id: &str, note: Option<GridNote>, tx: &mut Tx) {
    if let Some(st_snap) = cx.store().get::<GridStoreState>(cx.scope(), grid_key) {
        let prev = apply_note_map(&mut st_snap.notes.borrow_mut(), row_id, col_id, note.clone());
        let changed = prev != note;
        update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
            st.note_open = None;
            if changed && st.undo_redo_enabled {
                let mut stack = st.undo_stack.borrow_mut();
                if stack.len() >= st.undo_redo_limit.max(1) {
                    stack.pop_front();
                }
                stack.push_back(GridUndoAction {
                    note_changes: vec![(row_id.to_owned(), col_id.to_owned(), prev, note)],
                    initial_range: st.cell_range,
                    final_range: st.cell_range,
                    initial_active: st.active_cell,
                    final_active: st.active_cell,
                    ..Default::default()
                });
                st.redo_stack.borrow_mut().clear();
            }
        });
    }
    tx.instant();
}

pub fn refresh_notes(cx: &UiCtx, grid_key: &str, tx: &mut Tx) {
    if cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |_| ()).is_some() {
        update_grid_state_in_place(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |_| {});
    }
    tx.instant();
}
