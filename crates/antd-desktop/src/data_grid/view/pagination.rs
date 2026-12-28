//! Pagination bar UI, slice math, and programmatic paging APIs.

use std::rc::Rc;

use rune::{Cursor, El, StateAccess, Tx, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;
use antd_tokens::theme::AntTheme;

use crate::data_grid::state::update_grid_state;
use crate::data_grid::view::status_bar::format_grouped_int;
use crate::data_grid::{GridPalette, GridShared, GridStoreState, grid_viewport_key};
use crate::locale::DataGridLocale;

pub(crate) const DEFAULT_PAGE_SIZE: usize = 100;
pub(crate) const DEFAULT_PAGE_SIZE_SELECTOR: [usize; 3] = [20, 50, 100];
pub type GridPaginationChangeFn = Rc<dyn Fn(StateAccess<'_>, usize, usize, &mut Tx)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageSlice {
    pub page: usize, pub total_pages: usize, pub page_size: usize, pub start: usize, pub end: usize, pub total_nodes: usize,
}

impl PageSlice {
    pub(crate) fn compute(total_nodes: usize, requested_page: usize, page_size: usize) -> Self {
        let size = page_size.max(1);
        let total_pages = total_nodes.div_ceil(size).max(1);
        let page = requested_page.min(total_pages - 1);
        let start = (page * size).min(total_nodes);
        Self { page, total_pages, page_size: size, start, end: (start + size).min(total_nodes), total_nodes }
    }
}

pub fn pagination_current_page(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.pagination_page).unwrap_or(0)
}
pub fn pagination_total_pages(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.pagination_total_pages.max(1)).unwrap_or(1)
}
pub fn pagination_page_size(cx: &UiCtx, grid_key: &str) -> usize {
    cx.store().read_with::<GridStoreState, _>(cx.scope(), grid_key, |st| st.pagination_page_size.unwrap_or(DEFAULT_PAGE_SIZE).max(1)).unwrap_or(DEFAULT_PAGE_SIZE)
}

pub fn pagination_go_to_page(cx: &UiCtx, grid_key: &str, page: usize, tx: &mut Tx) -> usize {
    let mut target = 0;
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        target = page.min(st.pagination_total_pages.max(1) - 1);
        reset_for_page_change(st, target);
    });
    tx.scroll_to_instant_f64(grid_viewport_key(grid_key), 0.0, 0.0);
    tx.instant();
    target
}
pub fn pagination_go_to_next_page(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> usize {
    pagination_go_to_page(cx, grid_key, pagination_current_page(cx, grid_key).saturating_add(1), tx)
}
pub fn pagination_go_to_previous_page(cx: &UiCtx, grid_key: &str, tx: &mut Tx) -> usize {
    pagination_go_to_page(cx, grid_key, pagination_current_page(cx, grid_key).saturating_sub(1), tx)
}
pub fn pagination_set_page_size(cx: &UiCtx, grid_key: &str, size: usize, tx: &mut Tx) {
    let next = size.max(1);
    update_grid_state(cx.store(), cx.scope(), grid_key, SelectionMode::Multiple, |st| {
        st.pagination_page_size = Some(next);
        st.pagination_total_pages = st.pagination_total_rows.div_ceil(next).max(1);
        reset_for_page_change(st, 0);
    });
    tx.scroll_to_instant_f64(grid_viewport_key(grid_key), 0.0, 0.0);
    tx.instant();
}

fn reset_for_page_change(st: &mut GridStoreState, page: usize) {
    st.pagination_page = page;
    st.editing = None; st.row_editing = None; st.col_window.pinned_col = None;
    st.clear_cell_ranges(); st.active_cell = None; st.range_drag = Default::default();
    st.open_context_menu = None; st.open_column_menu = None; st.active_formula_refs.clear();
    st.selected_count_cache = None; st.selected_rows_cache = None; st.agg_cache = None;
    st.invalidate_find();
}

fn navigate_shared<T: 'static>(shared: &GridShared<T>, target_page: usize, new_size: Option<usize>, sa: StateAccess<'_>, tx: &mut Tx) {
    let (mut page, mut size) = (0, shared.pagination_page_size.max(1));
    shared.update(|st| {
        if let Some(s) = new_size {
            size = s.max(1);
            st.pagination_page_size = Some(size);
            st.pagination_total_pages = shared.pagination_total_nodes.div_ceil(size).max(1);
        }
        page = target_page.min(st.pagination_total_pages.max(1) - 1);
        reset_for_page_change(st, page);
    });
    tx.scroll_to_instant_f64(grid_viewport_key(&shared.key), 0.0, 0.0);
    tx.instant();
    if let Some(cb) = &shared.callbacks.on_pagination_change { cb(sa, page, size, tx); }
}

fn page_nav_btn(theme: &AntTheme, key: String, glyph: &'static str, label: String, disabled: bool, on_press: TxHandler) -> El {
    let btn = row().key(key).role("button").label(label.clone()).size(24.0, 22.0).center().shrink_by(0.0).radius(theme.border_radius_xs)
        .child(text(glyph).font(theme.font_tabular(theme.font_size_sm)).color(if disabled { theme.color_text_disabled } else { theme.color_text_secondary }));
    if disabled { btn.disabled(true).cursor(Cursor::NotAllowed) }
    else { btn.hover_fill(theme.color_bg_text_hover).press_fill(theme.color_bg_text_active).cursor(Cursor::Pointer).focusable(true).keyboard_focus_only().press_on_return().help(label).on_press(on_press) }
}

pub(in crate::data_grid) fn build_pagination_bar<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let (page, total_pages, page_size, total_nodes) =
        (shared.pagination_current_page, shared.pagination_total_pages.max(1), shared.pagination_page_size.max(1), shared.pagination_total_nodes);
    let from = if total_nodes == 0 { 0 } else { shared.pagination_page_offset + 1 };
    let to = (shared.pagination_page_offset + shared.display.len()).min(total_nodes);
    let mut bar = row().key(format!("{}-pagination", shared.key)).role("navigation").label(dl.pagination_label.clone())
        .w_full().h((theme.control_height_sm + 8.0).max(28.0)).shrink_by(0.0).px(shared.cell_pad_x)
        .gap(theme.padding_xs).items_center().clip_x().fill(palette.footer_bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
    if !shared.pagination_page_size_selector.is_empty() {
        bar = bar.child(text(dl.pagination_page_size.clone()).font(theme.font_sm()).color(theme.color_text_tertiary).shrink_by(0.0));
        for &opt in &shared.pagination_page_size_selector {
            let (active, sh) = (opt == page_size, Rc::clone(shared));
            let pill = row().key(format!("{}-page-size-{opt}", shared.key)).role("button").label(format!("{opt}")).a11y_selected(active)
                .h(20.0).px(6.0).center().shrink_by(0.0).radius(theme.border_radius_xs).cursor(Cursor::Pointer)
                .focusable(true).keyboard_focus_only().press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| navigate_shared(&sh, 0, Some(opt), sa, tx)));
            bar = bar.child(if active {
                pill.fill(theme.primary.bg).border(1.0, theme.primary.border).child(text(format!("{opt}")).font(theme.font_tabular(theme.font_size_sm)).color(theme.primary.text))
            } else {
                pill.hover_fill(theme.color_bg_text_hover).child(text(format!("{opt}")).font(theme.font_tabular(theme.font_size_sm)).color(theme.color_text_secondary))
            });
        }
    }
    let (at_first, at_last) = (page == 0, page + 1 >= total_pages);
    let (sh_f, sh_p, sh_n, sh_l) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared), Rc::clone(shared));
    bar.child(el().grow(1.0).min_w(0.0))
        .child(text(dl.pagination_rows_template.replace("{from}", &format_grouped_int(from)).replace("{to}", &format_grouped_int(to)).replace("{total}", &format_grouped_int(total_nodes)))
            .key(format!("{}-page-rows", shared.key)).font(theme.font_tabular(shared.font_size_sm)).color(theme.color_text_secondary).truncate())
        .child(el().w(1.0).h(14.0).shrink_by(0.0).fill(palette.border_color))
        .child(page_nav_btn(theme, format!("{}-page-first", shared.key), "|<", dl.pagination_first.clone(), at_first, TxHandler::from_erased(move |sa, tx| navigate_shared(&sh_f, 0, None, sa, tx))))
        .child(page_nav_btn(theme, format!("{}-page-prev", shared.key), "<", dl.pagination_prev.clone(), at_first, TxHandler::from_erased(move |sa, tx| navigate_shared(&sh_p, page.saturating_sub(1), None, sa, tx))))
        .child(text(dl.pagination_page_template.replace("{page}", &format_grouped_int(page + 1)).replace("{total}", &format_grouped_int(total_pages)))
            .key(format!("{}-page-summary", shared.key)).font(theme.font_tabular(shared.font_size_sm)).color(theme.color_text).shrink_by(0.0))
        .child(page_nav_btn(theme, format!("{}-page-next", shared.key), ">", dl.pagination_next.clone(), at_last, TxHandler::from_erased(move |sa, tx| navigate_shared(&sh_n, page.saturating_add(1), None, sa, tx))))
        .child(page_nav_btn(theme, format!("{}-page-last", shared.key), ">|", dl.pagination_last.clone(), at_last, TxHandler::from_erased(move |sa, tx| navigate_shared(&sh_l, total_pages.saturating_sub(1), None, sa, tx))))
}
