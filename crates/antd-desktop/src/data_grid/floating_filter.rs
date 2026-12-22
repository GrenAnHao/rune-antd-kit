//! Floating filter row rendered directly beneath the leaf header row.

use std::rc::Rc;

use rune::{El, Key, KeyHandler, TextEdit, TxHandler, el, row};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, FILTER};

use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DataGridLocale;

use super::header::system_col_width;
use super::virtual_body::{GridScrollSyncHandles, wrap_center_strip};
use super::{
    DataGridPart, GridPalette, GridShared, GridStoreState, ResolvedColumn, };

/// Shared inline search input for single-field grid filters (floating filter, advanced filter,
/// toolbar quick filter): handles Escape/Tab passthrough, text edits, clear, and focus restore.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_state_text_input<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    draft: &TextEdit,
    chrome_key: String,
    input_key: String,
    clear_key: String,
    placeholder: String,
    clear_label: String,
    height: f32,
    show_icon: bool,
    on_edit: impl Fn(&mut GridStoreState, &rune::KeyEvent) -> bool + 'static,
    on_clear: impl Fn(&mut GridStoreState) + 'static,
) -> El {
    let sh_key = Rc::clone(shared);
    let sh_clear = Rc::clone(shared);
    let focus_key = input_key.clone();
    build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key,
            input_key,
            clear_key,
            draft,
            placeholder,
            clear_label,
            height,
            show_icon,
            on_key: KeyHandler::any(move |ev, tx| {
                if matches!(ev.key, Key::Escape | Key::Tab) {
                    return false;
                }
                let mut handled = false;
                sh_key.update(|st| {
                    handled = on_edit(st, &ev);
                });
                if handled {
                    tx.instant();
                }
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

/// Inline floating-filter input bound to `state.floating_filters[col_id]` (shared by the
/// header-row floating filter and the Filter Tool Panel inputs).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_floating_filter_input<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    col_id: &str,
    draft: &TextEdit,
    dl: &DataGridLocale,
    prefix: &str,
    input_prefix: &str,
    height: f32,
    show_icon: bool,
) -> El {
    let cid_k = col_id.to_owned();
    let cid_c = col_id.to_owned();
    build_state_text_input(
        cx,
        shared,
        draft,
        format!("{}-{}-chrome-{}", shared.key, prefix, col_id),
        format!("{}-{}-{}", shared.key, input_prefix, col_id),
        format!("{}-{}-clear-{}", shared.key, prefix, col_id),
        dl.floating_filter_placeholder.clone(),
        dl.clear_filters.clone(),
        height,
        show_icon,
        move |s, ev| {
            let prev = s.floating_filters.get(&cid_k).cloned().unwrap_or_default();
            let mut ed = TextEdit::new(&prev);
            ed.set_return_inserts_newline(false);
            let out = ed.key(ev, None);
            if ed.text != prev {
                if ed.text.trim().is_empty() {
                    s.floating_filters.remove(&cid_k);
                } else {
                    s.floating_filters.insert(cid_k.clone(), ed.text.clone());
                }
                s.cached_projection = None;
                true
            } else {
                out.copy.is_some()
                    || matches!(
                        ev.key,
                        Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete
                    )
            }
        },
        move |s| {
            s.floating_filters.remove(&cid_c);
            s.cached_projection = None;
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_floating_filter_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
    float_h: f32,
    sys_w: f32,
    sync: &GridScrollSyncHandles,
    center_w: f32,
) -> El {
    let mut row_el = row()
        .key(format!("{}-float-filter-row", shared.key))
        .w_full()
        .h(float_h)
        .shrink_by(0.0)
        .fill(palette.header_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color);

    if sys_w > 0.0 {
        let sys = row()
            .key(format!("{}-float-sys", shared.key))
            .w(sys_w)
            .h(float_h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        row_el = row_el.child(sys);
    }

    let left_cols = shared.left_columns();
    if !left_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-float-left", shared.key))
            .h(float_h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        for c in left_cols {
            grp = grp.child(build_floating_filter_cell(cx, shared, state, c, palette, dl, float_h));
        }
        row_el = row_el.child(grp);
    }

    let center_cols = shared.visible_center_columns();
    let mut center_grp = row().key(format!("{}-float-center", shared.key)).h(float_h).shrink_by(0.0);
    if !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty()) {
        if shared.virtual_columns {
            center_grp = center_grp.child(el().w(shared.center_lead_w).h(float_h).shrink_by(0.0));
        }
        for c in center_cols {
            center_grp = center_grp.child(build_floating_filter_cell(cx, shared, state, c, palette, dl, float_h));
        }
        if shared.virtual_columns {
            center_grp = center_grp.child(el().w(shared.center_trail_w).h(float_h).shrink_by(0.0));
        }
    }
    row_el = row_el.child(wrap_center_strip(
        shared.allow_h,
        sync,
        center_w,
        float_h,
        center_grp,
        format!("{}-float-center-clip", shared.key),
    ));

    let right_cols = shared.right_columns();
    if !right_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-float-right", shared.key))
            .h(float_h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
        for c in right_cols {
            grp = grp.child(build_floating_filter_cell(cx, shared, state, c, palette, dl, float_h));
        }
        row_el = row_el.child(grp);
    }
    let _ = system_col_width(false, false, false);
    shared.parts.apply_part(DataGridPart::FloatingFilter, row_el, cx.theme())
}

fn build_floating_filter_cell<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    col_res: &ResolvedColumn<T>,
    palette: &GridPalette,
    dl: &DataGridLocale,
    float_h: f32,
) -> El {
    let col_id = col_res.def.id.clone();
    let raw = state.floating_filters.get(&col_id).cloned().unwrap_or_default();
    let draft = TextEdit::new(&raw);
    let input = build_floating_filter_input(
        cx,
        shared,
        &col_id,
        &draft,
        dl,
        "ff",
        "ff-input",
        (float_h - 6.0).max(20.0),
        false,
    );
    let mut cell = row()
        .key(format!("{}-ff-cell-{}", shared.key, col_res.def.id))
        .w(col_res.width)
        .h(float_h)
        .shrink_by(0.0)
        .px(3.0)
        .center_y()
        .child(row().grow(1.0).min_w(0.0).h(float_h).shrink_by(0.0).child(input));
    // The column filter menu trigger lives in the floating-filter cell (AG Grid layout); the
    // active-filter state tints the funnel so it stays discoverable without a header icon.
    if col_res.def.filterable || !col_res.def.filters.is_empty() {
        let active = state.floating_filters.get(&col_id).is_some_and(|v| !v.trim().is_empty())
            || state.filters.get(&col_id).is_some_and(|v| !v.is_empty());
        let sh = Rc::clone(shared);
        let cid = col_id.clone();
        let mut trigger = super::types::icon_button(
            el()
                .key(format!("{}-ff-menu-{}", shared.key, col_res.def.id))
                .role("button")
                .label(dl.filter_title.clone()),
            cx.theme(),
            18.0,
        )
        .shrink_by(0.0)
        .on_press(TxHandler::from_erased(move |_, _| {
            sh.update(|st| {
                st.open_column_menu = if st.open_column_menu.as_deref() == Some(cid.as_str()) {
                    None
                } else {
                    Some(cid.clone())
                };
            });
        }));
        if state.open_context_menu.is_none() && state.open_column_menu.is_none() {
            trigger = trigger.help(dl.filter_title.clone());
        }
        cell = cell.child(
            trigger.child(AntIcon::new(&FILTER).size(11.0)
                .color(if active { cx.theme().primary.base } else { cx.theme().color_text_tertiary })
                .build(cx)),
        );
    }
    if shared.cell_borders {
        cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
    }
    cell
}
