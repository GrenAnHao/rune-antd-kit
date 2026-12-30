//! Rendering pipeline for [`KeyValueEditor`]: `Table` ↔ `Bulk .env` sync, row reorder,
//! validation badge, presets, and `.env` / `JSON` / `cURL` / `Headers` export preview.

use std::collections::HashMap;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{CheckIndicator, CheckIndicatorState};
use antd_tokens::alpha_over;
use antd_tokens::types::ValidateStatus;
use rune::{
    Cursor, El, InputPressHandler, KeyHandler, ScrollSpec, TextEdit, TextStyle, TxHandler, col,
    el, row, text, text_input,
};

use super::presets::{
    is_valid_env_key, parse_dotenv_to_rows, preset_llm_api, preset_rust_prod, preset_scada_edge,
    serialize_rows_to_dotenv,
};
use super::{
    KeyValueEditor, KeyValueEditorPart, KeyValueEditorUiState, KeyValueExportFormat, KeyValueRow,
    KvEditMode, format_kv_export,
};
use crate::devtools::syntax::highlight_code_line;
use crate::devtools::{dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::DesktopLocale;

pub(crate) fn build_kv_editor(spec: KeyValueEditor, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let host = cx.host().clone();

    let init_rows = spec.rows.clone();
    let init_export = spec.show_export_default;
    let ui = store.get_or_insert_with(&scope, &spec.key, || {
        let mut kd = HashMap::new();
        let mut vd = HashMap::new();
        for r in &init_rows {
            kd.insert(r.id.clone(), TextEdit::new(r.key.clone()));
            vd.insert(r.id.clone(), TextEdit::new(r.value.clone()));
        }
        KeyValueEditorUiState {
            rows: None,
            next_seq: init_rows.len() + 1,
            show_export: init_export,
            bulk_draft: TextEdit::new(serialize_rows_to_dotenv(&init_rows)),
            key_drafts: kd,
            val_drafts: vd,
            ..KeyValueEditorUiState::default()
        }
    });
    let rows: Vec<KeyValueRow> = ui.rows.clone().unwrap_or_else(|| spec.rows.clone());

    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut invalid_keys = Vec::new();
    for r in &rows {
        let k = r.key.trim();
        if !k.is_empty() {
            if !is_valid_env_key(k) {
                invalid_keys.push(k.to_owned());
            }
            if r.enabled {
                *counts.entry(k.to_owned()).or_default() += 1;
            }
        }
    }
    let mut dup_keys: Vec<String> = counts
        .iter()
        .filter_map(|(k, c)| (*c > 1).then_some(k.clone()))
        .collect();
    dup_keys.sort();

    let bg = dev_surface(theme);
    let rec = dev_recessed(theme);
    let code_bg = dev_code_bg(theme);

    let make_btn = |key: String, label: String, active: bool, handler: TxHandler| {
        let fill = if active { theme.primary.bg } else { rec };
        let fg = if active {
            ensure_dev_aa(theme.primary.text, fill, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text, fill, theme.dark)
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

    // Validation status badge
    let (badge_txt, badge_col) = if !invalid_keys.is_empty() {
        (loc.kv_invalid_key_badge.clone(), theme.error.base)
    } else if !dup_keys.is_empty() {
        (loc.format_duplicate_keys(&dup_keys.join(", ")), theme.warning.base)
    } else {
        (loc.kv_valid_badge.clone(), theme.success.base)
    };
    let badge_bg = alpha_over(badge_col.alpha(if theme.dark { 0.18 } else { 0.12 }), bg);
    let mut validation_badge = el()
        .px(7.0)
        .h(20.0)
        .radius(theme.border_radius_sm)
        .fill(badge_bg)
        .border(1.0, badge_col.alpha(0.45))
        .center()
        .child(
            text(badge_txt)
                .font(TextStyle::new(10.0, 600.0).lh(12.0))
                .color(ensure_dev_aa(badge_col, badge_bg, theme.dark)),
        );
    if !dup_keys.is_empty() && invalid_keys.is_empty() {
        validation_badge = validation_badge.key(format!("{}/dup-warning", spec.key));
    }

    // Table ↔ Bulk .env toggle
    let st_mt = store.clone();
    let sc_mt = scope.clone();
    let k_mt = spec.key.clone();
    let rows_mt = rows.clone();
    let st_mb = store.clone();
    let sc_mb = scope.clone();
    let k_mb = spec.key.clone();
    let rows_mb = rows.clone();
    let mode_toggle = row()
        .gap(3.0)
        .center_y()
        .child(make_btn(
            format!("{}/mode-table", spec.key),
            loc.kv_mode_table.clone(),
            ui.edit_mode == KvEditMode::Table,
            TxHandler::from_erased(move |_, _tx| {
                st_mt.update(&sc_mt, &k_mt, KeyValueEditorUiState::default, |u| {
                    u.edit_mode = KvEditMode::Table;
                    let cur = u.rows.clone().unwrap_or_else(|| rows_mt.clone());
                    for r in &cur {
                        u.key_drafts.insert(r.id.clone(), TextEdit::new(r.key.clone()));
                        u.val_drafts.insert(r.id.clone(), TextEdit::new(r.value.clone()));
                    }
                });
            }),
        ))
        .child(make_btn(
            format!("{}/mode-bulk", spec.key),
            loc.kv_mode_bulk.clone(),
            ui.edit_mode == KvEditMode::BulkEnv,
            TxHandler::from_erased(move |_, _tx| {
                st_mb.update(&sc_mb, &k_mb, KeyValueEditorUiState::default, |u| {
                    let cur = u.rows.clone().unwrap_or_else(|| rows_mb.clone());
                    u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                    u.edit_mode = KvEditMode::BulkEnv;
                });
            }),
        ));

    // Add row + Export preview toggle
    let st_add = store.clone();
    let sc_add = scope.clone();
    let k_add = spec.key.clone();
    let rows_add = rows.clone();
    let on_ch_add = spec.on_change.clone();
    let add_btn = make_btn(
        format!("{}/add", spec.key),
        format!("+ {}", loc.kv_add_row),
        false,
        TxHandler::from_erased(move |sa, tx| {
            let mut emitted = None;
            st_add.update(&sc_add, &k_add, KeyValueEditorUiState::default, |u| {
                let mut cur = u.rows.clone().unwrap_or_else(|| rows_add.clone());
                let id = format!("row-{}", u.next_seq.max(cur.len() + 1));
                u.next_seq = u.next_seq.max(cur.len() + 1) + 1;
                cur.push(KeyValueRow::new(id.clone(), "", ""));
                u.key_drafts.insert(id.clone(), TextEdit::default());
                u.val_drafts.insert(id, TextEdit::default());
                u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                emitted = Some(cur.clone());
                u.rows = Some(cur);
            });
            if let (Some(next), Some(cb)) = (emitted, &on_ch_add) {
                cb(sa, next, tx);
            }
        }),
    );

    let st_exp = store.clone();
    let sc_exp = scope.clone();
    let k_exp = spec.key.clone();
    let export_btn = make_btn(
        format!("{}/preview-toggle", spec.key),
        if ui.show_export {
            loc.kv_hide_preview.clone()
        } else {
            loc.kv_export_preview.clone()
        },
        ui.show_export,
        TxHandler::from_erased(move |_, _tx| {
            st_exp.update(&sc_exp, &k_exp, KeyValueEditorUiState::default, |u| {
                u.show_export = !u.show_export;
            });
        }),
    );

    let mut left_tb = row().gap(8.0).flex_wrap().center_y().grow(1.0).min_w(0.0);
    if let Some(title) = spec.title.clone() {
        left_tb = left_tb.child(
            text(title)
                .font(TextStyle::new(12.5, 600.0).lh(18.0))
                .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
        );
    }
    left_tb = left_tb.child(mode_toggle).child(validation_badge);

    let toolbar = spec.parts.apply_part(KeyValueEditorPart::Toolbar, row()
            .w_full()
            .px(12.0)
            .py(7.0)
            .gap(8.0)
            .flex_wrap()
            .justify_between()
            .center_y()
            .fill(bg)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
            .child(left_tb)
            .child(row().gap(5.0).center_y().child(add_btn).child(export_btn)), theme);

    // Optional preset template bar
    let preset_bar = if spec.show_presets {
        let mut pb = row()
            .w_full()
            .px(12.0)
            .py(5.0)
            .gap(6.0)
            .flex_wrap()
            .center_y()
            .fill(rec)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
            .child(
                text(format!("{}:", loc.kv_presets_label))
                    .font(TextStyle::new(10.5, 600.0).lh(14.0))
                    .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark)),
            );
        for (slug, label, factory) in [
            ("rust-prod", "Rust Prod", preset_rust_prod as fn() -> Vec<KeyValueRow>),
            ("llm-api", "LLM API", preset_llm_api),
            ("scada", "SCADA Edge", preset_scada_edge),
        ] {
            let st_p = store.clone();
            let sc_p = scope.clone();
            let k_p = spec.key.clone();
            let on_ch_p = spec.on_change.clone();
            pb = pb.child(make_btn(
                format!("{}/preset-{slug}", spec.key),
                label.into(),
                false,
                TxHandler::from_erased(move |sa, tx| {
                    let next = factory();
                    st_p.update(&sc_p, &k_p, KeyValueEditorUiState::default, |u| {
                        u.key_drafts.clear();
                        u.val_drafts.clear();
                        for r in &next {
                            u.key_drafts.insert(r.id.clone(), TextEdit::new(r.key.clone()));
                            u.val_drafts.insert(r.id.clone(), TextEdit::new(r.value.clone()));
                        }
                        u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&next));
                        u.rows = Some(next.clone());
                        u.copied_export = false;
                    });
                    if let Some(cb) = &on_ch_p {
                        cb(sa, next, tx);
                    }
                }),
            ));
        }
        Some(pb)
    } else {
        None
    };

    // Main body: Table mode vs Bulk .env mode
    let body_inner = if ui.edit_mode == KvEditMode::BulkEnv {
        let bulk_key = format!("{}/bulk-input", spec.key);
        let bulk_focus = bulk_key.clone();
        let st_b = store.clone();
        let sc_b = scope.clone();
        let k_b = spec.key.clone();
        let rows_b = rows.clone();
        let on_ch_b = spec.on_change.clone();
        let bulk_init = cx.resolve_pooled_text_edit(&bulk_key, &ui.bulk_draft);
        let pool_lens = cx.pooled_text_edit_lens(&bulk_key, bulk_init.clone());
        let mut field = text_input(&bulk_init, TextStyle::new(12.0, 400.0).mono().lh(19.0))
            .key(bulk_key.clone())
            .label(loc.kv_mode_bulk.clone())
            .w_full()
            .min_h(170.0)
            .color(ensure_dev_aa(theme.color_text, code_bg, theme.dark))
            .caret(theme.color_text, theme.primary.base.alpha(0.24))
            .placeholder(loc.kv_bulk_hint.clone(), theme.color_text_placeholder);
        if let Some(lens) = pool_lens {
            let lc = lens.clone();
            field = field
                .on_edit_handler(lens)
                .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                    tx.focus(&bulk_focus, false);
                    false
                }))
                .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    let Some(ed) = lc.try_call(sa.reborrow()) else { return };
                    let snap = ed.clone();
                    let mut parsed_out = None;
                    st_b.update(&sc_b, &k_b, KeyValueEditorUiState::default, |u| {
                        u.bulk_draft = snap;
                        let existing = u.rows.clone().unwrap_or_else(|| rows_b.clone());
                        let parsed = parse_dotenv_to_rows(&u.bulk_draft.text, &existing);
                        u.key_drafts.clear();
                        u.val_drafts.clear();
                        for r in &parsed {
                            u.key_drafts.insert(r.id.clone(), TextEdit::new(r.key.clone()));
                            u.val_drafts.insert(r.id.clone(), TextEdit::new(r.value.clone()));
                        }
                        u.rows = Some(parsed.clone());
                        parsed_out = Some(parsed);
                        tx.instant();
                    });
                    if let (Some(next), Some(cb)) = (parsed_out, &on_ch_b) {
                        cb(sa, next, tx);
                    }
                }));
        } else {
            field = field
                .focusable(true)
                .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                    tx.focus(&bulk_focus, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                    let mut parsed_out = None;
                    let mut handled = false;
                    st_b.update(&sc_b, &k_b, KeyValueEditorUiState::default, |u| {
                        if crate::devtools::text_edit_step(&mut u.bulk_draft, ev) {
                            let existing = u.rows.clone().unwrap_or_else(|| rows_b.clone());
                            let parsed = parse_dotenv_to_rows(&u.bulk_draft.text, &existing);
                            u.key_drafts.clear();
                            u.val_drafts.clear();
                            for r in &parsed {
                                u.key_drafts.insert(r.id.clone(), TextEdit::new(r.key.clone()));
                                u.val_drafts.insert(r.id.clone(), TextEdit::new(r.value.clone()));
                            }
                            u.rows = Some(parsed.clone());
                            parsed_out = Some(parsed);
                            tx.instant();
                            handled = true;
                        }
                    });
                    if let (Some(next), Some(cb)) = (parsed_out, &on_ch_b) {
                        cb(sa, next, tx);
                    }
                    handled
                }));
        }
        col()
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .fill(code_bg)
            .child(
                text(loc.kv_bulk_hint.clone())
                    .font(TextStyle::new(10.5, 400.0).lh(14.0))
                    .color(ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark)),
            )
            .child(
                el().w_full()
                    .padding(8.0)
                    .radius(theme.border_radius_sm)
                    .fill(bg)
                    .border(1.0, theme.color_border_secondary)
                    .child(field),
            )
    } else {
        let mut table = col().w_full().min_w(0.0).fill(bg);
        let row_count = rows.len();
        for (idx, r) in rows.iter().enumerate() {
            let k_trim = r.key.trim();
            let is_dup = r.enabled && !k_trim.is_empty() && counts.get(k_trim).copied().unwrap_or(0) > 1;
            let is_invalid = !is_valid_env_key(k_trim);
            let k_draft = ui
                .key_drafts
                .get(&r.id)
                .cloned()
                .unwrap_or_else(|| TextEdit::new(r.key.clone()));
            let v_draft = ui
                .val_drafts
                .get(&r.id)
                .cloned()
                .unwrap_or_else(|| TextEdit::new(r.value.clone()));
            let is_revealed = ui.revealed.contains(&r.id);

            let st_en = store.clone();
            let sc_en = scope.clone();
            let k_en = spec.key.clone();
            let id_en = r.id.clone();
            let rows_en = rows.clone();
            let on_ch_en = spec.on_change.clone();
            let check_el = el()
                .key(format!("{}/en-{}", spec.key, r.id))
                .role("checkbox")
                .label(loc.kv_enable_row.clone())
                .checked(r.enabled)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let mut emitted = None;
                    st_en.update(&sc_en, &k_en, KeyValueEditorUiState::default, |u| {
                        let mut cur = u.rows.clone().unwrap_or_else(|| rows_en.clone());
                        if let Some(target) = cur.iter_mut().find(|x| x.id == id_en) {
                            target.enabled = !target.enabled;
                        }
                        u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                        emitted = Some(cur.clone());
                        u.rows = Some(cur);
                    });
                    if let (Some(next), Some(cb)) = (emitted, &on_ch_en) {
                        cb(sa, next, tx);
                    }
                }))
                .child(
                    CheckIndicator::new(if r.enabled {
                        CheckIndicatorState::Checked
                    } else {
                        CheckIndicatorState::Unchecked
                    })
                    .build(cx),
                );

            let key_in_key = format!("{}/key-{}", spec.key, r.id);
            let key_in_focus = key_in_key.clone();
            let st_ki = store.clone();
            let sc_ki = scope.clone();
            let k_ki = spec.key.clone();
            let id_ki = r.id.clone();
            let rows_ki = rows.clone();
            let on_ch_ki = spec.on_change.clone();
            let key_field = build_inline_text_input(
                cx,
                key_in_key,
                loc.kv_key_placeholder.clone(),
                &k_draft,
                TextStyle::new(11.5, 400.0).mono().lh(15.0),
                Some(loc.kv_key_placeholder.as_str()),
                false,
                false,
            )
            .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                tx.focus(&key_in_focus, false);
                true
            }))
            .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                let mut emitted = None;
                let mut handled = false;
                st_ki.update(&sc_ki, &k_ki, KeyValueEditorUiState::default, |u| {
                    let entry = u.key_drafts.entry(id_ki.clone()).or_default();
                    if crate::devtools::text_edit_step(entry, ev) {
                        let new_k = entry.text.clone();
                        let mut cur = u.rows.clone().unwrap_or_else(|| rows_ki.clone());
                        if let Some(target) = cur.iter_mut().find(|x| x.id == id_ki) {
                            target.key = new_k;
                        }
                        u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                        emitted = Some(cur.clone());
                        u.rows = Some(cur);
                        tx.instant();
                        handled = true;
                    }
                });
                if let (Some(next), Some(cb)) = (emitted, &on_ch_ki) {
                    cb(sa, next, tx);
                }
                handled
            }));

            let key_box = build_inline_chrome(
                cx,
                InlineChromeSpec {
                    key: format!("{}/key-chrome-{}", spec.key, r.id),
                    height: 26.0,
                    disabled: false,
                    read_only: false,
                    status: if is_invalid {
                        Some(ValidateStatus::Error)
                    } else if is_dup {
                        Some(ValidateStatus::Warning)
                    } else {
                        None
                    },
                    focused: None,
                },
                key_field,
            )
            .w(170.0)
            .min_w(110.0);

            let masked = r.secret && !is_revealed;
            let val_cell = if masked {
                el().key(format!("{}/vm-{}", spec.key, r.id))
                    .grow(1.0)
                    .min_w(100.0)
                    .h(26.0)
                    .px(8.0)
                    .radius(theme.border_radius_sm)
                    .fill(rec)
                    .border(1.0, theme.color_border_secondary)
                    .center_y()
                    .child(
                        text("••••••••••••")
                            .font(TextStyle::new(12.0, 400.0).mono().lh(15.0))
                            .color(ensure_dev_aa(theme.color_text_tertiary, rec, theme.dark)),
                    )
            } else {
                let val_in_key = format!("{}/v-{}", spec.key, r.id);
                let val_in_focus = val_in_key.clone();
                let st_vi = store.clone();
                let sc_vi = scope.clone();
                let k_vi = spec.key.clone();
                let id_vi = r.id.clone();
                let rows_vi = rows.clone();
                let on_ch_vi = spec.on_change.clone();
                let vf = build_inline_text_input(
                    cx,
                    val_in_key,
                    loc.kv_value_placeholder.clone(),
                    &v_draft,
                    TextStyle::new(11.5, 400.0).mono().lh(15.0),
                    Some(loc.kv_value_placeholder.as_str()),
                    false,
                    false,
                )
                .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                    tx.focus(&val_in_focus, false);
                    true
                }))
                .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                    let mut emitted = None;
                    let mut handled = false;
                    st_vi.update(&sc_vi, &k_vi, KeyValueEditorUiState::default, |u| {
                        let entry = u.val_drafts.entry(id_vi.clone()).or_default();
                        if crate::devtools::text_edit_step(entry, ev) {
                            let new_v = entry.text.clone();
                            let mut cur = u.rows.clone().unwrap_or_else(|| rows_vi.clone());
                            if let Some(target) = cur.iter_mut().find(|x| x.id == id_vi) {
                                target.value = new_v;
                            }
                            u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                            emitted = Some(cur.clone());
                            u.rows = Some(cur);
                            tx.instant();
                            handled = true;
                        }
                    });
                    if let (Some(next), Some(cb)) = (emitted, &on_ch_vi) {
                        cb(sa, next, tx);
                    }
                    handled
                }));
                build_inline_chrome(
                    cx,
                    InlineChromeSpec {
                        key: format!("{}/val-chrome-{}", spec.key, r.id),
                        height: 26.0,
                        disabled: false,
                        read_only: false,
                        status: None,
                        focused: None,
                    },
                    vf,
                )
                .grow(1.0)
                .min_w(100.0)
            };

            let mut actions = row().w(104.0).shrink_by(0.0).justify_end().gap(3.0).center_y();
            if idx > 0 {
                let st_u = store.clone();
                let sc_u = scope.clone();
                let k_u = spec.key.clone();
                let id_u = r.id.clone();
                let rows_u = rows.clone();
                let on_ch_u = spec.on_change.clone();
                actions = actions.child(
                    el().key(format!("{}/up-{}", spec.key, r.id))
                        .role("button")
                        .label(loc.kv_move_up.clone())
                        .w(22.0)
                        .h(22.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_u.update(&sc_u, &k_u, KeyValueEditorUiState::default, |u| {
                                let mut cur = u.rows.clone().unwrap_or_else(|| rows_u.clone());
                                if let Some(pos) = cur.iter().position(|x| x.id == id_u)
                                    && pos > 0
                                {
                                    cur.swap(pos - 1, pos);
                                    u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                                    emitted = Some(cur.clone());
                                    u.rows = Some(cur);
                                }
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_u) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::UP)
                                .size(10.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
                                .build(cx),
                        ),
                );
            }
            if idx + 1 < row_count {
                let st_d = store.clone();
                let sc_d = scope.clone();
                let k_d = spec.key.clone();
                let id_d = r.id.clone();
                let rows_d = rows.clone();
                let on_ch_d = spec.on_change.clone();
                actions = actions.child(
                    el().key(format!("{}/down-{}", spec.key, r.id))
                        .role("button")
                        .label(loc.kv_move_down.clone())
                        .w(22.0)
                        .h(22.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let mut emitted = None;
                            st_d.update(&sc_d, &k_d, KeyValueEditorUiState::default, |u| {
                                let mut cur = u.rows.clone().unwrap_or_else(|| rows_d.clone());
                                if let Some(pos) = cur.iter().position(|x| x.id == id_d)
                                    && pos + 1 < cur.len()
                                {
                                    cur.swap(pos, pos + 1);
                                    u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                                    emitted = Some(cur.clone());
                                    u.rows = Some(cur);
                                }
                            });
                            if let (Some(next), Some(cb)) = (emitted, &on_ch_d) {
                                cb(sa, next, tx);
                            }
                        }))
                        .child(
                            AntIcon::new(&core_icons::DOWN)
                                .size(10.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
                                .build(cx),
                        ),
                );
            }
            if r.secret {
                let st_rv = store.clone();
                let sc_rv = scope.clone();
                let k_rv = spec.key.clone();
                let id_rv = r.id.clone();
                actions = actions.child(
                    el().key(format!("{}/sec-{}", spec.key, r.id))
                        .role("button")
                        .label(if is_revealed {
                            loc.kv_hide_secret.clone()
                        } else {
                            loc.kv_show_secret.clone()
                        })
                        .w(22.0)
                        .h(22.0)
                        .radius(theme.border_radius_xs)
                        .center()
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(TxHandler::from_erased(move |_, _tx| {
                            st_rv.update(&sc_rv, &k_rv, KeyValueEditorUiState::default, |u| {
                                if !u.revealed.remove(&id_rv) {
                                    u.revealed.insert(id_rv.clone());
                                }
                            });
                        }))
                        .child(
                            AntIcon::new(if is_revealed {
                                &core_icons::EYE_INVISIBLE
                            } else {
                                &core_icons::EYE
                            })
                            .size(12.0)
                            .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
                            .build(cx),
                        ),
                );
            }
            let st_dl = store.clone();
            let sc_dl = scope.clone();
            let k_dl = spec.key.clone();
            let id_dl = r.id.clone();
            let rows_dl = rows.clone();
            let on_ch_dl = spec.on_change.clone();
            actions = actions.child(
                el().key(format!("{}/del-{}", spec.key, r.id))
                    .role("button")
                    .label(loc.kv_delete_row.clone())
                    .w(22.0)
                    .h(22.0)
                    .radius(theme.border_radius_xs)
                    .center()
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        let mut emitted = None;
                        st_dl.update(&sc_dl, &k_dl, KeyValueEditorUiState::default, |u| {
                            let mut cur = u.rows.clone().unwrap_or_else(|| rows_dl.clone());
                            cur.retain(|x| x.id != id_dl);
                            u.key_drafts.remove(&id_dl);
                            u.val_drafts.remove(&id_dl);
                            u.bulk_draft = TextEdit::new(serialize_rows_to_dotenv(&cur));
                            emitted = Some(cur.clone());
                            u.rows = Some(cur);
                        });
                        if let (Some(next), Some(cb)) = (emitted, &on_ch_dl) {
                            cb(sa, next, tx);
                        }
                    }))
                    .child(
                        AntIcon::new(&core_icons::DELETE)
                            .size(12.0)
                            .color(ensure_dev_aa(theme.error.base, bg, theme.dark))
                            .build(cx),
                    ),
            );

            table = table.child(
                row()
                    .key(format!("{}/row-{}", spec.key, r.id))
                    .w_full()
                    .min_w(0.0)
                    .px(12.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .opacity(if r.enabled { 1.0 } else { 0.62 })
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                    .child(check_el)
                    .child(key_box)
                    .child(val_cell)
                    .child(actions),
            );
        }
        table
    };

    let mut table_scroll = col()
        .key(format!("{}/body-scroll", spec.key))
        .w_full()
        .min_w(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(body_inner);
    if spec.flex_height {
        table_scroll = table_scroll.grow(1.0).min_h(0.0);
    } else if let Some(mh) = spec.max_height {
        table_scroll = table_scroll.max_h(mh);
    }
    let table_part = spec.parts.apply_part(KeyValueEditorPart::Table, table_scroll, theme);

    let export_panel = if ui.show_export {
        let formatted = format_kv_export(&rows, ui.export_format);
        let fmt_lang = match ui.export_format {
            KeyValueExportFormat::Json => "json",
            _ => "toml",
        };
        let mut tab_bar = row().gap(4.0).flex_wrap().center_y();
        for (fmt, slug, lbl) in [
            (KeyValueExportFormat::DotEnv, "dotenv", ".env"),
            (KeyValueExportFormat::Json, "json", "JSON"),
            (KeyValueExportFormat::Curl, "curl", loc.kv_export_curl.as_str()),
            (KeyValueExportFormat::Headers, "headers", "Headers"),
        ] {
            let st_f = store.clone();
            let sc_f = scope.clone();
            let k_f = spec.key.clone();
            tab_bar = tab_bar.child(make_btn(
                format!("{}/fmt-{slug}", spec.key),
                lbl.into(),
                ui.export_format == fmt,
                TxHandler::from_erased(move |_, _tx| {
                    st_f.update(&sc_f, &k_f, KeyValueEditorUiState::default, |u| {
                        u.export_format = fmt;
                        u.copied_export = false;
                    });
                }),
            ));
        }

        let h_cp = host.clone();
        let st_cp = store.clone();
        let sc_cp = scope.clone();
        let k_cp = spec.key.clone();
        let text_cp = formatted.clone();
        let copy_btn = make_btn(
            format!("{}/copy-export", spec.key),
            if ui.copied_export {
                loc.json_copied.clone()
            } else {
                loc.kv_copy_export.clone()
            },
            ui.copied_export,
            TxHandler::from_erased(move |_, tx| {
                let _ = h_cp.request_write_clipboard(&text_cp, tx);
                st_cp.update(&sc_cp, &k_cp, KeyValueEditorUiState::default, |u| {
                    u.copied_export = true;
                });
            }),
        );

        let mut code_col = col().w_full().min_w(0.0).py(6.0).px(10.0).fill(code_bg);
        for line in formatted.lines() {
            let spans = highlight_code_line(fmt_lang, line, code_bg, theme.dark);
            code_col = code_col.child(
                text(line.to_owned())
                    .font(TextStyle::new(11.0, 400.0).mono().lh(17.0))
                    .color(ensure_dev_aa(theme.color_text, code_bg, theme.dark))
                    .spans(spans)
                    .wrap(),
            );
        }

        Some(spec.parts.apply_part(KeyValueEditorPart::ExportPreview, col()
                .key(format!("{}/preview", spec.key))
                .w_full()
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
                .child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(6.0)
                        .justify_between()
                        .center_y()
                        .fill(rec)
                        .child(tab_bar)
                        .child(copy_btn),
                )
                .child(code_col), theme))
    } else {
        None
    };

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .fill(bg)
        .clip_rounded(theme.border_radius_lg)
        .child(toolbar);
    if let Some(pb) = preset_bar {
        root = root.child(pb);
    }
    root = root.child(table_part);
    if let Some(ep) = export_panel {
        root = root.child(ep);
    }
    if !spec.borderless {
        root = root
            .radius(theme.border_radius_lg)
            .border(1.0, theme.color_border_secondary);
    }
    if spec.flex_height {
        root = root.grow(1.0).h_full().min_h(0.0);
    }
    spec.parts.apply_root(root, theme)
}
