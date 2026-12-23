//! Filter tool panel tab (AG Grid Enterprise FiltersToolPanel subset): searchable list of
//! filterable columns with set-filter checkboxes, typed floating-filter inputs, per-column clear,
//! and clear-all with `on_filter_change` callbacks.

use std::collections::{BTreeSet, HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{El, StateAccess, TextEdit, Tx, TxHandler, col, row, text};

use antd_primitives::context::UiCtx;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::data_grid::model::column::{GridColumn, GridFilterOption};
use crate::data_grid::model::row_model::{GridFilterCondition, contains_ascii_ci};
use crate::data_grid::model::value::GridFilterType;
use crate::data_grid::query::floating_filter::{build_floating_filter_input, build_state_text_input};
use crate::data_grid::view::tool_panel_menu::{
    build_panel_header, build_panel_search_box, build_panel_tabs, ordered_column_ids,
};
use crate::data_grid::{GridShared, GridStoreState};
use crate::inline_controls::{InlineCheckState, InlineCheckboxSpec, build_inline_checkbox};
use crate::locale::DataGridLocale;

fn emit_filter_change<T: 'static>(shared: &GridShared<T>, sa: StateAccess<'_>, cid: &str, st: &GridStoreState, tx: &mut Tx) {
    if let Some(cb) = &shared.callbacks.on_filter_change {
        cb(sa, cid, st.filters.get(cid).map_or(&[], Vec::as_slice), tx);
    }
}

fn collect_cascading_set_options<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    target_col: &GridColumn<T>,
) -> Vec<GridFilterOption> {
    if !target_col.filters.is_empty() {
        return target_col.filters.clone();
    }
    if target_col.effective_filter_type() != GridFilterType::Set || shared.is_infinite || shared.rows.len() > 20_000 {
        return Vec::new();
    }
    let other_hash = {
        let mut h = DefaultHasher::new();
        let mut sk: Vec<_> = state.filters.iter().filter(|(id, v)| *id != &target_col.id && !v.is_empty()).collect();
        sk.sort_by_key(|(id, _)| *id);
        sk.hash(&mut h);
        let mut fk: Vec<_> = state.floating_filters.iter().filter(|(id, v)| *id != &target_col.id && !v.trim().is_empty()).collect();
        fk.sort_by_key(|(id, _)| *id);
        fk.hash(&mut h);
        h.finish()
    };
    let cache_key = (target_col.id.clone(), other_hash, shared.data_identity_hash);
    if let Some(rc) = &state.set_filter_options_cache
        && let Some(hit) = rc.borrow().get(&cache_key)
    {
        return hit.as_ref().clone();
    }
    let other_sets: Vec<_> = shared.all_columns.iter().filter(|c| c.id != target_col.id)
        .filter_map(|c| state.filters.get(&c.id).filter(|v| !v.is_empty()).map(|vals| (c, vals)))
        .collect();
    let other_floats: Vec<_> = shared.all_columns.iter().filter(|c| c.id != target_col.id)
        .filter_map(|c| {
            let cond = GridFilterCondition::parse_floating_for_type(state.floating_filters.get(&c.id)?, c.effective_filter_type());
            (!cond.is_empty()).then_some((c, cond))
        })
        .collect();
    let mut keys = BTreeSet::new();
    for i in 0..shared.rows.len() {
        if keys.len() >= 256 { break; }
        let _ = shared.rows.with_row(i, |item| {
            for (c, sel) in &other_sets {
                let ok = if let Some(pred) = &c.on_filter { sel.iter().any(|v| pred(item, v)) } else {
                    let k = c.extract_key(item, i);
                    sel.iter().any(|v| v == &k)
                };
                if !ok { return; }
            }
            for (c, cond) in &other_floats {
                let (raw, txt) = (c.extract_raw_value(item, i), c.extract_display_text(item, i));
                let num = c.extract_numeric_with_text(item, i, &txt);
                if !cond.matches_with_policy(&raw, &txt, num, c.include_blanks_in_filter) { return; }
            }
            keys.insert(target_col.extract_key(item, i));
        });
    }
    let out: Vec<GridFilterOption> = keys.into_iter().map(|k| {
        let label = if k.is_empty() { "(Blank)".to_owned() } else { k.clone() };
        GridFilterOption::new(label, k)
    }).collect();
    let rc_out = Rc::new(out.clone());
    if let Some(rc) = &state.set_filter_options_cache {
        let mut map = rc.borrow_mut();
        if map.len() > 64 { map.clear(); }
        map.insert(cache_key, rc_out);
    } else {
        let mut map = HashMap::new();
        map.insert(cache_key, rc_out);
        let rc = Rc::new(std::cell::RefCell::new(map));
        shared.update_silent(|st| st.set_filter_options_cache = Some(rc));
    }
    out
}

fn check_row(cx: &UiCtx, key: String, label: String, state: InlineCheckState, secondary: bool, on_press: TxHandler) -> El {
    let theme = cx.theme();
    row().w_full().gap(4.0).center_y()
        .child(build_inline_checkbox(cx, InlineCheckboxSpec {
            key, label: label.clone(), state, disabled: false, dense: true, on_press: Some(on_press),
        }))
        .child(text(label).font(theme.font_sm()).color(if secondary { theme.color_text_secondary } else { theme.color_text }).truncate().grow(1.0).min_w(0.0))
}

pub(crate) fn build_filter_panel<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let search_box = build_panel_search_box(cx, shared, dl, state, dl.filter_panel_search_placeholder.as_str());
    let af_draft = TextEdit::new(&state.advanced_filter);
    let advanced_box = build_state_text_input(
        cx, shared, &af_draft,
        format!("{}-af-chrome", shared.key), format!("{}-af-input", shared.key), format!("{}-af-clear", shared.key),
        dl.advanced_filter_placeholder.clone(), dl.clear_filters.clone(), 24.0, false,
        |s, ev| {
            let mut ed = TextEdit::new(&s.advanced_filter);
            ed.set_return_inserts_newline(false);
            let _ = ed.key(ev, None);
            if ed.text != s.advanced_filter { s.advanced_filter = ed.text.clone(); s.cached_projection = None; true } else { false }
        },
        |s| { s.advanced_filter.clear(); s.cached_projection = None; },
    );
    let sh_tog = Rc::clone(shared);
    let builder_toggle = DesktopActionButton::new(if state.filter_builder_open { "Builder ▾" } else { "Builder ▸" })
        .key(format!("{}-fb-toggle", shared.key))
        .size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            sh_tog.update(|st| st.filter_builder_open = !st.filter_builder_open);
            tx.instant();
        }))
        .build(cx);
    let visual_builder = state.filter_builder_open
        .then(|| crate::data_grid::query::filter_builder::build_visual_filter_builder(cx, shared, state, dl));
    let query = state.column_panel_search.trim().to_ascii_lowercase();
    let (mut list, mut shown) = (col().w_full().gap(6.0), 0usize);

    for col_id in ordered_column_ids(shared, state) {
        let Some(def) = shared.all_columns.iter().find(|c| c.id == col_id) else { continue };
        if !(def.filterable || !def.filters.is_empty()) { continue; }
        let title = def.title.search_text().unwrap_or(def.id.as_str()).to_owned();
        if !query.is_empty() && !contains_ascii_ci(&title, &query) && !contains_ascii_ci(&col_id, &query) { continue; }
        shown += 1;
        let active_set = state.filters.get(&col_id).cloned().unwrap_or_default();
        let float_val = state.floating_filters.get(&col_id).cloned().unwrap_or_default();
        let has_active = !active_set.is_empty()
            || !float_val.trim().is_empty()
            || state.multi_filters.get(&col_id).is_some_and(|g| !g.conditions.is_empty());

        let mut header_row = row().w_full().h(20.0).gap(4.0).center_y()
            .child(text(title).font(theme.font_sm()).color(theme.color_text).truncate().grow(1.0).min_w(0.0));
        if has_active {
            let (sh_c, cid_c) = (Rc::clone(shared), col_id.clone());
            header_row = header_row.child(
                crate::data_grid::types::icon_button(
                    rune::el().key(format!("{}-fp-clear-{}", shared.key, col_id)).role("button").label(dl.clear_filters.clone()).help(dl.clear_filters.clone()),
                    theme, 18.0,
                )
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let st = sh_c.update_clone(|st| {
                        st.filters.remove(&cid_c);
                        st.floating_filters.remove(&cid_c);
                        st.multi_filters.remove(&cid_c);
                        st.cached_projection = None;
                    });
                    emit_filter_change(&sh_c, sa, &cid_c, &st, tx);
                    tx.instant();
                }))
                .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary)),
            );
        }

        let mut card = col().key(format!("{}-fp-card-{}", shared.key, col_id)).w_full().gap(4.0).px(6.0).py(6.0)
            .radius(theme.border_radius_sm).fill(theme.color_fill_quaternary)
            .border(1.0, theme.color_border_secondary).child(header_row);

        let set_opts = collect_cascading_set_options(shared, state, def);
        if !set_opts.is_empty() {
            let set_query = state.set_filter_search.get(&col_id).cloned().unwrap_or_default();
            let set_q_lower = set_query.trim().to_ascii_lowercase();
            let visible_opts: Vec<_> = set_opts.iter()
                .filter(|o| set_q_lower.is_empty() || contains_ascii_ci(&o.text, &set_q_lower) || contains_ascii_ci(&o.value, &set_q_lower))
                .collect();
            let mut opts = col().w_full().gap(2.0);
            if set_opts.len() > 6 || !set_query.is_empty() {
                let s_draft = TextEdit::new(&set_query);
                let (cid_sk, cid_sc) = (col_id.clone(), col_id.clone());
                opts = opts.child(build_state_text_input(
                    cx, shared, &s_draft,
                    format!("{}-fp-setsearch-chrome-{}", shared.key, col_id),
                    format!("{}-fp-setsearch-{}", shared.key, col_id),
                    format!("{}-fp-setsearch-clear-{}", shared.key, col_id),
                    dl.filter_panel_search_placeholder.clone(), dl.clear_filters.clone(), 20.0, false,
                    move |st, ev| {
                        let prev = st.set_filter_search.get(&cid_sk).cloned().unwrap_or_default();
                        let mut ed = TextEdit::new(&prev);
                        ed.set_return_inserts_newline(false);
                        let _ = ed.key(ev, None);
                        if ed.text == prev { return false; }
                        if ed.text.is_empty() { st.set_filter_search.remove(&cid_sk); } else { st.set_filter_search.insert(cid_sk.clone(), ed.text.clone()); }
                        true
                    },
                    move |st| { st.set_filter_search.remove(&cid_sc); },
                ));
            }
            if !visible_opts.is_empty() {
                let match_vals: Vec<String> = visible_opts.iter().map(|o| o.value.clone()).collect();
                let checked = match_vals.iter().filter(|v| active_set.iter().any(|a| a == *v)).count();
                let all_checked = checked == match_vals.len();
                let all_state = if checked == 0 { InlineCheckState::Unchecked } else if all_checked { InlineCheckState::Checked } else { InlineCheckState::Indeterminate };
                let (sh_all, cid_all) = (Rc::clone(shared), col_id.clone());
                opts = opts.child(check_row(
                    cx, format!("{}-fp-all-{}", shared.key, col_id), dl.select_all_rows.clone(), all_state, true,
                    TxHandler::from_erased(move |sa, tx| {
                        let st = sh_all.update_clone(|st| {
                            if all_checked {
                                if let Some(entry) = st.filters.get_mut(&cid_all) {
                                    entry.retain(|v| !match_vals.contains(v));
                                    if entry.is_empty() { st.filters.remove(&cid_all); }
                                }
                            } else {
                                let entry = st.filters.entry(cid_all.clone()).or_default();
                                for mv in &match_vals {
                                    if !entry.contains(mv) { entry.push(mv.clone()); }
                                }
                            }
                            st.cached_projection = None;
                        });
                        emit_filter_change(&sh_all, sa, &cid_all, &st, tx);
                        tx.instant();
                    }),
                ));
            }
            for opt in visible_opts {
                let chk = if active_set.iter().any(|v| v == &opt.value) { InlineCheckState::Checked } else { InlineCheckState::Unchecked };
                let (sh, cid, val) = (Rc::clone(shared), col_id.clone(), opt.value.clone());
                opts = opts.child(check_row(
                    cx, format!("{}-fp-chk-{}-{}", shared.key, col_id, opt.value), opt.text.clone(), chk, false,
                    TxHandler::from_erased(move |sa, tx| {
                        let st = sh.update_clone(|st| crate::data_grid::state::toggle_filter_value(st, &cid, &val));
                        emit_filter_change(&sh, sa, &cid, &st, tx);
                        tx.instant();
                    }),
                ));
            }
            card = card.child(opts);
        }
        let draft = TextEdit::new(&float_val);
        card = card.child(build_floating_filter_input(cx, shared, &col_id, &draft, dl, "fp-input", "fp-input", 22.0, true));
        list = list.child(card);
    }
    if shown == 0 {
        list = list.child(text(dl.filter_panel_empty.clone()).key(format!("{}-fp-empty", shared.key)).font(theme.font_sm()).color(theme.color_text_tertiary).px(4.0).py(6.0));
    }

    let has_any = state.filters.values().any(|v| !v.is_empty())
        || state.floating_filters.values().any(|v| !v.trim().is_empty())
        || state.multi_filters.values().any(|g| !g.conditions.is_empty())
        || !state.advanced_filter.trim().is_empty();
    let sh_all_clear = Rc::clone(shared);
    let clear_all = DesktopActionButton::new(dl.clear_filters.clone())
        .key(format!("{}-fp-clear-all-btn", shared.key))
        .size(ComponentSize::Small)
        .disabled(!has_any)
        .on_press_handler(TxHandler::from_erased(move |mut sa, tx| {
            let changed: Vec<String> = sh_all_clear.store.get::<GridStoreState>(&sh_all_clear.scope, &sh_all_clear.key).map(|st| {
                let mut ids = Vec::new();
                let mut push = |cid: &String| if !ids.contains(cid) { ids.push(cid.clone()); };
                for (cid, v) in &st.filters { if !v.is_empty() { push(cid); } }
                for (cid, v) in &st.floating_filters { if !v.trim().is_empty() { push(cid); } }
                for (cid, g) in &st.multi_filters { if !g.conditions.is_empty() { push(cid); } }
                ids
            }).unwrap_or_default();
            let st = sh_all_clear.update_clone(|st| {
                st.filters.clear();
                st.floating_filters.clear();
                st.multi_filters.clear();
                st.advanced_filter.clear();
                st.cached_projection = None;
            });
            for cid in &changed { emit_filter_change(&sh_all_clear, sa.reborrow(), cid, &st, tx); }
            tx.instant();
        }))
        .build(cx);

    col().key(format!("{}-column-panel", shared.key)).w(206.0).h_full().shrink_by(0.0).px(8.0).py(8.0).gap(6.0)
        .fill(theme.color_bg_container)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary)
        .child(build_panel_header(cx, shared, dl.panel_tab_filters.clone()))
        .child(build_panel_tabs(cx, shared, state, dl))
        .child(search_box)
        .child(row().key(format!("{}-fp-adv-row", shared.key)).w_full().gap(4.0).center_y()
            .child(row().grow(1.0).min_w(0.0).child(advanced_box))
            .child(builder_toggle))
        .children(visual_builder)
        .child(col().key(format!("{}-fp-list-scroll", shared.key)).w_full().grow(1.0).min_h(0.0).scroll(rune::ScrollSpec::default()).gap(6.0).child(list))
        .child(clear_all)
}
