//! Rendering pipeline for [`KanbanBoard`]: top filter bar, `+ Add Column`, column collapse,
//! real pointer cross-column drag-and-drop with glowing Drop Placeholder + Escape rollback,
//! left/right fallback buttons, and inline card detail drawer.

use std::collections::BTreeSet;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Cursor, Drag, DragHandler, El, InputPressHandler, Key, KeyHandler, LayoutHandler, Phase,
    TextEdit, TextStyle, Tx, TxHandler, col, el, row, text,
};

use super::drawer::build_card_drawer;
use super::{
    KanbanBoard, KanbanBoardPart, KanbanCard, KanbanColumn, KanbanPriority, KanbanRectCache,
    KanbanUiState, move_card_to_column, shift_card_column,
};
use crate::devtools::{dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{
    InlineChromeSpec, InlineSearchSpec, build_inline_chrome, build_inline_search_box,
    build_inline_text_input,
};
use crate::locale::DesktopLocale;

fn open_card_in_store(
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    key: &str,
    card: &KanbanCard,
) {
    store.update(scope, key, KanbanUiState::default, |u| {
        u.selected_card_id = Some(card.id.clone());
        u.drawer_title = TextEdit::new(card.title.clone());
        u.drawer_desc = TextEdit::new(card.description.clone().unwrap_or_default());
        u.drawer_prio = card.priority;
        u.drawer_tag = TextEdit::new(card.tag.clone().unwrap_or_default());
        u.drawer_assignee = TextEdit::new(card.assignee.clone().unwrap_or_default());
    });
}

fn find_card<'a>(cols: &'a [KanbanColumn], card_id: &str) -> Option<&'a KanbanCard> {
    cols.iter().flat_map(|c| c.cards.iter()).find(|x| x.id == card_id)
}

fn resolve_target_col(
    rects: &std::collections::HashMap<String, (f32, f32, f32, f32)>,
    cols: &[KanbanColumn],
    ptr_x: f32,
) -> Option<String> {
    for c in cols {
        if let Some(&(x, _, w, _)) = rects.get(&c.id)
            && ptr_x >= x
            && ptr_x <= x + w.max(1.0)
        {
            return Some(c.id.clone());
        }
    }
    let mut best: Option<(f32, String)> = None;
    for c in cols {
        if let Some(&(x, _, w, _)) = rects.get(&c.id) {
            let cx = x + w * 0.5;
            let dist = (ptr_x - cx).abs();
            if best.as_ref().is_none_or(|(bd, _)| dist < *bd) {
                best = Some((dist, c.id.clone()));
            }
        }
    }
    best.map(|(_, id)| id)
}

pub(crate) fn build_kanban_board(spec: KanbanBoard, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();

    let rect_cache_key = format!("{}/rects", spec.key);
    let rect_cache = store.get_or_insert_with(&scope, &rect_cache_key, KanbanRectCache::default);

    let default_sel = spec.default_selected_card.clone();
    let init_cols = spec.columns.clone();
    let ui = store.get_or_insert_with(&scope, &spec.key, || {
        let mut st = KanbanUiState {
            next_seq: 1,
            ..KanbanUiState::default()
        };
        if let Some(cid) = &default_sel
            && let Some(card) = find_card(&init_cols, cid)
        {
            st.selected_card_id = Some(card.id.clone());
            st.drawer_title = TextEdit::new(card.title.clone());
            st.drawer_desc = TextEdit::new(card.description.clone().unwrap_or_default());
            st.drawer_prio = card.priority;
            st.drawer_tag = TextEdit::new(card.tag.clone().unwrap_or_default());
            st.drawer_assignee = TextEdit::new(card.assignee.clone().unwrap_or_default());
        }
        st
    });

    let cols: Vec<KanbanColumn> = ui.columns.clone().unwrap_or_else(|| spec.columns.clone());
    let bg = dev_surface(theme);
    let rec = dev_recessed(theme);

    let assignees: BTreeSet<String> = cols
        .iter()
        .flat_map(|c| c.cards.iter())
        .filter_map(|c| c.assignee.clone())
        .collect();
    let q_low = ui.filter_query.text.trim().to_ascii_lowercase();

    let make_pill = |key: String, label: String, active: bool, handler: TxHandler| {
        let fill = if active { theme.primary.bg } else { rec };
        let fg = if active {
            ensure_dev_aa(theme.primary.text, fill, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text_secondary, fill, theme.dark)
        };
        el().key(key)
            .role("button")
            .label(label.clone())
            .checked(active)
            .px(7.0)
            .h(22.0)
            .radius(theme.border_radius_sm)
            .fill(fill)
            .border(
                1.0,
                if active {
                    theme.primary.border
                } else {
                    theme.color_border_secondary
                },
            )
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(
                text(label)
                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                    .color(fg),
            )
    };

    // Top Filter Bar: Search + Priority Pills + Assignee Pills + Add Column
    let st_q = store.clone();
    let sc_q = scope.clone();
    let k_q = spec.key.clone();
    let st_qc = store.clone();
    let sc_qc = scope.clone();
    let k_qc = spec.key.clone();
    let search_box = build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}/search-chrome", spec.key),
            input_key: format!("{}/search", spec.key),
            clear_key: format!("{}/search-clear", spec.key),
            draft: &ui.filter_query,
            placeholder: loc.kanban_search_placeholder.clone(),
            clear_label: loc.log_clear_filter.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::from_erased(move |_, ev, tx| {
                let mut handled = false;
                st_q.update(&sc_q, &k_q, KanbanUiState::default, |u| {
                    if crate::devtools::text_edit_step(&mut u.filter_query, ev) {
                        tx.instant();
                        handled = true;
                    }
                });
                handled
            }),
            on_clear: TxHandler::from_erased(move |_, _tx| {
                st_qc.update(&sc_qc, &k_qc, KanbanUiState::default, |u| {
                    u.filter_query.clear();
                });
            }),
        },
    )
    .w(172.0);

    let mut prio_pills = row().gap(3.0).flex_wrap().center_y();
    let st_pa = store.clone();
    let sc_pa = scope.clone();
    let k_pa = spec.key.clone();
    prio_pills = prio_pills.child(make_pill(
        format!("{}/filter-prio-all", spec.key),
        loc.kanban_all_priorities.clone(),
        ui.filter_priority.is_none(),
        TxHandler::from_erased(move |_, _tx| {
            st_pa.update(&sc_pa, &k_pa, KanbanUiState::default, |u| {
                u.filter_priority = None;
            });
        }),
    ));
    for p in KanbanPriority::ALL {
        let lbl = match p {
            KanbanPriority::Urgent => loc.kanban_priority_urgent.clone(),
            KanbanPriority::High => loc.kanban_priority_high.clone(),
            KanbanPriority::Medium => loc.kanban_priority_medium.clone(),
            KanbanPriority::Low => loc.kanban_priority_low.clone(),
        };
        let st_p = store.clone();
        let sc_p = scope.clone();
        let k_p = spec.key.clone();
        prio_pills = prio_pills.child(make_pill(
            format!("{}/filter-prio-{}", spec.key, p.slug()),
            lbl,
            ui.filter_priority == Some(p),
            TxHandler::from_erased(move |_, _tx| {
                st_p.update(&sc_p, &k_p, KanbanUiState::default, |u| {
                    u.filter_priority = Some(p);
                });
            }),
        ));
    }

    let mut asg_pills = row().gap(3.0).flex_wrap().center_y();
    let st_aa = store.clone();
    let sc_aa = scope.clone();
    let k_aa = spec.key.clone();
    asg_pills = asg_pills.child(make_pill(
        format!("{}/filter-assignee-all", spec.key),
        loc.kanban_all_assignees.clone(),
        ui.filter_assignee.is_none(),
        TxHandler::from_erased(move |_, _tx| {
            st_aa.update(&sc_aa, &k_aa, KanbanUiState::default, |u| {
                u.filter_assignee = None;
            });
        }),
    ));
    for who in &assignees {
        let st_w = store.clone();
        let sc_w = scope.clone();
        let k_w = spec.key.clone();
        let who_c = who.clone();
        asg_pills = asg_pills.child(make_pill(
            format!("{}/filter-assignee-{who}", spec.key),
            who.clone(),
            ui.filter_assignee.as_deref() == Some(who.as_str()),
            TxHandler::from_erased(move |_, _tx| {
                st_w.update(&sc_w, &k_w, KanbanUiState::default, |u| {
                    u.filter_assignee = Some(who_c.clone());
                });
            }),
        ));
    }

    let add_col_ctrl = if ui.adding_col {
        let ac_key = format!("{}/add-col-in", spec.key);
        let ac_focus = ac_key.clone();
        let st_ci = store.clone();
        let sc_ci = scope.clone();
        let k_ci = spec.key.clone();
        let cols_ci = cols.clone();
        let on_ch_ci = spec.on_change.clone();
        let field = build_inline_text_input(
            cx,
            ac_key,
            loc.kanban_new_col_placeholder.clone(),
            &ui.add_col_draft,
            theme.font_sm(),
            Some(loc.kanban_new_col_placeholder.as_str()),
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&ac_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            if ev.key == Key::Enter {
                let mut emitted = None;
                st_ci.update(&sc_ci, &k_ci, KanbanUiState::default, |u| {
                    let name = u.add_col_draft.text.trim().to_owned();
                    if !name.is_empty() {
                        let mut cur = u.columns.clone().unwrap_or_else(|| cols_ci.clone());
                        let cid = format!("col-{}", u.next_seq.max(cur.len() + 1));
                        u.next_seq = u.next_seq.max(cur.len() + 1) + 1;
                        cur.push(KanbanColumn::new(cid, name, Vec::new()));
                        emitted = Some(cur.clone());
                        u.columns = Some(cur);
                    }
                    u.adding_col = false;
                    u.add_col_draft.clear();
                });
                if let (Some(next), Some(cb)) = (emitted, &on_ch_ci) {
                    cb(sa, next, tx);
                }
                return true;
            }
            if ev.key == Key::Escape {
                st_ci.update(&sc_ci, &k_ci, KanbanUiState::default, |u| {
                    u.adding_col = false;
                    u.add_col_draft.clear();
                });
                return true;
            }
            let mut handled = false;
            st_ci.update(&sc_ci, &k_ci, KanbanUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.add_col_draft, ev) {
                    tx.instant();
                    handled = true;
                }
            });
            handled
        }));

        let st_ok = store.clone();
        let sc_ok = scope.clone();
        let k_ok = spec.key.clone();
        let cols_ok = cols.clone();
        let on_ch_ok = spec.on_change.clone();
        let st_cn = store.clone();
        let sc_cn = scope.clone();
        let k_cn = spec.key.clone();
        row()
            .gap(4.0)
            .center_y()
            .child(
                build_inline_chrome(
                    cx,
                    InlineChromeSpec {
                        key: format!("{}/add-col-chrome", spec.key),
                        height: 24.0,
                        disabled: false,
                        read_only: false,
                        status: None,
                        focused: Some(true),
                    },
                    field,
                )
                .w(136.0),
            )
            .child(make_pill(
                format!("{}/add-col-ok", spec.key),
                loc.kanban_confirm.clone(),
                true,
                TxHandler::from_erased(move |sa, tx| {
                    let mut emitted = None;
                    st_ok.update(&sc_ok, &k_ok, KanbanUiState::default, |u| {
                        let name = u.add_col_draft.text.trim().to_owned();
                        if !name.is_empty() {
                            let mut cur = u.columns.clone().unwrap_or_else(|| cols_ok.clone());
                            let cid = format!("col-{}", u.next_seq.max(cur.len() + 1));
                            u.next_seq = u.next_seq.max(cur.len() + 1) + 1;
                            cur.push(KanbanColumn::new(cid, name, Vec::new()));
                            emitted = Some(cur.clone());
                            u.columns = Some(cur);
                        }
                        u.adding_col = false;
                        u.add_col_draft.clear();
                    });
                    if let (Some(next), Some(cb)) = (emitted, &on_ch_ok) {
                        cb(sa, next, tx);
                    }
                }),
            ))
            .child(make_pill(
                format!("{}/add-col-cancel", spec.key),
                loc.kanban_cancel.clone(),
                false,
                TxHandler::from_erased(move |_, _tx| {
                    st_cn.update(&sc_cn, &k_cn, KanbanUiState::default, |u| {
                        u.adding_col = false;
                        u.add_col_draft.clear();
                    });
                }),
            ))
    } else {
        let st_ao = store.clone();
        let sc_ao = scope.clone();
        let k_ao = spec.key.clone();
        let focus_key = format!("{}/add-col-in", spec.key);
        row().child(make_pill(
            format!("{}/add-col-open", spec.key),
            format!("+ {}", loc.kanban_add_column),
            false,
            TxHandler::from_erased(move |_, tx| {
                st_ao.update(&sc_ao, &k_ao, KanbanUiState::default, |u| {
                    u.adding_col = true;
                    u.add_col_draft.clear();
                });
                tx.focus(&focus_key, false);
            }),
        ))
    };

    let toolbar = spec.parts.apply_part(KanbanBoardPart::Toolbar, row()
            .w_full()
            .px(12.0)
            .py(7.0)
            .gap(8.0)
            .flex_wrap()
            .justify_between()
            .center_y()
            .fill(bg)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
            .child(
                row()
                    .gap(8.0)
                    .flex_wrap()
                    .center_y()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(search_box)
                    .child(prio_pills)
                    .child(asg_pills),
            )
            .child(add_col_ctrl), theme);

    // Columns lane row
    let mut lane_row = row()
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(10.0)
        .items_start()
        .scroll_x();

    let col_count = cols.len();
    for (ci, column) in cols.iter().enumerate() {
        let over_wip = column.wip_limit.is_some_and(|lim| column.cards.len() > lim);
        let is_drop_target = ui.drag_card_id.is_some()
            && ui.drag_target_col.as_deref() == Some(column.id.as_str())
            && ui.drag_origin_col.as_deref() != Some(column.id.as_str());

        let rc_col = rect_cache.cols.clone();
        let col_id_lay = column.id.clone();
        let on_col_layout = LayoutHandler::from_erased(move |_, rect, tx| {
            let mut map = rc_col.borrow_mut();
            map.insert(col_id_lay.clone(), (rect[0], rect[1], rect[2], rect[3]));
            tx.live_only();
        });

        let st_cc = store.clone();
        let sc_cc = scope.clone();
        let k_cc = spec.key.clone();
        let cid_cc = column.id.clone();
        let cols_cc = cols.clone();
        let on_ch_cc = spec.on_change.clone();

        if column.collapsed {
            let rail_bg = if is_drop_target {
                alpha_over(theme.primary.base.alpha(0.18), rec)
            } else {
                rec
            };
            let rail = col()
                .key(format!("{}/col-{}", spec.key, column.id))
                .w(44.0)
                .min_h(210.0)
                .padding(6.0)
                .gap(8.0)
                .items_center()
                .radius(theme.border_radius)
                .fill(rail_bg)
                .border(
                    1.0,
                    if is_drop_target {
                        theme.primary.base
                    } else {
                        theme.color_border_secondary
                    },
                )
                .on_layout_handler(on_col_layout)
                .child(
                    el().key(format!("{}/collapse-col-{}", spec.key, column.id))
                        .role("button")
                        .label(loc.kanban_expand_col.clone())
                        .w(24.0)
                        .h(24.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_cc.update(&sc_cc, &k_cc, KanbanUiState::default, |u| {
                                let mut cur = u.columns.clone().unwrap_or_else(|| cols_cc.clone());
                                if let Some(target) = cur.iter_mut().find(|x| x.id == cid_cc) {
                                    target.collapsed = false;
                                }
                                emitted = Some(cur.clone());
                                u.columns = Some(cur);
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_cc) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::RIGHT)
                                .size(11.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, rail_bg, theme.dark))
                                .build(cx),
                        ),
                )
                .child(
                    text(format!("{}", column.cards.len()))
                        .font(TextStyle { weight: 700.0, ..theme.font_tabular(11.0) }.lh(14.0))
                        .color(ensure_dev_aa(theme.color_text, rail_bg, theme.dark)),
                )
                .child(
                    text(column.title.clone())
                        .font(TextStyle::new(10.5, 600.0).lh(14.0))
                        .color(ensure_dev_aa(theme.color_text_secondary, rail_bg, theme.dark))
                        .wrap(),
                );
            lane_row = lane_row.child(spec.parts.apply_part(KanbanBoardPart::Column, rail, theme));
            continue;
        }

        let visible_cards: Vec<&KanbanCard> = column
            .cards
            .iter()
            .filter(|c| {
                if let Some(p) = ui.filter_priority
                    && c.priority != p
                {
                    return false;
                }
                if let Some(ref who) = ui.filter_assignee
                    && c.assignee.as_deref() != Some(who.as_str())
                {
                    return false;
                }
                if !q_low.is_empty() {
                    let hit = c.title.to_ascii_lowercase().contains(&q_low)
                        || c.tag.as_deref().is_some_and(|t| t.to_ascii_lowercase().contains(&q_low))
                        || c.assignee.as_deref().is_some_and(|a| a.to_ascii_lowercase().contains(&q_low));
                    if !hit {
                        return false;
                    }
                }
                true
            })
            .collect();

        let col_bg = if over_wip {
            alpha_over(
                theme.warning.base.alpha(if theme.dark { 0.12 } else { 0.08 }),
                rec,
            )
        } else {
            rec
        };
        let count_str = match column.wip_limit {
            Some(lim) => format!("{}/{lim}", column.cards.len()),
            None => format!("{}", column.cards.len()),
        };

        let mut col_body = col()
            .key(format!("{}/col-{}", spec.key, column.id))
            .grow(1.0)
            .min_w(188.0)
            .padding(8.0)
            .gap(7.0)
            .radius(theme.border_radius)
            .fill(col_bg)
            .border(
                1.0,
                if is_drop_target {
                    theme.primary.base
                } else if over_wip {
                    theme.warning.base.alpha(0.65)
                } else {
                    theme.color_border_secondary
                },
            )
            .on_layout_handler(on_col_layout);

        // Column Header
        col_body = col_body.child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(6.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .min_w(0.0)
                        .child(
                            text(column.title.clone())
                                .font(TextStyle::new(12.0, 600.0).lh(16.0))
                                .color(ensure_dev_aa(theme.color_text, col_bg, theme.dark))
                                .truncate(),
                        )
                        .child(
                            el().px(6.0)
                                .h(17.0)
                                .radius(8.5)
                                .fill(bg)
                                .center()
                                .child(
                                    text(count_str)
                                        .font(TextStyle { weight: 700.0, ..theme.font_tabular(10.0) }.lh(12.0))
                                        .color(ensure_dev_aa(
                                            if over_wip {
                                                theme.warning.base
                                            } else {
                                                theme.color_text_secondary
                                            },
                                            bg,
                                            theme.dark,
                                        )),
                                ),
                        ),
                )
                .child(
                    el().key(format!("{}/collapse-col-{}", spec.key, column.id))
                        .role("button")
                        .label(loc.kanban_collapse_col.clone())
                        .w(20.0)
                        .h(20.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_cc.update(&sc_cc, &k_cc, KanbanUiState::default, |u| {
                                let mut cur = u.columns.clone().unwrap_or_else(|| cols_cc.clone());
                                if let Some(target) = cur.iter_mut().find(|x| x.id == cid_cc) {
                                    target.collapsed = true;
                                }
                                emitted = Some(cur.clone());
                                u.columns = Some(cur);
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_cc) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::LEFT)
                                .size(10.0)
                                .color(ensure_dev_aa(theme.color_text_tertiary, col_bg, theme.dark))
                                .build(cx),
                        ),
                ),
        );

        if over_wip {
            col_body = col_body.child(
                text(loc.kanban_wip_exceeded.clone())
                    .font(TextStyle::new(10.0, 600.0).lh(12.0))
                    .color(ensure_dev_aa(theme.warning.base, col_bg, theme.dark)),
            );
        }

        // Cards
        for card in visible_cards {
            let is_selected = ui.selected_card_id.as_deref() == Some(card.id.as_str());
            let is_dragging = ui.drag_card_id.as_deref() == Some(card.id.as_str());
            let card_bg = if is_selected {
                alpha_over(theme.primary.base.alpha(if theme.dark { 0.16 } else { 0.08 }), bg)
            } else {
                bg
            };
            let pc = card.priority.color(theme.dark);
            let p_bg = alpha_over(pc.alpha(if theme.dark { 0.22 } else { 0.12 }), card_bg);
            let p_lbl = match card.priority {
                KanbanPriority::Urgent => loc.kanban_priority_urgent.clone(),
                KanbanPriority::High => loc.kanban_priority_high.clone(),
                KanbanPriority::Medium => loc.kanban_priority_medium.clone(),
                KanbanPriority::Low => loc.kanban_priority_low.clone(),
            };

            let st_open = store.clone();
            let sc_open = scope.clone();
            let k_open = spec.key.clone();
            let card_open = card.clone();

            let mut meta_row = row().gap(5.0).flex_wrap().center_y();
            meta_row = meta_row.child(
                el().px(5.0)
                    .h(16.0)
                    .radius(theme.border_radius_xs)
                    .fill(p_bg)
                    .center()
                    .child(
                        text(p_lbl)
                            .font(TextStyle::new(9.5, 600.0).lh(11.0))
                            .color(ensure_dev_aa(pc, p_bg, theme.dark)),
                    ),
            );
            if let Some(tag) = &card.tag {
                meta_row = meta_row.child(
                    el().px(5.0)
                        .h(16.0)
                        .radius(theme.border_radius_xs)
                        .fill(rec)
                        .center()
                        .child(
                            text(tag.clone())
                                .font(TextStyle::new(9.5, 500.0).lh(11.0))
                                .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark)),
                        ),
                );
            }

            let mut move_btns = row().gap(3.0).center_y();
            if ci > 0 {
                let st_l = store.clone();
                let sc_l = scope.clone();
                let k_l = spec.key.clone();
                let cid_l = card.id.clone();
                let cols_l = cols.clone();
                let on_ch_l = spec.on_change.clone();
                move_btns = move_btns.child(
                    el().key(format!("{}/left-{}", spec.key, card.id))
                        .role("button")
                        .label(loc.kanban_move_left.clone())
                        .w(18.0)
                        .h(18.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_l.update(&sc_l, &k_l, KanbanUiState::default, |u| {
                                let mut cur = u.columns.clone().unwrap_or_else(|| cols_l.clone());
                                if shift_card_column(&mut cur, &cid_l, -1) {
                                    emitted = Some(cur.clone());
                                    u.columns = Some(cur);
                                }
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_l) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::LEFT)
                                .size(9.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, card_bg, theme.dark))
                                .build(cx),
                        ),
                );
            }
            if ci + 1 < col_count {
                let st_r = store.clone();
                let sc_r = scope.clone();
                let k_r = spec.key.clone();
                let cid_r = card.id.clone();
                let cols_r = cols.clone();
                let on_ch_r = spec.on_change.clone();
                move_btns = move_btns.child(
                    el().key(format!("{}/right-{}", spec.key, card.id))
                        .role("button")
                        .label(loc.kanban_move_right.clone())
                        .w(18.0)
                        .h(18.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_r.update(&sc_r, &k_r, KanbanUiState::default, |u| {
                                let mut cur = u.columns.clone().unwrap_or_else(|| cols_r.clone());
                                if shift_card_column(&mut cur, &cid_r, 1) {
                                    emitted = Some(cur.clone());
                                    u.columns = Some(cur);
                                }
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_r) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::RIGHT)
                                .size(9.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, card_bg, theme.dark))
                                .build(cx),
                        ),
                );
            }

            let mut footer_row = row().w_full().justify_between().center_y().gap(6.0);
            footer_row = footer_row.child(meta_row).child(
                row().gap(4.0).center_y().child(
                    card.assignee
                        .as_ref()
                        .map(|who| {
                            let av_bg = alpha_over(theme.primary.base.alpha(0.18), card_bg);
                            el().px(5.0)
                                .h(17.0)
                                .radius(8.5)
                                .fill(av_bg)
                                .center()
                                .child(
                                    text(who.clone())
                                        .font(TextStyle::new(9.5, 700.0).lh(11.0))
                                        .color(ensure_dev_aa(theme.primary.base, av_bg, theme.dark)),
                                )
                        })
                        .unwrap_or_else(|| el().w(1.0).h(1.0)),
                )
                .child(move_btns),
            );

            // Real pointer drag handler with Escape rollback + drop placeholder targeting
            let st_dg = store.clone();
            let sc_dg = scope.clone();
            let k_dg = spec.key.clone();
            let origin_col_id = column.id.clone();
            let drag_card_id = card.id.clone();
            let drag_card_obj = card.clone();
            let cols_dg = cols.clone();
            let rc_dg = rect_cache.cols.clone();
            let on_ch_dg = spec.on_change.clone();

            let card_el = col()
                .key(format!("{}/card-{}", spec.key, card.id))
                .w_full()
                .min_w(0.0)
                .padding(8.0)
                .gap(6.0)
                .radius(theme.border_radius_sm)
                .fill(card_bg)
                .border(
                    1.0,
                    if is_selected {
                        theme.primary.base
                    } else {
                        theme.color_border_secondary
                    },
                )
                .opacity(if is_dragging { 0.45 } else { 1.0 })
                .cursor(Cursor::Grab)
                .on_drag_handler(DragHandler::from_erased(move |sa, d: &mut Drag, tx: &mut Tx| {
                    if d.cancelled() {
                        st_dg.update(&sc_dg, &k_dg, KanbanUiState::default, |u| {
                            u.drag_card_id = None;
                            u.drag_origin_col = None;
                            u.drag_target_col = None;
                            u.drag_dx = 0.0;
                            u.drag_dy = 0.0;
                        });
                        return;
                    }
                    match d.phase {
                        Phase::Down => {
                            let start_x = rc_dg
                                .borrow()
                                .get(&origin_col_id)
                                .map(|&(x, _, w, _)| x + w * 0.5)
                                .unwrap_or(0.0);
                            d.data = start_x;
                            tx.live_only();
                        }
                        Phase::Move => {
                            if d.dx.hypot(d.dy) < 4.0 {
                                tx.live_only();
                                return;
                            }
                            let ptr_x = d.data + d.dx;
                            let target = resolve_target_col(&rc_dg.borrow(), &cols_dg, ptr_x);
                            st_dg.update(&sc_dg, &k_dg, KanbanUiState::default, |u| {
                                u.drag_card_id = Some(drag_card_id.clone());
                                u.drag_origin_col = Some(origin_col_id.clone());
                                u.drag_target_col = target.clone();
                                u.drag_dx = d.dx;
                                u.drag_dy = d.dy;
                            });
                        }
                        Phase::Up => {
                            let mut moved_next = None;
                            let mut was_drag = false;
                            st_dg.update(&sc_dg, &k_dg, KanbanUiState::default, |u| {
                                was_drag = u.drag_card_id.is_some();
                                let target_opt = u.drag_target_col.take();
                                u.drag_card_id = None;
                                u.drag_origin_col = None;
                                u.drag_dx = 0.0;
                                u.drag_dy = 0.0;
                                if was_drag
                                    && let Some(tid) = target_opt
                                    && tid != origin_col_id
                                {
                                    let mut cur = u.columns.clone().unwrap_or_else(|| cols_dg.clone());
                                    if move_card_to_column(&mut cur, &drag_card_id, &tid) {
                                        moved_next = Some(cur.clone());
                                        u.columns = Some(cur);
                                    }
                                }
                            });
                            if !was_drag && d.dx.hypot(d.dy) < 4.0 {
                                open_card_in_store(&st_dg, &sc_dg, &k_dg, &drag_card_obj);
                            } else if let (Some(next), Some(cb)) = (moved_next, &on_ch_dg) {
                                cb(sa, next, tx);
                            }
                        }
                    }
                }))
                .child(
                    el().key(format!("{}/open-card-{}", spec.key, card.id))
                        .role("button")
                        .label(card.title.clone())
                        .w_full()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |_, _tx| {
                            open_card_in_store(&st_open, &sc_open, &k_open, &card_open);
                        }))
                        .child(
                            text(card.title.clone())
                                .font(TextStyle::new(11.5, 500.0).lh(16.0))
                                .color(ensure_dev_aa(theme.color_text, card_bg, theme.dark))
                                .wrap(),
                        ),
                )
                .child(footer_row);

            col_body = col_body.child(spec.parts.apply_part(KanbanBoardPart::Card, card_el, theme));
        }

        // Glowing drop placeholder while dragging over another column
        if is_drop_target {
            let glow_bg = alpha_over(
                theme.primary.base.alpha(if theme.dark { 0.22 } else { 0.12 }),
                col_bg,
            );
            col_body = col_body.child(
                el().key(format!("{}/drop-placeholder-{}", spec.key, column.id))
                    .w_full()
                    .h(46.0)
                    .radius(theme.border_radius_sm)
                    .fill(glow_bg)
                    .border(1.5, theme.primary.base)
                    .shadow(0.0, 12.0, theme.primary.base.alpha(0.42))
                    .shadow_outside()
                    .center()
                    .child(
                        text(loc.kanban_drop_here.clone())
                            .font(TextStyle::new(11.0, 600.0).lh(14.0))
                            .color(ensure_dev_aa(theme.primary.base, glow_bg, theme.dark)),
                    ),
            );
        }

        // Quick-add card footer
        if ui.adding_in.as_deref() == Some(column.id.as_str()) {
            let in_key = format!("{}/add-in-{}", spec.key, column.id);
            let in_focus = in_key.clone();
            let st_ai = store.clone();
            let sc_ai = scope.clone();
            let k_ai = spec.key.clone();
            let cid_ai = column.id.clone();
            let cols_ai = cols.clone();
            let on_ch_ai = spec.on_change.clone();
            let field = build_inline_text_input(
                cx,
                in_key,
                loc.kanban_new_card_placeholder.clone(),
                &ui.add_draft,
                theme.font_sm(),
                Some(loc.kanban_new_card_placeholder.as_str()),
                false,
                false,
            )
            .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                tx.focus(&in_focus, false);
                true
            }))
            .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                if ev.key == Key::Enter {
                    let mut emitted = None;
                    st_ai.update(&sc_ai, &k_ai, KanbanUiState::default, |u| {
                        let title = u.add_draft.text.trim().to_owned();
                        if !title.is_empty() {
                            let mut cur = u.columns.clone().unwrap_or_else(|| cols_ai.clone());
                            let id = format!("task-{}", u.next_seq);
                            u.next_seq += 1;
                            if let Some(col_m) = cur.iter_mut().find(|c| c.id == cid_ai) {
                                col_m.cards.push(KanbanCard::new(id, title));
                            }
                            emitted = Some(cur.clone());
                            u.columns = Some(cur);
                        }
                        u.adding_in = None;
                        u.add_draft.clear();
                    });
                    if let (Some(next), Some(cb)) = (emitted, &on_ch_ai) {
                        cb(sa, next, tx);
                    }
                    return true;
                }
                if ev.key == Key::Escape {
                    st_ai.update(&sc_ai, &k_ai, KanbanUiState::default, |u| {
                        u.adding_in = None;
                        u.add_draft.clear();
                    });
                    return true;
                }
                let mut handled = false;
                st_ai.update(&sc_ai, &k_ai, KanbanUiState::default, |u| {
                    if crate::devtools::text_edit_step(&mut u.add_draft, ev) {
                        tx.instant();
                        handled = true;
                    }
                });
                handled
            }));

            let st_ok = store.clone();
            let sc_ok = scope.clone();
            let k_ok = spec.key.clone();
            let cid_ok = column.id.clone();
            let cols_ok = cols.clone();
            let on_ch_ok = spec.on_change.clone();
            let st_cn = store.clone();
            let sc_cn = scope.clone();
            let k_cn = spec.key.clone();
            col_body = col_body.child(
                col()
                    .w_full()
                    .gap(5.0)
                    .child(build_inline_chrome(
                        cx,
                        InlineChromeSpec {
                            key: format!("{}/add-chrome-{}", spec.key, column.id),
                            height: 26.0,
                            disabled: false,
                            read_only: false,
                            status: None,
                            focused: Some(true),
                        },
                        field,
                    ))
                    .child(
                        row()
                            .gap(5.0)
                            .child(make_pill(
                                format!("{}/add-ok-{}", spec.key, column.id),
                                loc.kanban_confirm.clone(),
                                true,
                                TxHandler::from_erased(move |sa, tx| {
                                    let mut emitted = None;
                                    st_ok.update(&sc_ok, &k_ok, KanbanUiState::default, |u| {
                                        let title = u.add_draft.text.trim().to_owned();
                                        if !title.is_empty() {
                                            let mut cur = u.columns.clone().unwrap_or_else(|| cols_ok.clone());
                                            let id = format!("task-{}", u.next_seq);
                                            u.next_seq += 1;
                                            if let Some(col_m) = cur.iter_mut().find(|c| c.id == cid_ok) {
                                                col_m.cards.push(KanbanCard::new(id, title));
                                            }
                                            emitted = Some(cur.clone());
                                            u.columns = Some(cur);
                                        }
                                        u.adding_in = None;
                                        u.add_draft.clear();
                                    });
                                    if let (Some(next), Some(cb)) = (emitted, &on_ch_ok) {
                                        cb(sa, next, tx);
                                    }
                                }),
                            ))
                            .child(make_pill(
                                format!("{}/add-cancel-{}", spec.key, column.id),
                                loc.kanban_cancel.clone(),
                                false,
                                TxHandler::from_erased(move |_, _tx| {
                                    st_cn.update(&sc_cn, &k_cn, KanbanUiState::default, |u| {
                                        u.adding_in = None;
                                        u.add_draft.clear();
                                    });
                                }),
                            )),
                    ),
            );
        } else {
            let st_op = store.clone();
            let sc_op = scope.clone();
            let k_op = spec.key.clone();
            let cid_op = column.id.clone();
            let fk = format!("{}/add-in-{}", spec.key, column.id);
            col_body = col_body.child(
                el().key(format!("{}/add-open-{}", spec.key, column.id))
                    .role("button")
                    .label(loc.kanban_add_card.clone())
                    .w_full()
                    .h(26.0)
                    .radius(theme.border_radius_sm)
                    .fill(bg)
                    .border(1.0, theme.color_border_secondary)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .center()
                    .on_press(TxHandler::from_erased(move |_, tx| {
                        st_op.update(&sc_op, &k_op, KanbanUiState::default, |u| {
                            u.adding_in = Some(cid_op.clone());
                            u.add_draft.clear();
                        });
                        tx.focus(&fk, false);
                    }))
                    .child(
                        text(format!("+ {}", loc.kanban_add_card))
                            .font(TextStyle::new(11.0, 500.0).lh(14.0))
                            .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark)),
                    ),
            );
        }

        lane_row = lane_row.child(spec.parts.apply_part(KanbanBoardPart::Column, col_body, theme));
    }

    let mut content_row = row()
        .w_full()
        .min_w(0.0)
        .child(el().grow(1.0).min_w(0.0).clip_x().child(lane_row));
    if spec.flex_height {
        content_row = content_row.grow(1.0).min_h(0.0);
    }

    if let Some(sel_id) = ui.selected_card_id.as_deref()
        && find_card(&cols, sel_id).is_some()
    {
        content_row = content_row.child(build_card_drawer(
            &spec.key,
            sel_id,
            &cols,
            &ui,
            &store,
            &scope,
            spec.on_change.as_ref(),
            &spec.parts,
            cx,
        ));
    }

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .fill(bg)
        .clip_rounded(theme.border_radius_lg)
        .child(toolbar)
        .child(content_row);
    if !spec.borderless {
        root = root
            .radius(theme.border_radius_lg)
            .border(1.0, theme.color_border_secondary);
    }
    if spec.flex_height {
        root = root.grow(1.0).h_full().min_h(0.0);
    }
    let _ = hex(0);
    spec.parts.apply_root(root, theme)
}
