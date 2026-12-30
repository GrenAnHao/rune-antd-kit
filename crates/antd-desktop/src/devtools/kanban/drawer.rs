//! Inline card detail / edit drawer for [`KanbanBoard`].

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use rune::{
    Cursor, El, InputPressHandler, KeyHandler, TextStyle, TxHandler, col, el, row, text, text_input,
};

use super::{KanbanBoardPart, KanbanChangeFn, KanbanColumn, KanbanPriority, KanbanUiState};
use crate::devtools::{dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::DesktopLocale;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_card_drawer(
    key: &str,
    card_id: &str,
    cols: &[KanbanColumn],
    ui: &KanbanUiState,
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    on_change: Option<&KanbanChangeFn>,
    parts: &antd_primitives::primitives::PartModifiers<KanbanBoardPart>,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let bg = dev_surface(theme);
    let rec = dev_recessed(theme);

    let field_label = |s: &str| {
        text(s.to_owned())
            .font(TextStyle::new(10.5, 600.0).lh(14.0))
            .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
    };

    // Title
    let title_key = format!("{key}/drawer-title");
    let title_focus = title_key.clone();
    let st_t = store.clone();
    let sc_t = scope.to_owned();
    let k_t = key.to_owned();
    let title_in = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{key}/drawer-title-chrome"),
            height: 28.0,
            disabled: false,
            read_only: false,
            status: None,
            focused: None,
        },
        build_inline_text_input(
            cx,
            title_key,
            loc.kanban_field_title.clone(),
            &ui.drawer_title,
            theme.font_sm(),
            Some(loc.kanban_field_title.as_str()),
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&title_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
            let mut handled = false;
            st_t.update(&sc_t, &k_t, KanbanUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.drawer_title, ev) {
                    tx.instant();
                    handled = true;
                }
            });
            handled
        })),
    );

    // Description (multi-line)
    let desc_key = format!("{key}/drawer-desc");
    let desc_focus = desc_key.clone();
    let st_d = store.clone();
    let sc_d = scope.to_owned();
    let k_d = key.to_owned();
    let desc_in = el()
        .w_full()
        .min_h(72.0)
        .padding(8.0)
        .radius(theme.border_radius_sm)
        .fill(rec)
        .border(1.0, theme.color_border_secondary)
        .child({
            let desc_init = cx.resolve_pooled_text_edit(&desc_key, &ui.drawer_desc);
            let pool_lens = cx.pooled_text_edit_lens(&desc_key, desc_init.clone());
            let mut f = text_input(&desc_init, theme.font_sm())
                .key(desc_key.clone())
                .label(loc.kanban_field_desc.clone())
                .w_full()
                .min_h(56.0)
                .color(ensure_dev_aa(theme.color_text, rec, theme.dark))
                .caret(theme.color_text, theme.primary.base.alpha(0.24))
                .placeholder(loc.kanban_field_desc.clone(), theme.color_text_placeholder);
            if let Some(lens) = pool_lens {
                let lc = lens.clone();
                f = f
                    .on_edit_handler(lens)
                    .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                        tx.focus(&desc_focus, false);
                        false
                    }))
                    .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                        if let Some(ed) = lc.try_call(sa.reborrow()) {
                            let snap = ed.clone();
                            st_d.update(&sc_d, &k_d, KanbanUiState::default, |u| {
                                u.drawer_desc = snap;
                            });
                            tx.instant();
                        }
                    }));
            } else {
                f = f
                    .focusable(true)
                    .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                        tx.focus(&desc_focus, false);
                        true
                    }))
                    .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
                        let mut handled = false;
                        st_d.update(&sc_d, &k_d, KanbanUiState::default, |u| {
                            if crate::devtools::text_edit_step(&mut u.drawer_desc, ev) {
                                tx.instant();
                                handled = true;
                            }
                        });
                        handled
                    }));
            }
            f
        });

    // Priority pills
    let mut prio_row = row().gap(5.0).flex_wrap().center_y();
    for p in KanbanPriority::ALL {
        let lbl = match p {
            KanbanPriority::Urgent => loc.kanban_priority_urgent.clone(),
            KanbanPriority::High => loc.kanban_priority_high.clone(),
            KanbanPriority::Medium => loc.kanban_priority_medium.clone(),
            KanbanPriority::Low => loc.kanban_priority_low.clone(),
        };
        let active = ui.drawer_prio == p;
        let pc = p.color(theme.dark);
        let fill = if active {
            alpha_over(pc.alpha(if theme.dark { 0.24 } else { 0.14 }), bg)
        } else {
            rec
        };
        let fg = if active {
            ensure_dev_aa(pc, fill, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text_secondary, fill, theme.dark)
        };
        let st_p = store.clone();
        let sc_p = scope.to_owned();
        let k_p = key.to_owned();
        prio_row = prio_row.child(
            el().key(format!("{key}/drawer-prio-{}", p.slug()))
                .role("button")
                .label(lbl.clone())
                .checked(active)
                .px(8.0)
                .h(24.0)
                .radius(theme.border_radius_sm)
                .fill(fill)
                .border(1.0, if active { pc.alpha(0.65) } else { theme.color_border_secondary })
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(TxHandler::from_erased(move |_, _tx| {
                    st_p.update(&sc_p, &k_p, KanbanUiState::default, |u| {
                        u.drawer_prio = p;
                    });
                }))
                .child(
                    text(lbl)
                        .font(TextStyle::new(10.5, 600.0).lh(13.0))
                        .color(fg),
                ),
        );
    }

    // Tag + Assignee
    let tag_key = format!("{key}/drawer-tag");
    let tag_focus = tag_key.clone();
    let st_tg = store.clone();
    let sc_tg = scope.to_owned();
    let k_tg = key.to_owned();
    let tag_in = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{key}/drawer-tag-chrome"),
            height: 26.0,
            disabled: false,
            read_only: false,
            status: None,
            focused: None,
        },
        build_inline_text_input(
            cx,
            tag_key,
            loc.kanban_field_tag.clone(),
            &ui.drawer_tag,
            theme.font_sm(),
            Some(loc.kanban_field_tag.as_str()),
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&tag_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
            let mut handled = false;
            st_tg.update(&sc_tg, &k_tg, KanbanUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.drawer_tag, ev) {
                    tx.instant();
                    handled = true;
                }
            });
            handled
        })),
    );

    let asg_key = format!("{key}/drawer-assignee");
    let asg_focus = asg_key.clone();
    let st_as = store.clone();
    let sc_as = scope.to_owned();
    let k_as = key.to_owned();
    let asg_in = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{key}/drawer-assignee-chrome"),
            height: 26.0,
            disabled: false,
            read_only: false,
            status: None,
            focused: None,
        },
        build_inline_text_input(
            cx,
            asg_key,
            loc.kanban_field_assignee.clone(),
            &ui.drawer_assignee,
            theme.font_sm(),
            Some(loc.kanban_field_assignee.as_str()),
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&asg_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |_, ev, tx| {
            let mut handled = false;
            st_as.update(&sc_as, &k_as, KanbanUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.drawer_assignee, ev) {
                    tx.instant();
                    handled = true;
                }
            });
            handled
        })),
    );

    // Actions: Save / Delete / Close
    let st_sv = store.clone();
    let sc_sv = scope.to_owned();
    let k_sv = key.to_owned();
    let cid_sv = card_id.to_owned();
    let cols_sv = cols.to_vec();
    let on_ch_sv = on_change.cloned();

    let st_del = store.clone();
    let sc_del = scope.to_owned();
    let k_del = key.to_owned();
    let cid_del = card_id.to_owned();
    let cols_del = cols.to_vec();
    let on_ch_del = on_change.cloned();

    let st_cl = store.clone();
    let sc_cl = scope.to_owned();
    let k_cl = key.to_owned();

    let del_bg = alpha_over(theme.error.base.alpha(if theme.dark { 0.18 } else { 0.10 }), bg);

    parts.apply_part(KanbanBoardPart::Drawer, col()
            .key(format!("{key}/card-drawer"))
            .w(256.0)
            .shrink_by(0.0)
            .padding(12.0)
            .gap(9.0)
            .fill(bg)
            .border_sides([0.0, 0.0, 0.0, 1.0], theme.color_split)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .pb(6.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                    .child(
                        text(loc.kanban_drawer_title.clone())
                            .font(TextStyle::new(12.5, 600.0).lh(16.0))
                            .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
                    )
                    .child(
                        el().key(format!("{key}/drawer-close"))
                            .role("button")
                            .label(loc.kanban_close.clone())
                            .w(22.0)
                            .h(22.0)
                            .radius(theme.border_radius_xs)
                            .center()
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .on_press(TxHandler::from_erased(move |_, _tx| {
                                st_cl.update(&sc_cl, &k_cl, KanbanUiState::default, |u| {
                                    u.selected_card_id = None;
                                });
                            }))
                            .child(
                                AntIcon::new(&core_icons::CLOSE)
                                    .size(12.0)
                                    .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
                                    .build(cx),
                            ),
                    ),
            )
            .child(col().gap(4.0).child(field_label(&loc.kanban_field_title)).child(title_in))
            .child(col().gap(4.0).child(field_label(&loc.kanban_field_desc)).child(desc_in))
            .child(col().gap(4.0).child(field_label(&loc.kanban_field_priority)).child(prio_row))
            .child(
                row()
                    .gap(8.0)
                    .child(col().grow(1.0).min_w(0.0).gap(4.0).child(field_label(&loc.kanban_field_tag)).child(tag_in))
                    .child(col().w(84.0).gap(4.0).child(field_label(&loc.kanban_field_assignee)).child(asg_in)),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .pt(6.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
                    .child(
                        el().key(format!("{key}/drawer-delete"))
                            .role("button")
                            .label(loc.kanban_delete_card.clone())
                            .px(9.0)
                            .h(26.0)
                            .radius(theme.border_radius_sm)
                            .fill(del_bg)
                            .border(1.0, theme.error.base.alpha(0.45))
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center()
                            .on_press(TxHandler::from_erased(move |sa, tx| {
                                let mut emitted = None;
                                st_del.update(&sc_del, &k_del, KanbanUiState::default, |u| {
                                    let mut cur = u.columns.clone().unwrap_or_else(|| cols_del.clone());
                                    for c in &mut cur {
                                        c.cards.retain(|x| x.id != cid_del);
                                    }
                                    u.selected_card_id = None;
                                    emitted = Some(cur.clone());
                                    u.columns = Some(cur);
                                });
                                if let (Some(next), Some(cb)) = (emitted, &on_ch_del) {
                                    cb(sa, next, tx);
                                }
                            }))
                            .child(
                                text(loc.kanban_delete_card.clone())
                                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                    .color(ensure_dev_aa(theme.error.base, del_bg, theme.dark)),
                            ),
                    )
                    .child(
                        el().key(format!("{key}/drawer-save"))
                            .role("button")
                            .label(loc.kanban_save.clone())
                            .px(12.0)
                            .h(26.0)
                            .radius(theme.border_radius_sm)
                            .fill(antd_tokens::types::hex(0x0958D9))
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center()
                            .on_press(TxHandler::from_erased(move |sa, tx| {
                                let mut emitted = None;
                                st_sv.update(&sc_sv, &k_sv, KanbanUiState::default, |u| {
                                    let mut cur = u.columns.clone().unwrap_or_else(|| cols_sv.clone());
                                    let new_t = u.drawer_title.text.trim().to_owned();
                                    let new_d = u.drawer_desc.text.trim().to_owned();
                                    let new_tag = u.drawer_tag.text.trim().to_owned();
                                    let new_asg = u.drawer_assignee.text.trim().to_owned();
                                    for c in &mut cur {
                                        if let Some(card) = c.cards.iter_mut().find(|x| x.id == cid_sv) {
                                            if !new_t.is_empty() {
                                                card.title = new_t.clone();
                                            }
                                            card.description = (!new_d.is_empty()).then_some(new_d.clone());
                                            card.priority = u.drawer_prio;
                                            card.tag = (!new_tag.is_empty()).then_some(new_tag.clone());
                                            card.assignee = (!new_asg.is_empty()).then_some(new_asg.clone());
                                        }
                                    }
                                    emitted = Some(cur.clone());
                                    u.columns = Some(cur);
                                });
                                if let (Some(next), Some(cb)) = (emitted, &on_ch_sv) {
                                    cb(sa, next, tx);
                                }
                            }))
                            .child(
                                text(loc.kanban_save.clone())
                                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                    .color(ensure_dev_aa(rune::Color::WHITE, antd_tokens::types::hex(0x0958D9), true)),
                            ),
                    ),
            ), theme)
}
