//! Floating filter row rendered directly beneath the leaf header row via `build_row_bands`.

use std::rc::Rc;

use rune::{El, Key, KeyEvent, KeyHandler, TextEdit, TxHandler, el, row};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, FILTER};

use crate::data_grid::types::icon_button;
use crate::data_grid::view::cell_render::{BandLayout, build_row_bands};
use crate::data_grid::view::virtual_body::GridScrollSyncHandles;
use crate::data_grid::{DataGridPart, GridPalette, GridShared, GridStoreState, ResolvedColumn};
use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DataGridLocale;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_state_text_input<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, draft: &TextEdit, chrome_key: String,
    input_key: String, clear_key: String, placeholder: String, clear_label: String,
    height: f32, show_icon: bool,
    on_edit: impl Fn(&mut GridStoreState, &KeyEvent) -> bool + 'static,
    on_clear: impl Fn(&mut GridStoreState) + 'static,
) -> El {
    let (sh_key, sh_clear, focus_key) = (Rc::clone(shared), Rc::clone(shared), input_key.clone());
    build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key, input_key, clear_key, draft, placeholder, clear_label, height, show_icon,
            on_key: KeyHandler::any(move |ev, tx| {
                if matches!(ev.key, Key::Escape | Key::Tab) { return false; }
                let mut handled = false;
                sh_key.update(|st| handled = on_edit(st, &ev));
                if handled { tx.instant(); }
                handled
            }),
            on_clear: TxHandler::from_erased(move |_, tx| {
                sh_clear.update(|st| on_clear(st));
                tx.focus(focus_key.clone(), false);
                tx.instant();
            }),
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_floating_filter_input<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, col_id: &str, draft: &TextEdit, dl: &DataGridLocale,
    prefix: &str, input_prefix: &str, height: f32, show_icon: bool,
) -> El {
    let (cid_k, cid_c) = (col_id.to_owned(), col_id.to_owned());
    build_state_text_input(
        cx, shared, draft,
        format!("{}-{prefix}-chrome-{col_id}", shared.key),
        format!("{}-{input_prefix}-{col_id}", shared.key),
        format!("{}-{prefix}-clear-{col_id}", shared.key),
        dl.floating_filter_placeholder.clone(), dl.clear_filters.clone(), height, show_icon,
        move |s, ev| {
            let prev = s.floating_filters.get(&cid_k).cloned().unwrap_or_default();
            let mut ed = TextEdit::new(&prev);
            ed.set_return_inserts_newline(false);
            let out = ed.key(ev, None);
            if ed.text != prev {
                if ed.text.trim().is_empty() { s.floating_filters.remove(&cid_k); }
                else { s.floating_filters.insert(cid_k.clone(), ed.text.clone()); }
                s.cached_projection = None;
                true
            } else {
                out.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete)
            }
        },
        move |s| { s.floating_filters.remove(&cid_c); s.cached_projection = None; },
    )
}

#[allow(clippy::too_many_arguments)]
pub(in crate::data_grid) fn build_floating_filter_row<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    dl: &DataGridLocale, float_h: f32, sys_w: f32, sync: &GridScrollSyncHandles, center_w: f32,
) -> El {
    let fill_cells = |cols: &[ResolvedColumn<T>], mut grp: El| {
        for c in cols { grp = grp.child(build_floating_filter_cell(cx, shared, state, c, palette, dl, float_h)); }
        grp
    };
    let left_sys = if sys_w > 0.0 {
        vec![row().key(format!("{}-float-sys", shared.key)).w(sys_w).h(float_h).shrink_by(0.0).fill(palette.header_bg)]
    } else {
        Vec::new()
    };
    let row_el = row().key(format!("{}-float-filter-row", shared.key)).w_full().h(float_h).shrink_by(0.0)
        .fill(palette.header_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);
    let built = build_row_bands(
        row_el, shared, palette, float_h, Some(palette.header_bg),
        BandLayout::PinnedStrip { sync, center_w, clip_key: &format!("{}-float-center-clip", shared.key) },
        Some(format!("{}-float-left", shared.key)),
        Some(format!("{}-float-center", shared.key)),
        Some(format!("{}-float-right", shared.key)),
        left_sys,
        fill_cells, fill_cells, fill_cells,
        |_, _, grp| grp,
    );
    shared.parts.apply_part(DataGridPart::FloatingFilter, built, cx.theme())
}

fn build_floating_filter_cell<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, col_res: &ResolvedColumn<T>,
    palette: &GridPalette, dl: &DataGridLocale, float_h: f32,
) -> El {
    let col_id = col_res.def.id.clone();
    let draft = TextEdit::new(state.floating_filters.get(&col_id).map_or("", String::as_str));
    let input = build_floating_filter_input(cx, shared, &col_id, &draft, dl, "ff", "ff-input", (float_h - 6.0).max(20.0), false);
    let mut cell = row().key(format!("{}-ff-cell-{}", shared.key, col_id)).w(col_res.width).h(float_h)
        .shrink_by(0.0).px(3.0).center_y().child(row().grow(1.0).min_w(0.0).h(float_h).shrink_by(0.0).child(input));
    if col_res.def.filterable || !col_res.def.filters.is_empty() {
        let active = state.floating_filters.get(&col_id).is_some_and(|v| !v.trim().is_empty())
            || state.filters.get(&col_id).is_some_and(|v| !v.is_empty())
            || state.multi_filters.get(&col_id).is_some_and(|g| !g.conditions.is_empty());
        let (sh, cid) = (Rc::clone(shared), col_id.clone());
        let mut trigger = icon_button(el().key(format!("{}-ff-menu-{col_id}", shared.key)).role("button").label(dl.filter_title.clone()), cx.theme(), 18.0)
            .shrink_by(0.0)
            .on_press(TxHandler::from_erased(move |_, _| {
                sh.update(|st| {
                    st.open_column_menu = if st.open_column_menu.as_deref() == Some(cid.as_str()) { None } else { Some(cid.clone()) };
                });
            }));
        if state.open_context_menu.is_none() && state.open_column_menu.is_none() {
            trigger = trigger.help(dl.filter_title.clone());
        }
        cell = cell.child(trigger.child(AntIcon::new(&FILTER).size(11.0).color(if active { cx.theme().primary.base } else { cx.theme().color_text_tertiary }).build(cx)));
    }
    if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
    cell
}
