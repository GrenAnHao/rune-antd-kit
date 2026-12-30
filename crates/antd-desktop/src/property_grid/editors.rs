//! Core inline editors (`Bool`, `Number`, `Text`, `ReadOnly`, `DateTime`) and custom `Slot`
//! dispatcher for [`PropertyGrid`](super::PropertyGrid).

use rune::Cursor;
use rune::El;
use rune::InputPressHandler;
use rune::Key;
use rune::KeyHandler;
use rune::TextEdit;
use rune::TxHandler;
use rune::el;
use rune::row;
use rune::text;
use antd_primitives::context::UiCtx;
use antd_primitives::icons::AntIcon;
use antd_primitives::icons::CLOCK_CIRCLE;
use antd_primitives::icons::MINUS;
use antd_primitives::icons::PLUS;
use antd_primitives::store::WidgetStore;
use crate::inline_controls::InlineChromeSpec;
use crate::inline_controls::InlineSwitchSpec;
use crate::inline_controls::build_inline_chrome;
use crate::inline_controls::build_inline_switch;
use crate::inline_controls::build_inline_text_input;
use crate::inline_controls::clamp_number;
use crate::inline_controls::format_number_value;
use crate::locale::DesktopLocale;
use super::PropertyGridCallbacks;
use super::PropertyGridStoreState;
use super::PropertyItem;
use super::PropertyKind;
use super::PropertyValue;
use super::commit_property_value;
use super::select_active_property;
use std::path::PathBuf;
use rune::Align;
use rune::Color;
use rune::Tx;
use rune::text_input;
use antd_primitives::host::FileDialogOptions;
use antd_primitives::host::FileFilter;
use antd_primitives::host::HostState;
use antd_primitives::icons::FOLDER_OPEN;
use antd_primitives::primitives::ConcentricRing;
use antd_primitives::primitives::FieldChrome;
use antd_primitives::primitives::PopupFrame;
use antd_primitives::primitives::PopupWidthMode;
use antd_tokens::types::ComponentSize;
use antd_tokens::types::Placement;
use antd_tokens::types::Variant;
use antd_tokens::types::parse_hex;
use antd_tokens::types::to_hex;
use crate::file_picker::normalize_path;
use crate::inline_controls::InlineSelectItem;
use crate::inline_controls::InlineSelectPopupSpec;
use crate::inline_controls::InlineSelectTriggerSpec;
use crate::inline_controls::build_inline_select_trigger;
use crate::inline_controls::push_inline_select_popup;
use super::PropertyAlign;
use super::PropertyEnumOption;

pub(super) struct EditorCtx<'a> {
    pub grid_key: &'a str,
    pub scope: &'a str,
    pub store: &'a WidgetStore,
    pub callbacks: &'a PropertyGridCallbacks,
    pub state: &'a PropertyGridStoreState,
    pub editor_height: f32,
    pub is_dense: bool,
}

pub(super) fn render_property_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    eff_val: &PropertyValue,
) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let locked = item.disabled || item.read_only;

    if let Some(slot) = &item.custom_editor {
        let fg = if item.disabled { theme.color_text_disabled } else { theme.color_text };
        return row()
            .key(format!("{}-custom-{}", ectx.grid_key, item.key))
            .w_full()
            .min_w(0.0)
            .items_center()
            .child(slot.render_styled(cx, theme.font_base(), fg));
    }

    match &item.kind {
        PropertyKind::Bool => {
            render_bool_editor(cx, ectx, item, eff_val.as_bool().unwrap_or(false), locked)
        }
        PropertyKind::Number { min, max, step, precision, suffix } => render_number_editor(
            cx,
            ectx,
            item,
            eff_val.as_number().unwrap_or(0.0),
            *min,
            *max,
            *step,
            *precision,
            suffix.as_deref(),
            locked,
        ),
        PropertyKind::Text { placeholder } => {
            let cur = eff_val.as_text().unwrap_or("").to_owned();
            render_text_editor(cx, ectx, item, cur, placeholder.as_deref(), false, locked)
        }
        PropertyKind::ReadOnly => {
            let cur = eff_val.as_text().unwrap_or("").to_owned();
            text(cur)
                .key(format!("{}-ro-{}", ectx.grid_key, item.key))
                .font(theme.font_base())
                .color(theme.color_text_secondary)
                .help(pl.read_only_hint.clone())
                .truncate()
                .w_full()
                .min_w(0.0)
        }
        PropertyKind::Enum { options } => {
            let cur = eff_val.as_text().unwrap_or("").to_owned();
            render_enum_editor(cx, ectx, item, &cur, options, locked)
        }
        PropertyKind::Color { presets } => {
            let cur = eff_val.as_color().unwrap_or(theme.primary.base);
            render_color_editor(cx, ectx, item, cur, presets, locked)
        }
        PropertyKind::DateTime { format_hint } => {
            let cur = eff_val.as_text().unwrap_or("").to_owned();
            let ph = format_hint.as_deref().unwrap_or("YYYY-MM-DD HH:MM:SS");
            render_text_editor(cx, ectx, item, cur, Some(ph), true, locked)
        }
        PropertyKind::Path { directory, allowed_extensions } => {
            let cur = eff_val.as_path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            render_path_editor(cx, ectx, item, cur, *directory, allowed_extensions, locked)
        }
        PropertyKind::Align { .. } => {
            render_align_editor(cx, ectx, item, eff_val.as_align().unwrap_or_default(), locked)
        }
    }
}

fn render_bool_editor(cx: &UiCtx, ectx: &EditorCtx<'_>, item: &PropertyItem, checked: bool, _locked: bool) -> El {
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let label = if checked { &pl.bool_on } else { &pl.bool_off };

    let on_press = if item.disabled {
        None
    } else if item.read_only {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        Some(TxHandler::from_erased(move |sa, tx| {
            select_active_property(&st, &sc, &gk, &ik, &cb, sa, tx);
        }))
    } else {
        let (st, sc, gk, ik, snap, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
        );
        Some(TxHandler::from_erased(move |sa, tx| {
            commit_property_value(&st, &sc, &gk, &ik, &snap, PropertyValue::Bool(!checked), &cb, sa, tx);
        }))
    };

    build_inline_switch(
        cx,
        InlineSwitchSpec {
            key: format!("{}-bool-{}", ectx.grid_key, item.key),
            aria_label: format!("{}: {label}", item.label),
            text_label: Some(label.clone()),
            checked,
            disabled: item.disabled,
            read_only: item.read_only,
            dense: ectx.is_dense,
            on_press,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn render_number_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: f64,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    precision: Option<usize>,
    suffix: Option<&str>,
    locked: bool,
) -> El {
    let theme = cx.theme();
    let display = format_number_value(cur, precision);
    let draft = match ectx.state.draft_edits.get(&item.key) {
        Some((synced, ed)) if *synced == display => ed.clone(),
        _ => TextEdit::new(&display),
    };
    let input_key = format!("{}-num-input-{}", ectx.grid_key, item.key);
    let fkey = input_key.clone();
    let font_sz = if ectx.is_dense { theme.font_size_sm } else { theme.font_size };

    let mut field = build_inline_text_input(
        cx,
        input_key,
        item.label.clone(),
        &draft,
        theme.font_tabular(font_sz),
        None,
        item.disabled,
        item.read_only,
    );

    if !locked {
        let (st_p, sc_p, gk_p, ik_p, cb_p) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        field = field.on_input_press_handler(InputPressHandler::from_erased(
            move |sa, _, tx| {
                select_active_property(&st_p, &sc_p, &gk_p, &ik_p, &cb_p, sa, tx);
                tx.focus(&fkey, false);
                true
            },
        ));

        let (st_k, sc_k, gk_k, ik_k, snap_k, cb_k, disp_k) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
            display,
        );
        field = field.on_input_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
            if matches!(ev.key, Key::Escape | Key::Tab) {
                return false;
            }
            if matches!(ev.key, Key::Up | Key::Down) {
                let delta = if ev.key == Key::Up { step } else { -step };
                let base = st_k
                    .get::<PropertyGridStoreState>(&sc_k, &gk_k)
                    .and_then(|s| s.draft_edits.get(&ik_k).and_then(|d| d.1.text.trim().parse::<f64>().ok()))
                    .unwrap_or(cur);
                let next = clamp_number(base + delta, min, max);
                let fmt = format_number_value(next, precision);
                st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                    s.draft_edits.insert(ik_k.clone(), (fmt.clone(), TextEdit::new(&fmt)));
                });
                commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, PropertyValue::Number(next), &cb_k, sa, tx);
                return true;
            }

            let mut commit_val: Option<f64> = None;
            let mut handled = false;
            let is_enter = ev.key == Key::Enter;
            st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                let entry = s.draft_edits.entry(ik_k.clone()).or_insert_with(|| (disp_k.clone(), TextEdit::new(&disp_k)));
                let prev = entry.1.text.clone();
                entry.1.set_return_inserts_newline(false);
                let outcome = entry.1.key(ev, None);
                if is_enter {
                    let clamped = clamp_number(entry.1.text.trim().parse::<f64>().unwrap_or(cur), min, max);
                    let fmt = format_number_value(clamped, precision);
                    entry.0 = fmt.clone();
                    entry.1 = TextEdit::new(&fmt);
                    commit_val = Some(clamped);
                    handled = true;
                } else if entry.1.text != prev {
                    handled = true;
                    if let Ok(parsed) = entry.1.text.trim().parse::<f64>()
                        && parsed.is_finite()
                        && min.is_none_or(|lo| parsed >= lo)
                        && max.is_none_or(|hi| parsed <= hi)
                    {
                        entry.0 = format_number_value(parsed, precision);
                        commit_val = Some(parsed);
                    }
                } else if outcome.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End) {
                    handled = true;
                }
            });
            if let Some(next) = commit_val {
                commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, PropertyValue::Number(next), &cb_k, sa.reborrow(), tx);
            }
            handled
        }));
    }

    let mut inner = row().w_full().h_full().center_y().gap(4.0).child(field);
    if let Some(sfx) = suffix {
        inner = inner.child(text(sfx.to_owned()).font(theme.font_sm()).color(theme.color_text_tertiary));
    }

    let mut chrome = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{}-num-chrome-{}", ectx.grid_key, item.key),
            height: ectx.editor_height,
            disabled: item.disabled,
            read_only: item.read_only,
            status: None,
            focused: None,
        },
        inner,
    )
    .grow(1.0)
    .min_w(0.0);
    if item.read_only && !item.disabled {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        chrome = chrome
            .role("group")
            .label(item.label.clone())
            .cursor(Cursor::Default)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                select_active_property(&st, &sc, &gk, &ik, &cb, sa, tx);
            }));
    }
    if item.read_only {
        return row().w_full().min_w(0.0).center_y().child(chrome);
    }

    let step_btn = |tag: &str, icon: &'static rune::Icon, delta: f64| -> El {
        let mut b = el()
            .key(format!("{}-num-{tag}-{}", ectx.grid_key, item.key))
            .role("button")
            .label(tag.to_owned())
            .size(ectx.editor_height - 2.0, ectx.editor_height)
            .radius(theme.border_radius_xs)
            .border(1.0, theme.color_border)
            .fill(theme.color_bg_container)
            .center()
            .child(AntIcon::new(icon).size(10.0).color(if locked { theme.color_text_disabled } else { theme.color_text_secondary }).build(cx));
        if !locked {
            let (st, sc, gk, ik, snap, cb) = (
                ectx.store.clone(),
                ectx.scope.to_owned(),
                ectx.grid_key.to_owned(),
                item.key.clone(),
                item.value.clone(),
                ectx.callbacks.clone(),
            );
            b = b
                .cursor(Cursor::Pointer)
                .hover_border(theme.primary.hover)
                .hover_fill(theme.color_bg_text_hover)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let next = clamp_number(cur + delta, min, max);
                    let fmt = format_number_value(next, precision);
                    st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                        s.draft_edits.insert(ik.clone(), (fmt.clone(), TextEdit::new(&fmt)));
                    });
                    commit_property_value(&st, &sc, &gk, &ik, &snap, PropertyValue::Number(next), &cb, sa, tx);
                }));
        } else {
            b = b.cursor(Cursor::NotAllowed);
        }
        b
    };

    row().w_full().min_w(0.0).center_y().gap(4.0).child(chrome).child(step_btn("dec", &MINUS, -step)).child(step_btn("inc", &PLUS, step))
}

fn render_text_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: String,
    placeholder: Option<&str>,
    is_datetime: bool,
    locked: bool,
) -> El {
    let theme = cx.theme();
    let draft = match ectx.state.draft_edits.get(&item.key) {
        Some((synced, ed)) if *synced == cur => ed.clone(),
        _ => TextEdit::new(&cur),
    };
    let input_key = format!("{}-text-input-{}", ectx.grid_key, item.key);
    let fkey = input_key.clone();
    let draft = cx.resolve_pooled_text_edit(&input_key, &draft);
    let pool_lens = (!locked)
        .then(|| cx.pooled_text_edit_lens(&input_key, draft.clone()))
        .flatten();
    let font = if is_datetime {
        theme.font_tabular(if ectx.is_dense { theme.font_size_sm } else { theme.font_size })
    } else if ectx.is_dense {
        theme.font_sm()
    } else {
        theme.font_base()
    };

    let mut field = build_inline_text_input(
        cx,
        input_key.clone(),
        item.label.clone(),
        &draft,
        font,
        placeholder,
        item.disabled,
        item.read_only,
    );

    if !locked {
        let (st_p, sc_p, gk_p, ik_p, cb_p) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        let (st_k, sc_k, gk_k, ik_k, snap_k, cb_k, cur_k) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
            cur,
        );
        if let Some(lens) = pool_lens {
            let lc = lens.clone();
            field = field
                .on_edit_handler(lens)
                .on_input_press_handler(InputPressHandler::from_erased(move |sa, _, tx| {
                    select_active_property(&st_p, &sc_p, &gk_p, &ik_p, &cb_p, sa, tx);
                    tx.focus(&fkey, false);
                    false
                }))
                .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    let Some(ed) = lc.try_call(sa.reborrow()) else { return };
                    let snap = ed.clone();
                    let txt = snap.text.clone();
                    antd_primitives::mirror_slot_edit(&st_k, &sc_k, &input_key, ed);
                    st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                        s.draft_edits.insert(ik_k.clone(), (txt.clone(), snap));
                    });
                    let val = if is_datetime { PropertyValue::DateTime(txt) } else { PropertyValue::Text(txt) };
                    commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, val, &cb_k, sa, tx);
                }));
        } else {
            field = field
                .on_input_press_handler(InputPressHandler::from_erased(move |sa, _, tx| {
                    select_active_property(&st_p, &sc_p, &gk_p, &ik_p, &cb_p, sa, tx);
                    tx.focus(&fkey, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                    if matches!(ev.key, Key::Escape | Key::Tab) {
                        return false;
                    }
                    let mut next_text: Option<String> = None;
                    let mut handled = false;
                    st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                        let entry = s.draft_edits.entry(ik_k.clone()).or_insert_with(|| (cur_k.clone(), TextEdit::new(&cur_k)));
                        let prev = entry.1.text.clone();
                        entry.1.set_return_inserts_newline(false);
                        let outcome = entry.1.key(ev, None);
                        if entry.1.text != prev {
                            let txt = entry.1.text.clone();
                            entry.0 = txt.clone();
                            next_text = Some(txt);
                            handled = true;
                        } else if outcome.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End) {
                            handled = true;
                        }
                    });
                    if let Some(txt) = next_text {
                        let val = if is_datetime { PropertyValue::DateTime(txt) } else { PropertyValue::Text(txt) };
                        commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, val, &cb_k, sa.reborrow(), tx);
                    }
                    handled
                }));
        }
    }

    let mut inner = row().w_full().h_full().center_y().gap(6.0);
    if is_datetime {
        inner = inner.child(AntIcon::new(&CLOCK_CIRCLE).size(13.0).color(theme.color_text_tertiary).build(cx));
    }
    let mut out = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{}-text-chrome-{}", ectx.grid_key, item.key),
            height: ectx.editor_height,
            disabled: item.disabled,
            read_only: item.read_only,
            status: None,
            focused: None,
        },
        inner.child(field),
    );
    if item.read_only && !item.disabled {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        out = out
            .role("group")
            .label(item.label.clone())
            .cursor(Cursor::Default)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                select_active_property(&st, &sc, &gk, &ik, &cb, sa, tx);
            }));
    }
    out
}

// ─── Merged from `extra_editors.rs (Enum, Color, Path, Align)` ────────────────────────────────────────────────

const DEFAULT_COLOR_PRESETS: [u32; 8] = [
    0x1677FF, 0x52C41A, 0xFAAD14, 0xFF4D4F, 0x722ED1, 0x13C2C2, 0xEB2F96, 0x595959,
];

fn render_enum_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: &str,
    options: &[PropertyEnumOption],
    locked: bool,
) -> El {
    let trig_key = format!("{}-enum-{}", ectx.grid_key, item.key);
    let is_open = !locked && ectx.state.open_popup_key.as_deref() == Some(item.key.as_str());
    let display = options
        .iter()
        .find(|o| o.value == cur)
        .map_or(cur, |o| o.label.as_str())
        .to_owned();

    let on_press = (!locked).then(|| {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        TxHandler::from_erased(move |mut sa, tx| {
            select_active_property(&st, &sc, &gk, &ik, &cb, sa.reborrow(), tx);
            st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                s.open_popup_key = if s.open_popup_key.as_deref() == Some(ik.as_str()) {
                    None
                } else {
                    Some(ik.clone())
                };
            });
        })
    });

    let trig = build_inline_select_trigger(
        cx,
        InlineSelectTriggerSpec {
            key: trig_key.clone(),
            aria_label: format!("{}: {display}", item.label),
            display,
            height: ectx.editor_height,
            is_open,
            locked,
            dense: ectx.is_dense,
            on_press,
        },
    );

    if is_open {
        let (st_c, sc_c, gk_c) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
        );
        let close_tx = TxHandler::any(move |_| {
            st_c.update(&sc_c, &gk_c, PropertyGridStoreState::default, |s| {
                s.open_popup_key = None;
            });
        });
        let items: Vec<InlineSelectItem> = options
            .iter()
            .map(|o| InlineSelectItem {
                value: o.value.clone(),
                label: o.label.clone(),
            })
            .collect();
        push_inline_select_popup(
            cx,
            InlineSelectPopupSpec {
                scrim_key: format!("{}-enum-scrim-{}", ectx.grid_key, item.key),
                popup_key: format!("{}-enum-pop-{}", ectx.grid_key, item.key),
                trigger_key: trig_key,
                opt_key_prefix: format!("{}-enum-opt-{}-", ectx.grid_key, item.key),
                selected_value: cur.to_owned(),
                min_width: 140.0,
                on_close: close_tx,
            },
            &items,
            |opt| {
                let (st, sc, gk, ik, snap, cb, val) = (
                    ectx.store.clone(),
                    ectx.scope.to_owned(),
                    ectx.grid_key.to_owned(),
                    item.key.clone(),
                    item.value.clone(),
                    ectx.callbacks.clone(),
                    opt.value.clone(),
                );
                TxHandler::from_erased(move |sa, tx| {
                    st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                        s.open_popup_key = None;
                    });
                    commit_property_value(
                        &st,
                        &sc,
                        &gk,
                        &ik,
                        &snap,
                        PropertyValue::Enum(val.clone()),
                        &cb,
                        sa,
                        tx,
                    );
                })
            },
        );
    }
    trig
}

fn render_color_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: Color,
    presets: &[Color],
    locked: bool,
) -> El {
    let theme = cx.theme();
    let hex_str = to_hex(cur).to_ascii_uppercase();
    let trig_key = format!("{}-color-{}", ectx.grid_key, item.key);
    let is_open = !locked && ectx.state.open_popup_key.as_deref() == Some(item.key.as_str());

    let mut trig = row()
        .key(trig_key.clone())
        .role("button")
        .label(format!("{}: {hex_str}", item.label))
        .w_full()
        .h(ectx.editor_height)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(theme.border_radius_sm)
        .fill(if locked { theme.color_bg_container_disabled } else { theme.color_bg_container })
        .border(1.0, if is_open { theme.primary.base } else { theme.color_border })
        .child(el().w(14.0).h(14.0).radius(3.0).fill(cur).border(1.0, theme.color_border_secondary))
        .child(
            text(hex_str.clone())
                .font(theme.font_tabular(theme.font_size_sm))
                .color(if locked { theme.color_text_disabled } else { theme.color_text })
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );

    if !locked {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        trig = trig
            .cursor(Cursor::Pointer)
            .hover_border(theme.primary.hover)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |mut sa, tx| {
                select_active_property(&st, &sc, &gk, &ik, &cb, sa.reborrow(), tx);
                st.update(&sc, &gk, PropertyGridStoreState::default, |s| {
                    s.open_popup_key = if s.open_popup_key.as_deref() == Some(ik.as_str()) { None } else { Some(ik.clone()) };
                });
            }));
    } else {
        trig = trig.cursor(Cursor::NotAllowed);
    }

    if is_open {
        let (st_c, sc_c, gk_c) = (ectx.store.clone(), ectx.scope.to_owned(), ectx.grid_key.to_owned());
        let close_tx = TxHandler::any(move |_| {
            st_c.update(&sc_c, &gk_c, PropertyGridStoreState::default, |s| s.open_popup_key = None);
        });
        antd_primitives::primitives::PopupDismiss::new(
            format!("{}-color-scrim-{}", ectx.grid_key, item.key),
            close_tx.clone(),
        )
        .protect_popup(format!("{}-color-pop-{}", ectx.grid_key, item.key))
        .protect_trigger(trig_key.clone())
        .push(cx);

        let palette: Vec<Color> = if presets.is_empty() {
            DEFAULT_COLOR_PRESETS.iter().copied().map(antd_tokens::types::hex).collect()
        } else {
            presets.to_vec()
        };

        let mut swatches = row().flex_wrap().gap(6.0).max_w(188.0);
        for (idx, &swatch_c) in palette.iter().enumerate() {
            let active = swatch_c == cur;
            let (st, sc, gk, ik, snap, cb) = (
                ectx.store.clone(),
                ectx.scope.to_owned(),
                ectx.grid_key.to_owned(),
                item.key.clone(),
                item.value.clone(),
                ectx.callbacks.clone(),
            );
            let inner = if active {
                ConcentricRing::new(22.0, 2.0, theme.primary.base, theme.color_bg_elevated)
                    .child(el().w(14.0).h(14.0).radius(7.0).fill(swatch_c))
                    .build()
            } else {
                el().w(18.0).h(18.0).radius(9.0).fill(swatch_c)
            };
            swatches = swatches.child(
                el().key(format!("{}-swatch-{}-{idx}", ectx.grid_key, item.key))
                    .role("button")
                    .label(to_hex(swatch_c))
                    .size(22.0, 22.0)
                    .center()
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .preserve_focus_on_press(true)
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        st.update(&sc, &gk, PropertyGridStoreState::default, |s| s.open_popup_key = None);
                        commit_property_value(&st, &sc, &gk, &ik, &snap, PropertyValue::Color(swatch_c), &cb, sa, tx);
                    }))
                    .child(inner),
            );
        }

        let hex_draft = match ectx.state.draft_edits.get(&format!("{}::hex", item.key)) {
            Some((synced, ed)) if *synced == hex_str => ed.clone(),
            _ => TextEdit::new(&hex_str),
        };
        let hex_key = format!("{}-color-hex-{}", ectx.grid_key, item.key);
        let hex_focus = hex_key.clone();
        let (st_h, sc_h, gk_h, ik_h, snap_h, cb_h, cur_hex) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
            hex_str,
        );
        let hex_field = text_input(&hex_draft, theme.font_tabular(theme.font_size_sm))
            .key(hex_key)
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align_y(Align::Center)
            .color(theme.color_text)
            .caret(theme.color_text, theme.primary.base.alpha(0.22))
            .focusable(true)
            .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                tx.focus(&hex_focus, false);
                true
            }))
            .on_input_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                if matches!(ev.key, Key::Escape | Key::Tab) {
                    return false;
                }
                let draft_k = format!("{ik_h}::hex");
                let mut parsed_color = None;
                let mut handled = false;
                st_h.update(&sc_h, &gk_h, PropertyGridStoreState::default, |s| {
                    let entry = s.draft_edits.entry(draft_k).or_insert_with(|| (cur_hex.clone(), TextEdit::new(&cur_hex)));
                    let prev = entry.1.text.clone();
                    entry.1.set_return_inserts_newline(false);
                    let outcome = entry.1.key(ev, None);
                    if entry.1.text != prev {
                        handled = true;
                        if let Some(c) = parse_hex(entry.1.text.trim()) {
                            entry.0 = to_hex(c).to_ascii_uppercase();
                            parsed_color = Some(c);
                        }
                    } else if outcome.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End) {
                        handled = true;
                    }
                });
                if let Some(c) = parsed_color {
                    commit_property_value(&st_h, &sc_h, &gk_h, &ik_h, &snap_h, PropertyValue::Color(c), &cb_h, sa.reborrow(), tx);
                }
                handled
            }));

        let hex_box = FieldChrome::new(format!("{}-color-hex-box-{}", ectx.grid_key, item.key))
            .variant(Variant::Outlined)
            .size(ComponentSize::Small)
            .shell(hex_field, cx)
            .h(24.0);

        PopupFrame::new(format!("{}-color-pop-{}", ectx.grid_key, item.key), trig_key.clone())
            .placement(Placement::BottomLeft)
            .width_mode(PopupWidthMode::FitContent)
            .padding(8.0)
            .child_gap(8.0)
            .focus_return(trig_key)
            .on_close(close_tx)
            .child(swatches)
            .child(hex_box)
            .push(cx);
    }
    trig
}

fn render_path_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: String,
    directory: bool,
    allowed_extensions: &[String],
    locked: bool,
) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let host = cx.host().clone();

    let draft = match ectx.state.draft_edits.get(&item.key) {
        Some((synced, ed)) if *synced == cur => ed.clone(),
        _ => TextEdit::new(&cur),
    };
    let input_key = format!("{}-path-input-{}", ectx.grid_key, item.key);
    let fkey = input_key.clone();
    let draft = cx.resolve_pooled_text_edit(&input_key, &draft);
    let pool_lens = (!locked)
        .then(|| cx.pooled_text_edit_lens(&input_key, draft.clone()))
        .flatten();
    let fg = if item.disabled {
        theme.color_text_disabled
    } else if item.read_only {
        theme.color_text_secondary
    } else {
        theme.color_text
    };
    let mut field = text_input(&draft, if ectx.is_dense { theme.font_sm() } else { theme.font_base() })
        .key(input_key.clone())
        .label(item.label.clone())
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .align_y(Align::Center)
        .color(fg)
        .caret(theme.color_text, theme.primary.base.alpha(0.22))
        .read_only(locked);

    if locked {
        field = field.focusable(false).inert();
    } else {
        let (st_p, sc_p, gk_p, ik_p, cb_p) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        let (st_k, sc_k, gk_k, ik_k, snap_k, cb_k, cur_k) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
            cur,
        );
        if let Some(lens) = pool_lens {
            let lc = lens.clone();
            field = field
                .on_edit_handler(lens)
                .on_input_press_handler(InputPressHandler::from_erased(move |sa, _, tx| {
                    select_active_property(&st_p, &sc_p, &gk_p, &ik_p, &cb_p, sa, tx);
                    tx.focus(&fkey, false);
                    false
                }))
                .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    let Some(ed) = lc.try_call(sa.reborrow()) else { return };
                    let snap = ed.clone();
                    let txt = snap.text.clone();
                    antd_primitives::mirror_slot_edit(&st_k, &sc_k, &input_key, ed);
                    st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                        s.draft_edits.insert(ik_k.clone(), (txt.clone(), snap));
                    });
                    commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, PropertyValue::Path(PathBuf::from(txt)), &cb_k, sa, tx);
                }));
        } else {
            field = field
                .focusable(true)
                .on_input_press_handler(InputPressHandler::from_erased(move |sa, _, tx| {
                    select_active_property(&st_p, &sc_p, &gk_p, &ik_p, &cb_p, sa, tx);
                    tx.focus(&fkey, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                    if matches!(ev.key, Key::Escape | Key::Tab) {
                        return false;
                    }
                    let mut next_path: Option<String> = None;
                    let mut handled = false;
                    st_k.update(&sc_k, &gk_k, PropertyGridStoreState::default, |s| {
                        let entry = s.draft_edits.entry(ik_k.clone()).or_insert_with(|| (cur_k.clone(), TextEdit::new(&cur_k)));
                        let prev = entry.1.text.clone();
                        entry.1.set_return_inserts_newline(false);
                        let outcome = entry.1.key(ev, None);
                        if entry.1.text != prev {
                            let txt = entry.1.text.clone();
                            entry.0 = txt.clone();
                            next_path = Some(txt);
                            handled = true;
                        } else if outcome.copy.is_some() || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End) {
                            handled = true;
                        }
                    });
                    if let Some(txt) = next_path {
                        commit_property_value(&st_k, &sc_k, &gk_k, &ik_k, &snap_k, PropertyValue::Path(PathBuf::from(txt)), &cb_k, sa.reborrow(), tx);
                    }
                    handled
                }));
        }
    }

    let mut chrome_builder = FieldChrome::new(format!("{}-path-chrome-{}", ectx.grid_key, item.key))
        .variant(Variant::Outlined)
        .size(ComponentSize::Small)
        .disabled(item.disabled);
    if item.read_only && !item.disabled {
        chrome_builder = chrome_builder
            .track_focus_within(false)
            .focused(false)
            .bg(theme.color_fill_quaternary)
            .border_color(theme.color_border_secondary);
    }
    let mut chrome = chrome_builder
        .shell(field, cx)
        .h(ectx.editor_height)
        .grow(1.0)
        .min_w(0.0);
    if item.read_only && !item.disabled {
        let (st, sc, gk, ik, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            ectx.callbacks.clone(),
        );
        chrome = chrome
            .role("group")
            .label(item.label.clone())
            .cursor(Cursor::Default)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                select_active_property(&st, &sc, &gk, &ik, &cb, sa, tx);
            }));
    }
    if item.read_only {
        return row().w_full().min_w(0.0).center_y().child(chrome);
    }

    let mut browse_btn = row()
        .key(format!("{}-browse-{}", ectx.grid_key, item.key))
        .role("button")
        .label(pl.browse_path.clone())
        .help(pl.browse_path.clone())
        .h(ectx.editor_height)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .radius(theme.border_radius_sm)
        .fill(if locked { theme.color_bg_container_disabled } else { theme.color_bg_container })
        .border(1.0, theme.color_border)
        .child(AntIcon::new(&FOLDER_OPEN).size(12.0).color(if locked { theme.color_text_disabled } else { theme.color_text_secondary }).build(cx))
        .child(text(pl.browse_path.clone()).font(theme.font_sm()).color(if locked { theme.color_text_disabled } else { theme.color_text }));

    if !locked {
        let (st, sc, gk, ik, snap, cb) = (
            ectx.store.clone(),
            ectx.scope.to_owned(),
            ectx.grid_key.to_owned(),
            item.key.clone(),
            item.value.clone(),
            ectx.callbacks.clone(),
        );
        let mut opts = FileDialogOptions::new().title(pl.browse_path.clone()).multiple(false);
        if !allowed_extensions.is_empty() {
            opts = opts.filter(FileFilter::new(allowed_extensions.join(", "), allowed_extensions));
        }
        browse_btn = browse_btn
            .cursor(Cursor::Pointer)
            .hover_border(theme.primary.hover)
            .hover_fill(theme.color_bg_text_hover)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |mut sa, tx| {
                select_active_property(&st, &sc, &gk, &ik, &cb, sa.reborrow(), tx);
                let (st_f, sc_f, gk_f, ik_f, snap_f, cb_f) = (
                    st.clone(), sc.clone(), gk.clone(), ik.clone(), snap.clone(), cb.clone(),
                );
                let finish = move |host_st: HostState<'_>, chosen: PathBuf, tx: &mut Tx| {
                    let norm = normalize_path(&chosen);
                    let disp = norm.to_string_lossy().into_owned();
                    st_f.update(&sc_f, &gk_f, PropertyGridStoreState::default, |s| {
                        s.draft_edits.insert(ik_f.clone(), (disp.clone(), TextEdit::new(&disp)));
                    });
                    if let HostState::Access(access) = host_st {
                        commit_property_value(&st_f, &sc_f, &gk_f, &ik_f, &snap_f, PropertyValue::Path(norm), &cb_f, access, tx);
                    }
                };
                if directory {
                    host.request_folder(HostState::Access(sa), &opts, tx, Box::new(move |hs, dir, tx| {
                        if let Some(p) = dir { finish(hs, p, tx); }
                    }));
                } else {
                    host.request_files(HostState::Access(sa), &opts, tx, Box::new(move |hs, files, tx| {
                        if let Some(p) = files.into_iter().next() { finish(hs, p, tx); }
                    }));
                }
            }));
    } else {
        browse_btn = browse_btn.cursor(Cursor::NotAllowed);
    }

    row().w_full().min_w(0.0).center_y().gap(4.0).child(chrome).child(browse_btn)
}

fn render_align_editor(
    cx: &UiCtx,
    ectx: &EditorCtx<'_>,
    item: &PropertyItem,
    cur: PropertyAlign,
    locked: bool,
) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let pl = &dl.property_grid;
    let options = [
        (PropertyAlign::Start, "start", &pl.align_start),
        (PropertyAlign::Center, "center", &pl.align_center),
        (PropertyAlign::End, "end", &pl.align_end),
        (PropertyAlign::Stretch, "stretch", &pl.align_stretch),
    ];

    let mut seg = row()
        .w_full()
        .h(ectx.editor_height)
        .padding(2.0)
        .gap(2.0)
        .radius(theme.border_radius_sm)
        .fill(theme.color_fill_tertiary)
        .border(1.0, theme.color_border_secondary);

    for (val, tag, label) in options {
        let active = cur == val;
        let mut cell = el()
            .key(format!("{}-align-{}-{tag}", ectx.grid_key, item.key))
            .role("button")
            .label(label.clone())
            .help(label.clone())
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .h_full()
            .center()
            .radius(theme.border_radius_xs)
            .fill(if active { theme.color_bg_container } else { Color::TRANSPARENT })
            .child(
                text(label.clone())
                    .font(theme.font_sm())
                    .color(if locked {
                        theme.color_text_disabled
                    } else if active {
                        theme.primary.text
                    } else {
                        theme.color_text_secondary
                    })
                    .truncate(),
            );

        if !locked {
            let (st, sc, gk, ik, snap, cb) = (
                ectx.store.clone(),
                ectx.scope.to_owned(),
                ectx.grid_key.to_owned(),
                item.key.clone(),
                item.value.clone(),
                ectx.callbacks.clone(),
            );
            cell = cell
                .cursor(Cursor::Pointer)
                .hover_fill(if active { theme.color_bg_container } else { theme.color_bg_text_hover })
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    commit_property_value(&st, &sc, &gk, &ik, &snap, PropertyValue::Align(val), &cb, sa, tx);
                }));
        } else {
            cell = cell.cursor(Cursor::NotAllowed);
        }
        seg = seg.child(cell);
    }
    seg
}
