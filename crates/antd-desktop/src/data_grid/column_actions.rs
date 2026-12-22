//! Column actions shared by the grid context menu and the header column menu.

use std::rc::Rc;

use rune::{Icon, TxHandler};

use antd_primitives::icons;

use crate::context_menu::ContextMenuItem;
use crate::locale::DataGridLocale;

use super::{GridPin, GridShared, GridSortOrder, GridSortState, ResolvedColumn};

/// Column actions shared by the grid context menu and the header column menu, so both expose
/// the same sort / pin / auto-fit / hide commands with the same icons and checked states.
#[allow(clippy::too_many_arguments)]
pub(super) fn sort_menu_items<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    current_sort: Option<GridSortOrder>,
    prefix: &str,
    dl: &DataGridLocale,
) -> Vec<ContextMenuItem> {
    let make = |tag: String, label: String, icon: &'static Icon, order: Option<GridSortOrder>| {
        let sh = Rc::clone(shared);
        let cid = col_id.to_owned();
        ContextMenuItem::new(tag, label).icon(icon)
            .disabled(match order {
                Some(order) => current_sort == Some(order),
                None => current_sort.is_none(),
            })
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                let next = sh.update_clone(|st| {
                    match order {
                        Some(order) => st.sorts = vec![GridSortState::new(cid.clone(), order)],
                        None => st.sorts.retain(|s| s.column_id != cid),
                    }
                    st.cached_projection = None;
                }).sorts;
                tx.instant();
                if let Some(cb) = &sh.callbacks.on_sort { cb(sa, next.first(), tx); }
            }))
    };
    let mut items = vec![
        make(format!("{prefix}-asc"), dl.sort_ascending.clone(), &icons::CARET_UP, Some(GridSortOrder::Ascend)),
        make(format!("{prefix}-desc"), dl.sort_descending.clone(), &icons::CARET_DOWN, Some(GridSortOrder::Descend)),
    ];
    // "Clear Sort" only appears once there is a sort to clear (AG Grid `sortUnSort`).
    if current_sort.is_some() {
        items.push(make(format!("{prefix}-clear"), dl.clear_sort.clone(), &icons::FILTER, None));
    }
    items
}

/// "Pin Column" radio submenu showing the column's current pin state.
pub(super) fn pin_menu_item<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    current_pin: GridPin,
    id: &str,
    dl: &DataGridLocale,
) -> ContextMenuItem {
    let make = |tag: String, label: String, pin: GridPin| {
        let sh = Rc::clone(shared);
        let cid = col_id.to_owned();
        ContextMenuItem::radio(tag, "grid-pin-group", label)
            .checked(current_pin == pin)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                sh.update(|st| {
                    st.pins.insert(cid.clone(), pin);
                });
                tx.instant();
                if let Some(cb) = &sh.callbacks.on_pin_change { cb(sa, &cid, pin, tx); }
            }))
    };
    ContextMenuItem::submenu(id, dl.pin_column.clone(), vec![
        make(format!("pin-left-{col_id}"), dl.pin_left.clone(), GridPin::Left),
        make(format!("pin-right-{col_id}"), dl.pin_right.clone(), GridPin::Right),
        make(format!("unpin-{col_id}"), dl.unpin.clone(), GridPin::None),
    ]).icon(&icons::PUSHPIN)
}

/// Sizes one column to its sampled content width and reports the new width through
/// `on_column_resize`.
pub(super) fn autofit_column_item<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col: &ResolvedColumn<T>,
    id: &str,
    label: String,
) -> ContextMenuItem {
    let sh = Rc::clone(shared);
    let cid = col.def.id.clone();
    let visual_col = col.visual_col;
    ContextMenuItem::new(id, label).icon(&icons::COLUMN_HEIGHT).on_press_any(TxHandler::from_erased(
        move |sa, tx| {
            let Some(width) = super::header_resize::compute_resolved_auto_fit_width(&sh, visual_col) else {
                return;
            };
            sh.update(|st| {
                st.column_widths.insert(cid.clone(), width);
            });
            tx.instant();
            if let Some(cb) = &sh.callbacks.on_column_resize { cb(sa, &cid, width, tx); }
        },
    ))
}

/// Hides a column; the Columns tool panel restores it.
pub(super) fn hide_column_item<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    id: &str,
    label: String,
) -> ContextMenuItem {
    let sh = Rc::clone(shared);
    let cid = col_id.to_owned();
    ContextMenuItem::new(id, label).icon(&icons::EYE_INVISIBLE).on_press_any(TxHandler::from_erased(
        move |_, tx| {
            sh.update(|st| {
                st.hidden_columns.insert(cid.clone());
                st.cached_projection = None;
            });
            tx.instant();
        },
    ))
}

