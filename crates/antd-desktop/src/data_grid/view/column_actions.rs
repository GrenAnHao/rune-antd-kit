//! Column actions shared by the grid context menu and the header column menu.

use std::rc::Rc;

use rune::{Icon, TxHandler};

use antd_primitives::icons;

use crate::context_menu::ContextMenuItem;
use crate::data_grid::view::header_resize::compute_resolved_auto_fit_width;
use crate::data_grid::{GridPin, GridShared, GridSortOrder, GridSortState, ResolvedColumn};
use crate::locale::DataGridLocale;

pub(in crate::data_grid) fn sort_menu_items<T: 'static>(
    shared: &Rc<GridShared<T>>, col_id: &str, current_sort: Option<GridSortOrder>, prefix: &str, dl: &DataGridLocale,
) -> Vec<ContextMenuItem> {
    let make = |tag: String, label: String, icon: &'static Icon, order: Option<GridSortOrder>| {
        let (sh, cid) = (Rc::clone(shared), col_id.to_owned());
        ContextMenuItem::new(tag, label).icon(icon)
            .disabled(order.map_or(current_sort.is_none(), |o| current_sort == Some(o)))
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                let next = sh.update_clone(|st| {
                    match order {
                        Some(order) => st.sorts = vec![GridSortState::new(cid.clone(), order)],
                        None => st.sorts.retain(|s| s.column_id != cid),
                    }
                    st.cached_projection = None;
                }).sorts;
                tx.instant();
                if let Some(cb) = &sh.callbacks.on_sort { cb(sa, &next, tx); }
            }))
    };
    let mut items = vec![
        make(format!("{prefix}-asc"), dl.sort_ascending.clone(), &icons::CARET_UP, Some(GridSortOrder::Ascend)),
        make(format!("{prefix}-desc"), dl.sort_descending.clone(), &icons::CARET_DOWN, Some(GridSortOrder::Descend)),
    ];
    if current_sort.is_some() { items.push(make(format!("{prefix}-clear"), dl.clear_sort.clone(), &icons::FILTER, None)); }
    items
}

pub(in crate::data_grid) fn pin_menu_item<T: 'static>(
    shared: &Rc<GridShared<T>>, col_id: &str, current_pin: GridPin, id: &str, dl: &DataGridLocale,
) -> ContextMenuItem {
    let pin_locked = shared.columns.iter().find(|c| c.def.id == col_id).is_some_and(|c| c.def.lock_pinned || c.def.lock_position.is_some());
    let make = |tag: String, label: String, pin: GridPin| {
        let (sh, cid) = (Rc::clone(shared), col_id.to_owned());
        ContextMenuItem::radio(tag, "grid-pin-group", label).checked(current_pin == pin).disabled(pin_locked)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                sh.update(|st| { st.pins.insert(cid.clone(), pin); });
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

pub(in crate::data_grid) fn autofit_column_item<T: 'static>(
    shared: &Rc<GridShared<T>>, col: &ResolvedColumn<T>, id: &str, label: String,
) -> ContextMenuItem {
    let (sh, cid, vc) = (Rc::clone(shared), col.def.id.clone(), col.visual_col);
    ContextMenuItem::new(id, label).icon(&icons::COLUMN_HEIGHT).on_press_any(TxHandler::from_erased(move |sa, tx| {
        let Some(width) = compute_resolved_auto_fit_width(&sh, vc) else { return };
        sh.update(|st| { st.column_widths.insert(cid.clone(), width); });
        tx.instant();
        if let Some(cb) = &sh.callbacks.on_column_resize { cb(sa, &cid, width, tx); }
    }))
}

pub(in crate::data_grid) fn hide_column_item<T: 'static>(
    shared: &Rc<GridShared<T>>, col_id: &str, id: &str, label: String,
) -> ContextMenuItem {
    let lock_vis = shared.columns.iter().find(|c| c.def.id == col_id).is_some_and(|c| c.def.lock_visible);
    let (sh, cid) = (Rc::clone(shared), col_id.to_owned());
    ContextMenuItem::new(id, label).icon(&icons::EYE_INVISIBLE).disabled(lock_vis).on_press_any(TxHandler::from_erased(move |sa, tx| {
        if lock_vis { return; }
        sh.update(|st| { st.hidden_columns.insert(cid.clone()); st.cached_projection = None; });
        if let Some(cb) = &sh.callbacks.on_column_visible { cb(sa, &cid, false, tx); }
        tx.instant();
    }))
}
