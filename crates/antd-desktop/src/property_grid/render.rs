//! Layout, search filtering, collapsible categories, zero-drift `DragSession` label-column
//! splitter, and bottom description pane rendering for [`PropertyGrid`].

use rune::{
    Cursor, Drag, DragHandler, El, Key, KeyHandler, ScrollSpec, TextEdit, Tx, TxHandler, col, el,
    row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, RIGHT};
use antd_primitives::primitives::{DragOutcome, DragSession, FieldChrome, FieldClearButton};
use antd_tokens::theme::{AntTheme, DensityProfile};
use antd_tokens::types::{ComponentSize, Variant};

use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DesktopLocale;

use super::editors::{EditorCtx, render_property_editor};
use super::{
    PropertyGrid, PropertyGridCallbacks, PropertyGridPart, PropertyGridStoreState, PropertyItem,
    PropertyValue, select_active_property, values_match,
};

fn effective_item_value<'a>(
    item: &'a PropertyItem,
    state: &'a PropertyGridStoreState,
) -> &'a PropertyValue {
    if let Some((snap, local)) = state.overrides.get(&item.key)
        && values_match(snap, &item.value)
    {
        return local;
    }
    &item.value
}

fn matches_query(item: &PropertyItem, resolved_category: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    item.key.to_ascii_lowercase().contains(query_lower)
        || item.label.to_ascii_lowercase().contains(query_lower)
        || resolved_category.to_ascii_lowercase().contains(query_lower)
}

pub(super) fn build_property_grid(grid: PropertyGrid, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let scope = cx.scope().to_owned();
    let store = cx.store().clone();
    let is_dense = theme.density == DensityProfile::IdeDense;

    let def_label_w = grid
        .default_label_width
        .clamp(grid.min_label_width, grid.max_label_width);
    let def_active = grid.default_active_key.clone();
    let mut state = store.get_or_insert_with(&scope, &grid.key, || PropertyGridStoreState {
        label_width: def_label_w,
        active_key: def_active,
        ..PropertyGridStoreState::default()
    });
    if let Some(ref controlled_ak) = grid.active_key
        && state.active_key.as_deref() != Some(controlled_ak.as_str())
    {
        state.active_key = Some(controlled_ak.clone());
        store.update(&scope, &grid.key, PropertyGridStoreState::default, |s| {
            s.active_key = Some(controlled_ak.clone());
        });
    }

    let eff_label_w = grid
        .label_width
        .unwrap_or(state.label_width)
        .clamp(grid.min_label_width, grid.max_label_width);
    let eff_active_key = grid
        .active_key
        .clone()
        .or_else(|| state.active_key.clone());

    let callbacks = PropertyGridCallbacks {
        on_change: grid.on_change.clone(),
        on_active_change: grid.on_active_change.clone(),
        on_label_width_change: grid.on_label_width_change.clone(),
    };

    let row_h = if is_dense { 26.0 } else { 34.0 };
    let editor_h = if is_dense { 20.0 } else { 26.0 };
    let cat_h = if is_dense { 24.0 } else { 28.0 };

    let query_lower = state.search.text.trim().to_ascii_lowercase();
    let mut grouped: Vec<(String, Vec<&PropertyItem>)> = Vec::new();
    for item in &grid.items {
        let cat = item
            .category
            .as_deref()
            .unwrap_or(&pl.uncategorized_group)
            .to_owned();
        if !matches_query(item, &cat, &query_lower) {
            continue;
        }
        if let Some((_, list)) = grouped.iter_mut().find(|(name, _)| *name == cat) {
            list.push(item);
        } else {
            grouped.push((cat, vec![item]));
        }
    }

    let mut root = col()
        .key(grid.key.clone())
        .role("region")
        .min_w(0.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .clip_rounded(theme.border_radius_lg);

    root = if let Some(w) = grid.width {
        root.w(w)
    } else {
        root.w_full()
    };
    if let Some(h) = grid.height {
        root = root.h(h);
    } else if let Some(mh) = grid.max_height {
        root = root.max_h(mh);
    }

    if grid.show_search {
        let search_bar = build_search_bar(&grid, cx, theme, &state);
        root = root
            .child(search_bar)
            .child(el().w_full().h(1.0).fill(theme.color_split));
    }

    let ectx = EditorCtx {
        grid_key: &grid.key,
        scope: &scope,
        store: &store,
        callbacks: &callbacks,
        state: &state,
        editor_height: editor_h,
        is_dense,
    };

    let mut list = col()
        .key(format!("{}-list", grid.key))
        .w_full()
        .min_w(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if grouped.is_empty() {
        let empty_msg = grid
            .empty_text
            .clone()
            .unwrap_or_else(|| pl.empty_text.clone());
        let empty_el = col()
            .key(format!("{}-empty", grid.key))
            .w_full()
            .py(24.0)
            .items_center()
            .child(
                text(empty_msg)
                    .font(theme.font_base())
                    .color(theme.color_text_tertiary),
            );
        list = list.child(grid.parts.apply_part(PropertyGridPart::EmptyState, empty_el, theme));
    } else {
        let mut first_splitter_emitted = false;
        for (cat_idx, (cat_name, items)) in grouped.iter().enumerate() {
            let collapsed = state.collapsed_categories.contains(cat_name);
            let cat_hdr = build_category_header(
                &grid,
                cx,
                theme,
                cat_idx,
                cat_name,
                items.len(),
                collapsed,
                cat_h,
            );
            list = list.child(cat_hdr);

            if !collapsed && !items.is_empty() {
                let mut rows_col = col()
                    .key(format!("{}-cat-rows-{cat_idx}", grid.key))
                    .w_full()
                    .min_w(0.0);
                for item in items {
                    let row_el = build_property_row(
                        &grid,
                        cx,
                        theme,
                        &ectx,
                        item,
                        eff_label_w,
                        eff_active_key.as_deref() == Some(item.key.as_str()),
                        row_h,
                    );
                    rows_col = rows_col.child(row_el);
                }
                let splitter_key = if !first_splitter_emitted {
                    first_splitter_emitted = true;
                    format!("{}-splitter", grid.key)
                } else {
                    format!("{}-splitter-{cat_idx}", grid.key)
                };
                let splitter = build_column_splitter(
                    &grid,
                    theme,
                    &ectx,
                    eff_label_w,
                    &pl.splitter_aria,
                    splitter_key,
                );
                let rows_wrap = el()
                    .key(format!("{}-rows-wrap-{cat_idx}", grid.key))
                    .w_full()
                    .min_w(0.0)
                    .child(rows_col)
                    .child(splitter);
                list = list.child(rows_wrap);
            }
        }
    }

    let mut body_wrap = el()
        .key(format!("{}-body", grid.key))
        .w_full()
        .min_w(0.0)
        .clip_soft(0.0)
        .child(list);
    if grid.height.is_some() {
        body_wrap = body_wrap.grow(1.0).min_h(0.0);
    } else {
        body_wrap = body_wrap.shrink_by(1.0).min_h(0.0);
    }
    root = root.child(body_wrap);

    if grid.show_description {
        let desc_pane = build_description_pane(&grid, theme, eff_active_key.as_deref(), &pl.description_placeholder);
        root = root
            .child(el().w_full().h(1.0).fill(theme.color_split))
            .child(desc_pane);
    }

    let root = grid.parts.apply_part(PropertyGridPart::Root, root, theme);
    grid.parts.apply_root(root, theme)
}

fn build_search_bar(
    grid: &PropertyGrid,
    cx: &UiCtx,
    theme: &AntTheme,
    state: &PropertyGridStoreState,
) -> El {
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let ph = grid
        .search_placeholder
        .clone()
        .unwrap_or_else(|| pl.search_placeholder.clone());
    let (st_k, sc_k, gk_k) = (
        cx.store().clone(),
        cx.scope().to_owned(),
        grid.key.clone(),
    );
    let (st_c, sc_c, gk_c) = (
        cx.store().clone(),
        cx.scope().to_owned(),
        grid.key.clone(),
    );

    let search_key = format!("{}-search-input", grid.key);
    let search_draft = cx.resolve_pooled_text_edit(&search_key, &state.search);
    let pool_lens = cx.pooled_text_edit_lens(&search_key, search_draft.clone());
    let has_pool = pool_lens.is_some();
    let clear_lens = pool_lens.clone();
    let (st_ch, sc_ch, gk_ch, sk_ch) = (
        cx.store().clone(),
        cx.scope().to_owned(),
        grid.key.clone(),
        search_key.clone(),
    );
    let box_el = if let Some(lens) = pool_lens {
        let lc = lens.clone();
        let fkey = search_key.clone();
        let clear_sk = search_key.clone();
        let theme = cx.theme();
        let field = crate::inline_controls::build_inline_text_input(
            cx,
            search_key,
            ph.clone(),
            &search_draft,
            theme.font_sm(),
            Some(ph.as_str()),
            false,
            false,
        )
        .on_edit_handler(lens)
        .on_input_press_handler(rune::InputPressHandler::any(move |_, tx| {
            tx.focus(&fkey, false);
            false
        }))
        .on_input_change_handler(TxHandler::from_erased(move |mut sa, _| {
            if let Some(ed) = lc.try_call(sa.reborrow()) {
                let snap = ed.clone();
                antd_primitives::mirror_slot_edit(&st_ch, &sc_ch, &sk_ch, ed);
                st_ch.update(&sc_ch, &gk_ch, PropertyGridStoreState::default, |s| {
                    s.search = snap;
                });
            }
        }));
        let mut inner = row().w_full().h_full().center_y().gap(5.0)
            .child(AntIcon::new(&antd_primitives::icons::SEARCH).size(13.0).color(theme.color_text_tertiary).build(cx))
            .child(field);
        if !search_draft.text.is_empty() {
            inner = inner.child(
                FieldClearButton::new(format!("{}-search-clear", grid.key), pl.clear_search.clone())
                    .padded(2.0, theme.border_radius_xs)
                    .preserve_focus_on_press(true)
                    .on_press(TxHandler::from_erased(move |mut sa, tx| {
                        antd_primitives::write_slot_text(&st_c, &sc_c, &clear_sk, "");
                        if let Some(lens) = &clear_lens
                            && let Some(ed) = lens.try_call(sa.reborrow())
                        {
                            *ed = TextEdit::default();
                        }
                        st_c.update(&sc_c, &gk_c, PropertyGridStoreState::default, |s| {
                            s.search = TextEdit::default();
                        });
                        tx.focus(&clear_sk, false);
                    }))
                    .build(cx),
            );
        }
        let _ = has_pool;
        FieldChrome::new(format!("{}-search-chrome", grid.key))
            .variant(Variant::Outlined)
            .size(ComponentSize::Small)
            .shell(inner, cx)
            .h(26.0)
    } else {
        build_inline_search_box(
            cx,
            InlineSearchSpec {
                chrome_key: format!("{}-search-chrome", grid.key),
                input_key: search_key,
                clear_key: format!("{}-search-clear", grid.key),
                draft: &state.search,
                placeholder: ph,
                clear_label: pl.clear_search.clone(),
                height: 26.0,
                show_icon: true,
                on_key: KeyHandler::any(move |ev, _| {
                    if matches!(ev.key, Key::Escape | Key::Tab) {
                        return false;
                    }
                    let mut handled = false;
                    st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                        let prev = s.search.text.clone();
                        s.search.set_return_inserts_newline(false);
                        let outcome = s.search.key(ev, None);
                        handled = s.search.text != prev
                            || outcome.copy.is_some()
                            || matches!(
                                ev.key,
                                Key::Backspace
                                    | Key::Delete
                                    | Key::Left
                                    | Key::Right
                                    | Key::Home
                                    | Key::End
                            )
                            || ev.edit_command().is_some();
                    });
                    handled
                }),
                on_clear: TxHandler::any(move |_| {
                    st_c.update(&sc_c, &gk_c, PropertyGridStoreState::default, |s| {
                        s.search = TextEdit::default();
                    });
                }),
            },
        )
    };

    let bar = row()
        .key(format!("{}-search-bar", grid.key))
        .w_full()
        .padding(8.0)
        .fill(theme.color_fill_alter)
        .child(box_el);
    grid.parts.apply_part(PropertyGridPart::SearchBar, bar, theme)
}

#[allow(clippy::too_many_arguments)]
fn build_category_header(
    grid: &PropertyGrid,
    cx: &UiCtx,
    theme: &AntTheme,
    cat_idx: usize,
    cat_name: &str,
    count: usize,
    collapsed: bool,
    cat_h: f32,
) -> El {
    let (st, sc, gk, name_owned) = (
        cx.store().clone(),
        cx.scope().to_owned(),
        grid.key.clone(),
        cat_name.to_owned(),
    );
    let hdr = row()
        .key(format!("{}-cat-{cat_idx}", grid.key))
        .role("button")
        .label(cat_name.to_owned())
        .w_full()
        .h(cat_h)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .justify_between()
        .fill(theme.color_fill_tertiary)
        .hover_fill(theme.color_fill_secondary)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(TxHandler::any(move |_| {
            st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                if !s.collapsed_categories.remove(&name_owned) {
                    s.collapsed_categories.insert(name_owned.clone());
                }
            });
        }))
        .child(
            row()
                .gap(6.0)
                .center_y()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    AntIcon::new(if collapsed { &RIGHT } else { &CARET_DOWN })
                        .size(10.0)
                        .color(theme.color_text_tertiary)
                        .build(cx),
                )
                .child(
                    text(cat_name.to_owned())
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .truncate(),
                ),
        )
        .child(
            text(format!("{count}"))
                .font(theme.font_tabular(theme.font_size_sm))
                .color(theme.color_text_tertiary),
        );

    grid.parts.apply_part(PropertyGridPart::CategoryHeader, hdr, theme)
}

#[allow(clippy::too_many_arguments)]
fn build_property_row(
    grid: &PropertyGrid,
    cx: &UiCtx,
    theme: &AntTheme,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    label_w: f32,
    is_active: bool,
    row_h: f32,
) -> El {
    let eff_val = effective_item_value(item, ectx.state);
    let mut lbl_el = row()
        .key(format!("{}-label-{}", grid.key, item.key))
        .role("button")
        .label(item.label.clone())
        .w(label_w)
        .h_full()
        .px(10.0)
        .center_y()
        .shrink_by(0.0)
        .clip_x()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .child(
            text(item.label.clone())
                .font(if ectx.is_dense {
                    theme.font_sm()
                } else {
                    theme.font_base()
                })
                .color(if item.disabled {
                    theme.color_text_disabled
                } else if is_active {
                    theme.primary.text
                } else {
                    theme.color_text
                })
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );

    if let Some(desc) = &item.description {
        lbl_el = lbl_el.help(desc.clone());
    }
    let (st_l, sc_l, gk_l, ik_l, cb_l) = (
        ectx.store.clone(),
        ectx.scope.to_owned(),
        grid.key.clone(),
        item.key.clone(),
        ectx.callbacks.clone(),
    );
    lbl_el = lbl_el.on_press(TxHandler::from_erased(move |sa, tx| {
        select_active_property(&st_l, &sc_l, &gk_l, &ik_l, &cb_l, sa, tx);
    }));
    let lbl_cell = grid.parts.apply_part(PropertyGridPart::LabelCell, lbl_el, theme);

    let editor_inner = render_property_editor(cx, ectx, item, eff_val);
    let ed_el = row()
        .key(format!("{}-editor-{}", grid.key, item.key))
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(8.0)
        .center_y()
        .child(editor_inner);
    let ed_cell = grid.parts.apply_part(PropertyGridPart::EditorCell, ed_el, theme);

    let (st_r, sc_r, gk_r, ik_r, cb_r) = (
        ectx.store.clone(),
        ectx.scope.to_owned(),
        grid.key.clone(),
        item.key.clone(),
        ectx.callbacks.clone(),
    );
    let row_el = row()
        .key(format!("{}-row-{}", grid.key, item.key))
        .role("group")
        .label(item.label.clone())
        .w_full()
        .min_w(0.0)
        .min_h(row_h)
        .center_y()
        .cursor(Cursor::Default)
        .fill(if is_active {
            theme.primary.bg
        } else {
            theme.color_bg_container
        })
        .hover_fill(if is_active {
            theme.primary.bg
        } else {
            theme.color_fill_alter
        })
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .on_press(TxHandler::from_erased(move |sa, tx| {
            select_active_property(&st_r, &sc_r, &gk_r, &ik_r, &cb_r, sa, tx);
        }))
        .child(lbl_cell)
        .child(el().w(1.0).h_full().fill(theme.color_split))
        .child(ed_cell);

    grid.parts.apply_part(PropertyGridPart::Row, row_el, theme)
}

fn build_column_splitter(
    grid: &PropertyGrid,
    theme: &AntTheme,
    ectx: &EditorCtx<'_>,
    eff_label_w: f32,
    aria_label: &str,
    splitter_key: String,
) -> El {
    let session = DragSession::horizontal().range(grid.min_label_width, grid.max_label_width);
    let (st, sc, gk, cb, controlled_w) = (
        ectx.store.clone(),
        ectx.scope.to_owned(),
        grid.key.clone(),
        ectx.callbacks.clone(),
        grid.label_width,
    );

    let handler = DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| {
        let start_w = if d.phase == rune::Phase::Down {
            controlled_w.unwrap_or_else(|| {
                st.get::<PropertyGridStoreState>(&sc, &gk)
                    .map_or(eff_label_w, |s| s.label_width)
            })
        } else {
            d.data
        };
        match session.step_delta(d, start_w, 1.0) {
            DragOutcome::Start(_) => tx.live_only(),
            DragOutcome::Move(next_w) => {
                if (next_w - start_w).abs() > 0.05 || d.dx.abs() > 0.5 {
                    st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                        s.label_width = next_w;
                    });
                    tx.instant();
                    if let Some(f) = &cb.on_label_width_change {
                        f(sa.reborrow(), next_w, tx);
                    }
                } else {
                    tx.live_only();
                }
            }
            DragOutcome::Cancelled(saved_start) => {
                st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                    s.label_width = saved_start;
                });
                tx.instant();
                if let Some(f) = &cb.on_label_width_change {
                    f(sa, saved_start, tx);
                }
            }
            DragOutcome::Commit(final_w) => {
                st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                    s.label_width = final_w;
                });
                tx.instant();
                if let Some(f) = &cb.on_label_width_change {
                    f(sa, final_w, tx);
                }
            }
        }
    });

    let splitter = el()
        .key(splitter_key)
        .role("separator")
        .label(aria_label.to_owned())
        .pin(Some(eff_label_w - 4.0), Some(0.0), None, Some(0.0))
        .w(8.0)
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover_group_pointer()
        .on_drag_handler(handler)
        .child(
            el().w(2.0)
                .h_full()
                .fill(rune::Color::TRANSPARENT)
                .group_fill(theme.primary.base),
        );

    grid.parts.apply_part(PropertyGridPart::Splitter, splitter, theme)
}

fn build_description_pane(
    grid: &PropertyGrid,
    theme: &AntTheme,
    active_key: Option<&str>,
    default_placeholder: &str,
) -> El {
    let active_item = active_key.and_then(|k| grid.items.iter().find(|i| i.key == k));
    let placeholder = grid
        .description_placeholder
        .as_deref()
        .unwrap_or(default_placeholder);

    let mut pane = col()
        .key(format!("{}-description", grid.key))
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(8.0)
        .gap(2.0)
        .fill(theme.color_fill_alter);

    if let Some(item) = active_item {
        pane = pane
            .child(
                text(item.label.clone())
                    .font(theme.font_strong())
                    .color(theme.color_text),
            )
            .child(
                text(
                    item.description
                        .clone()
                        .unwrap_or_else(|| placeholder.to_owned()),
                )
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
            );
    } else {
        pane = pane.child(
            text(placeholder.to_owned())
                .font(theme.font_sm())
                .color(theme.color_text_tertiary)
                .wrap(),
        );
    }

    grid.parts.apply_part(PropertyGridPart::DescriptionPane, pane, theme)
}
