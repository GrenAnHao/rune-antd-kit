//! Right-side column/filters/pivot tool panel and built-in grid context menu.

use std::collections::HashSet;
use std::rc::Rc;
use rune::{Chord, ChordKey, ChordMod, Color, Cursor, El, Key, KeyHandler, KeyPlatform, ScrollSpec, TextEdit, TxHandler, col, el, row, text};
use antd_primitives::context::UiCtx;
use antd_primitives::dnd::{CollisionDetection, DndContext, DragModifier, DragOverlay, DragOverlayStyle, SortingStrategy, array_move};
use antd_primitives::icons;
use antd_tokens::types::ComponentSize;
use crate::action_button::DesktopActionButton;
use crate::context_menu::{ContextMenu, ContextMenuItem};
use crate::data_grid::export::data::{csv_with_utf8_bom, save_export_via_host};
use crate::data_grid::export::excel::{GridExcelExportOptions, build_xlsx_with_options};
use crate::data_grid::export::pdf::build_pdf;
use crate::data_grid::interact::column_dnd::resolve_columns;
use crate::data_grid::interact::notes::{open_note_editor, remove_note_ui};
use crate::data_grid::interact::range_selection::{perform_clear, perform_copy_with_headers, perform_cut, perform_paste, serialize_selection_csv};
use crate::data_grid::model::row_model::{DisplayRowNode, GridAggFunc, GridAggregation, ProjectedBacking, contains_ascii_ci};
use crate::data_grid::model::value::GridRowPin;
use crate::data_grid::types::{GridSideBarPanel, icon_button};
use crate::data_grid::view::column_actions::{autofit_column_item, hide_column_item, pin_menu_item, sort_menu_items};
use crate::data_grid::view::header_resize::compute_resolved_auto_fit_width;
use crate::data_grid::view::range_chart::build_chart_context_menu_item;
use crate::data_grid::view::row_group_panel::{apply_group_change, build_panel_row_group_section, group_menu_item};
use crate::data_grid::{GridPanelTab, GridPin, GridShared, GridStoreState, ResolvedColumn, update_grid_state};
use crate::inline_controls::{InlineCheckState, InlineCheckboxSpec, InlineSearchSpec, build_inline_checkbox, build_inline_search_box};
use crate::locale::DataGridLocale;

pub(in crate::data_grid) fn ordered_column_ids<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Vec<String> {
    let mut ids = Vec::with_capacity(shared.all_columns.len());
    if let Some(order) = &state.column_order {
        for id in order { if shared.all_columns.iter().any(|c| &c.id == id) && !ids.contains(id) { ids.push(id.clone()); } }
    }
    for c in &shared.all_columns { if !ids.contains(&c.id) { ids.push(c.id.clone()); } }
    ids
}

pub(in crate::data_grid) fn build_panel_search_box<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, dl: &DataGridLocale, state: &GridStoreState, placeholder: &str) -> El {
    let (sel_mode, draft) = (shared.selection_mode, TextEdit::new(&state.column_panel_search));
    let ((st_k, sc_k, gk_k), (st_c, sc_c, gk_c)) = ((shared.store.clone(), shared.scope.clone(), shared.key.clone()), (shared.store.clone(), shared.scope.clone(), shared.key.clone()));
    build_inline_search_box(cx, InlineSearchSpec {
        chrome_key: format!("{}-cp-search-chrome", shared.key), input_key: format!("{}-cp-search-input", shared.key),
        clear_key: format!("{}-cp-search-clear", shared.key), draft: &draft, placeholder: placeholder.to_owned(),
        clear_label: dl.clear_filters.clone(), height: 24.0, show_icon: true,
        on_key: KeyHandler::any(move |ev, _| {
            if matches!(ev.key, Key::Escape | Key::Tab) { return false; }
            let mut changed = false;
            st_k.update(&sc_k, &gk_k, || GridStoreState::new(sel_mode), |s| {
                let mut ed = TextEdit::new(&s.column_panel_search); ed.set_return_inserts_newline(false); let _ = ed.key(ev, None);
                if ed.text != s.column_panel_search { s.column_panel_search = ed.text.clone(); changed = true; }
            });
            changed
        }),
        on_clear: TxHandler::from_erased(move |_, _| { st_c.update(&sc_c, &gk_c, || GridStoreState::new(sel_mode), |s| s.column_panel_search.clear()); }),
    })
}

pub(in crate::data_grid) fn build_panel_header<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, title: String) -> El {
    let (theme, sh_close) = (cx.theme(), Rc::clone(shared));
    let close_btn = icon_button(el().key(format!("{}-cp-close", shared.key)).role("button").label(title.clone()).help(title.clone()), theme, 20.0)
        .on_press(TxHandler::from_erased(move |_, tx| { sh_close.update(|st| st.column_panel_open = false); tx.instant(); }))
        .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));
    row().key(format!("{}-cp-header", shared.key)).w_full().gap(4.0).center_y()
        .child(text(title).font(theme.font_strong()).color(theme.color_text).grow(1.0).min_w(0.0)).child(close_btn)
}

pub(in crate::data_grid) fn build_panel_tabs<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale) -> El {
    let theme = cx.theme();
    let tab = |tag: &'static str, label: String, active: bool, target: GridPanelTab| {
        let sh = Rc::clone(shared);
        el().key(format!("{}-panel-tab-{tag}", shared.key)).role("tab").label(label.clone()).a11y_selected(active)
            .h(24.0).grow(1.0).center().radius(theme.border_radius_xs).fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return()
            .on_press(TxHandler::from_erased(move |_, tx| { sh.update(|st| st.panel_tab = target.clone()); tx.instant(); }))
            .child(text(label).font(theme.font_sm()).color(if active { theme.primary.base } else { theme.color_text_secondary }))
    };
    row().key(format!("{}-panel-tabs", shared.key)).w_full().h(24.0).gap(2.0).fill(theme.color_fill_quaternary).radius(theme.border_radius_xs)
        .child(tab("columns", dl.columns_panel_title.clone(), state.panel_tab == GridPanelTab::Columns, GridPanelTab::Columns))
        .child(tab("filters", dl.panel_tab_filters.clone(), state.panel_tab == GridPanelTab::Filters, GridPanelTab::Filters))
        .child(tab("pivot", dl.panel_tab_pivot.clone(), state.panel_tab == GridPanelTab::Pivot, GridPanelTab::Pivot))
}

fn panel_shell<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale, width: f32, title: String) -> El {
    let theme = cx.theme();
    col().key(format!("{}-column-panel", shared.key)).w(width).h_full().shrink_by(0.0).px(8.0).py(8.0).gap(6.0)
        .fill(theme.color_bg_container).border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary)
        .child(build_panel_header(cx, shared, title)).child(build_panel_tabs(cx, shared, state, dl))
}

fn pivot_check_section<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, tag: &str, title: String, items: Vec<(String, String, bool, TxHandler)>) -> El {
    let theme = cx.theme();
    let mut sec = col().key(format!("{}-{tag}-sec", shared.key)).w_full().gap(2.0)
        .child(text(title).key(format!("{}-{tag}-title", shared.key)).font(theme.font_strong()).color(theme.color_text_secondary));
    for (cid, label, checked, on_press) in items {
        sec = sec.child(row().key(format!("{}-{tag}-row-{cid}", shared.key)).w_full().gap(4.0).center_y()
            .child(build_inline_checkbox(cx, InlineCheckboxSpec {
                key: format!("{}-{tag}-{cid}", shared.key), label: label.clone(),
                state: if checked { InlineCheckState::Checked } else { InlineCheckState::Unchecked },
                disabled: false, dense: true, on_press: Some(on_press),
            }))
            .child(text(label).font(theme.font_sm()).color(theme.color_text).truncate()));
    }
    sec
}

fn build_pivot_panel<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale) -> El {
    let sh_mode = Rc::clone(shared);
    let mode_btn = DesktopActionButton::new(format!("{}: {}", dl.pivot_mode, if state.pivot_mode { "ON" } else { "OFF" }))
        .key(format!("{}-pivot-mode-toggle", shared.key)).size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| { sh_mode.update(|st| { st.pivot_mode = !st.pivot_mode; st.cached_projection = None; }); tx.instant(); })).build(cx);
    let (any_rg, any_pv) = (shared.all_columns.iter().any(|c| c.enable_row_group), shared.all_columns.iter().any(|c| c.enable_pivot));
    let rg_items = shared.all_columns.iter().filter(|c| shared.effective_group_columns.contains(&c.id) || if any_rg { c.enable_row_group } else { !c.numeric }).map(|c| {
        let (cid, checked, sh) = (c.id.clone(), shared.effective_group_columns.contains(&c.id), Rc::clone(shared));
        let mut next = shared.effective_group_columns.clone();
        if checked { next.retain(|x| x != &cid); } else { next.push(cid.clone()); }
        (cid.clone(), c.title.search_text().unwrap_or(&cid).to_owned(), checked, TxHandler::from_erased(move |sa, tx| apply_group_change(&sh, next.clone(), sa, tx)))
    }).collect();
    let pv_items = shared.all_columns.iter().filter(|c| state.pivot_columns.contains(&c.id) || if any_pv { c.enable_pivot } else { !c.numeric }).map(|c| {
        let (cid, checked, sh) = (c.id.clone(), state.pivot_columns.contains(&c.id), Rc::clone(shared));
        (cid.clone(), c.title.search_text().unwrap_or(&cid).to_owned(), checked, TxHandler::from_erased(move |_, tx| {
            sh.update(|st| { if let Some(p) = st.pivot_columns.iter().position(|x| x == &cid) { st.pivot_columns.remove(p); } else { st.pivot_columns.push(cid.clone()); } st.cached_projection = None; });
            tx.instant();
        }))
    }).collect();
    let val_items = shared.all_columns.iter().filter(|c| c.numeric || c.enable_value).map(|c| {
        let (cid, checked, sh, agg) = (c.id.clone(), state.value_columns.iter().any(|a| a.column_id == c.id), Rc::clone(shared), c.agg_func.clone().unwrap_or(GridAggFunc::Sum));
        (cid.clone(), c.title.search_text().unwrap_or(&cid).to_owned(), checked, TxHandler::from_erased(move |_, tx| {
            sh.update(|st| { if let Some(p) = st.value_columns.iter().position(|x| x.column_id == cid) { st.value_columns.remove(p); } else { st.value_columns.push(GridAggregation::new(cid.clone(), agg.clone())); } st.cached_projection = None; });
            tx.instant();
        }))
    }).collect();
    let body = col().key(format!("{}-pv-body", shared.key)).w_full().gap(8.0)
        .child(pivot_check_section(cx, shared, "pv-rg", dl.row_groups_title.clone(), rg_items))
        .child(pivot_check_section(cx, shared, "pv-col", dl.pivot_columns_title.clone(), pv_items))
        .child(pivot_check_section(cx, shared, "pv-val", dl.pivot_values_title.clone(), val_items));
    panel_shell(cx, shared, state, dl, 216.0, dl.panel_tab_pivot.clone()).child(mode_btn)
        .child(col().key(format!("{}-pv-scroll", shared.key)).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
}

pub(crate) fn build_column_panel<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, dl: &DataGridLocale) -> El {
    if state.panel_tab == GridPanelTab::Filters { return crate::data_grid::query::filter_panel::build_filter_panel(cx, shared, state, dl); }
    if state.panel_tab == GridPanelTab::Pivot { return build_pivot_panel(cx, shared, state, dl); }
    if let GridPanelTab::Custom(ref cid) = state.panel_tab && let Some(GridSideBarPanel::Custom { title, render, .. }) = shared.side_bar_panels.iter().find(|p| matches!(p, GridSideBarPanel::Custom { id, .. } if id == cid)) {
        return panel_shell(cx, shared, state, dl, 220.0, title.clone()).child(render(cx));
    }
    let (theme, sel_mode, ids) = (cx.theme(), shared.selection_mode, ordered_column_ids(shared, state));
    let search_box = build_panel_search_box(cx, shared, dl, state, dl.columns_search_placeholder.as_str());
    let (ids_end, st_d, sc_d, gk_d, cb_reorder) = (ids.clone(), shared.store.clone(), shared.scope.clone(), shared.key.clone(), shared.callbacks.on_column_reorder.clone());
    let locked_ids: HashSet<String> = shared.all_columns.iter().filter(|c| c.suppress_movable || c.lock_position.is_some()).map(|c| c.id.clone()).collect();
    let dnd = DndContext::new(format!("{}-panel-dnd", shared.key)).activation_distance(4.0).collision_detection(CollisionDetection::ClosestCenterY).modifier(DragModifier::RestrictToVerticalAxis)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some(ref over) = ev.over else { return };
            if locked_ids.contains(&ev.active.id) || locked_ids.contains(&over.id) { return; }
            let Some((from, to)) = ev.sortable_indices(&ids_end) else { return };
            let mut next = ids_end.clone(); array_move(&mut next, from, to);
            update_grid_state(&st_d, &sc_d, &gk_d, sel_mode, |st| st.column_order = Some(next.clone()));
            if let Some(cb) = &cb_reorder { cb(s, &next, tx); }
        }).open(cx);
    let sortable = dnd.sortable(ids.clone()).container_id("column-panel").strategy(SortingStrategy::VerticalList);
    let (query, mut list) = (state.column_panel_search.trim().to_ascii_lowercase(), col().w_full().gap(2.0));
    for col_id in &ids {
        let Some(def) = shared.all_columns.iter().find(|c| &c.id == col_id) else { continue };
        let title = def.title.search_text().unwrap_or(&def.id).to_owned();
        if !query.is_empty() && !contains_ascii_ci(&title, &query) && !contains_ascii_ci(&def.id, &query) { continue; }
        let (visible, pin, (sh_cb, cid_cb)) = (!state.hidden_columns.contains(&def.id), state.pins.get(&def.id).copied().unwrap_or(def.fixed), (Rc::clone(shared), def.id.clone()));
        let cb = build_inline_checkbox(cx, InlineCheckboxSpec {
            key: format!("{}-cp-chk-{}", shared.key, def.id), label: title.clone(),
            state: if visible { InlineCheckState::Checked } else { InlineCheckState::Unchecked }, disabled: def.lock_visible, dense: true,
            on_press: (!def.lock_visible).then(|| TxHandler::from_erased(move |sa, tx| {
                let mut now_vis = true;
                sh_cb.update(|st| {
                    if !st.hidden_columns.remove(&cid_cb) { st.hidden_columns.insert(cid_cb.clone()); now_vis = false; }
                });
                if let Some(cb) = &sh_cb.callbacks.on_column_visible { cb(sa, &cid_cb, now_vis, tx); }
            })),
        });
        let pin_btn = |tag: &'static str, label: &'static str, target: GridPin| {
            let (sh_p, cid_p) = (Rc::clone(shared), def.id.clone());
            icon_button(el().key(format!("{}-cp-{tag}-{}", shared.key, def.id)).role("button").label(label.to_owned()).help(label.to_owned()), theme, 20.0)
                .on_press(TxHandler::from_erased(move |sa, tx| { sh_p.update(|st| { st.pins.insert(cid_p.clone(), target); }); if let Some(cb) = &sh_p.callbacks.on_pin_change { cb(sa, &cid_p, target, tx); } }))
                .child(text(label).font(theme.font_sm()).color(theme.color_text_tertiary))
        };
        let (item, move_locked) = (sortable.item(&def.id), def.suppress_movable || def.lock_position.is_some());
        let grip = el().key(format!("{}-cp-grip-{}", shared.key, def.id)).role("button").label(title.clone()).size(14.0, 20.0).center()
            .cursor(if move_locked { Cursor::Default } else { Cursor::Grab })
            .child(text("⋮⋮").font(theme.font_tabular(9.0)).color(if move_locked { theme.color_text_disabled } else { theme.color_text_quaternary }));
        let mut r = row().key(format!("{}-cp-row-{}", shared.key, def.id)).w_full().h(24.0).gap(4.0).center_y()
            .child(if move_locked { grip } else { item.attach_handle(grip) }).child(cb)
            .child(text(title).font(theme.font_sm()).color(theme.color_text).truncate().grow(1.0).min_w(0.0))
            .child(text(match pin { GridPin::Left => "L", GridPin::Right => "R", GridPin::None => "-" }).font(theme.font_tabular(10.0)).color(theme.primary.base));
        if !(def.lock_pinned || def.lock_position.is_some()) { r = r.child(pin_btn("pin-left", "L", GridPin::Left)).child(pin_btn("pin-right", "R", GridPin::Right)).child(pin_btn("unpin", "U", GridPin::None)); }
        list = list.child(item.attach_droppable(r));
    }
    let titles: Vec<(String, String)> = shared.all_columns.iter().map(|c| (c.id.clone(), c.title.search_text().unwrap_or(&c.id).to_owned())).collect();
    DragOverlay::new(&dnd).key(format!("{}-cp-overlay", shared.key)).style(DragOverlayStyle::Raw).push(cx, move |active| {
        let label = titles.iter().find(|(id, _)| id == &active.id).map_or(active.id.clone(), |(_, t)| t.clone());
        row().w_full().h_full().px(8.0).center_y().radius(theme.border_radius_sm).fill(theme.color_bg_elevated).border(1.0, theme.primary.border).child(text(label).font(theme.font_sm()).color(theme.color_text).truncate())
    });
    let (sh_fit, sh_rst) = (Rc::clone(shared), Rc::clone(shared));
    let est_vp_w = (if state.col_window.viewport_w > 1.0 { state.col_window.viewport_w } else { 690.0 } - shared.sys_w).max(120.0);
    let fit_btn = DesktopActionButton::new(dl.size_columns_to_fit.clone()).key(format!("{}-cp-fit-btn", shared.key)).size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            let st = sh_fit.store.get::<GridStoreState>(&sh_fit.scope, &sh_fit.key).unwrap_or_else(|| GridStoreState::new(sh_fit.selection_mode));
            let (cols, _, _, _) = resolve_columns(&sh_fit.all_columns, &st);
            if cols.is_empty() { return; }
            let scale = (est_vp_w / cols.iter().map(|c| c.width).sum::<f32>().max(1.0)).max(0.5);
            sh_fit.update(|s| { for c in &cols { s.column_widths.insert(c.def.id.clone(), (c.width * scale).clamp(c.def.min_width, c.def.max_width)); } });
            tx.instant();
        })).build(cx);
    let reset_btn = DesktopActionButton::new(dl.reset_column_widths.clone()).key(format!("{}-cp-reset-btn", shared.key)).size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| { sh_rst.update(|st| { st.column_widths.clear(); st.hidden_columns.clear(); }); tx.instant(); })).build(cx);
    let mut body_scroll = col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).gap(6.0).child(list);
    if let Some(rg_section) = build_panel_row_group_section(cx, shared, state, dl) { body_scroll = body_scroll.child(rg_section); }
    panel_shell(cx, shared, state, dl, 206.0, dl.columns_panel_title.clone()).child(search_box).child(body_scroll).child(fit_btn).child(reset_btn)
}

fn selection_abilities<T: 'static>(sh: &GridShared<T>, st: &GridStoreState) -> (bool, bool) {
    let (mut has_sel, mut has_edit, last_row, is_data) = (false, false, sh.display.len().saturating_sub(1), |r: usize| sh.display.is_data_row(r));
    for ((r0, c0), (r1, c1)) in st.normalized_cell_ranges() {
        if r0 <= last_row && (r0..=r1.min(last_row)).any(is_data) {
            has_sel = true;
            has_edit |= sh.columns.get(c0..=c1.min(sh.columns.len().saturating_sub(1))).is_some_and(|cs| cs.iter().any(|c| c.def.is_editable()));
        }
    }
    if let Some((r, c)) = st.active_cell && is_data(r) { has_sel = true; has_edit |= sh.columns.get(c).is_some_and(|col| col.def.is_editable()); }
    if sh.has_selected_data_row(st) { has_sel = true; has_edit |= sh.columns.iter().any(|c| c.def.is_editable()); }
    (has_sel, has_edit)
}

fn context_target<'a, T: 'static>(sh: &'a GridShared<T>, st: &GridStoreState) -> Option<&'a ResolvedColumn<T>> { sh.columns.get(st.context_cell.or(st.active_cell)?.1) }
fn primary_shortcut(ch: char, shift: bool) -> String {
    let c = Chord::new(ChordKey::Char(ch)).with(ChordMod::Primary);
    (if shift { c.with(ChordMod::Shift) } else { c }).label_on(if cfg!(target_os = "macos") { KeyPlatform::Mac } else { KeyPlatform::Windows })
}

pub(crate) fn build_grid_context_menu<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>) -> ContextMenu {
    let desktop = cx.locale_ext::<crate::locale::DesktopLocale>();
    let (dl, sh_close) = (&desktop.data_grid, Rc::clone(shared));
    let menu = ContextMenu::new(format!("{}-grid-ctx-menu", shared.key)).min_width(248.0).max_height(600.0)
        .on_open_change_any(Rc::new(move |_, open, _| { if !open { sh_close.update(|st| st.open_context_menu = None); } }));
    let st = shared.store.get::<GridStoreState>(&shared.scope, &shared.key).unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let ((has_sel, has_edit), target) = (selection_abilities(shared, &st), context_target(shared, &st));
    let can_paste = st.active_cell.is_some() && shared.host.read_clipboard_text().is_some_and(|t| !t.is_empty());
    let current_sort = target.and_then(|c| st.sorts.iter().find(|s| s.column_id == c.def.id)).map(|s| s.order);
    let has_groups = !shared.group_config.columns.is_empty() || shared.tree_parent.is_some();

    macro_rules! action {
        ($key:expr, $label:expr, $icon:expr, $shortcut:expr, $disabled:expr, |$sh:ident, $sa:ident, $tx:ident| $body:block) => {{
            let mut item = ContextMenuItem::new($key, $label).icon($icon).disabled($disabled);
            if let Some(hint) = $shortcut { item = item.shortcut(hint); }
            let $sh = Rc::clone(shared);
            item.on_press_any(TxHandler::from_erased(move |$sa, $tx| $body))
        }};
    }
    let (t_csv_h, t_csv_r, t_xlsx, t_pdf) = (dl.export_csv_headers.clone(), dl.export_csv_rows.clone(), dl.export_excel.clone(), dl.export_pdf.clone());
    let export_sub = ContextMenuItem::submenu("ctx-export", dl.export_menu.clone(), vec![
        action!("ctx-export-h", t_csv_h.clone(), &icons::FILE_TEXT, None::<String>, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key).unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_csv { cb(sa, &serialize_selection_csv(&sh, &st, true, true), tx); }
            else { let sh_b = Rc::clone(&sh); save_export_via_host(&sh.host, sa, tx, t_csv_h.clone(), &sh.key, "csv", "CSV", move || csv_with_utf8_bom(&serialize_selection_csv(&sh_b, &st, true, true))); }
        }),
        action!("ctx-export-rows", t_csv_r.clone(), &icons::FILE_TEXT, None::<String>, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key).unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_csv { cb(sa, &serialize_selection_csv(&sh, &st, false, false), tx); }
            else { let sh_b = Rc::clone(&sh); save_export_via_host(&sh.host, sa, tx, t_csv_r.clone(), &sh.key, "csv", "CSV", move || csv_with_utf8_bom(&serialize_selection_csv(&sh_b, &st, false, false))); }
        }),
        action!("ctx-export-xlsx", t_xlsx.clone(), &icons::FILE_EXCEL, None::<String>, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key).unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_excel { cb(sa, &build_xlsx_with_options(&sh, &st, &GridExcelExportOptions::default()), tx); }
            else { let sh_b = Rc::clone(&sh); save_export_via_host(&sh.host, sa, tx, t_xlsx.clone(), &sh.key, "xlsx", "Excel", move || build_xlsx_with_options(&sh_b, &st, &GridExcelExportOptions::default())); }
        }),
        action!("ctx-export-pdf", t_pdf.clone(), &icons::FILE_PDF, None::<String>, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key).unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_pdf { cb(sa, &build_pdf(&sh, &st, true, true), tx); }
            else { let sh_b = Rc::clone(&sh); save_export_via_host(&sh.host, sa, tx, t_pdf.clone(), &sh.key, "pdf", "PDF", move || build_pdf(&sh_b, &st, true, true)); }
        }),
    ]).icon(&icons::TABLE);

    let mut menu = menu
        .item(action!("ctx-copy", dl.copy_selection.clone(), &icons::COPY, Some(primary_shortcut('c', false)), !has_sel, |sh, sa, tx| { let _ = perform_copy_with_headers(&sh, false, false, sa, tx); }))
        .item(action!("ctx-copy-h", dl.copy_with_headers.clone(), &icons::COPY, Some(primary_shortcut('c', true)), !has_sel, |sh, sa, tx| { let g = sh.copy_group_headers; let _ = perform_copy_with_headers(&sh, true, g, sa, tx); }))
        .item(action!("ctx-copy-gh", dl.copy_with_group_headers.clone(), &icons::COPY, None::<String>, !has_sel, |sh, sa, tx| { let _ = perform_copy_with_headers(&sh, true, true, sa, tx); }))
        .item(action!("ctx-cut", dl.cut_selection.clone(), &icons::SCISSOR, Some(primary_shortcut('x', false)), !has_edit, |sh, sa, tx| { perform_cut(&sh, sa, tx); }))
        .item(action!("ctx-paste", dl.paste_selection.clone(), &icons::SNIPPETS, Some(primary_shortcut('v', false)), !can_paste, |sh, sa, tx| { perform_paste(&sh, sa, tx); }))
        .item(action!("ctx-delete", dl.clear_selection.clone(), &icons::DELETE, Some(desktop.shortcuts.key_delete.clone()), !has_edit, |sh, sa, tx| { perform_clear(&sh, sa, tx); }))
        .item(action!("ctx-find", dl.find_title.clone(), &icons::SEARCH, Some(primary_shortcut('f', false)), false, |sh, _sa, tx| { sh.update(|s| s.find_bar_open = true); tx.focus(format!("{}-find-input", sh.key), false); tx.instant(); }));

    let undo_items = crate::data_grid::interact::undo_redo::build_context_menu_items(shared, &st, dl, primary_shortcut('z', false), primary_shortcut('y', false));
    if !undo_items.is_empty() { menu = menu.item(ContextMenuItem::divider()); for item in undo_items { menu = menu.item(item); } }
    if shared.notes_enabled && let Some((dr, vc)) = st.context_cell.or(st.active_cell) && shared.display.is_data_row(dr)
        && let Some(orig) = shared.display.orig_index(dr) && let Some(col) = shared.columns.get(vc) && let Some(row_id) = shared.row_key_at(orig, None)
    {
        let existing = shared.notes.borrow().get(&row_id).and_then(|m| m.get(&col.def.id)).cloned();
        let (sh, rid, cid) = (Rc::clone(shared), row_id.clone(), col.def.id.clone());
        menu = menu.item(ContextMenuItem::divider()).item(ContextMenuItem::new("ctx-note-edit", if existing.is_some() { dl.edit_note.clone() } else { dl.add_note.clone() })
            .icon(&icons::EDIT).on_press_any(TxHandler::from_erased(move |_, tx| open_note_editor(&sh, &rid, &cid, tx))));
        if existing.is_some_and(|n| !n.read_only) {
            let (sh, rid, cid) = (Rc::clone(shared), row_id, col.def.id.clone());
            menu = menu.item(ContextMenuItem::new("ctx-note-remove", dl.note_remove.clone()).icon(&icons::DELETE).danger(true)
                .on_press_any(TxHandler::from_erased(move |sa, tx| { sh.update(|s| s.open_context_menu = None); remove_note_ui(&sh, &rid, &cid, sa, tx); })));
        }
    }
    menu = menu.item(ContextMenuItem::divider()).item(export_sub);
    if let Some(chart_item) = build_chart_context_menu_item(shared, has_sel, dl) { menu = menu.item(chart_item); }
    menu = menu.item(action!("ctx-columns", dl.columns_panel_button.clone(), &icons::APPSTORE, None::<String>, false, |sh, _sa, tx| {
        sh.update(|s| { s.column_panel_open = true; s.panel_tab = GridPanelTab::Columns; }); tx.instant();
    }));
    if let Some(col) = target {
        let cid = col.def.id.clone(); menu = menu.item(ContextMenuItem::divider());
        if col.def.sortable { for item in sort_menu_items(shared, &cid, current_sort, "ctx-sort", dl) { menu = menu.item(item); } menu = menu.item(ContextMenuItem::divider()); }
        menu = menu.item(pin_menu_item(shared, &cid, st.pins.get(&cid).copied().unwrap_or(col.def.fixed), "ctx-pin", dl))
            .item(autofit_column_item(shared, col, "ctx-autofit-col", dl.auto_fit_column.clone()))
            .item(hide_column_item(shared, &cid, "ctx-hide-col", dl.hide_column.clone()));
        if let Some(gi) = group_menu_item(shared, &cid, col.def.title.search_text().unwrap_or(&cid), col.def.enable_row_group, "ctx", dl) { menu = menu.item(gi); }
    }
    menu = menu.item(ContextMenuItem::divider())
        .item(action!("ctx-autofit", dl.auto_fit_all_columns.clone(), &icons::COLUMN_WIDTH, None::<String>, false, |sh, sa, tx| {
            let resized: Vec<_> = sh.columns.iter().filter_map(|c| compute_resolved_auto_fit_width(&sh, c.visual_col).map(|w| (c.def.id.clone(), w))).collect();
            sh.update(|s| { for (cid, w) in &resized { s.column_widths.insert(cid.clone(), *w); } });
            let mut sa = sa;
            if let Some(cb) = &sh.callbacks.on_column_resize { for (cid, w) in &resized { cb(sa.reborrow(), cid, *w, tx); } }
            tx.instant();
        }))
        .item(action!("ctx-reset", dl.reset_column_widths.clone(), &icons::RELOAD, None::<String>, false, |sh, _sa, tx| {
            sh.update(|s| { s.column_widths.clear(); s.hidden_columns.clear(); }); tx.instant();
        }));
    if shared.enable_row_pinning && let Some((dr, _)) = st.context_cell.or(st.active_cell) && let Some(row_id) = shared.display_row_id(dr) {
        let mk_pin = |id: &'static str, label: String, pin: Option<GridRowPin>| {
            let (sh, rid) = (Rc::clone(shared), row_id.clone());
            ContextMenuItem::new(id, label).icon(&icons::PUSHPIN).on_press_any(TxHandler::from_erased(move |sa, tx| {
                sh.update(|s| { match pin { Some(p) => { s.pinned_data_rows.insert(rid.clone(), p); } None => { s.pinned_data_rows.remove(&rid); } } s.cached_projection = None; });
                if let Some(cb) = &sh.callbacks.on_pinned_rows_changed { cb(sa, &rid, pin, tx); }
                tx.instant();
            }))
        };
        menu = menu.item(ContextMenuItem::divider())
            .item(mk_pin("ctx-pin-row-top", dl.pin_row_top.clone(), Some(GridRowPin::Top)))
            .item(mk_pin("ctx-pin-row-bottom", dl.pin_row_bottom.clone(), Some(GridRowPin::Bottom)))
            .item(mk_pin("ctx-unpin-row", dl.unpin_row.clone(), None));
    }
    if has_groups {
        menu = menu.item(ContextMenuItem::divider())
            .item(action!("ctx-expand", dl.expand_all_groups.clone(), &icons::MENU_UNFOLD, None::<String>, false, |sh, _sa, _tx| {
                sh.update(|s| { s.expanded_groups.clear(); s.collapsed_tree.clear(); s.cached_projection = None; });
            }))
            .item(action!("ctx-collapse", dl.collapse_all_groups.clone(), &icons::MENU_FOLD, None::<String>, false, |sh, _sa, _tx| {
                let mut gkeys = Vec::new();
                if let ProjectedBacking::Nodes(nodes) = &sh.display.backing {
                    for n in nodes.iter() {
                        match n {
                            DisplayRowNode::Group(g) => gkeys.push(g.group_key.clone()),
                            DisplayRowNode::Data { orig_idx, has_children: true, .. } => if let Some(rid) = sh.row_key_at(*orig_idx, None) { gkeys.push(rid); },
                            _ => {}
                        }
                    }
                }
                if let Some(parent_fn) = &sh.tree_parent {
                    let mut parents = HashSet::new();
                    for i in 0..sh.rows.len() { if let Some(Some((p, _))) = sh.rows.with_row(i, |item| parent_fn(item, i)) { parents.insert(p); } }
                    for p in parents { if let Some(rid) = sh.row_key_at(p, None) { gkeys.push(rid); } }
                }
                sh.update(|s| { for k in gkeys { s.expanded_groups.insert(k.clone()); s.collapsed_tree.insert(k); } s.cached_projection = None; });
            }));
    }
    if let Some(hook) = &shared.get_context_menu_items {
        let extra = hook(st.context_cell.or(st.active_cell).and_then(|(r, c)| shared.columns.get(c).map(|col| (r, col.def.id.as_str()))));
        if !extra.is_empty() { menu = menu.item(ContextMenuItem::divider()); for item in extra { menu = menu.item(item); } }
    }
    menu
}

pub(crate) fn attach_grid_context_menu<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, frame: El, trigger_key: &str) -> El {
    let Some((_, _, _, x, y)) = state.open_context_menu else { return frame };
    let menu = build_grid_context_menu(cx, shared);
    let frame = menu.clone().trigger_focus_key(trigger_key).attach_silent(cx, frame);
    menu.push_open(cx, None, [x, y], trigger_key);
    frame
}
