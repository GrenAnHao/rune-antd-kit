//! Empty-state and no-matching-rows panel rendered by `virtual_body`.

use rune::{El, col, text};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::SelectionMode;

use crate::data_grid::{GridPalette, GridShared, GridStoreState};

pub(crate) fn build_empty_view<T: 'static>(
    cx: &UiCtx, shared: &GridShared<T>, palette: &GridPalette, total_cols_w: f32, has_active_filters: bool,
) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<crate::locale::DesktopLocale>().data_grid.clone();
    let label = shared.empty_text.clone().unwrap_or_else(|| {
        if has_active_filters { dl.no_matching_rows.clone() } else { dl.empty_text.clone() }
    });
    let mut inner = col().items_center().justify_center().gap(theme.padding_xs)
        .child(text(label).key(format!("{}-empty-text", shared.key)).font(theme.font_base()).color(theme.color_text_tertiary));
    if has_active_filters {
        let (st, sc, gk) = (shared.store.clone(), shared.scope.clone(), shared.key.clone());
        inner = inner.child(
            crate::action_button::DesktopActionButton::new(dl.clear_filters.clone())
                .key(format!("{}-clear-filters-btn", shared.key))
                .size(antd_tokens::types::ComponentSize::Small)
                .on_press_handler(rune::TxHandler::from_erased(move |_, _| {
                    st.update(&sc, &gk, || GridStoreState::new(SelectionMode::Multiple), |s| {
                        s.filters.clear();
                        s.floating_filters.clear();
                        s.multi_filters.clear();
                        s.advanced_filter.clear();
                        s.quick_filter.clear();
                        s.cached_projection = None;
                    });
                }))
                .build(cx),
        );
    }
    col().key(format!("{}-empty", shared.key)).min_w(total_cols_w).w_full().grow(1.0).min_h(120.0)
        .fill(palette.row_bg).items_center().justify_center().child(inner)
}
