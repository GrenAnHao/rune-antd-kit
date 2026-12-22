use rune::{Color, Cursor, El, StateAccess, Tx, TxHandler, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons::CARET_DOWN;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{PartModifiers, PopupFrame, PopupWidthMode};
use antd_primitives::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::Placement;

use crate::locale::DesktopLocale;

use super::{
    Ribbon, RibbonCommand, RibbonCommandFn, RibbonCommandKind, RibbonGroup, RibbonMenuItem,
    RibbonPart, RibbonTab,
};

#[derive(Clone, Debug)]
pub(super) struct RibbonState {
    pub(super) active_tab: String,
    pub(super) collapsed: bool,
    pub(super) popup_open_tab: Option<String>,
    pub(super) open_split_cmd: Option<String>,
    pub(super) keytips_active: bool,
}

pub(super) fn state_key(key: &str) -> String {
    format!("{key}::ribbon")
}

pub(super) fn render_keytip_badge(
    rb_key: &str,
    suffix: &str,
    tip: &str,
    theme: &AntTheme,
    parts: &PartModifiers<RibbonPart>,
) -> El {
    let badge = el()
        .key(format!("{rb_key}/keytip-{suffix}"))
        .px(4.0)
        .py(1.0)
        .radius(3.0)
        .fill(theme.color_bg_spotlight)
        .inert()
        .child(text(tip).font(theme.font_tabular(10.0)).color(Color::WHITE));
    parts.apply_part(RibbonPart::KeyTip, badge, theme)
}

pub(super) fn dispatch_command(
    mut sa: StateAccess<'_>,
    tx: &mut Tx,
    store: &WidgetStore,
    scope: &str,
    st_key: &str,
    on_command: &Option<RibbonCommandFn>,
    cmd_key: &str,
) {
    if let Some(cur) = store.get::<RibbonState>(scope, st_key) {
        store.set(
            scope,
            st_key,
            RibbonState {
                popup_open_tab: None,
                open_split_cmd: None,
                keytips_active: false,
                ..cur
            },
        );
    }
    if let Some(cb) = on_command {
        cb(sa.reborrow(), cmd_key.to_owned(), tx);
    }
}

fn render_split_menu(
    cx: &UiCtx,
    rb: &Ribbon,
    cmd_key: &str,
    items: &[RibbonMenuItem],
    st_key: &str,
) {
    let theme = cx.theme();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let anchor_key = format!("{}/split-trigger-{cmd_key}", rb.key);

    let (st_sc, sc_sc, sk_sc) = (store.clone(), scope.clone(), st_key.to_owned());
    let close_tx = TxHandler::from_erased(move |_, _| {
        if let Some(cur) = st_sc.get::<RibbonState>(&sc_sc, &sk_sc) {
            st_sc.set(&sc_sc, &sk_sc, RibbonState { open_split_cmd: None, ..cur });
        }
    });
    antd_primitives::primitives::PopupDismiss::new(
        format!("{}/split-scrim-{cmd_key}", rb.key),
        close_tx.clone(),
    )
    .protect_popup(format!("{}/split-menu-{cmd_key}", rb.key))
    .protect_trigger(anchor_key.clone())
    .push(cx);

    let menu_items: Vec<El> = items
        .iter()
        .map(|item| {
            let mut line = row()
                .key(format!("{}/menu-item-{}", rb.key, item.key))
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .items_center()
                .justify_between()
                .radius(theme.border_radius_sm)
                .focusable(!item.disabled)
                .keyboard_focus_only()
                .cursor(if item.disabled { Cursor::NotAllowed } else { Cursor::Pointer });
            let mut left = row().gap(8.0).items_center();
            if let Some(ic) = &item.icon {
                left = left.child(
                    AntIcon::new(ic.clone())
                        .size(14.0)
                        .color(theme.color_text_secondary)
                        .build(cx),
                );
            }
            left = left.child(
                text(&item.label)
                    .font(theme.font_sm())
                    .color(if item.disabled { theme.color_text_disabled } else { theme.color_text }),
            );
            line = line.child(left);
            if let Some(sc) = &item.shortcut {
                line = line.child(
                    text(sc)
                        .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                        .color(theme.color_text_tertiary),
                );
            }
            if !item.disabled {
                line = line.hover_fill(theme.color_fill_tertiary);
                let (st_i, sc_i, sk_i, cb_i) = (
                    store.clone(),
                    scope.clone(),
                    st_key.to_owned(),
                    rb.on_command.clone(),
                );
                let ik = item.key.clone();
                line = line.on_press(TxHandler::from_erased(move |sa, tx| {
                    dispatch_command(sa, tx, &st_i, &sc_i, &sk_i, &cb_i, &ik);
                }));
            }
            line
        })
        .collect();

    let card = PopupFrame::new(format!("{}/split-menu-{cmd_key}", rb.key), &anchor_key)
        .placement(Placement::BottomLeft)
        .width_mode(PopupWidthMode::FitContent)
        .min_width(150.0)
        .padding(4.0)
        .role("menu")
        .focus_return(anchor_key)
        .on_close(close_tx)
        .children(menu_items)
        .build(cx);
    cx.push_popup(card);
}

fn render_command_btn(
    cx: &UiCtx,
    rb: &Ribbon,
    cmd: &RibbonCommand,
    st_key: &str,
    keytips_active: bool,
    open_split_cmd: Option<&str>,
) -> El {
    let theme = cx.theme();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let dl = cx.locale_ext::<DesktopLocale>();
    let rl = &dl.ribbon;

    let mut btn = match &cmd.kind {
        RibbonCommandKind::Slot(slot) => {
            return el()
                .key(format!("{}/cmd-{}", rb.key, cmd.key))
                .child(slot.clone().render_styled(cx, theme.font_sm(), theme.color_text));
        }
        RibbonCommandKind::Large => {
            let mut inner = col()
                .key(format!("{}/cmd-{}", rb.key, cmd.key))
                .role("button")
                .label(cmd.label.clone())
                .w(64.0)
                .h(58.0)
                .px(6.0)
                .py(4.0)
                .gap(4.0)
                .center()
                .radius(theme.border_radius_sm)
                .fill(if cmd.selected { theme.primary.bg } else { Color::TRANSPARENT })
                .focusable(!cmd.disabled)
                .keyboard_focus_only()
                .cursor(if cmd.disabled { Cursor::NotAllowed } else { Cursor::Pointer });
            if let Some(ic) = &cmd.icon {
                let c = if cmd.disabled {
                    theme.color_text_disabled
                } else if cmd.selected {
                    theme.primary.base
                } else {
                    theme.color_text
                };
                inner = inner.child(AntIcon::new(ic.clone()).size(20.0).color(c).build(cx));
            }
            inner = inner.child(
                text(&cmd.label)
                    .font(theme.font_sm())
                    .color(if cmd.disabled { theme.color_text_disabled } else { theme.color_text })
                    .truncate(),
            );
            inner
        }
        RibbonCommandKind::Compact => {
            let mut inner = row()
                .key(format!("{}/cmd-{}", rb.key, cmd.key))
                .role("button")
                .label(cmd.label.clone())
                .h(20.0)
                .px(6.0)
                .gap(5.0)
                .items_center()
                .radius(theme.border_radius_sm)
                .fill(if cmd.selected { theme.primary.bg } else { Color::TRANSPARENT })
                .focusable(!cmd.disabled)
                .keyboard_focus_only()
                .cursor(if cmd.disabled { Cursor::NotAllowed } else { Cursor::Pointer });
            if let Some(ic) = &cmd.icon {
                let c = if cmd.disabled {
                    theme.color_text_disabled
                } else if cmd.selected {
                    theme.primary.base
                } else {
                    theme.color_text_secondary
                };
                inner = inner.child(AntIcon::new(ic.clone()).size(13.0).color(c).build(cx));
            }
            if !cmd.label.is_empty() {
                inner = inner.child(
                    text(&cmd.label)
                        .font(theme.font_sm())
                        .color(if cmd.disabled { theme.color_text_disabled } else { theme.color_text }),
                );
            }
            inner
        }
        RibbonCommandKind::Split { items } => {
            let is_open = open_split_cmd == Some(cmd.key.as_str());
            if is_open && !cmd.disabled {
                render_split_menu(cx, rb, &cmd.key, items, st_key);
            }
            let mut top_btn = col()
                .key(format!("{}/cmd-{}", rb.key, cmd.key))
                .role("button")
                .label(cmd.label.clone())
                .w_full()
                .grow(1.0)
                .center()
                .radius(theme.border_radius_sm)
                .focusable(!cmd.disabled)
                .keyboard_focus_only()
                .cursor(if cmd.disabled { Cursor::NotAllowed } else { Cursor::Pointer });
            if let Some(ic) = &cmd.icon {
                top_btn = top_btn.child(
                    AntIcon::new(ic.clone())
                        .size(20.0)
                        .color(if cmd.disabled { theme.color_text_disabled } else { theme.color_text })
                        .build(cx),
                );
            }
            if !cmd.disabled {
                top_btn = top_btn.hover_fill(theme.color_fill_tertiary);
                let (st_t, sc_t, sk_t, cb_t) = (
                    store.clone(),
                    scope.clone(),
                    st_key.to_owned(),
                    rb.on_command.clone(),
                );
                let ck = cmd.key.clone();
                top_btn = top_btn.on_press(TxHandler::from_erased(move |sa, tx| {
                    dispatch_command(sa, tx, &st_t, &sc_t, &sk_t, &cb_t, &ck);
                }));
            }
            let mut drop_btn = row()
                .key(format!("{}/split-trigger-{}", rb.key, cmd.key))
                .role("button")
                .label(format!("{} {}", cmd.label, rl.more_commands))
                .w_full()
                .px(4.0)
                .py(2.0)
                .gap(3.0)
                .center()
                .radius(theme.border_radius_sm)
                .focusable(!cmd.disabled)
                .keyboard_focus_only()
                .cursor(if cmd.disabled { Cursor::NotAllowed } else { Cursor::Pointer })
                .child(
                    text(&cmd.label)
                        .font(theme.font_sm())
                        .color(if cmd.disabled { theme.color_text_disabled } else { theme.color_text }),
                )
                .child(AntIcon::new(&CARET_DOWN).size(9.0).color(theme.color_text_tertiary).build(cx));
            if !cmd.disabled {
                drop_btn = drop_btn.hover_fill(theme.color_fill_tertiary);
                let (st_s, sc_s, sk_s) = (store, scope, st_key.to_owned());
                let ck = cmd.key.clone();
                drop_btn = drop_btn.on_press(TxHandler::from_erased(move |_, _| {
                    if let Some(cur) = st_s.get::<RibbonState>(&sc_s, &sk_s) {
                        let next = if cur.open_split_cmd.as_deref() == Some(ck.as_str()) {
                            None
                        } else {
                            Some(ck.clone())
                        };
                        st_s.set(&sc_s, &sk_s, RibbonState { open_split_cmd: next, ..cur });
                    }
                }));
            }
            let mut wrap = col()
                .w(66.0)
                .h(58.0)
                .py(5.0)
                .gap(2.0)
                .items_center()
                .justify_center()
                .child(top_btn)
                .child(drop_btn);
            if keytips_active {
                if let Some(tip) = &cmd.keytip {
                    wrap = wrap.child(
                        el()
                            .pin(Some(2.0), Some(2.0), None, None)
                            .inert()
                            .child(render_keytip_badge(&rb.key, &format!("cmd-{}", cmd.key), tip, theme, &rb.parts)),
                    );
                }
            }
            return rb.parts.apply_part(RibbonPart::Command, wrap, theme);
        }
    };

    if !cmd.disabled {
        btn = btn.hover_fill(if cmd.selected { theme.primary.bg_hover } else { theme.color_fill_tertiary });
        let (st_b, sc_b, sk_b, cb_b) = (store, scope, st_key.to_owned(), rb.on_command.clone());
        let ck = cmd.key.clone();
        btn = btn.on_press(TxHandler::from_erased(move |sa, tx| {
            dispatch_command(sa, tx, &st_b, &sc_b, &sk_b, &cb_b, &ck);
        }));
    }
    if keytips_active {
        if let Some(tip) = &cmd.keytip {
            btn = btn.child(
                el()
                    .pin(Some(2.0), Some(2.0), None, None)
                    .inert()
                    .child(render_keytip_badge(&rb.key, &format!("cmd-{}", cmd.key), tip, theme, &rb.parts)),
            );
        }
    }
    rb.parts.apply_part(RibbonPart::Command, btn, theme)
}

fn render_group(
    cx: &UiCtx,
    rb: &Ribbon,
    group: &RibbonGroup,
    st_key: &str,
    keytips_active: bool,
    open_split_cmd: Option<&str>,
    show_divider: bool,
) -> El {
    let theme = cx.theme();
    let mut cols: Vec<El> = Vec::new();
    let mut compact_batch: Vec<El> = Vec::new();

    for cmd in &group.commands {
        let el_cmd = render_command_btn(cx, rb, cmd, st_key, keytips_active, open_split_cmd);
        match &cmd.kind {
            RibbonCommandKind::Compact => {
                compact_batch.push(el_cmd);
                if compact_batch.len() == 3 {
                    cols.push(col().gap(1.0).items_start().children(std::mem::take(&mut compact_batch)));
                }
            }
            _ => {
                if !compact_batch.is_empty() {
                    cols.push(col().gap(1.0).items_start().children(std::mem::take(&mut compact_batch)));
                }
                cols.push(el_cmd);
            }
        }
    }
    if !compact_batch.is_empty() {
        cols.push(col().gap(1.0).items_start().children(compact_batch));
    }

    let mut box_el = col()
        .key(format!("{}/group-{}", rb.key, group.key))
        .px(8.0)
        .py(4.0)
        .gap(4.0)
        .items_center()
        .child(row().gap(4.0).items_center().min_h(60.0).children(cols))
        .child(
            text(&group.label)
                .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                .color(theme.color_text_tertiary),
        );
    if show_divider {
        box_el = box_el.border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary);
    }
    rb.parts.apply_part(RibbonPart::Group, box_el, theme)
}

pub(super) fn render_groups_body(
    cx: &UiCtx,
    rb: &Ribbon,
    tab: &RibbonTab,
    body_key: String,
    st_key: &str,
    keytips_active: bool,
    open_split_cmd: Option<&str>,
) -> El {
    let theme = cx.theme();
    let group_len = tab.groups.len();
    let group_els: Vec<El> = tab
        .groups
        .iter()
        .enumerate()
        .map(|(idx, g)| {
            render_group(
                cx,
                rb,
                g,
                st_key,
                keytips_active,
                open_split_cmd,
                idx + 1 < group_len,
            )
        })
        .collect();
    let body = row()
        .key(body_key)
        .w_full()
        .px(8.0)
        .py(4.0)
        .gap(4.0)
        .items_start()
        .fill(theme.color_bg_container)
        .children(group_els);
    rb.parts.apply_part(RibbonPart::Body, body, theme)
}
