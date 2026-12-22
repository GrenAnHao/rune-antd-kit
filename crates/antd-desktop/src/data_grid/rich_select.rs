//! AG Grid Enterprise Rich Select cell editor subset (`agRichSelectCellEditor`): anchored value
//! list with type-to-filter search, Arrow Up/Down highlight, Enter/Tab commit, Escape cancel and
//! click-to-select options, working with normal edits, validation and batch edit staging.

use rune::{Cursor, El, Key, KeyHandler, StateAccess, Tx, TxHandler, col, el, row, text};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{PopupFrame, PopupWidthMode};
use antd_tokens::types::{Placement, ValidateStatus};

use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::DataGridLocale;

use super::editing::{cancel_edit_now, commit_explicit_value};
use super::state::{ActiveCellEdit};
use super::{
    GridCellEditorKind, GridColumn, GridEditorOption, GridShared, GridStoreState, ResolvedColumn,
};

fn filtered_indices(options: &[GridEditorOption], query: &str) -> Vec<usize> {
    let needle = query.trim();
    if needle.is_empty() {
        return (0..options.len()).collect();
    }
    options
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let hit = super::row_model::contains_ascii_ci(&o.label, needle)
                || super::row_model::contains_ascii_ci(&o.value, needle);
            hit.then_some(i)
        })
        .collect()
}

fn option_indices_for<T: 'static>(shared: &GridShared<T>, col_id: &str, query: &str) -> Vec<usize> {
    let Some(col) = shared.columns.iter().find(|c| c.def.id == col_id) else {
        return Vec::new();
    };
    filtered_indices(&col.def.editor_options, query)
}

fn selected_value<T: 'static>(shared: &GridShared<T>) -> Option<String> {
    let edit = shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)?
        .editing?;
    let col: &GridColumn<T> = shared
        .columns
        .iter()
        .find(|c| c.def.id == edit.column_id)
        .map(|c| &c.def)?;
    let filtered = filtered_indices(&col.editor_options, &edit.draft.text);
    if filtered.is_empty() {
        return None;
    }
    let pos = edit.rich_highlight.min(filtered.len() - 1);
    Some(col.editor_options[filtered[pos]].value.clone())
}

/// Builds the inline Rich Select search input chrome (current value label as placeholder).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_rich_select_editor<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    col_res: &ResolvedColumn<T>,
    row_id: &str,
    edit: &ActiveCellEdit,
    editor_h: f32,
    status: Option<ValidateStatus>,
    input_key: String,
) -> El {
    let theme = cx.theme();
    let current = col_res
        .def
        .editor_options
        .iter()
        .find(|o| o.value == edit.initial_text || o.label == edit.initial_text)
        .map_or_else(|| edit.initial_text.clone(), |o| o.label.clone());
    let field = build_inline_text_input(
        cx,
        input_key,
        current,
        &edit.draft,
        theme.font_sm(),
        None,
        false,
        false,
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

/// Key handler for the Rich Select search input.
pub(super) fn rich_select_key_handler<T: 'static>(shared: Rc<GridShared<T>>) -> KeyHandler {
    KeyHandler::from_erased(move |sa, ev, tx| {
        match ev.key {
            Key::Escape => {
                cancel_edit_now(&shared, tx);
                return true;
            }
            Key::Enter | Key::Tab => {
                if let Some(value) = selected_value(&shared) {
                    commit_explicit_value(&shared, &value, sa, tx);
                } else {
                    cancel_edit_now(&shared, tx);
                }
                return true;
            }
            Key::Down | Key::Up => {
                let delta: isize = if matches!(ev.key, Key::Down) { 1 } else { -1 };
                shared.update(|st| {
                let Some((col_id, query, cur)) = st.editing.as_ref().map(|ed| {
                    (ed.column_id.clone(), ed.draft.text.clone(), ed.rich_highlight)
                }) else {
                    return;
                };
                let len = option_indices_for(&shared, &col_id, &query).len();
                if len > 0
                    && let Some(ed) = st.editing.as_mut()
                {
                    let cur = cur.min(len - 1) as isize;
                    let next = (cur + delta).rem_euclid(len as isize) as usize;
                    ed.rich_highlight = next;
                }
            });
                tx.instant();
                return true;
            }
            _ => {}
        }
        let handled = super::types::apply_editing_key(&shared, &ev, |ed| {
            ed.rich_highlight = 0;
            ed.error = None;
        });
        if handled {
            tx.instant();
        }
        handled
    })
}

/// Pushes the anchored rich-select option list onto `cx` while a Rich Select cell is editing.
pub(crate) fn push_popup_if_editing<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) {
    let Some(edit) = &state.editing else { return };
    if shared
        .columns
        .iter()
        .any(|c| c.def.id == edit.column_id && c.def.editor == GridCellEditorKind::RichSelect)
    {
        push_rich_select_popup(cx, shared, state, dl);
    }
}

fn push_rich_select_popup<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) {
    let Some(edit) = &state.editing else { return };
    let Some(col_res) = shared.columns.iter().find(|c| c.def.id == edit.column_id) else {
        return;
    };
    if col_res.def.editor != GridCellEditorKind::RichSelect {
        return;
    }
    let col_def = &col_res.def;
    let theme = cx.theme();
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
            let sh = Rc::clone(shared);
            let value = opt.value.clone();
            let bg = if selected { theme.primary.bg } else { theme.color_bg_elevated };
            let fg = if selected { theme.primary.base } else { theme.color_text };
            let item = row()
                .key(format!("{}-rich-opt-{orig_idx}", shared.key))
                .role("option")
                .label(opt.label.clone())
                .a11y_selected(selected)
                .w_full()
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(theme.border_radius_xs)
                .fill(bg)
                .hover_fill(theme.color_bg_text_hover)
                .cursor(Cursor::Pointer)
                .preserve_focus_on_press(true)
                .child(
                    text(opt.label.clone())
                        .font(theme.font_sm())
                        .color(fg)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .on_press(TxHandler::from_erased(move |sa: StateAccess<'_>, tx: &mut Tx| {
                    commit_explicit_value(&sh, &value, sa, tx);
                }));
            list = list.child(item);
        }
    }

    let sh_close = Rc::clone(shared);
    let row_id = shared
        .display
        .orig_index(edit.display_row)
        .and_then(|orig| shared.row_key_at(orig, None))
        .unwrap_or_default();
    let cell_key = super::grid_cell_key(&shared.key, &row_id, &edit.column_id);
    PopupFrame::new(format!("{}-rich-popup", shared.key), cell_key)
        .placement(Placement::BottomLeft)
        .gap(2.0)
        .width_mode(PopupWidthMode::Fixed(196.0))
        .max_height(224.0)
        .padding(4.0)
        .child_gap(0.0)
        .label(col_def.id.clone())
        .on_close(TxHandler::from_erased(move |_, tx| {
            cancel_edit_now(&sh_close, tx);
        }))
        .child(el().w_full().max_h(216.0).clip_y().child(list))
        .push(cx);
}
