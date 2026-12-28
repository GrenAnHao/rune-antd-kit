//! Rendering pipeline for [`LogViewer`]: aligned tabular columns, ANSI SGR + yellow search/regex
//! highlighting, expandable JSON payload / stacktrace detail drawer, burst Start/Pause, Clear,
//! Copy Filtered, and strict `0-FPS` idle readout.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{
    OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarConfig, ScrollBarVisibility,
    build_overlay_scrollbar_track, get_or_init_overlay_scrollbar_handles,
};
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Cursor, El, Key, KeyHandler, LayoutHandler, ScrollSpec, Span, SpanBox, TextStyle, TxHandler,
    col, el, row, text,
};

use super::filter::{
    LogEntry, LogFilterCache, LogLevel, LogLevelIndex, find_match_ranges, parse_ansi_sgr,
    strip_ansi_fast,
};
use super::{LogViewer, LogViewerPart, LogViewerUiState, register_burst_handle};
use crate::data_grid::SafeRegex;
use crate::devtools::syntax::highlight_code_line;
use crate::devtools::{ansi_color, dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DesktopLocale;

const LOG_ROW_H: f32 = 23.0;
const DETAIL_H: f32 = 152.0;

fn row_top_offset(pos: usize, expanded_pos: Option<usize>) -> f32 {
    let base = pos as f32 * LOG_ROW_H;
    match expanded_pos {
        Some(ep) if pos > ep => base + DETAIL_H,
        _ => base,
    }
}

pub(crate) fn build_log_viewer(spec: LogViewer, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let host = cx.host().clone();

    let show_ts_def = spec.show_timestamps_default;
    let ft_def = spec.follow_tail_default;
    let init_h = spec.height;
    let mut ui = store.get_or_insert_with(&scope, &spec.key, || LogViewerUiState {
        show_timestamps: show_ts_def,
        follow_tail: ft_def,
        viewport_h: init_h,
        ..LogViewerUiState::default()
    });
    if spec.allow_burst {
        register_burst_handle(&store, &scope, &spec.key, ui.burst_running);
    }

    let base_len = if ui.cleared { 0 } else { spec.source.len() };
    let burst_entries = Rc::clone(&ui.burst_entries);
    let burst_len = burst_entries.len();
    let total_len = base_len + burst_len;
    let src_sig = (spec.source.version(), base_len, burst_len, ui.cleared);

    let get_entry = |idx: usize| -> Option<LogEntry> {
        if idx < base_len {
            spec.source.get(idx)
        } else {
            burst_entries.get(idx - base_len).cloned()
        }
    };

    let raw_query = ui.query.text.trim().to_owned();
    let compiled_re = if ui.regex_mode && !raw_query.is_empty() {
        Some(SafeRegex::compile(&raw_query, ui.case_sensitive))
    } else {
        None
    };
    let regex_err_now = compiled_re.as_ref().and_then(|r| r.as_ref().err().cloned());
    let re_ok = compiled_re.as_ref().and_then(|r| r.as_ref().ok());

    let sig = (
        src_sig.0,
        base_len,
        burst_len,
        ui.cleared,
        ui.level_mask,
        raw_query.clone(),
        ui.regex_mode,
        ui.case_sensitive,
    );

    let (filtered, level_counts, regex_error): (Rc<Vec<usize>>, [usize; 5], Option<String>) =
        match &ui.cache {
            Some(c) if c.sig == sig => (Rc::clone(&c.indices), c.counts, c.regex_error.clone()),
            _ => {
                let (level_bits, counts): (Rc<Vec<u8>>, [usize; 5]) = match &ui.level_index {
                    Some(idx) if idx.sig == src_sig => (Rc::clone(&idx.level_bits), idx.counts),
                    _ => {
                        let mut bits = Vec::with_capacity(total_len);
                        let mut counts = [0usize; 5];
                        for i in 0..base_len {
                            if let Some(entry) = spec.source.get(i) {
                                bits.push(entry.level.bit());
                                counts[entry.level as usize] += 1;
                            } else {
                                bits.push(0);
                            }
                        }
                        for entry in burst_entries.iter() {
                            bits.push(entry.level.bit());
                            counts[entry.level as usize] += 1;
                        }
                        let bits_rc = Rc::new(bits);
                        let built = LogLevelIndex {
                            sig: src_sig,
                            level_bits: Rc::clone(&bits_rc),
                            counts,
                        };
                        store.update(&scope, &spec.key, LogViewerUiState::default, |u| {
                            u.level_index = Some(built);
                        });
                        (bits_rc, counts)
                    }
                };
                let all_levels = ui.level_mask == LogLevel::all_mask();
                let mut idxs = Vec::with_capacity(if all_levels && raw_query.is_empty() {
                    total_len
                } else {
                    (total_len / 4).max(16)
                });
                if regex_err_now.is_none() {
                    if raw_query.is_empty() {
                        for (i, &bit) in level_bits.iter().enumerate() {
                            if bit != 0 && (all_levels || (ui.level_mask & bit) != 0) {
                                idxs.push(i);
                            }
                        }
                    } else {
                        let q_low = (!ui.case_sensitive && !ui.regex_mode)
                            .then(|| raw_query.to_ascii_lowercase());
                        for (i, &bit) in level_bits.iter().enumerate() {
                            if bit == 0 || (!all_levels && (ui.level_mask & bit) == 0) {
                                continue;
                            }
                            if let Some(entry) = get_entry(i) {
                                let plain = strip_ansi_fast(&entry.message);
                                let matched = if ui.regex_mode {
                                    re_ok.is_some_and(|re| {
                                        !re.find_all(&entry.target).is_empty()
                                            || !re.find_all(&plain).is_empty()
                                    })
                                } else if ui.case_sensitive {
                                    entry.target.contains(&raw_query) || plain.contains(&raw_query)
                                } else {
                                    let q = q_low.as_deref().unwrap_or("");
                                    entry.target.to_ascii_lowercase().contains(q)
                                        || plain.to_ascii_lowercase().contains(q)
                                };
                                if matched {
                                    idxs.push(i);
                                }
                            }
                        }
                    }
                }
                let rc = Rc::new(idxs);
                let cache = LogFilterCache {
                    sig,
                    indices: Rc::clone(&rc),
                    counts,
                    regex_error: regex_err_now.clone(),
                };
                store.update(&scope, &spec.key, LogViewerUiState::default, |u| {
                    u.cache = Some(cache);
                    u.active_match_pos = 0;
                });
                ui.cache = store
                    .get::<LogViewerUiState>(&scope, &spec.key)
                    .and_then(|s| s.cache);
                (rc, counts, regex_err_now)
            }
        };

    let bg = dev_surface(theme);
    let code_bg = dev_code_bg(theme);
    let rec = dev_recessed(theme);
    let scroll_key = format!("{}/scroll", spec.key);
    let shown_len = filtered.len();
    let active_match_pos = if shown_len == 0 {
        0
    } else {
        ui.active_match_pos.min(shown_len - 1)
    };
    let expanded_pos = ui
        .expanded_row
        .and_then(|orig| filtered.iter().position(|&idx| idx == orig));
    let total_content_h =
        shown_len as f32 * LOG_ROW_H + if expanded_pos.is_some() { DETAIL_H } else { 0.0 };

    // Level filter pills
    let mut pills = row().gap(4.0).flex_wrap().center_y();
    for lvl in LogLevel::ALL {
        let enabled = (ui.level_mask & lvl.bit()) != 0;
        let lc = lvl.color(theme.dark);
        let pill_fill = if enabled {
            alpha_over(lc.alpha(if theme.dark { 0.22 } else { 0.14 }), bg)
        } else {
            rec
        };
        let fg = if enabled {
            ensure_dev_aa(lc, pill_fill, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text_tertiary, pill_fill, theme.dark)
        };
        let st_lv = store.clone();
        let sc_lv = scope.clone();
        let k_lv = spec.key.clone();
        let cnt = level_counts[lvl as usize];
        pills = pills.child(
            row()
                .key(format!("{}/lvl-{}", spec.key, lvl.as_str()))
                .role("button")
                .label(format!("{} ({cnt})", lvl.as_str()))
                .checked(enabled)
                .px(6.0)
                .h(22.0)
                .gap(4.0)
                .radius(theme.border_radius_sm)
                .fill(pill_fill)
                .border(
                    1.0,
                    if enabled {
                        lc.alpha(0.55)
                    } else {
                        theme.color_border_secondary
                    },
                )
                .opacity(if enabled { 1.0 } else { 0.65 })
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center_y()
                .on_press(TxHandler::from_erased(move |_, _| {
                    st_lv.update(&sc_lv, &k_lv, LogViewerUiState::default, |u| {
                        u.level_mask ^= lvl.bit();
                        u.scroll_y = 0.0;
                        u.active_match_pos = 0;
                    });
                }))
                .child(text(lvl.as_str()).font(TextStyle::new(10.0, 700.0).lh(12.0)).color(fg))
                .child(
                    text(format_compact_count(cnt))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(fg),
                ),
        );
    }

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

    let st_q = store.clone();
    let sc_q = scope.clone();
    let k_q = spec.key.clone();
    let st_clr_q = store.clone();
    let sc_clr_q = scope.clone();
    let k_clr_q = spec.key.clone();
    let search_box = build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}/search-chrome", spec.key),
            input_key: format!("{}/search", spec.key),
            clear_key: format!("{}/search-clear", spec.key),
            draft: &ui.query,
            placeholder: loc.log_search_placeholder.clone(),
            clear_label: loc.log_clear_filter.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::from_erased(move |_, ev, tx| {
                let mut handled = false;
                st_q.update(&sc_q, &k_q, LogViewerUiState::default, |u| {
                    if ev.key == Key::Escape {
                        u.query.clear();
                        handled = true;
                    } else {
                        let prev = u.query.text.clone();
                        let out = u.query.key(ev, None);
                        handled = u.query.text != prev
                            || out.copy.is_some()
                            || matches!(ev.key, Key::Left | Key::Right | Key::Home | Key::End);
                    }
                    u.copied_tag = None;
                });
                if handled {
                    tx.instant();
                }
                handled
            }),
            on_clear: TxHandler::from_erased(move |_, tx| {
                st_clr_q.update(&sc_clr_q, &k_clr_q, LogViewerUiState::default, |u| {
                    u.query.clear();
                    u.active_match_pos = 0;
                    u.copied_tag = None;
                });
                tx.instant();
            }),
        },
    );

    let st_case = store.clone();
    let sc_case = scope.clone();
    let k_case = spec.key.clone();
    let st_rx = store.clone();
    let sc_rx = scope.clone();
    let k_rx = spec.key.clone();
    let st_ts = store.clone();
    let sc_ts = scope.clone();
    let k_ts = spec.key.clone();
    let st_ft = store.clone();
    let sc_ft = scope.clone();
    let k_ft = spec.key.clone();
    let sk_ft = scroll_key.clone();
    let eff_vh = ui.viewport_h.max(120.0);
    let tail_y = (total_content_h - eff_vh).max(0.0);

    let status_pill_bg = if ui.burst_running {
        alpha_over(theme.success.base.alpha(if theme.dark { 0.25 } else { 0.16 }), bg)
    } else {
        rec
    };
    let status_pill_fg = if ui.burst_running {
        ensure_dev_aa(theme.success.text, status_pill_bg, theme.dark)
    } else {
        ensure_dev_aa(theme.color_text_secondary, status_pill_bg, theme.dark)
    };

    let mut top_right = row()
        .gap(5.0)
        .center_y()
        .flex_wrap()
        .child(
            el().key(format!("{}/mode-badge", spec.key))
                .px(6.0)
                .h(20.0)
                .radius(10.0)
                .fill(status_pill_bg)
                .center()
                .child(
                    text(if ui.burst_running {
                        loc.log_live_badge.clone()
                    } else {
                        loc.log_paused.clone()
                    })
                    .font(theme.font_tabular(10.0).lh(12.0))
                    .color(status_pill_fg),
                ),
        );

    if spec.allow_burst {
        let st_b = store.clone();
        let sc_b = scope.clone();
        let k_b = spec.key.clone();
        let running = ui.burst_running;
        top_right = top_right.child(make_btn(
            format!("{}/burst-btn", spec.key),
            if running {
                loc.log_pause_burst.clone()
            } else {
                loc.log_start_burst.clone()
            },
            running,
            TxHandler::from_erased(move |_, tx| {
                let mut next_run = false;
                st_b.update(&sc_b, &k_b, LogViewerUiState::default, |u| {
                    u.burst_running = !u.burst_running;
                    u.burst_last_tick = None;
                    if u.burst_running {
                        u.cleared = false;
                        u.follow_tail = true;
                    }
                    next_run = u.burst_running;
                });
                register_burst_handle(&st_b, &sc_b, &k_b, next_run);
                if next_run {
                    tx.wake_after(std::time::Duration::from_millis(120));
                }
            }),
        ));
    }

    let st_clear_all = store.clone();
    let sc_clear_all = scope.clone();
    let k_clear_all = spec.key.clone();
    let st_copy_f = store.clone();
    let sc_copy_f = scope.clone();
    let k_copy_f = spec.key.clone();
    let h_copy_f = host.clone();
    let filtered_cp = Rc::clone(&filtered);
    let burst_cp = Rc::clone(&burst_entries);
    let src_cp = spec.source.clone();

    top_right = top_right
        .child(make_btn(
            format!("{}/clear-btn", spec.key),
            loc.log_clear.clone(),
            false,
            TxHandler::from_erased(move |_, _| {
                st_clear_all.update(&sc_clear_all, &k_clear_all, LogViewerUiState::default, |u| {
                    u.cleared = true;
                    u.burst_entries = Rc::new(Vec::new());
                    u.expanded_row = None;
                    u.scroll_y = 0.0;
                    u.active_match_pos = 0;
                    u.cache = None;
                    u.level_index = None;
                    u.copied_tag = None;
                });
            }),
        ))
        .child(make_btn(
            format!("{}/copy-filtered-btn", spec.key),
            if ui.copied_tag.as_deref() == Some("filtered") {
                loc.log_copied.clone()
            } else {
                loc.log_copy_filtered.clone()
            },
            false,
            TxHandler::from_erased(move |_, tx| {
                let mut out = String::new();
                for &idx in filtered_cp.iter().take(500) {
                    let entry = if idx < base_len {
                        src_cp.get(idx)
                    } else {
                        burst_cp.get(idx - base_len).cloned()
                    };
                    if let Some(e) = entry {
                        out.push_str(&format!(
                            "{} {:5} {:13} {}\n",
                            e.timestamp,
                            e.level.as_str(),
                            e.target,
                            strip_ansi_fast(&e.message)
                        ));
                    }
                }
                let _ = h_copy_f.request_write_clipboard(&out, tx);
                st_copy_f.update(&sc_copy_f, &k_copy_f, LogViewerUiState::default, |u| {
                    u.copied_tag = Some("filtered".into());
                });
            }),
        ))
        .child(make_btn(
            format!("{}/ts-btn", spec.key),
            loc.log_timestamps.clone(),
            ui.show_timestamps,
            TxHandler::from_erased(move |_, _| {
                st_ts.update(&sc_ts, &k_ts, LogViewerUiState::default, |u| {
                    u.show_timestamps = !u.show_timestamps;
                });
            }),
        ))
        .child(make_btn(
            format!("{}/tail-btn", spec.key),
            loc.log_follow_tail.clone(),
            ui.follow_tail,
            TxHandler::from_erased(move |_, tx| {
                let mut next_ft = false;
                st_ft.update(&sc_ft, &k_ft, LogViewerUiState::default, |u| {
                    u.follow_tail = !u.follow_tail;
                    next_ft = u.follow_tail;
                    if next_ft {
                        u.scroll_y = tail_y;
                    }
                });
                if next_ft {
                    tx.scroll_to_y(&sk_ft, tail_y);
                }
            }),
        ));

    let mut top_row = row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .justify_between()
        .center_y()
        .flex_wrap();
    if let Some(t) = spec.title {
        top_row = top_row.child(text(t).font(theme.font_strong()).color(theme.color_text));
    }
    top_row = top_row.child(top_right);

    let st_pm = store.clone();
    let sc_pm = scope.clone();
    let k_pm = spec.key.clone();
    let sk_pm = scroll_key.clone();
    let st_nm = store.clone();
    let sc_nm = scope.clone();
    let k_nm = spec.key.clone();
    let sk_nm = scroll_key.clone();

    let search_row = row()
        .w_full()
        .min_w(0.0)
        .gap(5.0)
        .center_y()
        .flex_wrap()
        .child(pills)
        .child(el().grow(1.0).min_w(140.0).child(search_box))
        .child(make_btn(
            format!("{}/case-btn", spec.key),
            "Aa".into(),
            ui.case_sensitive,
            TxHandler::from_erased(move |_, _| {
                st_case.update(&sc_case, &k_case, LogViewerUiState::default, |u| {
                    u.case_sensitive = !u.case_sensitive;
                    u.active_match_pos = 0;
                });
            }),
        ))
        .child(make_btn(
            format!("{}/regex-btn", spec.key),
            ".*".into(),
            ui.regex_mode,
            TxHandler::from_erased(move |_, _| {
                st_rx.update(&sc_rx, &k_rx, LogViewerUiState::default, |u| {
                    u.regex_mode = !u.regex_mode;
                    u.active_match_pos = 0;
                });
            }),
        ))
        .child(
            el().key(format!("{}/prev-match", spec.key))
                .role("button")
                .label(loc.log_prev_match.clone())
                .size(22.0, 22.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(TxHandler::from_erased(move |_, tx| {
                    if shown_len == 0 {
                        return;
                    }
                    let next_pos = if active_match_pos == 0 {
                        shown_len - 1
                    } else {
                        active_match_pos - 1
                    };
                    let y = (row_top_offset(next_pos, expanded_pos) - 60.0).max(0.0);
                    st_pm.update(&sc_pm, &k_pm, LogViewerUiState::default, |u| {
                        u.active_match_pos = next_pos;
                        u.scroll_y = y;
                    });
                    tx.scroll_to_y(&sk_pm, y);
                }))
                .child(AntIcon::new(&core_icons::UP).size(10.0).color(theme.color_text).build(cx)),
        )
        .child(
            el().key(format!("{}/next-match", spec.key))
                .role("button")
                .label(loc.log_next_match.clone())
                .size(22.0, 22.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(TxHandler::from_erased(move |_, tx| {
                    if shown_len == 0 {
                        return;
                    }
                    let next_pos = (active_match_pos + 1) % shown_len;
                    let y = (row_top_offset(next_pos, expanded_pos) - 60.0).max(0.0);
                    st_nm.update(&sc_nm, &k_nm, LogViewerUiState::default, |u| {
                        u.active_match_pos = next_pos;
                        u.scroll_y = y;
                    });
                    tx.scroll_to_y(&sk_nm, y);
                }))
                .child(AntIcon::new(&core_icons::DOWN).size(10.0).color(theme.color_text).build(cx)),
        );

    let mut toolbar = col()
        .w_full()
        .min_w(0.0)
        .px(10.0)
        .py(7.0)
        .gap(5.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .child(top_row)
        .child(search_row);
    if let Some(err) = &regex_error {
        let err_bg = alpha_over(theme.error.base.alpha(if theme.dark { 0.18 } else { 0.10 }), bg);
        toolbar = toolbar.child(
            row()
                .key(format!("{}/regex-error", spec.key))
                .px(8.0)
                .py(3.0)
                .radius(4.0)
                .fill(err_bg)
                .child(
                    text(format!("{}: {err}", loc.log_invalid_regex))
                        .font(TextStyle::new(10.5, 500.0).lh(14.0))
                        .color(ensure_dev_aa(theme.error.text, err_bg, theme.dark)),
                ),
        );
    }
    let toolbar = spec
        .parts
        .apply_part(LogViewerPart::Toolbar, toolbar, theme);

    // Aligned tabular column header
    let hdr_fg = ensure_dev_aa(theme.color_text_tertiary, rec, theme.dark);
    let mut col_hdr = row()
        .w_full()
        .h(22.0)
        .px(10.0)
        .gap(8.0)
        .fill(rec)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .center_y()
        .child(
            text(loc.log_col_line.clone())
                .w(54.0)
                .shrink_by(0.0)
                .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                .color(hdr_fg),
        );
    if ui.show_timestamps {
        col_hdr = col_hdr.child(
            text(loc.log_col_time.clone())
                .w(84.0)
                .shrink_by(0.0)
                .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                .color(hdr_fg),
        );
    }
    col_hdr = col_hdr
        .child(
            text(loc.log_col_level.clone())
                .w(56.0)
                .shrink_by(0.0)
                .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                .color(hdr_fg),
        )
        .child(
            text(loc.log_col_module.clone())
                .w(110.0)
                .shrink_by(0.0)
                .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                .color(hdr_fg),
        )
        .child(
            text(loc.log_col_message.clone())
                .grow(1.0)
                .min_w(0.0)
                .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                .color(hdr_fg),
        );

    // Virtualization window accounting for optional inline detail drawer
    let vis_count = (eff_vh / LOG_ROW_H).ceil() as usize + 6;
    let max_scroll = (total_content_h - eff_vh).max(0.0);
    let eff_scroll_y = if ui.follow_tail {
        max_scroll
    } else {
        ui.scroll_y.clamp(0.0, max_scroll)
    };
    let approx_start = match expanded_pos {
        Some(ep) if eff_scroll_y > ep as f32 * LOG_ROW_H + DETAIL_H => {
            ((eff_scroll_y - DETAIL_H) / LOG_ROW_H).floor() as usize
        }
        Some(ep) if eff_scroll_y > ep as f32 * LOG_ROW_H => ep,
        _ => (eff_scroll_y / LOG_ROW_H).floor() as usize,
    };
    let start = approx_start.saturating_sub(2).min(shown_len);
    let end = (start + vis_count).min(shown_len);

    let top_spacer_h = row_top_offset(start, expanded_pos);
    let bot_spacer_h = (total_content_h - row_top_offset(end, expanded_pos)).max(0.0);

    let mono = TextStyle::new(11.5, 400.0).mono().lh(16.0);
    let ts_fg = ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark);
    let hit_hl_bg = hex(if theme.dark { 0xE3B341 } else { 0xFFE58F }).alpha(if theme.dark { 0.42 } else { 0.85 });

    let mut visible_rows = Vec::with_capacity(end.saturating_sub(start) + 1);
    for pos in start..end {
        let orig_idx = filtered[pos];
        let Some(entry) = get_entry(orig_idx) else {
            continue;
        };
        let is_exp = ui.expanded_row == Some(orig_idx);
        let is_active_hit = !raw_query.is_empty() && pos == active_match_pos;
        let row_bg = if is_exp || is_active_hit {
            alpha_over(theme.primary.bg.alpha(if theme.dark { 0.72 } else { 0.65 }), code_bg)
        } else if pos % 2 == 1 {
            alpha_over(theme.color_fill_quaternary, code_bg)
        } else {
            code_bg
        };
        let lvl_base = entry.level.color(theme.dark);
        let badge_bg = alpha_over(lvl_base.alpha(if theme.dark { 0.22 } else { 0.14 }), row_bg);
        let lc = ensure_dev_aa(lvl_base, badge_bg, theme.dark);

        let parsed = parse_ansi_sgr(&entry.message);
        let mut plain = String::with_capacity(entry.message.len());
        let mut spans = Vec::with_capacity(parsed.len());
        for sp in parsed {
            let s0 = plain.len();
            plain.push_str(&sp.text);
            let s1 = plain.len();
            if s1 > s0 {
                let fg = sp
                    .fg
                    .map(|c| ensure_dev_aa(ansi_color(c, theme.dark), row_bg, theme.dark))
                    .unwrap_or(theme.color_text);
                spans.push(Span::new(s0, s1).color(fg));
            }
        }
        let msg_hits = find_match_ranges(&plain, &raw_query, ui.regex_mode, ui.case_sensitive, re_ok);
        let mut msg_el = text(plain)
            .grow(1.0)
            .min_w(0.0)
            .font(mono)
            .color(theme.color_text)
            .spans(spans)
            .truncate();
        for hr in msg_hits {
            msg_el = msg_el.span_box(hr, SpanBox::new().bg(hit_hl_bg).corners([2.0; 4]));
        }

        let tgt_hits =
            find_match_ranges(&entry.target, &raw_query, ui.regex_mode, ui.case_sensitive, re_ok);
        let mut tgt_el = text(entry.target.clone())
            .w(110.0)
            .shrink_by(0.0)
            .font(TextStyle::new(10.5, 500.0).mono().lh(14.0))
            .color(ensure_dev_aa(theme.color_text_secondary, row_bg, theme.dark))
            .truncate();
        for hr in tgt_hits {
            tgt_el = tgt_el.span_box(hr, SpanBox::new().bg(hit_hl_bg).corners([2.0; 4]));
        }

        let st_row = store.clone();
        let sc_row = scope.clone();
        let k_row = spec.key.clone();
        let mut line = row()
            .key(format!("{}/r-{orig_idx}", spec.key))
            .role("button")
            .label(format!("Log row {} {}", entry.id + 1, entry.level.as_str()))
            .w_full()
            .h(LOG_ROW_H)
            .px(10.0)
            .gap(8.0)
            .fill(row_bg)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center_y()
            .on_press(TxHandler::from_erased(move |_, _| {
                st_row.update(&sc_row, &k_row, LogViewerUiState::default, |u| {
                    u.expanded_row = if u.expanded_row == Some(orig_idx) {
                        None
                    } else {
                        Some(orig_idx)
                    };
                });
            }))
            .child(
                row()
                    .w(54.0)
                    .shrink_by(0.0)
                    .gap(4.0)
                    .center_y()
                    .child(
                        AntIcon::new(if is_exp {
                            &core_icons::DOWN
                        } else {
                            &core_icons::RIGHT
                        })
                        .size(8.5)
                        .color(ts_fg)
                        .build(cx),
                    )
                    .child(
                        text(format!("{:>5}", entry.id + 1))
                            .font(theme.font_tabular(10.5).lh(14.0))
                            .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark)),
                    ),
            );
        if ui.show_timestamps {
            line = line.child(
                text(entry.timestamp.clone())
                    .w(84.0)
                    .shrink_by(0.0)
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark)),
            );
        }
        line = line
            .child(
                el().w(56.0)
                    .h(16.0)
                    .radius(3.0)
                    .fill(badge_bg)
                    .border(1.0, lvl_base.alpha(0.4))
                    .shrink_by(0.0)
                    .center()
                    .child(
                        text(entry.level.as_str())
                            .font(TextStyle::new(9.5, 700.0).mono().lh(11.0))
                            .color(lc),
                    ),
            )
            .child(tgt_el)
            .child(msg_el);
        visible_rows.push(line);

        if is_exp {
            let drawer_bg = alpha_over(
                if theme.dark {
                    hex(0x0D1117).alpha(0.92)
                } else {
                    hex(0xF3F5F8).alpha(0.98)
                },
                code_bg,
            );
            let payload_txt = entry.payload.clone().unwrap_or_else(|| {
                format!(
                    "{{\n  \"id\": {},\n  \"level\": \"{}\",\n  \"module\": \"{}\",\n  \"message\": \"{}\"\n}}",
                    entry.id,
                    entry.level.as_str(),
                    entry.target,
                    strip_ansi_fast(&entry.message).replace('"', "\\\"")
                )
            });
            let payload_cp = payload_txt.clone();
            let h_dc = host.clone();
            let st_dc = store.clone();
            let sc_dc = scope.clone();
            let k_dc = spec.key.clone();
            let json_lines: Vec<El> = payload_txt
                .lines()
                .map(|ln| {
                    let sp = highlight_code_line("json", ln, drawer_bg, theme.dark);
                    let mut t = text(ln.to_owned())
                        .font(TextStyle::new(11.0, 400.0).mono().lh(15.0))
                        .color(theme.color_text)
                        .selectable(true);
                    if !sp.is_empty() {
                        t = t.spans(sp);
                    }
                    t
                })
                .collect();

            let mut detail_row = row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .items_start()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(4.0)
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .center_y()
                                .child(
                                    text(loc.log_detail_payload.clone())
                                        .font(TextStyle::new(10.0, 700.0).lh(12.0))
                                        .color(ensure_dev_aa(theme.color_text_secondary, drawer_bg, theme.dark)),
                                )
                                .child(make_btn(
                                    format!("{}/detail-copy-{orig_idx}", spec.key),
                                    if ui.copied_tag.as_deref() == Some("detail") {
                                        loc.log_copied.clone()
                                    } else {
                                        "Copy JSON".into()
                                    },
                                    false,
                                    TxHandler::from_erased(move |_, tx| {
                                        let _ = h_dc.request_write_clipboard(&payload_cp, tx);
                                        st_dc.update(&sc_dc, &k_dc, LogViewerUiState::default, |u| {
                                            u.copied_tag = Some("detail".into());
                                        });
                                    }),
                                )),
                        )
                        .child(
                            col()
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .padding(6.0)
                                .radius(4.0)
                                .fill(code_bg)
                                .border(1.0, theme.color_border_secondary)
                                .scroll(ScrollSpec { stick_bottom: false })
                                .children(json_lines),
                        ),
                );
            if let Some(st_txt) = entry.stacktrace.clone() {
                detail_row = detail_row.child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .gap(4.0)
                        .child(
                            text(loc.log_detail_stacktrace.clone())
                                .font(TextStyle::new(10.0, 700.0).lh(12.0))
                                .color(ensure_dev_aa(theme.error.text, drawer_bg, theme.dark)),
                        )
                        .child(
                            col()
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .padding(6.0)
                                .radius(4.0)
                                .fill(code_bg)
                                .border(1.0, theme.color_border_secondary)
                                .scroll(ScrollSpec { stick_bottom: false })
                                .child(
                                    text(st_txt)
                                        .font(TextStyle::new(10.5, 400.0).mono().lh(15.0))
                                        .color(ensure_dev_aa(theme.color_text_secondary, code_bg, theme.dark))
                                        .selectable(true)
                                        .wrap(),
                                ),
                        ),
                );
            }

            visible_rows.push(
                col()
                    .key(format!("{}/detail-{orig_idx}", spec.key))
                    .w_full()
                    .h(DETAIL_H)
                    .px(16.0)
                    .py(8.0)
                    .fill(drawer_bg)
                    .border_sides([1.0, 0.0, 1.0, 0.0], theme.primary.border.alpha(0.5))
                    .clip_soft(0.0)
                    .child(detail_row),
            );
        }
    }

    let sb = get_or_init_overlay_scrollbar_handles(&store, &scope, &format!("{}/sb", spec.key));
    let sb_style = OverlayScrollBarStyle::desktop_grid(theme);
    sb.configure(ScrollBarConfig {
        visibility: ScrollBarVisibility::Always,
        allow_v: true,
        allow_h: false,
        split_axes: false,
        gutter_h: false,
        insets: OverlayScrollBarInsets::default(),
        style: sb_style,
    });
    let sb_sync = sb.clone();
    let st_sc = store.clone();
    let sc_sc = scope.clone();
    let k_sc = spec.key.clone();

    let content = if shown_len == 0 {
        el().w_full().h(eff_vh.clamp(80.0, 200.0)).center().child(
            text(loc.log_no_matches.clone())
                .font(theme.font_base())
                .color(ensure_dev_aa(theme.color_text_secondary, code_bg, theme.dark)),
        )
    } else {
        col()
            .w_full()
            .min_w(0.0)
            .child(el().w_full().h(top_spacer_h))
            .children(visible_rows)
            .child(el().w_full().h(bot_spacer_h))
    };

    let mut scroll_vp = col()
        .key(scroll_key.clone())
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(code_bg)
        .scroll(ScrollSpec {
            stick_bottom: ui.follow_tail,
        })
        .chain_scroll_offset(move |pos| {
            sb_sync.sync(pos);
        })
        .on_scroll_offset_handler(move |_, pos, tx| {
            let sy = pos.offset[1].max(0.0);
            let vh = if pos.viewport[1] > 1.0 {
                pos.viewport[1]
            } else {
                eff_vh
            };
            if (sy - eff_scroll_y).abs() >= LOG_ROW_H * 0.5 || (vh - eff_vh).abs() > 2.0 {
                st_sc.update(&sc_sc, &k_sc, LogViewerUiState::default, |u| {
                    u.scroll_y = sy;
                    u.viewport_h = vh;
                });
                tx.instant();
            }
        })
        .child(content);
    scroll_vp = if spec.flex_height {
        scroll_vp.grow(1.0)
    } else {
        scroll_vp.h(spec.height)
    };

    let st_lay = store.clone();
    let sc_lay = scope.clone();
    let k_lay = spec.key.clone();
    let mut vp_wrap = col()
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .on_layout_handler(LayoutHandler::from_erased(move |_, rect, tx| {
            if rect[3] > 40.0 && (rect[3] - eff_vh).abs() > 4.0 {
                st_lay.update(&sc_lay, &k_lay, LogViewerUiState::default, |u| {
                    u.viewport_h = rect[3];
                });
            }
            tx.live_only();
        }))
        .child(scroll_vp)
        .child(build_overlay_scrollbar_track(
            sb,
            1,
            &scroll_key.clone(),
            scroll_key,
            ScrollBarVisibility::Always,
            sb_style,
        ));
    vp_wrap = if spec.flex_height {
        vp_wrap.grow(1.0)
    } else {
        vp_wrap.h(spec.height)
    };
    let vp_wrap = spec
        .parts
        .apply_part(LogViewerPart::Viewport, vp_wrap, theme);

    let status_bar = row()
        .w_full()
        .h(24.0)
        .px(10.0)
        .fill(rec)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
        .justify_between()
        .center_y()
        .child(
            text(loc.format_showing(shown_len, total_len))
                .font(theme.font_tabular(10.5).lh(13.0))
                .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark)),
        )
        .child(
            text(if !raw_query.is_empty() && shown_len > 0 {
                format!("{} / {}", active_match_pos + 1, shown_len)
            } else {
                format!("DOM: {} rows", end.saturating_sub(start))
            })
            .font(theme.font_tabular(10.0).lh(13.0))
            .color(ensure_dev_aa(theme.color_text_tertiary, rec, theme.dark)),
        );
    let status_bar = spec
        .parts
        .apply_part(LogViewerPart::StatusBar, status_bar, theme);

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(bg)
        .child(toolbar)
        .child(col_hdr)
        .child(vp_wrap)
        .child(status_bar);
    if spec.flex_height {
        root = root.h_full();
    }
    if !spec.borderless {
        root = root
            .radius(theme.border_radius_lg)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius_lg);
    }
    spec.parts.apply_root(root, theme)
}

fn format_compact_count(n: usize) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}
