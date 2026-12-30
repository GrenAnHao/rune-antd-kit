//! Dropdown popup, virtualized option list, search field, and custom `popup_render`
//! builder for [`Select`](super::Select).

use std::borrow::Cow;
use std::rc::Rc;

use rune::{
    El, GrowthSpec, KeyHandler, ScrollSpec, TextEdit, VirtualFill, col, el, text,
};
use rune_headless::EditActs;

use crate::context::UiCtx;
use crate::data_entry::auto_complete_parts::PopupMatchWidth;
use super::select_parts::{
    SelectMode, SelectOption, SelectOptionRender, SelectPart, SelectPopupRender, SelectPopupRow,
    SelectUiState, measured_or_width,
};
use crate::icons::AntIcon;
use crate::primitives::{
    MenuRow, MenuRowPalette, PartModifiers, PopupFrame, PopupSearchBox, PopupWidthMode, Slot,
};

pub(crate) struct SelectPopupArgs<'a> {
    pub(crate) key: &'a str,
    pub(crate) trigger_key: &'a str,
    pub(crate) mode: SelectMode,
    pub(crate) placement: crate::types::Placement,
    pub(crate) match_width: PopupMatchWidth,
    pub(crate) search_edit: Option<&'a TextEdit>,
    pub(crate) on_search_edit: Option<EditActs>,
    pub(crate) has_builtin_search: bool,
    pub(crate) query: &'a str,
    pub(crate) search_placeholder: String,
    pub(crate) tags_search_placeholder: String,
    pub(crate) empty_text: String,
    pub(crate) not_found_slot: Option<Slot>,
    pub(crate) rows: Vec<SelectPopupRow>,
    pub(crate) raw_search: &'a str,
    pub(crate) cur_selected: Vec<String>,
    pub(crate) active_idx: Option<usize>,
    pub(crate) at_max: bool,
    pub(crate) is_multi: bool,
    pub(crate) virtual_scroll: Option<bool>,
    pub(crate) emit_choose: rune_headless::StrHandler,
    pub(crate) close_handler: rune::TxHandler,
    pub(crate) key_handler_popup: KeyHandler,
    pub(crate) key_handler_search_edit: KeyHandler,
    pub(crate) key_handler_search_builtin: KeyHandler,
    pub(crate) option_render: Option<SelectOptionRender>,
    pub(crate) popup_render: Option<SelectPopupRender>,
    pub(crate) parts: PartModifiers<SelectPart>,
}

#[allow(clippy::too_many_arguments)]
fn build_option_row(
    cx: &UiCtx,
    widget_key: &str,
    idx: usize,
    opt: SelectOption,
    cur_selected: &[String],
    active_idx: Option<usize>,
    at_max: bool,
    is_multi: bool,
    opt_h: f32,
    emit_choose: &rune_headless::StrHandler,
    close_handler: &rune::TxHandler,
    option_render: Option<&SelectOptionRender>,
    parts: &PartModifiers<SelectPart>,
) -> El {
    let theme = cx.theme();
    let sel = cur_selected.iter().any(|s| s == &opt.value);
    let row_dis = opt.disabled || (at_max && !sel);
    let kb_mode = active_idx.is_some();
    let kb_active = active_idx == Some(idx);
    let pal = MenuRowPalette::option(theme, sel, row_dis);
    let indent = if opt.group.is_some() { 20.0 } else { 12.0 };
    let content = if let Some(render) = option_render {
        el().grow(1.0).min_w(0.0).child(render(cx, &opt))
    } else {
        text(opt.label.clone())
            .grow(1.0)
            .truncate()
            .font(if sel {
                theme.font_strong()
            } else {
                theme.font_base()
            })
            .color(pal.fg)
    };

    let mut row_b = MenuRow::new(format!("{widget_key}/opt-{idx}"), pal)
        .role("option")
        .label(opt.label.clone())
        .a11y_selected(sel)
        .height(opt_h)
        .pl(indent)
        .pr(12.0)
        .gap(8.0)
        .justify_between(true)
        .radius(theme.border_radius_sm)
        .active(kb_active)
        .suppress_hover(kb_mode)
        .disabled(row_dis)
        .focusable(!row_dis)
        .preserve_focus_on_press(true)
        .focus_ring_width(0.0)
        .child(content);
    if sel {
        let ck_c = if row_dis {
            theme.color_text_disabled
        } else {
            theme.primary.base
        };
        row_b = row_b.child(AntIcon::new(&crate::icons::CHECK).size(12.0).color(ck_c).build(cx));
    }
    let mut opt_row = row_b.build(theme);
    if !row_dis {
        let ch = emit_choose.clone();
        let cl = close_handler.clone();
        let val = opt.value;
        let (st_h, sc_h, wk_h) = (cx.store().clone(), cx.scope().to_owned(), widget_key.to_owned());
        opt_row = opt_row
            .on_hover_change_any(move |hovered, tx| {
                let mut cleared_kb = false;
                st_h.update_in_place_silent(&sc_h, &wk_h, SelectUiState::default, |st| {
                    if hovered {
                        st.pointer_hovered_idx = Some(idx);
                        cleared_kb = st.active_idx.take().is_some();
                    } else if st.pointer_hovered_idx == Some(idx) {
                        st.pointer_hovered_idx = None;
                    }
                });
                if cleared_kb {
                    st_h.update(&sc_h, &wk_h, SelectUiState::default, |_| {});
                    tx.instant();
                } else {
                    tx.live_only();
                }
            })
            .on_press(rune::TxHandler::from_erased(move |mut s, tx| {
                ch(s.reborrow(), &val, tx);
                if !is_multi {
                    cl.call(s, tx);
                }
            }));
    }
    parts.apply_part(SelectPart::OptionRow, opt_row, theme)
}

fn build_group_header(
    cx: &UiCtx,
    key: String,
    label: String,
    h: f32,
    parts: &PartModifiers<SelectPart>,
) -> El {
    let theme = cx.theme();
    let hdr = el().key(key).w_full().h(h).px(12.0).center_y().child(
        text(label)
            .font(theme.font_sm())
            .color(theme.color_text_tertiary),
    );
    parts.apply_part(SelectPart::GroupHeader, hdr, theme)
}

pub(crate) fn render_select_popup(cx: &UiCtx, args: SelectPopupArgs<'_>) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let opaque_bg = rune::Color {
        a: 1.0,
        ..antd_tokens::types::alpha_over(theme.color_bg_elevated, theme.color_bg_container)
    };
    let mut frame = PopupFrame::new(format!("{}/popup", args.key), args.trigger_key)
        .role("listbox")
        .placement(args.placement)
        .bg(opaque_bg)
        .gap(4.0)
        .padding(4.0)
        .child_gap(2.0)
        .focus_return(args.trigger_key)
        .on_close(args.close_handler.clone());
    frame = match args.match_width {
        PopupMatchWidth::MatchTrigger => {
            frame.min_width(measured_or_width(cx, args.trigger_key, None))
        }
        PopupMatchWidth::MinTrigger => frame.min_width(120.0),
        PopupMatchWidth::Fixed(w) => frame.width_mode(PopupWidthMode::Fixed(w)),
    };
    let mut popup = frame.build(cx).on_key_handler(args.key_handler_popup);

    let hide_search_ph = !args.cur_selected.is_empty() || !args.raw_search.is_empty();
    if let (Some(edit), Some(acts)) = (args.search_edit, args.on_search_edit) {
        let ph_txt = if hide_search_ph || !edit.text.is_empty() {
            String::new()
        } else {
            args.search_placeholder
        };
        let mut si = rune::text_input(edit, theme.font_sm())
            .key(format!("{}/search", args.key))
            .label("Search options")
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align_y(rune::Align::Center)
            .color(theme.color_text)
            .caret(theme.primary.base, theme.primary.base.alpha(0.22))
            .placeholder(ph_txt, theme.color_text_placeholder);
        si = acts
            .apply(si, false)
            .on_escape_handler(args.close_handler.clone())
            .on_key_handler(args.key_handler_search_edit);
        let search_box = PopupSearchBox::wrap_input(cx, si, None, 0.20);
        let search_box = args.parts.apply_part(SelectPart::SearchInput, search_box, theme);
        popup = popup.child(el().w_full().padding(4.0).child(search_box));
    } else if args.has_builtin_search {
        let placeholder_txt = if hide_search_ph {
            String::new()
        } else if args.mode == SelectMode::Tags {
            args.tags_search_placeholder
        } else {
            args.search_placeholder
        };
        let mut sb = PopupSearchBox::new(
            format!("{}/search", args.key),
            args.query,
            placeholder_txt,
        )
        .label("Search options")
        .on_key(args.key_handler_search_builtin)
        .on_escape(args.close_handler.clone())
        .on_ime_commit({
            let k_ime = args.key.to_owned();
            let store_ime = store.clone();
            let scope_ime = scope.to_owned();
            Rc::new(move |txt: &str, _| {
                store_ime.update(&scope_ime, &k_ime, SelectUiState::default, |st| {
                    st.query.push_str(txt);
                });
                true
            })
        });
        if !args.query.is_empty() {
            let k_q = args.key.to_owned();
            let store_q = store.clone();
            let scope_q = scope.to_owned();
            sb = sb
                .clear_key(format!("{}/search-clear", args.key))
                .on_clear(rune::TxHandler::from_erased(move |_, tx| {
                    store_q.update(&scope_q, &k_q, SelectUiState::default, |st| {
                        st.query.clear();
                    });
                    tx.instant();
                }));
        }
        let search_box = args.parts.apply_part(SelectPart::SearchInput, sb.build(cx), theme);
        popup = popup.child(el().w_full().padding(4.0).child(search_box));
    }

    let opt_h = theme.control_height;
    let use_virtual = args.virtual_scroll.unwrap_or(args.rows.len() > 64);

    let list = if args.rows.is_empty() {
        let empty = if let Some(slot) = args.not_found_slot {
            el().w_full().py(16.0).center().child(slot.render_el(cx))
        } else {
            col()
                .w_full()
                .py(16.0)
                .center()
                .gap(4.0)
                .child(rune::icon(crate::icons::empty_simple(theme.dark), 40.0))
                .child(
                    text(args.empty_text)
                        .font(theme.font_sm())
                        .color(theme.color_text_disabled),
                )
        };
        let empty = args.parts.apply_part(SelectPart::Empty, empty, theme);
        col().w_full().child(empty)
    } else if use_virtual {
        let row_count = args.rows.len();
        let vp_h = ((row_count as f32) * (opt_h + 2.0)).min(256.0).max(opt_h);
        let rows_rc = Rc::new(args.rows);
        let rows_k = Rc::clone(&rows_rc);
        let rows_b = Rc::clone(&rows_rc);
        let k_str = args.key.to_owned();
        let k_row = k_str.clone();
        let row_cx = cx.clone();
        let cur_sel = args.cur_selected;
        let act_idx = args.active_idx;
        let at_max = args.at_max;
        let is_multi = args.is_multi;
        let emit_ch = args.emit_choose;
        let close_h = args.close_handler;
        let opt_r = args.option_render;
        let parts_v = args.parts.clone();
        let ver = (
            args.raw_search.to_owned(),
            row_count,
            act_idx,
            cur_sel.clone(),
        );
        let selected_key = act_idx.map(|idx| format!("{k_str}/opt-{idx}"));

        let mut vrows = col()
            .key(format!("{k_str}/vrows"))
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows_erased(
                row_count,
                opt_h,
                move |_, i| match &rows_k[i] {
                    SelectPopupRow::Group(g) => Cow::Owned(format!("{k_str}/grp-{i}-{g}")),
                    SelectPopupRow::Option { idx, .. } => Cow::Owned(format!("{k_str}/opt-{idx}")),
                },
                move |_, i| match &rows_b[i] {
                    SelectPopupRow::Group(g) => build_group_header(
                        &row_cx,
                        format!("{k_row}/grp-{i}-{g}"),
                        g.clone(),
                        opt_h,
                        &parts_v,
                    ),
                    SelectPopupRow::Option { idx, opt } => build_option_row(
                        &row_cx,
                        &k_row,
                        *idx,
                        opt.clone(),
                        &cur_sel,
                        act_idx,
                        at_max,
                        is_multi,
                        opt_h,
                        &emit_ch,
                        &close_h,
                        opt_r.as_ref(),
                        &parts_v,
                    ),
                },
            )
            .virtual_rows_version(ver)
            .virtual_overscan(0.5, 0.25)
            .virtual_fill(VirtualFill::Eager);
        if let Some(sel_k) = selected_key {
            vrows = vrows.virtual_selected_row(Some(sel_k.as_str()));
        }
        col()
            .w_full()
            .h(vp_h)
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(vrows)
    } else {
        let mut col_list = col()
            .w_full()
            .max_h(256.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .gap(2.0);
        for (row_i, row_entry) in args.rows.into_iter().enumerate() {
            let child = match row_entry {
                SelectPopupRow::Group(g) => build_group_header(
                    cx,
                    format!("{}/grp-{row_i}-{g}", args.key),
                    g,
                    28.0,
                    &args.parts,
                ),
                SelectPopupRow::Option { idx, opt } => build_option_row(
                    cx,
                    args.key,
                    idx,
                    opt,
                    &args.cur_selected,
                    args.active_idx,
                    args.at_max,
                    args.is_multi,
                    opt_h,
                    &args.emit_choose,
                    &args.close_handler,
                    args.option_render.as_ref(),
                    &args.parts,
                ),
            };
            col_list = col_list.child(child);
        }
        col_list
    };

    let body = if let Some(render_popup) = args.popup_render {
        render_popup(cx, list)
    } else {
        list
    };

    args.parts.apply_part(SelectPart::Popup, popup.child(body), theme)
}
