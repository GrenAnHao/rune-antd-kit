//! Popup menu list, item rows, arrow, and surface builders for `Dropdown` backed by
//! `antd_primitives::primitives::menu`.

use std::time::Duration;

use rune::{Align, BoolHandler, El, ScrollSpec, Side, StateAccess, Transition, Tx, col, el, text};
use rune_headless::StrHandler;

use super::dropdown::{DropdownItem, DropdownPart};
use super::dropdown_menu::DropdownRtState;
use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::{
    MenuFocusState, MenuRow, MenuRowPalette, MenuSurfaceCard, PartModifiers, PopupSurface,
    menu_divider, menu_group_header,
};
use crate::theme::AntTheme;

#[allow(clippy::too_many_arguments)]
fn build_leaf_row(
    cx: &UiCtx,
    root_key: &str,
    row_key: String,
    item: DropdownItem,
    depth: usize,
    focus: &MenuFocusState,
    auto_close: bool,
    on_select: &Option<StrHandler>,
    effective_close: &rune::TxHandler,
) -> El {
    let theme = cx.theme();
    let icon_sz = if theme.compact { 12.0 } else { 14.0 };
    let kb_mode = focus.is_keyboard_mode();
    let is_active = focus.is_row_active(depth, &item.key);
    let pal = MenuRowPalette::dropdown(theme, item.selected, item.danger, item.disabled);
    let fg = pal.resolved_fg(is_active);
    let hover_fg = pal.hover_group_fg(is_active, item.disabled, kb_mode);

    let a11y_label = if item.label.trim().is_empty() {
        item.key.clone()
    } else {
        item.label.clone()
    };
    let mut row_b = MenuRow::new(row_key, pal)
        .role("menuitem")
        .label(a11y_label)
        .height(theme.control_height)
        .px(theme.padding_sm)
        .gap(theme.margin_xs)
        .radius(theme.border_radius_sm)
        .active(is_active)
        .suppress_hover(kb_mode)
        .disabled(item.disabled)
        .focusable(!item.disabled)
        .focus_ring_width(2.0);

    if let Some(ic) = item.icon {
        let mut ic_b = AntIcon::new(ic).size(icon_sz).color(fg);
        if let Some(hfg) = hover_fg {
            ic_b = ic_b.group_color(hfg);
        }
        row_b = row_b.child(ic_b.build(cx));
    }
    let lbl = if let Some(ref slot) = item.label_slot {
        slot.render_styled(cx, theme.font_base(), fg).grow(1.0)
    } else {
        let mut t = text(item.label).grow(1.0).font(theme.font_base()).color(fg);
        if let Some(hfg) = hover_fg {
            t = t.group_color(hfg);
        }
        t
    };
    row_b = row_b.child(lbl);

    if let Some(extra) = item.extra {
        let mut ex = text(extra).font(theme.font_sm()).color(if is_active && hover_fg.is_none() && item.danger {
            fg
        } else {
            theme.color_text_tertiary
        });
        if let Some(hfg) = hover_fg {
            ex = ex.group_color(hfg);
        }
        row_b = row_b.child(ex);
    } else if item.selected {
        row_b = row_b.child(
            AntIcon::new(&crate::icons::CHECK)
                .size(12.0)
                .color(theme.primary.base)
                .build(cx),
        );
    }

    let mut row_el = row_b.build(theme);
    if !item.disabled {
        let store_h = cx.store().clone();
        let scope_h = cx.scope().to_owned();
        let k_h = root_key.to_owned();
        let iid_h = item.key.clone();
        let item_key = item.key.clone();
        let on_sel = on_select.clone();
        let on_close = effective_close.clone();
        row_el = row_el
            .on_hover_change_handler(BoolHandler::from_erased(move |_, inside, tx| {
                if !inside {
                    store_h.update_in_place_silent(&scope_h, &k_h, DropdownRtState::default, |st| {
                        st.focus.on_row_hover_leave(&iid_h);
                    });
                    tx.live_only();
                    return;
                }
                let mut need_commit = false;
                let mut path_changed = false;
                store_h.update_in_place_silent(&scope_h, &k_h, DropdownRtState::default, |st| {
                    (need_commit, path_changed) =
                        st.focus.on_row_hover_enter(depth, &iid_h, false, true);
                });
                if !need_commit {
                    tx.live_only();
                } else {
                    store_h.update(&scope_h, &k_h, DropdownRtState::default, |_| {});
                    if !path_changed {
                        tx.instant();
                    }
                }
            }))
            .on_press(rune::TxHandler::from_erased(
                move |mut s: StateAccess<'_>, tx: &mut Tx| {
                    if let Some(sel) = &on_sel {
                        sel(s.reborrow(), &item_key, tx);
                    }
                    if auto_close {
                        on_close.call(s, tx);
                    }
                },
            ));
    }
    row_el
}

#[allow(clippy::too_many_arguments)]
fn build_submenu_row(
    cx: &UiCtx,
    root_key: &str,
    sub_key: &str,
    label: &str,
    item: &DropdownItem,
    depth: usize,
    focus: &MenuFocusState,
    leave_delay: f32,
) -> El {
    let theme = cx.theme();
    let icon_sz = if theme.compact { 12.0 } else { 14.0 };
    let kb_mode = focus.is_keyboard_mode();
    let is_active = focus.is_row_active(depth, sub_key) && !item.disabled;
    let is_open = focus.active_path.get(depth).is_some_and(|p| p == sub_key) && !item.disabled;
    let base_pal = MenuRowPalette::dropdown(theme, false, false, item.disabled);
    let pal = MenuRowPalette {
        fg: if !item.disabled && is_open {
            theme.primary.base
        } else {
            base_pal.fg
        },
        ..base_pal
    };
    let fg = pal.resolved_fg(is_active);

    let mut row_b = MenuRow::new(format!("{root_key}/sub-row-{sub_key}"), pal)
        .role("menuitem")
        .label(label.to_owned())
        .height(theme.control_height)
        .px(theme.padding_sm)
        .gap(theme.margin_xs)
        .radius(theme.border_radius_sm)
        .active(is_active)
        .suppress_hover(kb_mode)
        .has_popup_menu(true)
        .expanded(is_open)
        .disabled(item.disabled)
        .focusable(!item.disabled)
        .focus_ring_width(2.0);

    if let Some(ref ic) = item.icon {
        row_b = row_b.child(AntIcon::new(ic.clone()).size(icon_sz).color(fg).build(cx));
    }
    row_b = row_b
        .child(text(label.to_owned()).grow(1.0).font(theme.font_base()).color(fg))
        .child(
            AntIcon::new(&crate::icons::RIGHT)
                .size(10.0)
                .color(if item.disabled {
                    theme.color_text_disabled
                } else {
                    theme.color_text_tertiary
                })
                .build(cx),
        );

    let mut row_el = row_b.build(theme);
    if !item.disabled {
        let store_hov = cx.store().clone();
        let scope_hov = cx.scope().to_owned();
        let k_hov = root_key.to_owned();
        let sk_hov = sub_key.to_owned();

        let store_clk = store_hov.clone();
        let scope_clk = scope_hov.clone();
        let k_clk = k_hov.clone();
        let sk_clk = sk_hov.clone();

        row_el = row_el
            .hover_delays(
                Duration::from_secs_f32(0.04),
                Duration::from_secs_f32(leave_delay.max(0.05)),
            )
            .on_hover_change_handler(BoolHandler::from_erased(move |_, inside, tx| {
                let mut need_commit = false;
                let mut path_changed = false;
                store_hov.update_in_place_silent(&scope_hov, &k_hov, DropdownRtState::default, |st| {
                    if inside {
                        if !st.hovered_submenu_rows.contains(&sk_hov) {
                            st.hovered_submenu_rows.push(sk_hov.clone());
                        }
                        (need_commit, path_changed) =
                            st.focus.on_row_hover_enter(depth, &sk_hov, true, true);
                    } else {
                        st.hovered_submenu_rows.retain(|r| r != &sk_hov);
                        st.focus.on_row_hover_leave(&sk_hov);
                        if !st.hovered_submenu_cards.contains(&sk_hov)
                            && st.focus.active_path.get(depth).map(String::as_str)
                                == Some(sk_hov.as_str())
                        {
                            st.focus.active_path.truncate(depth);
                            need_commit = true;
                            path_changed = true;
                        }
                    }
                });
                if !need_commit {
                    tx.live_only();
                } else {
                    store_hov.update(&scope_hov, &k_hov, DropdownRtState::default, |_| {});
                    if !path_changed {
                        tx.instant();
                    }
                }
            }))
            .on_press(rune::TxHandler::any(move |_| {
                store_clk.update(&scope_clk, &k_clk, DropdownRtState::default, |st| {
                    if st.focus.active_path.get(depth).map(String::as_str) == Some(sk_clk.as_str())
                    {
                        st.focus.active_path.truncate(depth);
                    } else {
                        st.focus.active_path.truncate(depth);
                        st.focus.active_path.push(sk_clk.clone());
                    }
                });
            }));
    }
    row_el
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_menu_list(
    cx: &UiCtx,
    root_key: &str,
    items: Vec<DropdownItem>,
    item_key_prefix: &str,
    depth: usize,
    focus: &MenuFocusState,
    auto_close: bool,
    leave_delay: f32,
    on_select: &Option<StrHandler>,
    effective_close: &rune::TxHandler,
    parts: &PartModifiers<DropdownPart>,
) -> El {
    let theme = cx.theme();
    let mut list = col().w_full().min_w(152.0).gap(2.0);
    for (idx, item) in items.into_iter().enumerate() {
        if item.divider_before {
            let div = parts.apply_part(
                DropdownPart::Divider,
                menu_divider(
                    format!("{root_key}/{item_key_prefix}-div-{idx}"),
                    false,
                    theme.margin_xxs,
                    theme,
                ),
                theme,
            );
            list = list.child(div);
        }
        if item.is_group {
            let gt_inner = if let Some(ref slot) = item.label_slot {
                slot.render_styled(cx, theme.font_base(), theme.color_text_tertiary)
            } else {
                text(item.label)
                    .font(theme.font_base())
                    .color(theme.color_text_tertiary)
            };
            let gt = parts.apply_part(
                DropdownPart::GroupTitle,
                menu_group_header(
                    format!("{root_key}/{item_key_prefix}-grp-{idx}"),
                    gt_inner,
                    theme.padding_sm,
                    5.0,
                ),
                theme,
            );
            list = list.child(gt);
            let mut g_col = col().w_full().pl(theme.margin_xs).gap(2.0);
            for (gidx, child) in item.children.into_iter().enumerate() {
                if child.divider_before {
                    let div = parts.apply_part(
                        DropdownPart::Divider,
                        menu_divider(
                            format!("{root_key}/{item_key_prefix}-div-{idx}-{gidx}"),
                            false,
                            theme.margin_xxs,
                            theme,
                        ),
                        theme,
                    );
                    g_col = g_col.child(div);
                }
                let rkey = format!("{root_key}/{item_key_prefix}-{idx}-{gidx}");
                let leaf = build_leaf_row(
                    cx,
                    root_key,
                    rkey,
                    child,
                    depth,
                    focus,
                    auto_close,
                    on_select,
                    effective_close,
                );
                g_col = g_col.child(parts.apply_part(DropdownPart::Item, leaf, theme));
            }
            list = list.child(g_col);
        } else if !item.children.is_empty() {
            let sk = item.key.clone();
            let row_el =
                build_submenu_row(cx, root_key, &sk, &item.label, &item, depth, focus, leave_delay);
            list = list.child(parts.apply_part(DropdownPart::Item, row_el, theme));
        } else {
            let rkey = format!("{root_key}/{item_key_prefix}-{idx}");
            let leaf = build_leaf_row(
                cx,
                root_key,
                rkey,
                item,
                depth,
                focus,
                auto_close,
                on_select,
                effective_close,
            );
            list = list.child(parts.apply_part(DropdownPart::Item, leaf, theme));
        }
    }
    list
}

pub(super) fn build_dropdown_surface(
    side: Side,
    align: Align,
    point_at_center: bool,
    trigger_size: [f32; 2],
    theme: &AntTheme,
) -> PopupSurface {
    let horiz = matches!(side, Side::Top | Side::Bottom);
    let trig_span = trigger_size[if horiz { 0 } else { 1 }];
    let inset = if point_at_center && trig_span > 8.0 {
        (trig_span * 0.5).clamp(13.5, 132.0)
    } else if horiz {
        16.5
    } else {
        14.5
    };
    PopupSurface::elevated(side, align, theme).edge_inset(inset)
}

pub(super) fn build_menu_card(
    key: String,
    list: El,
    surface: Option<PopupSurface>,
    theme: &AntTheme,
    footer: Option<El>,
) -> El {
    let mut card = MenuSurfaceCard::new(key)
        .padding(theme.padding_xxs)
        .child(list.max_h(312.0).scroll(ScrollSpec { stick_bottom: false }));
    if let Some(surf) = surface {
        card = card.surface(surf);
    }
    if let Some(footer_el) = footer {
        card = card
            .child(el().w_full().h(1.0).my(theme.margin_xxs).fill(theme.color_split))
            .child(
                el().w_full()
                    .px(theme.padding_xs)
                    .py(theme.padding_xxs)
                    .child(footer_el),
            );
    }
    card.build(theme)
}

pub(super) fn slide_transition(side: Side) -> Transition {
    let (ox, oy) = match side {
        Side::Bottom => (0.0, -4.0),
        Side::Top => (0.0, 4.0),
        Side::Right => (-4.0, 0.0),
        Side::Left => (4.0, 0.0),
    };
    Transition::offset(ox, oy).combined(Transition::opacity())
}
