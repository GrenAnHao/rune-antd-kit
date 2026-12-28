use rune::{
    Anim, Cursor, El, Key, KeyHandler, Modifier, StateAccess, Tx, TxHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons::{CARET_DOWN, CARET_UP};
use antd_primitives::icons::AntIcon;
use antd_primitives::motion::slide_anim;
use antd_primitives::primitives::{PopupFrame, PopupWidthMode};
use antd_primitives::WidgetStore;
use antd_tokens::types::Placement;

use crate::locale::DesktopLocale;

use super::commands::{
    RibbonState, dispatch_command, render_groups_body, render_keytip_badge, state_key,
};
use super::{Ribbon, RibbonCollapseChangeFn, RibbonPart, RibbonTabChangeFn};

// Private tab-selection callback helper carrying controlled/uncontrolled ribbon wiring.
#[allow(clippy::too_many_arguments)]
fn select_tab(
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
    store: &WidgetStore,
    scope: &str,
    st_key: &str,
    ctrl_tab: &Option<String>,
    on_tab: &Option<RibbonTabChangeFn>,
    next_tab: &str,
    open_if_collapsed: bool,
) {
    if let Some(cur) = store.get::<RibbonState>(scope, st_key) {
        let next_popup = if open_if_collapsed && cur.collapsed {
            if cur.popup_open_tab.as_deref() == Some(next_tab) {
                None
            } else {
                Some(next_tab.to_owned())
            }
        } else {
            None
        };
        store.set(
            scope,
            st_key,
            RibbonState {
                active_tab: if ctrl_tab.is_none() { next_tab.to_owned() } else { cur.active_tab },
                popup_open_tab: next_popup,
                open_split_cmd: None,
                ..cur
            },
        );
    }
    if let Some(cb) = on_tab {
        cb(sa.reborrow(), next_tab.to_owned(), tx);
    }
}

fn toggle_collapse(
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
    store: &WidgetStore,
    scope: &str,
    st_key: &str,
    ctrl_collapsed: Option<bool>,
    on_collapse: &Option<RibbonCollapseChangeFn>,
) {
    let next_collapsed = if let Some(cur) = store.get::<RibbonState>(scope, st_key) {
        let toggled = !ctrl_collapsed.unwrap_or(cur.collapsed);
        store.set(
            scope,
            st_key,
            RibbonState {
                collapsed: if ctrl_collapsed.is_none() { toggled } else { cur.collapsed },
                popup_open_tab: None,
                open_split_cmd: None,
                ..cur
            },
        );
        toggled
    } else {
        true
    };
    if let Some(cb) = on_collapse {
        cb(sa.reborrow(), next_collapsed, tx);
    }
}

pub(crate) fn build_ribbon(rb: Ribbon, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let rl = &dl.ribbon;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let st_key = state_key(&rb.key);

    let first_tab = rb.tabs.first().map(|t| t.key.clone()).unwrap_or_default();
    let state = store.get_or_insert_with(&scope, &st_key, || RibbonState {
        active_tab: rb.default_active_tab.clone().unwrap_or_else(|| first_tab.clone()),
        collapsed: rb.default_collapsed,
        popup_open_tab: None,
        open_split_cmd: None,
        keytips_active: false,
    });
    let active_key = rb.active_tab.clone().unwrap_or_else(|| state.active_tab.clone());
    let is_collapsed = rb.collapsed.unwrap_or(state.collapsed);
    let ctrl_tab = rb.active_tab.clone();
    let ctrl_col = rb.collapsed;

    let mut sections: Vec<El> = Vec::new();
    if !rb.quick_access.is_empty() || rb.leading_slot.is_some() || rb.trailing_slot.is_some() {
        let mut qat_items: Vec<El> = Vec::new();
        for qc in &rb.quick_access {
            let mut qb = el()
                .key(format!("{}/qat-{}", rb.key, qc.key))
                .role("button")
                .label(qc.label.clone())
                .px(5.0)
                .py(3.0)
                .radius(theme.border_radius_sm)
                .focusable(!qc.disabled)
                .keyboard_focus_only()
                .cursor(if qc.disabled { Cursor::NotAllowed } else { Cursor::Pointer });
            if let Some(ic) = &qc.icon {
                qb = qb.child(
                    AntIcon::new(ic.clone())
                        .size(14.0)
                        .color(if qc.disabled { theme.color_text_disabled } else { theme.color_text })
                        .build(cx),
                );
            } else {
                qb = qb.child(text(&qc.label).font(theme.font_sm()).color(theme.color_text));
            }
            if !qc.disabled {
                qb = qb.hover_fill(theme.color_fill_tertiary);
                let (st_q, sc_q, sk_q, cb_q) = (
                    store.clone(),
                    scope.clone(),
                    st_key.clone(),
                    rb.on_command.clone(),
                );
                let qk = qc.key.clone();
                qb = qb.on_press(TxHandler::from_erased(move |sa, tx| {
                    dispatch_command(sa, tx, &st_q, &sc_q, &sk_q, &cb_q, &qk);
                }));
            }
            qat_items.push(qb);
        }
        let qat = row()
            .key(format!("{}/qat", rb.key))
            .role("toolbar")
            .label(rl.quick_access_aria.clone())
            .gap(2.0)
            .items_center()
            .children(qat_items);
        let qat = rb.parts.apply_part(RibbonPart::QuickAccess, qat, theme);

        let mut left_top = row().gap(8.0).items_center();
        if let Some(lead) = &rb.leading_slot {
            left_top = left_top.child(lead.clone().render_styled(cx, theme.font_base(), theme.color_text));
        }
        if !rb.quick_access.is_empty() {
            left_top = left_top.child(qat);
        }
        let mut right_top = row().gap(8.0).items_center().child(
            text(&rl.keytips_hint)
                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                .color(theme.color_text_tertiary),
        );
        if let Some(trail) = &rb.trailing_slot {
            right_top = right_top.child(trail.clone().render_styled(cx, theme.font_base(), theme.color_text));
        }
        let header_strip = row()
            .key(format!("{}/header-strip", rb.key))
            .w_full()
            .px(10.0)
            .py(4.0)
            .justify_between()
            .items_center()
            .fill(theme.color_bg_layout)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
            .child(left_top)
            .child(right_top);
        sections.push(rb.parts.apply_part(RibbonPart::HeaderStrip, header_strip, theme));
    }

    let tab_keys: Vec<String> = rb.tabs.iter().filter(|t| !t.disabled).map(|t| t.key.clone()).collect();
    let ink_anim = if theme.motion { slide_anim(theme) } else { Anim::INSTANT };
    let mut tab_els: Vec<El> = Vec::new();

    for tab in &rb.tabs {
        let is_active = if is_collapsed {
            state.popup_open_tab.as_deref() == Some(tab.key.as_str())
        } else {
            tab.key == active_key
        };
        let mut lbl = text(&tab.label)
            .font(if is_active { theme.font_strong() } else { theme.font_base() })
            .color(if tab.disabled {
                theme.color_text_disabled
            } else if is_active {
                theme.primary.text
            } else {
                theme.color_text
            });
        if state.keytips_active
            && let Some(tip) = &tab.keytip {
                lbl = row()
                    .gap(4.0)
                    .items_center()
                    .child(lbl)
                    .child(render_keytip_badge(&rb.key, &format!("tab-{}", tab.key), tip, theme, &rb.parts));
            }
        let mut ind_slot = el().w_full().h(2.0);
        if is_active {
            let mut ind = el()
                .key(format!("{}/ink-{}", rb.key, tab.key))
                .matched(format!("ribbon-ink:{}", rb.key))
                .matched_motion(ink_anim)
                .w_full()
                .h(2.0)
                .radius(1.0)
                .fill(theme.primary.base)
                .inert();
            if theme.motion {
                ind = ind.animated_changes();
            }
            ind_slot = ind_slot.child(rb.parts.apply_part(RibbonPart::TabIndicator, ind, theme));
        }

        let mut tab_btn = col()
            .key(format!("{}/tab-{}", rb.key, tab.key))
            .role("tab")
            .label(tab.label.clone())
            .px(12.0)
            .pt(6.0)
            .gap(4.0)
            .items_center()
            .focusable(!tab.disabled)
            .keyboard_focus_only()
            .cursor(if tab.disabled { Cursor::NotAllowed } else { Cursor::Pointer })
            .child(lbl)
            .child(ind_slot);

        if !tab.disabled {
            tab_btn = tab_btn.hover_fill(theme.color_fill_tertiary);
            let (st_p, sc_p, sk_p, ct_p, ot_p, tk_p) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                ctrl_tab.clone(),
                rb.on_tab_change.clone(),
                tab.key.clone(),
            );
            tab_btn = tab_btn.on_press(TxHandler::from_erased(move |sa, tx| {
                select_tab(sa, tx, &st_p, &sc_p, &sk_p, &ct_p, &ot_p, &tk_p, true);
            }));

            let (st_d, sc_d, sk_d, oc_d) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                rb.on_collapse_change.clone(),
            );
            let was_collapsed = is_collapsed;
            tab_btn = tab_btn.on_double_press(TxHandler::from_erased(move |sa, tx| {
                if !was_collapsed {
                    toggle_collapse(sa, tx, &st_d, &sc_d, &sk_d, ctrl_col, &oc_d);
                }
            }));

            let (st_k, sc_k, sk_k, ct_k, ot_k, rbk) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                ctrl_tab.clone(),
                rb.on_tab_change.clone(),
                rb.key.clone(),
            );
            let all_tabs = tab_keys.clone();
            let cur_tk = tab.key.clone();
            tab_btn = tab_btn.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                if all_tabs.is_empty() {
                    return false;
                }
                let idx = all_tabs.iter().position(|k| k == &cur_tk).unwrap_or(0);
                let next_idx = match ev.key {
                    Key::Right => (idx + 1) % all_tabs.len(),
                    Key::Left => (idx + all_tabs.len() - 1) % all_tabs.len(),
                    _ => return false,
                };
                let next_key = &all_tabs[next_idx];
                select_tab(sa, tx, &st_k, &sc_k, &sk_k, &ct_k, &ot_k, next_key, false);
                tx.focus(format!("{rbk}/tab-{next_key}"), true);
                true
            }));
        }
        tab_els.push(rb.parts.apply_part(RibbonPart::Tab, tab_btn, theme));
    }

    let collapse_lbl = if is_collapsed { rl.pin_ribbon.clone() } else { rl.collapse_ribbon.clone() };
    let (st_c, sc_c, sk_c, oc_c) = (
        store.clone(),
        scope.clone(),
        st_key.clone(),
        rb.on_collapse_change.clone(),
    );
    let collapse_btn = el()
        .key(format!("{}/collapse-btn", rb.key))
        .role("button")
        .label(collapse_lbl)
        .size(26.0, 26.0)
        .center()
        .radius(theme.border_radius_sm)
        .hover_fill(theme.color_fill_tertiary)
        .focusable(true)
        .keyboard_focus_only()
        .cursor(Cursor::Pointer)
        .child(
            AntIcon::new(if is_collapsed { &CARET_DOWN } else { &CARET_UP })
                .size(12.0)
                .color(theme.color_text_secondary)
                .build(cx),
        )
        .on_press(TxHandler::from_erased(move |sa, tx| {
            toggle_collapse(sa, tx, &st_c, &sc_c, &sk_c, ctrl_col, &oc_c);
        }));
    let collapse_btn = rb.parts.apply_part(RibbonPart::CollapseButton, collapse_btn, theme);

    let tab_strip_key = format!("{}/tab-strip", rb.key);
    let tab_strip = PopupFrame::attach_trigger_width_observer(
        row()
            .key(tab_strip_key.clone())
            .role("tablist")
            .label(rl.tabs_aria.clone())
            .w_full()
            .px(8.0)
            .justify_between()
            .items_center()
            .fill(theme.color_bg_container)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
            .child(row().gap(2.0).items_center().children(tab_els))
            .child(collapse_btn),
        cx,
        &tab_strip_key,
        state.popup_open_tab.is_some(),
    );
    sections.push(rb.parts.apply_part(RibbonPart::TabStrip, tab_strip, theme));

    if !is_collapsed {
        if let Some(tab) = rb.tabs.iter().find(|t| t.key == active_key).or_else(|| rb.tabs.first()) {
            sections.push(render_groups_body(
                cx,
                &rb,
                tab,
                format!("{}/body", rb.key),
                &st_key,
                state.keytips_active,
                state.open_split_cmd.as_deref(),
            ));
        }
    } else if let Some(pop_tab_key) = &state.popup_open_tab
        && let Some(tab) = rb.tabs.iter().find(|t| &t.key == pop_tab_key) {
            let (st_pc, sc_pc, sk_pc) = (store.clone(), scope.clone(), st_key.clone());
            let close_popup = TxHandler::from_erased(move |_, _| {
                if let Some(cur) = st_pc.get::<RibbonState>(&sc_pc, &sk_pc) {
                    st_pc.set(&sc_pc, &sk_pc, RibbonState { popup_open_tab: None, open_split_cmd: None, ..cur });
                }
            });
            let mut dismiss = antd_primitives::primitives::PopupDismiss::new(
                format!("{}/popup-scrim", rb.key),
                close_popup.clone(),
            )
            .protect_popup(format!("{}/popup", rb.key))
            .protect_trigger(format!("{}/tab-{}", rb.key, tab.key));
            if let Some(ref split_cmd) = state.open_split_cmd {
                dismiss = dismiss.protect_popup(format!("{}/split-menu-{split_cmd}", rb.key));
            }
            dismiss.push(cx);
            let body = render_groups_body(
                cx,
                &rb,
                tab,
                format!("{}/popup-body", rb.key),
                &st_key,
                state.keytips_active,
                state.open_split_cmd.as_deref(),
            );
            let card = PopupFrame::new(format!("{}/popup", rb.key), &tab_strip_key)
                .placement(Placement::BottomLeft)
                .width_mode(PopupWidthMode::MatchTrigger)
                .fallback_width(640.0)
                .padding(4.0)
                .focus_return(format!("{}/tab-{}", rb.key, tab.key))
                .on_close(close_popup)
                .child(body)
                .build(cx);
            cx.push_popup(card);
        }

    let (st_kl, sc_kl, sk_kl, ct_kl, ot_kl, oc_kl) = (
        store,
        scope,
        st_key,
        ctrl_tab,
        rb.on_tab_change,
        rb.on_command,
    );
    let tab_tips: Vec<(String, String)> = rb
        .tabs
        .iter()
        .filter(|t| !t.disabled)
        .filter_map(|t| t.keytip.clone().map(|tip| (tip.to_uppercase(), t.key.clone())))
        .collect();
    let tab_cmd_tips: Vec<(String, Vec<(String, String)>)> = rb
        .tabs
        .iter()
        .map(|t| {
            let cmds = t
                .groups
                .iter()
                .flat_map(|g| g.commands.iter())
                .filter(|c| !c.disabled)
                .filter_map(|c| c.keytip.clone().map(|tip| (tip.to_uppercase(), c.key.clone())))
                .collect();
            (t.key.clone(), cmds)
        })
        .collect();

    let root = col()
        .key(rb.key.clone())
        .w_full()
        .radius(theme.border_radius)
        .border(1.0, theme.color_border_secondary)
        .clip_x()
        .children(sections)
        .key_layer_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            let Some(cur) = st_kl.get::<RibbonState>(&sc_kl, &sk_kl) else { return false };
            match &ev.key {
                Key::Function(10)
                | Key::Modifier {
                    modifier: Modifier::AltLeft | Modifier::AltRight,
                    pressed: true,
                } => {
                    st_kl.set(&sc_kl, &sk_kl, RibbonState { keytips_active: !cur.keytips_active, ..cur });
                    true
                }
                Key::Escape if cur.keytips_active => {
                    st_kl.set(&sc_kl, &sk_kl, RibbonState { keytips_active: false, ..cur });
                    true
                }
                Key::Text(ch) if cur.keytips_active || ev.mods.alt => {
                    let needle = ch.to_uppercase();
                    let cur_tab_key = ct_kl.as_deref().unwrap_or(cur.active_tab.as_str());
                    if let Some((_, cmds)) = tab_cmd_tips.iter().find(|(tk, _)| tk == cur_tab_key)
                        && let Some((_, cmd_key)) = cmds.iter().find(|(tip, _)| tip == &needle) {
                            dispatch_command(sa, tx, &st_kl, &sc_kl, &sk_kl, &oc_kl, cmd_key);
                            return true;
                        }
                    if let Some((_, next_tab)) = tab_tips.iter().find(|(tip, _)| tip == &needle) {
                        select_tab(sa, tx, &st_kl, &sc_kl, &sk_kl, &ct_kl, &ot_kl, next_tab, true);
                        return true;
                    }
                    false
                }
                _ => false,
            }
        }));
    let root = rb.parts.apply_part(RibbonPart::Root, root, theme);
    rb.parts.apply_root(root, theme)
}
