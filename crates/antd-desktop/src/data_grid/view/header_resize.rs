//! Zero-drift column resize (`DragSession`), auto-fit width sampling, and column menu popup.

use std::rc::Rc;

use rune::{Color, Cursor, Drag, DragHandler, El, Tx, TxHandler, el};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{DragOutcome, DragSession};

use crate::context_menu::{ContextMenu, ContextMenuItem};
use crate::data_grid::{GridColumn, GridRows, GridShared, GridStoreState, ResolvedColumn};
use crate::locale::DataGridLocale;

pub fn estimate_text_width(sample: &str, font_size: f32) -> f32 {
    let sz = if font_size.is_finite() && font_size > 0.0 { font_size } else { 14.0 };
    let units: f32 = sample.chars().map(|ch| {
        if ch.is_ascii_digit() { 0.60 }
        else if ch.is_ascii() {
            match ch { 'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.32, 'W' | 'M' | '@' | '%' => 0.85, _ => 0.56 }
        } else { 1.02 }
    }).sum();
    (units * sz).ceil()
}

fn auto_fit_sample<T: 'static>(
    col: &GridColumn<T>, rows: &GridRows<T>, total: usize, font_size: f32, cell_pad_x: f32,
    skip_header: bool, map_orig: impl Fn(usize) -> Option<usize>,
) -> f32 {
    let title_w = if skip_header {
        0.0
    } else {
        estimate_text_width(&col.resolved_header_text(), font_size)
            + if col.sortable { 20.0 } else { 0.0 }
            + if col.filterable || !col.filters.is_empty() { 20.0 } else { 0.0 }
    };
    let mut max_w = title_w;
    let step = if total <= 512 { 1 } else { (total / 512).max(1) };
    let mut probe = |di: usize| {
        if let Some(orig) = map_orig(di)
            && let Some(w) = rows.with_row(orig, |r| estimate_text_width(&col.extract_text(r, orig), font_size))
        {
            max_w = max_w.max(w);
        }
    };
    let mut idx = 0usize;
    while idx < total { probe(idx); idx = idx.saturating_add(step); }
    if total > 0 { probe(total - 1); }
    (max_w + cell_pad_x * 2.0 + 10.0).ceil().clamp(col.min_width, col.max_width)
}

pub fn compute_auto_fit_width<T: 'static>(column: &GridColumn<T>, rows: &GridRows<T>, font_size: f32, cell_pad_x: f32) -> f32 {
    auto_fit_sample(column, rows, rows.len(), font_size, cell_pad_x, false, Some)
}

pub(in crate::data_grid) fn compute_auto_fit_width_ex<T: 'static>(
    column: &GridColumn<T>, rows: &GridRows<T>, font_size: f32, cell_pad_x: f32, skip_header: bool,
) -> f32 {
    auto_fit_sample(column, rows, rows.len(), font_size, cell_pad_x, skip_header, Some)
}

pub(in crate::data_grid) fn compute_resolved_auto_fit_width<T: 'static>(shared: &GridShared<T>, visual_col: usize) -> Option<f32> {
    let col = shared.columns.get(visual_col)?;
    Some(auto_fit_sample(&col.def, &shared.rows, shared.display.len(), shared.font_size, shared.cell_pad_x, false, |i| shared.display.data_orig_index(i)))
}

pub(in crate::data_grid) fn build_resize_handle<T: 'static>(
    shared: &Rc<GridShared<T>>, col_res: &ResolvedColumn<T>, active_color: Color, rest_color: Color,
) -> El {
    let (col_id, default_w, visual_col) = (col_res.def.id.clone(), col_res.width, col_res.visual_col);
    let session = DragSession::horizontal().range(col_res.def.min_width, col_res.def.max_width);
    let was_manual = Rc::new(std::cell::Cell::new(false));
    let (wm_down, sh_drag, cid_drag) = (Rc::clone(&was_manual), Rc::clone(shared), col_id.clone());
    let drag_handler = DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| {
        let start_w = if d.phase == rune::Phase::Down {
            let (stored, manual) = sh_drag.store.read_with::<GridStoreState, _>(&sh_drag.scope, &sh_drag.key, |st| {
                (st.column_widths.get(&cid_drag).copied(), st.column_widths.contains_key(&cid_drag))
            }).unwrap_or((None, false));
            wm_down.set(manual);
            stored.unwrap_or(default_w)
        } else { d.data };
        match session.step_delta(d, start_w, 1.0) {
            DragOutcome::Start(_) => tx.live_only(),
            DragOutcome::Move(next_w) if (next_w - start_w).abs() > 0.05 || d.dx.abs() > 0.5 => {
                sh_drag.update(|st| { st.column_widths.insert(cid_drag.clone(), next_w); });
                tx.instant();
                if let Some(cb) = &sh_drag.callbacks.on_column_resize { cb(sa.reborrow(), &cid_drag, next_w, tx); }
            }
            DragOutcome::Cancelled(saved_start) => {
                let manual = was_manual.get();
                sh_drag.update(|st| {
                    if manual { st.column_widths.insert(cid_drag.clone(), saved_start); } else { st.column_widths.remove(&cid_drag); }
                });
                tx.instant();
                if let Some(cb) = &sh_drag.callbacks.on_column_resize { cb(sa, &cid_drag, saved_start, tx); }
            }
            DragOutcome::Commit(final_w) => {
                let cur_w = sh_drag.store.get::<GridStoreState>(&sh_drag.scope, &sh_drag.key)
                    .and_then(|st| st.column_widths.get(&cid_drag).copied()).unwrap_or(default_w);
                if d.dx.abs() > 0.5 || (cur_w - final_w).abs() > 0.05 {
                    sh_drag.update(|st| { st.column_widths.insert(cid_drag.clone(), final_w); });
                    tx.instant();
                    if let Some(cb) = &sh_drag.callbacks.on_column_resize { cb(sa, &cid_drag, final_w, tx); }
                } else { tx.live_only(); }
            }
            DragOutcome::Move(_) => tx.live_only(),
        }
    });
    let (sh_dbl, cid_dbl) = (Rc::clone(shared), col_id.clone());
    let dbl_handler = TxHandler::from_erased(move |sa, tx| {
        if let Some(fitted) = compute_resolved_auto_fit_width(&sh_dbl, visual_col) {
            sh_dbl.update(|st| { st.column_widths.insert(cid_dbl.clone(), fitted); });
            tx.instant();
            if let Some(cb) = &sh_dbl.callbacks.on_column_resize { cb(sa, &cid_dbl, fitted, tx); }
        }
    });
    el().key(format!("{}-resize-{}", shared.key, col_id)).role("separator")
        .label(col_res.def.title.search_text().unwrap_or(&col_id).to_owned())
        .pin(None, Some(0.0), Some(0.0), Some(0.0)).w(8.0).h_full().center()
        .cursor(Cursor::ResizeColumn).hover_group_pointer()
        .on_drag_handler(drag_handler).on_double_press(dbl_handler)
        .child(el().key(format!("{}-resize-bar-{}", shared.key, col_id)).w(2.0).h((shared.header_height * 0.5).max(12.0)).radius(1.0).fill(rest_color).group_fill(active_color))
}

pub(in crate::data_grid) fn push_column_menu_popup<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, col_res: &ResolvedColumn<T>,
    active_filters: &[String], trigger_key: &str, dl: &DataGridLocale,
) {
    let col_id = col_res.def.id.clone();
    let sh_close = Rc::clone(shared);
    let mut menu = ContextMenu::new(format!("{}-col-menu-{}", shared.key, col_id))
        .min_width(180.0).trigger_focus_key(trigger_key).anchor_key(trigger_key)
        .on_open_change_any(Rc::new(move |_, open, _| if !open { sh_close.update(|st| st.open_column_menu = None); }));
    let st = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let current_sort = st.sorts.iter().find(|s| s.column_id == col_id).map(|s| s.order);
    if col_res.def.sortable {
        for item in crate::data_grid::view::column_actions::sort_menu_items(shared, &col_id, current_sort, "sort", dl) { menu = menu.item(item); }
        menu = menu.item(ContextMenuItem::divider());
    }
    if !col_res.def.filters.is_empty() {
        menu = menu.item(ContextMenuItem::group("filter-group", dl.filter_title.clone()));
        for opt in &col_res.def.filters {
            let (sh, cid, val) = (Rc::clone(shared), col_id.clone(), opt.value.clone());
            menu = menu.item(ContextMenuItem::checkbox(format!("flt-{}", opt.value), opt.text.clone())
                .checked(active_filters.iter().any(|v| v == &opt.value))
                .on_press_any(TxHandler::from_erased(move |sa, tx| {
                    let st = sh.update_clone(|st| crate::data_grid::state::toggle_filter_value(st, &cid, &val));
                    if let Some(cb) = &sh.callbacks.on_filter_change { cb(sa, &cid, st.filters.get(&cid).map_or(&[], Vec::as_slice), tx); }
                })));
        }
        menu = menu.item(ContextMenuItem::divider());
    }
    let current_pin = st.pins.get(&col_id).copied().unwrap_or(col_res.def.fixed);
    let col_title = col_res.def.title.search_text().unwrap_or(&col_id).to_owned();
    menu = menu
        .item(crate::data_grid::view::column_actions::pin_menu_item(shared, &col_id, current_pin, "pin", dl))
        .item(crate::data_grid::view::column_actions::autofit_column_item(shared, col_res, &format!("autofit-{col_id}"), dl.auto_fit_column.clone()))
        .item(crate::data_grid::view::column_actions::hide_column_item(shared, &col_id, &format!("hide-{col_id}"), dl.hide_column.clone()));
    if let Some(gi) = crate::data_grid::view::row_group_panel::group_menu_item(shared, &col_id, &col_title, col_res.def.enable_row_group, "col", dl) {
        menu = menu.item(gi);
    }
    let sh_rst = Rc::clone(shared);
    menu = menu.item(ContextMenuItem::divider()).item(
        ContextMenuItem::new(format!("reset-widths-{col_id}"), dl.reset_column_widths.clone())
            .icon(&antd_primitives::icons::RELOAD)
            .on_press_any(TxHandler::from_erased(move |_, tx| {
                sh_rst.update(|st| { st.column_widths.clear(); st.open_column_menu = None; });
                tx.instant();
            })),
    );
    if let Some(hook) = &shared.get_main_menu_items {
        let extra = hook(&col_id);
        if !extra.is_empty() {
            menu = menu.item(ContextMenuItem::divider());
            for item in extra { menu = menu.item(item); }
        }
    }
    menu.push_open(cx, Some(trigger_key), [0.0, 0.0], trigger_key);
}
