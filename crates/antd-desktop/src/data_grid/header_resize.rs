//! `DragSession` 1:1 zero-drift column resize with `Escape` rollback, double-click column
//! auto-fit, and unified `ContextMenu`-based column filter/pin/resize menu.

use std::rc::Rc;

use rune::{Color, Cursor, Drag, DragHandler, El, Tx, TxHandler, el};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{DragOutcome, DragSession};

use crate::context_menu::{ContextMenu, ContextMenuItem};
use crate::locale::DataGridLocale;

use super::{
    GridColumn, GridPalette, GridRows, GridShared, GridStoreState, ResolvedColumn,
    };

/// Estimates the pixel width of `sample` at `font_size` for column auto-fit calculations.
pub fn estimate_text_width(sample: &str, font_size: f32) -> f32 {
    let sz = if font_size.is_finite() && font_size > 0.0 { font_size } else { 14.0 };
    let mut units = 0.0_f32;
    for ch in sample.chars() {
        units += if ch.is_ascii_digit() {
            0.60
        } else if ch.is_ascii() {
            match ch {
                'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.32,
                'W' | 'M' | '@' | '%' => 0.85,
                _ => 0.56,
            }
        } else {
            1.02
        };
    }
    (units * sz).ceil()
}

/// Computes the clamped auto-fit width in logical points for `column` against `rows`.
pub fn compute_auto_fit_width<T: 'static>(
    column: &GridColumn<T>,
    rows: &GridRows<T>,
    font_size: f32,
    cell_pad_x: f32,
) -> f32 {
    let title_text = column.title.search_text().unwrap_or("");
    let icons_w = if column.sortable { 20.0 } else { 0.0 }
        + if column.filterable || !column.filters.is_empty() { 20.0 } else { 0.0 };
    let mut max_w = estimate_text_width(title_text, font_size) + icons_w;
    let total = rows.len();
    let step = if total <= 512 { 1 } else { (total / 512).max(1) };
    let mut idx = 0usize;
    while idx < total {
        if let Some(w) = rows.with_row(idx, |r| estimate_text_width(&column.extract_text(r, idx), font_size)) {
            max_w = max_w.max(w);
        }
        idx = idx.saturating_add(step);
    }
    if total > 0
        && let Some(w) = rows.with_row(total - 1, |r| estimate_text_width(&column.extract_text(r, total - 1), font_size))
    {
        max_w = max_w.max(w);
    }
    (max_w + cell_pad_x * 2.0 + 10.0).ceil().clamp(column.min_width, column.max_width)
}

pub(super) fn compute_resolved_auto_fit_width<T: 'static>(
    shared: &GridShared<T>,
    visual_col: usize,
) -> Option<f32> {
    let col = shared.columns.get(visual_col)?;
    let title_text = col.def.title.search_text().unwrap_or("");
    let icons_w = if col.def.sortable { 20.0 } else { 0.0 }
        + if col.def.filterable || !col.def.filters.is_empty() { 20.0 } else { 0.0 };
    let mut max_w = estimate_text_width(title_text, shared.font_size) + icons_w;
    let total = shared.display.len();
    let step = if total <= 512 { 1 } else { (total / 512).max(1) };
    let mut idx = 0usize;
    while idx < total {
        if let Some(orig_idx) = shared.display.data_orig_index(idx)
            && let Some(w) = shared.rows.with_row(orig_idx, |r| estimate_text_width(&col.def.extract_text(r, orig_idx), shared.font_size))
        {
            max_w = max_w.max(w);
        }
        idx = idx.saturating_add(step);
    }
    if total > 0
        && let Some(orig_idx) = shared.display.data_orig_index(total - 1)
        && let Some(w) = shared.rows.with_row(orig_idx, |r| estimate_text_width(&col.def.extract_text(r, orig_idx), shared.font_size))
    {
        max_w = max_w.max(w);
    }
    Some((max_w + shared.cell_pad_x * 2.0 + 10.0).ceil().clamp(col.def.min_width, col.def.max_width))
}

pub(super) fn build_resize_handle<T: 'static>(
    shared: &Rc<GridShared<T>>,
    col_res: &ResolvedColumn<T>,
    active_color: Color,
    rest_color: Color,
) -> El {
    let col_id = col_res.def.id.clone();
    // Use the rendered width (including flex resolution) rather than the nominal definition width.
    let default_w = col_res.width;
    let session = DragSession::horizontal().range(col_res.def.min_width, col_res.def.max_width);
    let was_manual = Rc::new(std::cell::Cell::new(false));
    let was_manual_down = Rc::clone(&was_manual);

    let sh_drag = Rc::clone(shared);
    let cid_drag = col_id.clone();
    let drag_handler = DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| {
        let start_w = if d.phase == rune::Phase::Down {
            let (stored, manual) = sh_drag
                .store
                .read_with::<GridStoreState, _>(&sh_drag.scope, &sh_drag.key, |st| {
                    (
                        st.column_widths.get(&cid_drag).copied(),
                        st.column_widths.contains_key(&cid_drag),
                    )
                })
                .unwrap_or((None, false));
            was_manual_down.set(manual);
            stored.unwrap_or(default_w)
        } else {
            d.data
        };
        match session.step_delta(d, start_w, 1.0) {
            DragOutcome::Start(_) => tx.live_only(),
            DragOutcome::Move(next_w) => {
                if (next_w - start_w).abs() > 0.05 || d.dx.abs() > 0.5 {
                    sh_drag.update(|st| {
                    st.column_widths.insert(cid_drag.clone(), next_w);
                });
                    tx.instant();
                    if let Some(cb) = &sh_drag.callbacks.on_column_resize {
                        cb(sa.reborrow(), &cid_drag, next_w, tx);
                    }
                } else {
                    tx.live_only();
                }
            }
            DragOutcome::Cancelled(saved_start) => {
                let manual = was_manual.get();
                sh_drag.update(|st| {
                if manual {
                    st.column_widths.insert(cid_drag.clone(), saved_start);
                } else {
                    // Escape restores the original flex/auto width instead of pinning a manual one.
                    st.column_widths.remove(&cid_drag);
                }
            });
                tx.instant();
                if let Some(cb) = &sh_drag.callbacks.on_column_resize {
                    cb(sa, &cid_drag, saved_start, tx);
                }
            }
            DragOutcome::Commit(final_w) => {
                let cur_w = sh_drag
                    .store
                    .get::<GridStoreState>(&sh_drag.scope, &sh_drag.key)
                    .and_then(|st| st.column_widths.get(&cid_drag).copied())
                    .unwrap_or(default_w);
                if d.dx.abs() > 0.5 || (cur_w - final_w).abs() > 0.05 {
                    sh_drag.update(|st| {
                    st.column_widths.insert(cid_drag.clone(), final_w);
                });
                    tx.instant();
                    if let Some(cb) = &sh_drag.callbacks.on_column_resize {
                        cb(sa, &cid_drag, final_w, tx);
                    }
                } else {
                    tx.live_only();
                }
            }
        }
    });

    let sh_dbl = Rc::clone(shared);
    let cid_dbl = col_id.clone();
    let visual_col = col_res.visual_col;
    let dbl_handler = TxHandler::from_erased(move |sa, tx| {
        if let Some(fitted) = compute_resolved_auto_fit_width(&sh_dbl, visual_col) {
            sh_dbl.update(|st| {
            st.column_widths.insert(cid_dbl.clone(), fitted);
        });
            tx.instant();
            if let Some(cb) = &sh_dbl.callbacks.on_column_resize {
                cb(sa, &cid_dbl, fitted, tx);
            }
        }
    });

    let sep_label = col_res.def.title.search_text().unwrap_or(&col_id).to_owned();
    el().key(format!("{}-resize-{}", shared.key, col_id))
        .role("separator")
        .label(sep_label)
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(8.0)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover_group_pointer()
        .on_drag_handler(drag_handler)
        .on_double_press(dbl_handler)
        .child(
            el().key(format!("{}-resize-bar-{}", shared.key, col_id))
                .w(2.0)
                .h((shared.header_height * 0.5).max(12.0))
                .radius(1.0)
                .fill(rest_color)
                .group_fill(active_color),
        )
}

/// Opens the column filter / pin / auto-fit / reset menu using the shared desktop `ContextMenu`.
pub(super) fn push_column_menu_popup<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    col_res: &ResolvedColumn<T>,
    active_filters: &[String],
    trigger_key: &str,
    dl: &DataGridLocale,
) {
    let col_id = col_res.def.id.clone();
    let menu_key = format!("{}-col-menu-{}", shared.key, col_id);
    let mut menu = ContextMenu::new(menu_key.clone())
        .min_width(180.0)
        .trigger_focus_key(trigger_key)
        .anchor_key(trigger_key);

    // Clear grid open_column_menu when menu closes.
    let sh_close = Rc::clone(shared);
    menu = menu.on_open_change_any(Rc::new(move |_, open, _| {
        if !open {
            sh_close.update(|st| {
            st.open_column_menu = None;
        });
        }
    }));

    let st = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let current_sort = st.sorts.iter().find(|s| s.column_id == col_id).map(|s| s.order);

    // Sort / pin / auto-fit / hide reuse the grid context menu builders so both menus match.
    if col_res.def.sortable {
        for item in super::column_actions::sort_menu_items(shared, &col_id, current_sort, "sort", dl) {
            menu = menu.item(item);
        }
        menu = menu.item(ContextMenuItem::divider());
    }

    if !col_res.def.filters.is_empty() {
        menu = menu.item(ContextMenuItem::group("filter-group", dl.filter_title.clone()));
        for opt in &col_res.def.filters {
            let checked = active_filters.iter().any(|v| v == &opt.value);
            let (sh, cid, val) = (Rc::clone(shared), col_id.clone(), opt.value.clone());
            let item = ContextMenuItem::checkbox(
                format!("flt-{}", opt.value),
                opt.text.clone(),
            )
            .checked(checked)
            .on_press_any(TxHandler::from_erased(move |sa, tx| {
                let st = sh.update_clone(|st| {
                    super::state::toggle_filter_value(st, &cid, &val);
                });
                if let Some(cb) = &sh.callbacks.on_filter_change {
                    cb(sa, &cid, st.filters.get(&cid).map_or(&[], Vec::as_slice), tx);
                }
            }));
            menu = menu.item(item);
        }
        menu = menu.item(ContextMenuItem::divider());
    }

    let current_pin = st.pins.get(&col_id).copied().unwrap_or(col_res.def.fixed);
    let col_title = col_res.def.title.search_text().unwrap_or(&col_id).to_owned();
    let sh_rst = Rc::clone(shared);
    menu = menu
        .item(super::column_actions::pin_menu_item(shared, &col_id, current_pin, "pin", dl))
        .item(super::column_actions::autofit_column_item(
            shared,
            col_res,
            &format!("autofit-{col_id}"),
            dl.auto_fit_column.clone(),
        ))
        .item(super::column_actions::hide_column_item(
            shared,
            &col_id,
            &format!("hide-{col_id}"),
            dl.hide_column.clone(),
        ));
    if let Some(group_item) = super::row_group_panel::group_menu_item(
        shared,
        &col_id,
        &col_title,
        col_res.def.enable_row_group,
        "col",
        dl,
    ) {
        menu = menu.item(group_item);
    }
    menu = menu
        .item(ContextMenuItem::divider())
        .item(
            ContextMenuItem::new(format!("reset-widths-{col_id}"), dl.reset_column_widths.clone())
                .icon(&antd_primitives::icons::RELOAD)
                .on_press_any(TxHandler::from_erased(move |_, tx| {
                    sh_rst.update(|st| {
                        st.column_widths.clear();
                        st.open_column_menu = None;
                    });
                    tx.instant();
                })),
        );

    menu.push_open(cx, Some(trigger_key), [0.0, 0.0], trigger_key);
    let _ = GridPalette::from_theme(cx.theme());
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::Key;

    use antd_primitives::testing::RuneTestHarness;
    use antd_primitives::testing::drivers::key_center;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use super::compute_auto_fit_width;
    use crate::data_grid::{
        GridColumn, GridRows, GridSortOrder, GridSortState, VirtualDataGrid,
    };
    use crate::locale::DesktopLocale;

    #[derive(Clone)]
    struct Item {
        id: String,
        name: String,
        score: i32,
    }

    fn sample_rows() -> GridRows<Item> {
        GridRows::from(vec![
            Item { id: "r0".into(), name: "VeryLongServiceEndpointIdentifierNameForAutoFitCheck".into(), score: 20 },
            Item { id: "r1".into(), name: "Beta".into(), score: 5 },
            Item { id: "r2".into(), name: "Gamma".into(), score: 50 },
        ])
    }

    #[test]
    fn auto_fit_width_respects_content_and_clamp() {
        let rows = sample_rows();
        let col = GridColumn::text("name", "Name", |r: &Item| r.name.clone())
            .sortable(true)
            .min_width(60.0)
            .max_width(360.0);
        let fitted = compute_auto_fit_width(&col, &rows, 14.0, 8.0);
        assert!(fitted > 240.0 && fitted <= 360.0, "unexpected auto-fit {fitted}");

        let tight = GridColumn::text("id", "ID", |r: &Item| r.id.clone()).min_width(80.0).max_width(90.0);
        assert_eq!(compute_auto_fit_width(&tight, &rows, 14.0, 8.0), 80.0);
    }

    #[test]
    fn drag_resize_escape_rollback_and_double_click_autofit() {
        #[derive(Default)]
        struct State {
            events: Rc<RefCell<Vec<(String, f32)>>>,
        }
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            State { events: Rc::clone(&events) },
            |_, cx| {
                let cols = vec![
                    GridColumn::text("name", "Name", |r: &Item| r.name.clone())
                        .width(100.0)
                        .min_width(60.0)
                        .max_width(420.0),
                    GridColumn::text("score", "Score", |r: &Item| r.score.to_string()).width(90.0),
                ];
                VirtualDataGrid::new("dg", cols, sample_rows(), |r| r.id.clone())
                    .on_column_resize::<State>(|s, id, w, _| {
                        s.events.borrow_mut().push((id.to_owned(), w));
                    })
                    .build(cx)
            },
            (600.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);

        let w0 = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
        assert!((w0 - 100.0).abs() < 0.5);

        let (hx, hy) = key_center(h.runtime(), "dg-resize-name");
        h.runtime_mut().pointer_move(hx, hy);
        h.step(0.016);
        h.runtime_mut().pointer_down(hx, hy);
        h.step(0.016);
        h.runtime_mut().pointer_move(hx + 65.0, hy);
        h.step(0.016);
        let mid_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
        assert!(mid_w > 155.0, "expected live drag > 155, got {mid_w}");

        h.press_key(Key::Escape);
        h.step(0.016);
        h.runtime_mut().pointer_up(hx + 65.0, hy);
        h.pump_frames(2, 0.016);
        let rolled_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
        assert!((rolled_w - 100.0).abs() < 0.5, "expected rollback to 100.0, got {rolled_w}");

        h.drag_key("dg-resize-name", (70.0, 0.0), 4);
        h.pump_frames(2, 0.016);
        let dragged_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
        assert!(dragged_w > 160.0, "expected committed drag > 160, got {dragged_w}");

        h.click_key("dg-resize-name");
        h.click_key("dg-resize-name");
        h.pump_frames(2, 0.016);
        let fitted_w = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-hdr-cell-name")).unwrap().rect[2];
        assert!(fitted_w > 240.0, "expected double-click auto-fit > 240, got {fitted_w}");
        assert!(!events.borrow().is_empty());
    }

    #[test]
    fn sort_cycle_and_localized_column_menu() {
        #[derive(Default)]
        struct State {
            sorts: Rc<RefCell<Vec<Option<GridSortState>>>>,
        }
        let sorts = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::with_config(
            State { sorts: Rc::clone(&sorts) },
            |_, cx| {
                let cols = vec![
                    GridColumn::text("name", "Name", |r: &Item| r.name.clone()).width(140.0),
                    GridColumn::text("score", "Score", |r: &Item| r.score.to_string())
                        .sorter(|a, b| a.score.cmp(&b.score))
                        .width(120.0),
                ];
                VirtualDataGrid::new("dg", cols, sample_rows(), |r| r.id.clone())
                    .on_sort::<State>(|s, sort, _| s.sorts.borrow_mut().push(sort.cloned()))
                    .build(cx)
            },
            (500.0, 320.0),
            ThemeConfig::default(),
            AntLocale::zh_cn(),
        );
        h.pump_frames(2, 0.016);

        h.click_key("dg-hdr-content-score");
        h.pump_frames(2, 0.016);
        let top_asc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-row-r1")).unwrap().rect[1];
        let bot_asc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-row-r2")).unwrap().rect[1];
        assert!(top_asc < bot_asc, "ascending sort must place score 5 before 50");

        h.click_key("dg-hdr-content-score");
        h.pump_frames(2, 0.016);
        let top_desc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-row-r2")).unwrap().rect[1];
        let bot_desc = h.runtime().elements().into_iter().find(|e| e.key.as_deref() == Some("dg-row-r1")).unwrap().rect[1];
        assert!(top_desc < bot_desc, "descending sort must place score 50 before 5");

        h.click_key("dg-hdr-content-score");
        h.pump_frames(2, 0.016);
        assert_eq!(
            sorts.borrow().as_slice(),
            &[
                Some(GridSortState::new("score", GridSortOrder::Ascend)),
                Some(GridSortState::new("score", GridSortOrder::Descend)),
                None,
            ]
        );

        h.right_click_key("dg-hdr-cell-score");
        h.pump_frames(2, 0.016);
        // Pin choices live in the "Pin Column" submenu (AG Grid `pinColumn`).
        let pin_row = h.runtime().elements().into_iter()
            .find(|e| e.key.as_deref() == Some("dg-col-menu-score/d0/pin"))
            .expect("pin column submenu").rect;
        h.runtime_mut().pointer_move(pin_row[0] + pin_row[2] * 0.5, pin_row[1] + pin_row[3] * 0.5);
        for _ in 0..6 {
            h.step(0.016);
        }
        let zh = AntLocale::zh_cn();
        let zh_dl = &zh.ext::<DesktopLocale>().data_grid;
        let texts: Vec<String> = h.runtime().elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts.iter().any(|t| t == &zh_dl.pin_left), "missing zh pin_left in {texts:?}");
    }
}
