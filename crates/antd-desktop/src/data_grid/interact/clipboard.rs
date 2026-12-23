//! TSV clipboard serialization (`Mod+C`) via `DesktopHost` and bottom selection/status footer.

use std::rc::Rc;

use rune::{Cursor, El, Icon, KeyEvent, StateAccess, Tx, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::icons::{APPSTORE, AntIcon, COPY, RELOAD};
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::data_grid::export::data::push_tsv_cell;
use crate::data_grid::interact::batch::{batch_pending_count, commit_batch_store, reset_batch_state};
use crate::data_grid::interact::excel_keys::is_primary_char;
use crate::data_grid::interact::range_selection::serialize_selection_tsv_for;
use crate::data_grid::types::GridStatusBarItem;
use crate::data_grid::view::status_bar::{build_agg_strip, compute_selection_agg, format_row_count};
use crate::data_grid::{GridColumn, GridPalette, GridRows, GridShared, GridStoreState, grid_focus_key, selected_cell_count};
use crate::locale::DataGridLocale;

pub fn is_copy_shortcut(ev: &KeyEvent) -> bool {
    !ev.mods.shift && !ev.mods.alt && is_primary_char(ev, 'c')
}

pub fn serialize_selection_tsv<T: 'static>(
    columns: &[GridColumn<T>], rows: &GridRows<T>, selected_orig_rows: &[usize],
) -> String {
    if selected_orig_rows.is_empty() || columns.is_empty() {
        return String::new();
    }
    let (mut out, mut written, single) = (String::new(), false, columns.len() == 1);
    for &orig_idx in selected_orig_rows {
        rows.with_row(orig_idx, |row| {
            if written { out.push('\n'); }
            written = true;
            for (ci, col) in columns.iter().enumerate() {
                if ci > 0 { out.push('\t'); }
                let text = col.extract_text(row, orig_idx);
                if single && text.is_empty() { out.push_str("\"\""); } else { push_tsv_cell(&mut out, &text); }
            }
        });
    }
    out
}

pub fn copy_selection_to_host(host: &dyn DesktopHost, tsv: &str) -> bool {
    !tsv.is_empty() && host.write_clipboard_text(tsv)
}

pub(in crate::data_grid) fn serialize_grid_selection_tsv<T: 'static>(
    shared: &GridShared<T>, state: &GridStoreState,
) -> String {
    if shared.columns.is_empty() || shared.display.is_empty() {
        return String::new();
    }
    let tsv = serialize_selection_tsv_for(shared, state, false, false);
    if !tsv.is_empty() {
        return tsv;
    }
    if shared.cell_selection
        && let Some((r, c)) = state.active_cell
        && let Some(orig_idx) = shared.display.orig_index(r)
        && let Some(col_res) = shared.columns.get(c)
        && let Some(txt) = shared.rows.with_row(orig_idx, |row| col_res.def.extract_text(row, orig_idx))
    {
        if txt.is_empty() { return "\"\"".to_owned(); }
        let mut out = String::new();
        push_tsv_cell(&mut out, &txt);
        return out;
    }
    String::new()
}

pub(in crate::data_grid) fn emit_copy_and_flash<T: 'static>(
    shared: &Rc<GridShared<T>>, tsv: String, sa: StateAccess<'_>, tx: &mut Tx,
) -> Option<String> {
    if tsv.is_empty() {
        return None;
    }
    let _ = copy_selection_to_host(shared.host.as_ref(), &tsv);
    if let Some(cb) = &shared.callbacks.on_copy {
        cb(sa, &tsv, tx);
    }
    flash_copied_cells(shared, tx);
    Some(tsv)
}

pub(in crate::data_grid) fn perform_copy<T: 'static>(
    shared: &Rc<GridShared<T>>, sa: StateAccess<'_>, tx: &mut Tx,
) -> Option<String> {
    let state = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    emit_copy_and_flash(shared, serialize_grid_selection_tsv(shared, &state), sa, tx)
}

pub(in crate::data_grid) fn flash_copied_cells<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) {
    if shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |_| ()).is_some() {
        shared.update(|st| {
            st.copy_flash.borrow_mut().fire();
        });
        tx.instant();
    }
}

fn footer_icon_button(
    cx: &UiCtx, key: String, icon: &'static Icon, label: String, disabled: bool, on_press: TxHandler,
) -> El {
    let theme = cx.theme();
    let mut btn = row()
        .key(key).role("button").label(label.clone()).size(24.0, 24.0).center().shrink_by(0.0)
        .radius(theme.border_radius_xs)
        .child(AntIcon::new(icon).size(14.0).color(if disabled { theme.color_text_disabled } else { theme.color_text_secondary }).build(cx));
    if disabled {
        btn = btn.disabled(true).cursor(Cursor::NotAllowed);
    } else {
        btn = btn.hover_fill(theme.color_bg_text_hover).press_fill(theme.color_bg_text_active)
            .cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return()
            .focus_ring(3.0, 1.0, theme.primary.border).help(label).on_press(on_press);
    }
    btn
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_grid_footer<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    footer_h: f32, copy_enabled: bool, copy_label_override: Option<&str>,
    reset_label_override: Option<&str>, dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let cell_count = if shared.cell_selection
        && (state.range_count() > 0 || state.cell_range.is_some() || state.row_selection.len() <= 1)
    {
        selected_cell_count(state)
    } else {
        0
    };
    let row_count = shared.selected_display_row_count(state);
    let summary_text = if cell_count > 0 {
        dl.format_selected_cells_count(cell_count)
    } else if row_count > 0 {
        dl.format_selected_rows_count(row_count)
    } else {
        String::new()
    };
    let has_selection = cell_count > 0 || row_count > 0;
    let tab_font = theme.font_tabular(shared.font_size_sm);

    let mut bar = row()
        .key(format!("{}-footer", shared.key)).w_full().h(footer_h).shrink_by(0.0)
        .px(shared.cell_pad_x).gap(theme.padding_xs).items_center().clip_x()
        .fill(palette.footer_bg).border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
    for item in &shared.status_bar {
        match item {
            GridStatusBarItem::TotalRowCount => {
                bar = bar.child(text(format!("{}: {}", dl.status_total_rows, shared.rows.len())).font(tab_font.clone()).color(theme.color_text_secondary));
            }
            GridStatusBarItem::FilteredRowCount => {
                bar = bar.child(text(format!("{}: {}", dl.status_filtered_rows, shared.display.data_row_count())).font(tab_font.clone()).color(theme.color_text_secondary));
            }
            GridStatusBarItem::SelectedRowCount => {
                bar = bar.child(text(format!("{}: {}", dl.status_selected_rows, row_count)).font(tab_font.clone()).color(theme.color_text_secondary));
            }
            GridStatusBarItem::SelectionAggregations => {
                if let Some(agg) = compute_selection_agg(shared, state) {
                    bar = bar.child(build_agg_strip(cx, &shared.key, theme, agg, dl));
                }
            }
            GridStatusBarItem::Custom { id, render } => {
                bar = bar.child(render(&cx.with_scope(&format!("sb-{id}"))));
            }
        }
    }
    if state.batch_editing {
        let pending = batch_pending_count(&state.batch_edits);
        bar = bar.child(
            text(dl.batch_pending_template.replace("{count}", &pending.to_string()))
                .key(format!("{}-batch-count", shared.key)).font(tab_font.clone()).color(theme.warning.base).truncate(),
        );
        let (sh_save, sh_cancel) = (Rc::clone(shared), Rc::clone(shared));
        bar = bar
            .child(
                DesktopActionButton::new(dl.batch_commit.clone()).key(format!("{}-batch-save", shared.key))
                    .size(ComponentSize::Small).disabled(pending == 0)
                    .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                        commit_batch_store(&sh_save.store, &sh_save.scope, &sh_save.key, sh_save.selection_mode, sa, tx);
                        tx.focus(grid_focus_key(&sh_save.key), false);
                    }))
                    .build(cx),
            )
            .child(
                DesktopActionButton::new(dl.batch_cancel.clone()).key(format!("{}-batch-cancel", shared.key))
                    .size(ComponentSize::Small)
                    .on_press_handler(TxHandler::from_erased(move |_, tx| {
                        sh_cancel.update(|st| { let _ = reset_batch_state(st); });
                        tx.focus(grid_focus_key(&sh_cancel.key), false);
                        tx.instant();
                    }))
                    .build(cx),
            );
    }
    let has_summary = !summary_text.is_empty();
    if has_summary {
        bar = bar.child(text(summary_text).key(format!("{}-selection-summary", shared.key)).font(tab_font.clone()).color(theme.color_text_secondary).truncate());
    }
    let has_status_agg = shared.status_bar.iter().any(|it| matches!(it, GridStatusBarItem::SelectionAggregations));
    if !has_status_agg && let Some(agg) = compute_selection_agg(shared, state) {
        if has_summary {
            bar = bar.child(el().key(format!("{}-footer-divider", shared.key)).w(1.0).h(14.0).shrink_by(0.0).fill(palette.border_color));
        }
        bar = bar.child(build_agg_strip(cx, &shared.key, theme, agg, dl));
    }
    let sh_btn = Rc::clone(shared);
    bar = bar
        .child(el().grow(1.0).min_w(0.0))
        .child(
            text(format_row_count(shared.display.data_row_count(), shared.rows.len(), shared.is_infinite, &dl.group_count_suffix))
                .key(format!("{}-status-rows", shared.key)).font(tab_font).color(theme.color_text_tertiary).truncate(),
        )
        .child(footer_icon_button(
            cx, format!("{}-columns-btn", shared.key), &APPSTORE, dl.columns_panel_button.clone(), false,
            TxHandler::from_erased(move |_, tx| {
                sh_btn.update(|st| st.column_panel_open = !st.column_panel_open);
                tx.instant();
            }),
        ));
    if !state.column_widths.is_empty() {
        let sh_reset = Rc::clone(shared);
        bar = bar.child(footer_icon_button(
            cx, format!("{}-reset-widths-btn", shared.key), &RELOAD,
            reset_label_override.unwrap_or(dl.reset_column_widths.as_str()).to_owned(), false,
            TxHandler::from_erased(move |_, tx| {
                sh_reset.update(|st| st.column_widths.clear());
                tx.instant();
            }),
        ));
    }
    if copy_enabled {
        let sh_copy = Rc::clone(shared);
        bar = bar.child(footer_icon_button(
            cx, format!("{}-copy-btn", shared.key), &COPY,
            copy_label_override.unwrap_or(dl.copy_selection.as_str()).to_owned(), !has_selection,
            TxHandler::from_erased(move |sa, tx| { perform_copy(&sh_copy, sa, tx); }),
        ));
    }
    bar
}
