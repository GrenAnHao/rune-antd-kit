//! Filter tool panel tab (AG Grid Enterprise FiltersToolPanel subset): searchable list of
//! filterable columns with set-filter checkboxes, typed floating-filter inputs, per-column clear,
//! and clear-all with `on_filter_change` callbacks.

use std::rc::Rc;

use rune::{El, StateAccess, TextEdit, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::inline_controls::{
    InlineCheckState, InlineCheckboxSpec, build_inline_checkbox,
};
use crate::locale::DataGridLocale;

use super::tool_panel_menu::{
    build_panel_header, build_panel_search_box, build_panel_tabs, ordered_column_ids,
};
use super::{GridShared, GridStoreState};

fn emit_filter_change<T: 'static>(shared: &GridShared<T>, sa: StateAccess<'_>, cid: &str, st: &GridStoreState, tx: &mut Tx) {
    if let Some(cb) = &shared.callbacks.on_filter_change {
        cb(sa, cid, st.filters.get(cid).map_or(&[], Vec::as_slice), tx);
    }
}

pub(crate) fn build_filter_panel<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let search_box = build_panel_search_box(
        cx,
        shared,
        dl,
        state,
        dl.filter_panel_search_placeholder.as_str(),
    );
    let af_draft = TextEdit::new(&state.advanced_filter);
    let af_focus = format!("{}-af-input", shared.key);
    let advanced_box = super::floating_filter::build_state_text_input(
        cx,
        shared,
        &af_draft,
        format!("{}-af-chrome", shared.key),
        af_focus,
        format!("{}-af-clear", shared.key),
        dl.advanced_filter_placeholder.clone(),
        dl.clear_filters.clone(),
        24.0,
        false,
        |s, ev| {
            let mut ed = TextEdit::new(&s.advanced_filter);
            ed.set_return_inserts_newline(false);
            let _ = ed.key(ev, None);
            if ed.text != s.advanced_filter {
                s.advanced_filter = ed.text.clone();
                s.cached_projection = None;
                true
            } else {
                false
            }
        },
        |s| {
            s.advanced_filter.clear();
            s.cached_projection = None;
        },
    );
    let query = state.column_panel_search.trim().to_ascii_lowercase();
    let mut list = col().w_full().gap(6.0);
    let mut shown = 0usize;

    for col_id in ordered_column_ids(shared, state) {
        let Some(def) = shared.all_columns.iter().find(|c| c.id == col_id) else {
            continue;
        };
        if !(def.filterable || !def.filters.is_empty()) {
            continue;
        }
        let title = def.title.search_text().unwrap_or(def.id.as_str()).to_owned();
        if !query.is_empty()
            && !super::row_model::contains_ascii_ci(&title, &query)
            && !super::row_model::contains_ascii_ci(&col_id, &query)
        {
            continue;
        }
        shown += 1;
        let active_set = state.filters.get(&col_id).cloned().unwrap_or_default();
        let float_val = state.floating_filters.get(&col_id).cloned().unwrap_or_default();
        let has_active = !active_set.is_empty()
            || !float_val.trim().is_empty()
            || state.multi_filters.get(&col_id).is_some_and(|g| !g.conditions.is_empty());

        let mut header_row = row()
            .w_full()
            .h(20.0)
            .gap(4.0)
            .center_y()
            .child(
                text(title)
                    .font(theme.font_sm())
                    .color(theme.color_text)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );
        if has_active {
            let sh_clear = Rc::clone(shared);
            let cid_clear = col_id.clone();
            header_row = header_row.child(
                super::types::icon_button(
                    el()
                        .key(format!("{}-fp-clear-{}", shared.key, col_id))
                        .role("button")
                        .label(dl.clear_filters.clone())
                        .help(dl.clear_filters.clone()),
                    theme,
                    18.0,
                )
                .on_press(TxHandler::from_erased(move |sa, tx| {
                        let st = sh_clear.update_clone(|st| {
                            st.filters.remove(&cid_clear);
                            st.floating_filters.remove(&cid_clear);
                            st.multi_filters.remove(&cid_clear);
                            st.cached_projection = None;
                        });
                        emit_filter_change(&sh_clear, sa, &cid_clear, &st, tx);
                        tx.instant();
                    }))
                    .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary)),
            );
        }

        let mut card = col()
            .key(format!("{}-fp-card-{}", shared.key, col_id))
            .w_full()
            .gap(4.0)
            .px(6.0)
            .py(6.0)
            .radius(theme.border_radius_sm)
            .fill(theme.color_fill_quaternary)
            .border(1.0, theme.color_border_secondary)
            .child(header_row);

        if !def.filters.is_empty() {
            let mut opts = col().w_full().gap(2.0);
            for opt in &def.filters {
                let checked = active_set.iter().any(|v| v == &opt.value);
                let sh = Rc::clone(shared);
                let cid = col_id.clone();
                let val = opt.value.clone();
                let cb = build_inline_checkbox(
                    cx,
                    InlineCheckboxSpec {
                        key: format!("{}-fp-chk-{}-{}", shared.key, col_id, opt.value),
                        label: opt.text.clone(),
                        state: if checked {
                            InlineCheckState::Checked
                        } else {
                            InlineCheckState::Unchecked
                        },
                        disabled: false,
                        dense: true,
                        on_press: Some(TxHandler::from_erased(move |sa, tx| {
                            let st = sh.update_clone(|st| {
                                super::state::toggle_filter_value(st, &cid, &val);
                            });
                            emit_filter_change(&sh, sa, &cid, &st, tx);
                            tx.instant();
                        })),
                    },
                );
                opts = opts.child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .center_y()
                        .child(cb)
                        .child(
                            text(opt.text.clone())
                                .font(theme.font_sm())
                                .color(theme.color_text)
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                );
            }
            card = card.child(opts);
        }

        let draft = TextEdit::new(&float_val);
        let input = super::floating_filter::build_floating_filter_input(
            cx,
            shared,
            &col_id,
            &draft,
            dl,
            "fp-input",
            "fp-input",
            22.0,
            true,
        );
        card = card.child(input);
        list = list.child(card);
    }

    if shown == 0 {
        list = list.child(
            text(dl.filter_panel_empty.clone())
                .key(format!("{}-fp-empty", shared.key))
                .font(theme.font_sm())
                .color(theme.color_text_tertiary)
                .px(4.0)
                .py(6.0),
        );
    }

    let has_any = !state.filters.values().all(|v| v.is_empty())
        || !state.floating_filters.values().all(|v| v.trim().is_empty())
        || state.multi_filters.values().any(|g| !g.conditions.is_empty())
        || !state.advanced_filter.trim().is_empty();
    let clear_all = {
        let sh = Rc::clone(shared);
        DesktopActionButton::new(dl.clear_filters.clone())
            .key(format!("{}-fp-clear-all-btn", shared.key))
            .size(ComponentSize::Small)
            .disabled(!has_any)
            .on_press_handler(TxHandler::from_erased(move |mut sa, tx| {
                let changed: Vec<String> = sh
                    .store
                    .get::<GridStoreState>(&sh.scope, &sh.key)
                    .map(|st| {
                        let mut ids: Vec<String> = Vec::new();
                        for (cid, vals) in &st.filters {
                            if !vals.is_empty() && !ids.contains(cid) {
                                ids.push(cid.clone());
                            }
                        }
                        for (cid, val) in &st.floating_filters {
                            if !val.trim().is_empty() && !ids.contains(cid) {
                                ids.push(cid.clone());
                            }
                        }
                        for (cid, group) in &st.multi_filters {
                            if !group.conditions.is_empty() && !ids.contains(cid) {
                                ids.push(cid.clone());
                            }
                        }
                        ids
                    })
                    .unwrap_or_default();
                let st = sh.update_clone(|st| {
                    st.filters.clear();
                    st.floating_filters.clear();
                    st.multi_filters.clear();
                    st.advanced_filter.clear();
                    st.cached_projection = None;
                });
                for cid in &changed {
                    emit_filter_change(&sh, sa.reborrow(), cid, &st, tx);
                }
                tx.instant();
            }))
            .build(cx)
    };

    col()
        .key(format!("{}-column-panel", shared.key))
        .w(206.0)
        .h_full()
        .shrink_by(0.0)
        .px(8.0)
        .py(8.0)
        .gap(6.0)
        .fill(theme.color_bg_container)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary)
        .child(build_panel_header(cx, shared, dl.panel_tab_filters.clone()))
        .child(build_panel_tabs(cx, shared, state, dl))
        .child(search_box)
        .child(advanced_box)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .gap(6.0)
                .child(list),
        )
        .child(clear_all)
}
