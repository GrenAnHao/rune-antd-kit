//! Trigger content builders and popup assembly for `DatePicker` (multiple tags, mask input, popup).

use std::rc::Rc;

use rune::{
    Align, Curve, Easing, El, InputPressHandler, Key, KeyEvent, KeyHandler, TextEdit,
    TextStyle, Transition, Tx, TxHandler, row, text, text_input,
};

use super::picker_chrome_mod::{
    DateUiState, apply_mask_edit, finish_picker_popup_placed, update_date_ui,
};
use super::picker_date_mod::{
    CalendarDate, CellRenderFn, CustomPanelFn, DateChangeCb, DatePickerPart, DatePreset,
    DateViewCb, DisabledDateFn, DisabledTime, DisabledTimeFn, ExtraFooterFn, PickerMode,
    PickerPanelMode, PickerStyles, ShowTimeConfig,
};
use super::picker_panel_mod::{
    FooterOpts, append_panel_footer, build_date_presets_rail, build_time_subpanel,
};
use super::picker_panel_mod::{CalendarPanelOpts, DualSide, PanelExtraOpts, build_calendar_panel};
use crate::context::UiCtx;
use crate::data_entry::input::{apply_uncontrolled_text_key_diff, field_pad_x};
use crate::data_entry::time_picker::TimeValue;
use crate::primitives::{SelectionOverflowTag, SelectionTag};
use crate::primitives::PartModifiers;
use crate::types::{ComponentSize, Placement, Variant};

pub(crate) type EmitCommitFn =
    Rc<dyn Fn(rune::StateAccess<'_>, Option<CalendarDate>, Option<TimeValue>, &mut Tx)>;
pub(crate) type EmitMultiFn = Rc<dyn Fn(rune::StateAccess<'_>, Vec<CalendarDate>, &mut Tx)>;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_multi_trigger_inner(
    cx: &UiCtx,
    mut trigger: El,
    key: &str,
    size: ComponentSize,
    h: f32,
    variant: Variant,
    disabled: bool,
    remove_on_backspace: bool,
    max_tag_count: Option<usize>,
    max_tag_responsive: bool,
    cur_multi: &[CalendarDate],
    ph: &str,
    label_font: TextStyle,
    fg: rune::Color,
    target_w: Option<f32>,
    prefix: Option<El>,
    format_val: &dyn Fn(CalendarDate, Option<TimeValue>) -> String,
    emit_multi: &EmitMultiFn,
) -> El {
    let theme = cx.theme();
    let (tag_h, base_pad, cont_pad) = match size {
        ComponentSize::Small => (16.0, 3.0, 2.0),
        ComponentSize::Large => (32.0, 3.0, 2.0),
        ComponentSize::Middle => (24.0, 3.0, 2.0),
    };
    let chip_font = theme.font_base();
    trigger = trigger
        .min_h(h)
        .h_fit()
        .pl(base_pad)
        .pr(field_pad_x(size))
        .py(cont_pad)
        .gap(4.0);
    let mut tags_wrap = row().grow(1.0).min_w(0.0).flex_wrap().gap(4.0).center_y();
    if cur_multi.is_empty() {
        tags_wrap = tags_wrap.child(
            text(ph.to_owned())
                .font(label_font)
                .color(theme.color_text_placeholder)
                .px(4.0),
        );
    } else {
        let cap = max_tag_count
            .or_else(|| max_tag_responsive.then_some(3))
            .unwrap_or(usize::MAX);
        let visible_n = cur_multi.len().min(cap);
        let overflow_n = cur_multi.len().saturating_sub(visible_n);
        let chip_bg = if variant == Variant::Filled {
            theme.color_bg_container
        } else {
            theme.color_fill_secondary
        };
        for (i, d) in cur_multi.iter().take(visible_n).enumerate() {
            let chip_txt = format_val(*d, None);
            let mut chip_b = SelectionTag::new(chip_txt)
                .key(format!("{key}/tag-{}", d.format_iso()))
                .height(tag_h)
                .pl(8.0)
                .pr(4.0)
                .font(chip_font)
                .fg(fg)
                .bg(chip_bg)
                .bordered(variant == Variant::Filled)
                .disabled(disabled)
                .close_key(format!("{key}/tag-x-{i}"))
                .close_label(format!("Remove tag {i}"))
                .close_box_width(10.0);
            if !disabled {
                let next_vec: Vec<CalendarDate> = cur_multi
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, &v)| (idx != i).then_some(v))
                    .collect();
                let em = emit_multi.clone();
                chip_b = chip_b.on_close(TxHandler::from_erased(move |s, tx| {
                    em(s, next_vec.clone(), tx)
                }));
            }
            let chip = chip_b.build(cx);
            let chip = if theme.motion {
                chip.transition(Transition::opacity()).transition_motion(
                    Curve::tween(0.15, Easing::EASE_OUT),
                    Curve::tween(0.15, Easing::EASE_IN),
                )
            } else {
                chip.transition(Transition::none())
            };
            tags_wrap = tags_wrap.child(chip);
        }
        if overflow_n > 0 {
            let ov = SelectionOverflowTag::new(overflow_n)
                .height(tag_h)
                .px(8.0)
                .font(chip_font)
                .fg(fg)
                .bg(chip_bg)
                .bordered(variant == Variant::Filled)
                .build(cx);
            tags_wrap = tags_wrap.child(ov);
        }
    }
    if !disabled && remove_on_backspace && !cur_multi.is_empty() {
        let mut trimmed = cur_multi.to_vec();
        trimmed.pop();
        let em = emit_multi.clone();
        trigger = trigger.on_key_handler(KeyHandler::from_erased(move |s, ev: &KeyEvent, tx| {
            if ev.key == Key::Backspace {
                em(s, trimmed.clone(), tx);
                true
            } else {
                false
            }
        }));
    }
    trigger = if let Some(w) = target_w {
        trigger.w(w)
    } else {
        trigger.w_full()
    };
    if let Some(pre) = prefix {
        trigger = trigger.child(pre);
    }
    trigger.child(tags_wrap)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_mask_trigger_inner(
    cx: &UiCtx,
    mut trigger: El,
    key: &str,
    size: ComponentSize,
    h: f32,
    block: bool,
    has_time: bool,
    disabled: bool,
    buddhist_era: bool,
    eff_fmt: &str,
    ph: &str,
    label_font: TextStyle,
    fg: rune::Color,
    target_w: Option<f32>,
    mask_edit: Option<TextEdit>,
    cur_val_formatted: Option<String>,
    prefix: Option<El>,
    emit_commit: &EmitCommitFn,
    emit_view: &DateViewCb,
) -> El {
    let theme = cx.theme();
    let constrained = target_w.is_some() || block;
    trigger = trigger.h(h).px(field_pad_x(size)).gap(theme.padding_xxs);
    trigger = if let Some(w) = target_w {
        trigger.w(w)
    } else if block {
        trigger.w_full()
    } else {
        trigger.w_fit().max_w_full().shrink()
    };
    if let Some(pre) = prefix {
        trigger = trigger.child(pre);
    }
    let fkey = format!("{key}/input");
    let init_ed = cx.resolve_pooled_text_edit(
        &fkey,
        &mask_edit.unwrap_or_else(|| TextEdit::new(cur_val_formatted.unwrap_or_default())),
    );
    let pool_lens = (!disabled)
        .then(|| cx.pooled_text_edit_lens(&fkey, init_ed.clone()))
        .flatten();
    let k_mk = key.to_owned();
    let fmt_for_parse = eff_fmt.to_owned();
    let ec_mk = emit_commit.clone();
    let vw_mk = emit_view.clone();
    let k_press = key.to_owned();
    let fkey_press = fkey.clone();
    let mut field = text_input(&init_ed, label_font)
        .key(fkey.clone())
        .label(ph.to_owned())
        .single_line();
    field = if constrained {
        field.grow(1.0).min_w(0.0)
    } else {
        field.w(if has_time { 165.0 } else { 107.0 }).shrink().min_w(0.0)
    };
    field = field
        .h_full()
        .align_y(Align::Center)
        .color(fg)
        .caret(theme.color_text, theme.primary.base.alpha(0.22))
        .placeholder(ph.to_owned(), theme.color_text_placeholder)
        .read_only(disabled);
    if !disabled {
        let init_seed = init_ed;
        let store_p = cx.store().clone();
        let scope_p = cx.scope().to_owned();
        let store_k = cx.store().clone();
        let scope_k = cx.scope().to_owned();
        if let Some(lens) = &pool_lens {
            let lens_chg = lens.clone();
            let k_chg = key.to_owned();
            let fmt_chg = eff_fmt.to_owned();
            let ec_chg = emit_commit.clone();
            let vw_chg = emit_view.clone();
            let st_chg = cx.store().clone();
            let sc_chg = cx.scope().to_owned();
            field = field
                .on_edit_handler(lens.clone())
                .on_input_press_handler(InputPressHandler::from_erased(move |_, _, tx| {
                    update_date_ui(&store_p, &scope_p, &k_press, |st| st.open = true);
                    tx.focus(&fkey_press, false);
                    false
                }))
                .on_input_change_handler(TxHandler::from_erased(move |mut s, tx| {
                    let Some(ed) = lens_chg.try_call(s.reborrow()) else {
                        return;
                    };
                    if ed.is_composing() {
                        return;
                    }
                    let prev = ed.text.clone();
                    let masked = apply_mask_edit(&prev, &ed.text, &fmt_chg);
                    if masked != ed.text {
                        let end = masked.len();
                        ed.text = masked.clone();
                        ed.anchor = end;
                        ed.focus = end;
                    }
                    let ed_snap = ed.clone();
                    update_date_ui(&st_chg, &sc_chg, &k_chg, |st| {
                        st.mask_edit = Some(ed_snap);
                    });
                    if let Some((parsed_d, parsed_t)) =
                        CalendarDate::parse_patterns(&masked, &[&fmt_chg], buddhist_era)
                    {
                        vw_chg(s.reborrow(), CalendarDate::new(parsed_d.year, parsed_d.month, 1), tx);
                        ec_chg(s, Some(parsed_d), parsed_t, tx);
                    } else if masked.is_empty() {
                        ec_chg(s, None, None, tx);
                    }
                }));
        } else {
            field = field
                .focusable(true)
                .on_input_press_handler(InputPressHandler::from_erased(move |_, _, tx| {
                    update_date_ui(&store_p, &scope_p, &k_press, |st| st.open = true);
                    tx.focus(&fkey_press, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |mut s, ev: &KeyEvent, tx| {
                    let mut changed_masked: Option<String> = None;
                    let mut caret_changed = false;
                    update_date_ui(&store_k, &scope_k, &k_mk, |st| {
                        let ed = st.mask_edit.get_or_insert_with(|| init_seed.clone());
                        let prev = ed.text.clone();
                        let (tc, cc) = apply_uncontrolled_text_key_diff(ed, ev, false, None);
                        caret_changed = cc;
                        if tc {
                            let masked = apply_mask_edit(&prev, &ed.text, &fmt_for_parse);
                            let end = masked.len();
                            ed.text = masked.clone();
                            ed.anchor = end;
                            ed.focus = end;
                            changed_masked = Some(masked);
                        }
                    });
                    if let Some(masked) = changed_masked {
                        if let Some((parsed_d, parsed_t)) =
                            CalendarDate::parse_patterns(&masked, &[&fmt_for_parse], buddhist_era)
                        {
                            vw_mk(s.reborrow(), CalendarDate::new(parsed_d.year, parsed_d.month, 1), tx);
                            ec_mk(s, Some(parsed_d), parsed_t, tx);
                        } else if masked.is_empty() {
                            ec_mk(s, None, None, tx);
                        }
                        return true;
                    }
                    caret_changed
                }));
        }
    }
    trigger.child(field)
}

pub(crate) struct DatePopupCfg<'a> {
    pub(crate) key: &'a str,
    pub(crate) trigger_key: String,
    pub(crate) cur_view: CalendarDate,
    pub(crate) pmode: PickerPanelMode,
    pub(crate) mode: PickerMode,
    pub(crate) today: CalendarDate,
    pub(crate) explicit_today: Option<CalendarDate>,
    pub(crate) explicit_now: Option<TimeValue>,
    pub(crate) multiple: bool,
    pub(crate) has_time: bool,
    pub(crate) show_sec: bool,
    pub(crate) need_conf: bool,
    pub(crate) show_today: bool,
    pub(crate) show_now: bool,
    pub(crate) buddhist_era: bool,
    pub(crate) show_time: Option<&'a ShowTimeConfig>,
    pub(crate) shown_sel: Option<CalendarDate>,
    pub(crate) shown_time: TimeValue,
    pub(crate) cur_time: TimeValue,
    pub(crate) cur_multi: &'a [CalendarDate],
    pub(crate) placement: Placement,
    pub(crate) min_date: Option<CalendarDate>,
    pub(crate) max_date: Option<CalendarDate>,
    pub(crate) disabled_date: Option<&'a DisabledDateFn>,
    pub(crate) disabled_time: Option<&'a DisabledTimeFn>,
    pub(crate) cell_render: Option<&'a CellRenderFn>,
    pub(crate) custom_panel: Option<&'a CustomPanelFn>,
    pub(crate) presets: &'a [DatePreset],
    pub(crate) extra_footer: Option<ExtraFooterFn>,
    pub(crate) styles: &'a PickerStyles,
    pub(crate) enter_tween: Option<rune::Tween<f32>>,
    pub(crate) emit_commit: EmitCommitFn,
    pub(crate) emit_multi: EmitMultiFn,
    pub(crate) emit_view: DateViewCb,
    pub(crate) user_ok: Option<TxHandler>,
    pub(crate) close_handler: TxHandler,
    pub(crate) parts: &'a PartModifiers<DatePickerPart>,
}

pub(crate) fn push_date_popup(cfg: DatePopupCfg<'_>, cx: &UiCtx) {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let cur_time = cfg.cur_time;
    let has_time = cfg.has_time;
    let need_conf = cfg.need_conf;
    let multiple = cfg.multiple;
    let shown_sel = cfg.shown_sel;
    let shown_time = cfg.shown_time;

    let day_pick: DateChangeCb = if multiple {
        let em = cfg.emit_multi.clone();
        let prev = cfg.cur_multi.to_vec();
        Rc::new(move |s, d, tx| {
            let Some(date) = d else { return; };
            let mut next = prev.clone();
            if let Some(pos) = next.iter().position(|&x| x == date) {
                next.remove(pos);
            } else {
                next.push(date);
            }
            em(s, next, tx);
        })
    } else if need_conf {
        let k_p = cfg.key.to_owned();
        let store_p = store.clone();
        let scope_p = scope.to_owned();
        Rc::new(move |_, d, _| {
            update_date_ui(&store_p, &scope_p, &k_p, |st| st.pending = d);
        })
    } else {
        let ec = cfg.emit_commit.clone();
        Rc::new(move |s, d, tx| ec(s, d, has_time.then_some(cur_time), tx))
    };

    let confirm_handler = need_conf.then(|| {
        let ec = cfg.emit_commit.clone();
        let cl = cfg.close_handler.clone();
        let k_ok = cfg.key.to_owned();
        let u_ok = cfg.user_ok;
        let store_ok = store.clone();
        let scope_ok = scope.to_owned();
        TxHandler::from_erased(move |mut s, tx| {
            let ui = store_ok
                .get::<DateUiState>(&scope_ok, &k_ok)
                .unwrap_or_default();
            let chosen_d = ui.pending.or(shown_sel);
            let chosen_t = ui.pending_time.unwrap_or(shown_time);
            if let Some(d) = chosen_d {
                ec(s.reborrow(), Some(d), has_time.then_some(chosen_t), tx);
            }
            if let Some(cb) = &u_ok {
                cb.call(s.reborrow(), tx);
            }
            cl.call(s, tx);
        })
    });

    let now_handler = (has_time && cfg.show_now).then(|| {
        let ec = cfg.emit_commit.clone();
        let vw = cfg.emit_view.clone();
        let cl = cfg.close_handler.clone();
        let explicit_today = cfg.explicit_today;
        let explicit_now = cfg.explicit_now;
        let k_n = cfg.key.to_owned();
        let store_n = store.clone();
        let scope_n = scope.to_owned();
        TxHandler::from_erased(move |mut s, tx| {
            let (t, now_tv) = match (explicit_today, explicit_now) {
                (Some(d), Some(tv)) => (d, tv),
                _ => {
                    let (live_d, live_t) = CalendarDate::now_local();
                    (explicit_today.unwrap_or(live_d), explicit_now.unwrap_or(live_t))
                }
            };
            update_date_ui(&store_n, &scope_n, &k_n, |st| {
                st.pending = Some(t);
                st.pending_time = Some(now_tv);
            });
            vw(s.reborrow(), t.first_of_month(), tx);
            ec(s.reborrow(), Some(t), Some(now_tv), tx);
            cl.call(s, tx);
        })
    });

    let k_pm = cfg.key.to_owned();
    let store_pm = store.clone();
    let scope_pm = scope.to_owned();
    let on_pm = Rc::new(move |m: PickerPanelMode| {
        update_date_ui(&store_pm, &scope_pm, &k_pm, |st| st.panel_mode = Some(m));
    });

    let extra_el = cfg.extra_footer.map(|f| f(cfg.pmode, theme));
    let close_on_pick = (!need_conf && !multiple).then(|| cfg.close_handler.clone());
    let has_custom = cfg.custom_panel.is_some();
    let show_time_footer = has_time && !has_custom;
    let show_today_link = cfg.show_today && !multiple && !has_time && !has_custom;
    let ec_today = cfg.emit_commit.clone();
    let today_pick: DateChangeCb = Rc::new(move |s, d, tx| ec_today(s, d, None, tx));
    let (panel_extra_el, outer_extra_el) = if show_time_footer {
        (None, extra_el)
    } else {
        (extra_el, None)
    };
    let (panel_now, outer_now) = if show_time_footer {
        (None, now_handler)
    } else {
        (now_handler, None)
    };
    let (panel_ok, outer_ok) = if show_time_footer {
        (None, confirm_handler)
    } else {
        (confirm_handler, None)
    };

    let panel = build_calendar_panel(CalendarPanelOpts {
        key: cfg.key,
        view_month: cfg.cur_view,
        panel_mode: cfg.pmode,
        target_mode: cfg.mode,
        dual_side: DualSide::Single,
        selected_start: if multiple { None } else { shown_sel },
        selected_end: None,
        selected_multi: cfg.cur_multi,
        hover_date: None,
        hover_from: None,
        today: cfg.today,
        explicit_today: cfg.explicit_today,
        buddhist_era: cfg.buddhist_era,
        min_date: cfg.min_date,
        max_date: cfg.max_date,
        disabled_date: cfg.disabled_date,
        cell_render: cfg.cell_render,
        custom_panel: cfg.custom_panel,
        cx,
        on_view_change: Some(cfg.emit_view.clone()),
        on_panel_mode_change: Some(on_pm),
        on_hover_cell: None,
        on_pick: Some(day_pick),
        extra: PanelExtraOpts {
            show_today: show_today_link,
            show_now: false,
            need_confirm: need_conf && !has_custom && !show_time_footer,
            extra_footer: panel_extra_el,
            popup_styles: &cfg.styles.popup,
            on_today_pick: Some(today_pick),
            on_now_pick: panel_now,
            on_confirm: panel_ok,
            on_close: close_on_pick,
            on_today_close: Some(cfg.close_handler.clone()),
        },
        parts: Some(cfg.parts),
    });

    let core = if show_time_footer {
        let dis_t = cfg
            .disabled_time
            .map_or_else(DisabledTime::default, |f| f(shown_sel.unwrap_or(cfg.today)));
        let hide_dis = cfg.show_time.is_some_and(|c| c.hide_disabled_options);
        let k_pt = cfg.key.to_owned();
        let ec_t = cfg.emit_commit.clone();
        let cur_d_for_time = shown_sel.unwrap_or(cfg.today);
        let store_pt = store.clone();
        let scope_pt = scope.to_owned();
        let on_time_chg = Rc::new(move |s: rune::StateAccess<'_>, tv: TimeValue, tx: &mut Tx| {
            update_date_ui(&store_pt, &scope_pt, &k_pt, |st| {
                st.pending = Some(cur_d_for_time);
                st.pending_time = Some(tv);
            });
            if !need_conf {
                ec_t(s, Some(cur_d_for_time), Some(tv), tx);
            }
        });
        let time_sub = build_time_subpanel(
            cfg.key,
            shown_time,
            cfg.show_sec,
            &dis_t,
            hide_dis,
            cfg.styles.popup.header_bg,
            cfg.styles.popup.body_bg,
            theme,
            on_time_chg,
        );
        let dt_row = row().key(format!("{}/datetime", cfg.key)).gap(0.0).child(panel).child(time_sub);
        append_panel_footer(
            cx,
            rune::col().key(format!("{}/datetime-col", cfg.key)).child(dt_row),
            cfg.key,
            FooterOpts {
                show_today: false,
                show_now: cfg.show_now,
                need_confirm: need_conf,
                ok_disabled: shown_sel.is_none(),
                today_disabled: false,
                extra_footer: outer_extra_el,
                footer_bg: cfg.styles.popup.footer_bg,
                on_today: None,
                on_now: outer_now,
                on_ok: outer_ok,
                parts: Some(cfg.parts),
            },
        )
    } else {
        panel
    };

    let mut popup_body = if cfg.presets.is_empty() {
        core
    } else {
        let ec_p = cfg.emit_commit;
        let rail_cb = Rc::new(
            move |s: rune::StateAccess<'_>, d: CalendarDate, t: Option<TimeValue>, tx: &mut Tx| {
                ec_p(s, Some(d), t, tx);
            },
        );
        let rail = build_date_presets_rail(
            cfg.key,
            cfg.presets,
            rail_cb,
            cfg.emit_view,
            cfg.close_handler.clone(),
            theme,
        );
        row().key(format!("{}/popup", cfg.key)).gap(0.0).child(rail).child(core)
    };
    let popup_key = if let Some(k) = popup_body.key_ref() {
        k.to_owned()
    } else {
        let fallback = format!("{}/popup", cfg.key);
        popup_body = popup_body.key(fallback.clone());
        fallback
    };

    crate::primitives::PopupDismiss::new(format!("{}/scrim", cfg.key), cfg.close_handler.clone())
        .protect_popup(popup_key)
        .protect_trigger(cfg.trigger_key.clone())
        .push(cx);

    let popup_el = finish_picker_popup_placed(
        cx,
        popup_body,
        cfg.trigger_key,
        cfg.placement,
        Some(cfg.close_handler),
        &cfg.styles.popup,
        cfg.enter_tween.as_ref(),
    );
    cx.push_popup(cfg.parts.apply_part(DatePickerPart::Popup, popup_el, theme));
}
