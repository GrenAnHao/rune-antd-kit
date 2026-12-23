//! AG Grid Enterprise Rich Select cell editor (`agRichSelectCellEditor`): supports both
//! single-cell (`st.editing`) and full-row (`st.row_editing`) edit sessions.

use std::rc::Rc;

use rune::{Cursor, El, Key, KeyHandler, StateAccess, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PopupFrame, PopupWidthMode};
use antd_tokens::types::{Placement, ValidateStatus};

use crate::data_grid::interact::editing::{cancel_edit_now, commit_explicit_value};
use crate::data_grid::interact::row_edit::{cancel_row_edit, set_row_edit_cell_value};
use crate::data_grid::state::ActiveCellEdit;
use crate::data_grid::{
    GridCellEditorKind, GridEditorOption, GridShared, GridStoreState, ResolvedColumn, grid_cell_key,
};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::DataGridLocale;

fn filtered_indices(options: &[GridEditorOption], query: &str) -> Vec<usize> {
    let needle = query.trim();
    if needle.is_empty() {
        return (0..options.len()).collect();
    }
    options
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            (crate::data_grid::model::row_model::contains_ascii_ci(&o.label, needle)
                || crate::data_grid::model::row_model::contains_ascii_ci(&o.value, needle))
                .then_some(i)
        })
        .collect()
}

fn active_rich_edit(st: &GridStoreState) -> Option<(&ActiveCellEdit, bool)> {
    if let Some(ed) = st.editing.as_ref() {
        return Some((ed, false));
    }
    st.row_editing
        .as_ref()
        .and_then(|re| re.cells.get(&re.focused_col).map(|ed| (ed, true)))
}

fn active_rich_edit_mut(st: &mut GridStoreState) -> Option<(&mut ActiveCellEdit, bool)> {
    if let Some(ed) = st.editing.as_mut() {
        return Some((ed, false));
    }
    let re = st.row_editing.as_mut()?;
    let fc = re.focused_col.clone();
    re.cells.get_mut(&fc).map(|ed| (ed, true))
}

fn selected_value<T: 'static>(shared: &GridShared<T>) -> Option<(String, String, bool)> {
    let st = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)?;
    let (edit, in_row_edit) = active_rich_edit(&st)?;
    let col = shared.columns.iter().find(|c| c.def.id == edit.column_id)?;
    let filtered = filtered_indices(&col.def.editor_options, &edit.draft.text);
    if filtered.is_empty() {
        return None;
    }
    let pos = edit.rich_highlight.min(filtered.len() - 1);
    Some((edit.column_id.clone(), col.def.editor_options[filtered[pos]].value.clone(), in_row_edit))
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_rich_select_editor<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, col_res: &ResolvedColumn<T>, row_id: &str,
    edit: &ActiveCellEdit, editor_h: f32, status: Option<ValidateStatus>, input_key: String,
) -> El {
    let current = col_res
        .def
        .editor_options
        .iter()
        .find(|o| o.value == edit.initial_text || o.label == edit.initial_text)
        .map_or_else(|| edit.initial_text.clone(), |o| o.label.clone());
    let field = build_inline_text_input(
        cx, input_key, current, &edit.draft, cx.theme().font_sm(), None, false, false,
    )
    .on_input_key_handler(rich_select_key_handler(Rc::clone(shared)));
    build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{}-edit-chrome-{}-{}", shared.key, row_id, col_res.def.id),
            height: editor_h,
            disabled: false,
            read_only: false,
            status,
            focused: Some(true),
        },
        field,
    )
}

pub(in crate::data_grid) fn rich_select_key_handler<T: 'static>(shared: Rc<GridShared<T>>) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| {
        let in_row_edit = shared
            .store
            .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| active_rich_edit(st).is_some_and(|(_, r)| r))
            .unwrap_or(false);
        match ev.key {
            Key::Escape => {
                if in_row_edit { cancel_row_edit(&shared, tx); } else { cancel_edit_now(&shared, tx); }
                return true;
            }
            Key::Enter | Key::Tab => {
                if let Some((col_id, value, is_row)) = selected_value(&shared) {
                    if is_row {
                        set_row_edit_cell_value(&shared, &col_id, &value, tx);
                    } else {
                        commit_explicit_value(&shared, &value, sa, tx);
                    }
                } else if in_row_edit {
                    cancel_row_edit(&shared, tx);
                } else {
                    cancel_edit_now(&shared, tx);
                }
                return true;
            }
            Key::Down | Key::Up => {
                let delta: isize = if ev.key == Key::Down { 1 } else { -1 };
                shared.update(|st| {
                    let Some((col_id, query, cur)) = active_rich_edit(st).map(|(ed, _)| {
                        (ed.column_id.clone(), ed.draft.text.clone(), ed.rich_highlight)
                    }) else {
                        return;
                    };
                    let len = shared
                        .columns
                        .iter()
                        .find(|c| c.def.id == col_id)
                        .map_or(0, |c| filtered_indices(&c.def.editor_options, &query).len());
                    if len > 0
                        && let Some((ed, _)) = active_rich_edit_mut(st)
                    {
                        ed.rich_highlight = (cur.min(len - 1) as isize + delta).rem_euclid(len as isize) as usize;
                    }
                });
                tx.instant();
                return true;
            }
            _ => {}
        }
        let mut handled = false;
        shared.update(|st| {
            if let Some((ed, _)) = active_rich_edit_mut(st) {
                let prev = ed.draft.text.clone();
                ed.draft.focused = true;
                ed.draft.set_return_inserts_newline(false);
                let out = ed.draft.key(&ev, None);
                if ed.draft.text != prev {
                    ed.rich_highlight = 0;
                    ed.error = None;
                    handled = true;
                } else if out.copy.is_some()
                    || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete)
                {
                    handled = true;
                }
            }
        });
        if handled {
            tx.instant();
        }
        handled
    })
}

pub(crate) fn push_popup_if_editing<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale,
) {
    let Some((edit, in_row_edit)) = active_rich_edit(state) else { return };
    let Some(col_res) = shared.columns.iter().find(|c| c.def.id == edit.column_id && c.def.editor == GridCellEditorKind::RichSelect) else {
        return;
    };
    let (col_def, theme) = (&col_res.def, cx.theme());
    let filtered = filtered_indices(&col_def.editor_options, &edit.draft.text);
    let highlight = edit.rich_highlight.min(filtered.len().saturating_sub(1));
    let mut list = col().w_full().gap(1.0);
    if filtered.is_empty() {
        list = list.child(
            text(dl.rich_select_empty.clone())
                .key(format!("{}-rich-empty", shared.key))
                .padding(6.0)
                .font(theme.font_sm())
                .color(theme.color_text_tertiary),
        );
    } else {
        for (pos, &orig_idx) in filtered.iter().enumerate() {
            let opt = &col_def.editor_options[orig_idx];
            let selected = pos == highlight;
            let (sh, value, col_id) = (Rc::clone(shared), opt.value.clone(), col_def.id.clone());
            list = list.child(
                row()
                    .key(format!("{}-rich-opt-{orig_idx}", shared.key))
                    .role("option")
                    .label(opt.label.clone())
                    .a11y_selected(selected)
                    .w_full()
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(theme.border_radius_xs)
                    .fill(if selected { theme.primary.bg } else { theme.color_bg_elevated })
                    .hover_fill(theme.color_bg_text_hover)
                    .cursor(Cursor::Pointer)
                    .preserve_focus_on_press(true)
                    .child(text(opt.label.clone()).font(theme.font_sm()).color(if selected { theme.primary.base } else { theme.color_text }).truncate().grow(1.0).min_w(0.0))
                    .on_press(TxHandler::from_erased(move |sa: StateAccess<'_>, tx: &mut Tx| {
                        if in_row_edit {
                            set_row_edit_cell_value(&sh, &col_id, &value, tx);
                        } else {
                            commit_explicit_value(&sh, &value, sa, tx);
                        }
                    })),
            );
        }
    }
    let sh_close = Rc::clone(shared);
    let row_id = shared.display.orig_index(edit.display_row).and_then(|o| shared.row_key_at(o, None)).unwrap_or_default();
    PopupFrame::new(format!("{}-rich-popup", shared.key), grid_cell_key(&shared.key, &row_id, &edit.column_id))
        .placement(Placement::BottomLeft)
        .gap(2.0)
        .width_mode(PopupWidthMode::Fixed(196.0))
        .max_height(224.0)
        .padding(4.0)
        .child_gap(0.0)
        .label(col_def.id.clone())
        .on_close(TxHandler::from_erased(move |_, tx| {
            if in_row_edit { cancel_row_edit(&sh_close, tx); } else { cancel_edit_now(&sh_close, tx); }
        }))
        .child(el().w_full().max_h(216.0).clip_y().child(list))
        .push(cx);
}
