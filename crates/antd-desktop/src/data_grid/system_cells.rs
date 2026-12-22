//! System row cells shared by `cell_render`: drag handle cell (`draggable_rows`) and tri-state
//! selection checkbox cell (`show_checkbox_col`).

use std::rc::Rc;

use rune::{Color, Cursor, El, TxHandler, col, el, row};

use antd_primitives::context::UiCtx;

use crate::inline_controls::{InlineCheckState, InlineCheckboxSpec, build_inline_checkbox};

use super::{
    GridPalette, GridShared, selected_indices_after_sync, };

pub(super) fn build_drag_handle_cell<T: 'static>(
    _cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    row_h: f32,
    bg: Color,
    palette: &GridPalette,
) -> El {
    let mut bars = col().gap(2.0).items_center();
    for _ in 0..3 {
        bars = bars.child(el().w(8.0).h(1.5).radius(0.75).fill(palette.border_color).inert());
    }
    row()
        .key(format!("{}-drag-{display_idx}", shared.key))
        .w(26.0)
        .h(row_h)
        .shrink_by(0.0)
        .center()
        .fill(bg)
        .cursor(Cursor::Grab)
        .child(bars)
        .on_press(TxHandler::from_erased(|_, _| {}))
}

pub(super) fn build_row_checkbox_cell<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    display_idx: usize,
    is_selected: bool,
    is_disabled: bool,
    row_h: f32,
) -> El {
    let sh = Rc::clone(shared);
    let state = if is_selected {
        InlineCheckState::Checked
    } else {
        InlineCheckState::Unchecked
    };
    let on_press = (!is_disabled).then(|| {
        TxHandler::from_erased(move |sa, tx| {
            let total = sh.display.len();
            if display_idx >= total || sh.is_display_row_disabled(display_idx) {
                return;
            }
            let mods = tx.mods();
            let mut next = None;
            sh.update(|st| {
            let changed = st.selection.click(display_idx, mods, |i| sh.is_display_row_disabled(i));
            if changed {
                next = Some(selected_indices_after_sync(&sh, st.selection.selected()));
            }
        });
            if let (Some(sel), Some(cb)) = (next, &sh.callbacks.on_selection_change) {
                cb(sa, &sel, tx);
            }
        })
    });
    row()
        .key(format!("{}-cbc-{display_idx}", shared.key))
        .w(34.0)
        .h(row_h)
        .shrink_by(0.0)
        .center()
        .child(build_inline_checkbox(
            cx,
            InlineCheckboxSpec {
                key: format!("{}-cb-{display_idx}", shared.key),
                label: format!("row {display_idx}"),
                state,
                disabled: is_disabled,
                dense: true,
                on_press,
            },
        ))
}