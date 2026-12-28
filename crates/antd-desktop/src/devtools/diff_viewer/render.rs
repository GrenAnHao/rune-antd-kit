//! Rendering pipeline for [`DiffViewer`]: syntax highlighting, hatched filler spacer cells,
//! `+N -M` diffstat squares, hunk Stage/Revert actions, and Word-Wrap / Ignore-WS toggles.

use std::ops::Range;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, El, ScrollSpec, Shape, SpanBox, TextStyle, TxHandler, col, el, row, text,
};

use super::engine::{
    DiffLine, DiffLineKind, DiffSegment, build_split_pairs, compute_all_diff_lines,
    compute_inline_diff_multi_spans, compute_unified_inline_highlights, segment_diff_lines,
    split_row_count,
};
use super::{DiffHunkAction, DiffViewMode, DiffViewer, DiffViewerPart, DiffViewerUiState};
use crate::devtools::file_icons::{detect_language_from_name, file_type_icon};
use crate::devtools::syntax::highlight_code_line;
use crate::devtools::{dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::locale::DesktopLocale;

const LINE_H: f32 = 22.0;
const BAR_H: f32 = 26.0;

fn render_diffstat_blocks(added: usize, removed: usize, dark: bool) -> El {
    let total = added + removed;
    let add_c = hex(if dark { 0x3FB950 } else { 0x1A7F37 });
    let rem_c = hex(if dark { 0xF85149 } else { 0xCF222E });
    let neu_c = hex(if dark { 0x30363D } else { 0xD0D7DE });
    let (add_blocks, rem_blocks) = if total == 0 {
        (0, 0)
    } else if total <= 5 {
        (added.min(5), removed.min(5 - added.min(5)))
    } else {
        let a = ((added as f32 / total as f32) * 5.0).round() as usize;
        let a = if added > 0 && a == 0 { 1 } else { a.min(5) };
        let r = if removed > 0 && a == 5 {
            1
        } else {
            (5 - a).min(((removed as f32 / total as f32) * 5.0).round() as usize)
        };
        let a = a.min(5 - r);
        (a, r)
    };
    let mut strip = row().gap(2.0).center_y().shrink_by(0.0);
    for idx in 0..5 {
        let c = if idx < add_blocks {
            add_c
        } else if idx < add_blocks + rem_blocks {
            rem_c
        } else {
            neu_c
        };
        strip = strip.child(el().size(7.0, 7.0).radius(1.5).fill(c));
    }
    strip
}

/// Renders a subtle diagonal hatched spacer cell used for unmatched Split diff rows.
fn render_hatched_filler(cell_w_hint: f32, dark: bool, bg: Color) -> El {
    let stripe = if dark {
        hex(0xFFFFFF).alpha(0.055)
    } else {
        hex(0x1F2328).alpha(0.055)
    };
    let span = cell_w_hint.max(520.0);
    let h = LINE_H + 16.0;
    let step = 10.0;
    let count = ((span + h) / step).ceil() as usize;
    let mut sh = Shape::with_capacity(count).view_box(span, h);
    let mut x = -h;
    while x < span + step {
        sh = sh.stroke(vec![[x, h], [x + h, 0.0]], 1.0, stripe);
        x += step;
    }
    el().grow(1.0)
        .min_w(0.0)
        .min_h(LINE_H)
        .fill(bg)
        .clip_soft(0.0)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .shape(sh),
        )
}

fn render_code_line_text(
    lang: &str,
    txt: &str,
    hl_ranges: &[Range<usize>],
    hl_col: Color,
    row_bg: Color,
    word_wrap: bool,
    theme: &AntTheme,
) -> El {
    let mono = TextStyle::new(12.0, 400.0).mono().lh(17.0);
    let mut t = text(txt.to_owned())
        .font(mono)
        .color(theme.color_text)
        .selectable(true);
    let syn_spans = highlight_code_line(lang, txt, row_bg, theme.dark);
    if !syn_spans.is_empty() {
        t = t.spans(syn_spans);
    }
    for r in hl_ranges {
        if r.start < r.end && txt.is_char_boundary(r.start) && txt.is_char_boundary(r.end) {
            t = t.span_box(r.clone(), SpanBox::new().bg(hl_col).corners([2.0; 4]));
        }
    }
    if word_wrap {
        t.grow(1.0).min_w(0.0).wrap()
    } else {
        t.shrink_by(0.0)
    }
}

pub(crate) fn build_diff_viewer(spec: DiffViewer, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let ui = store
        .get::<DiffViewerUiState>(&scope, &spec.key)
        .unwrap_or_default();

    let ctrl_mode = spec.mode.is_some();
    let mode = spec
        .mode
        .unwrap_or_else(|| ui.mode_override.unwrap_or(spec.default_mode));
    let word_wrap = ui.word_wrap.unwrap_or(spec.word_wrap_default);
    let ignore_ws = ui.ignore_whitespace.unwrap_or(spec.ignore_ws_default);
    let lang = spec
        .language
        .as_deref()
        .or_else(|| spec.title.as_deref().map(detect_language_from_name))
        .unwrap_or("rust")
        .to_owned();

    let bg = dev_surface(theme);
    let code_bg = dev_code_bg(theme);
    let rec = dev_recessed(theme);
    let filler_bg = alpha_over(
        if theme.dark {
            hex(0x0D1117).alpha(0.75)
        } else {
            hex(0xEEF1F5).alpha(0.95)
        },
        code_bg,
    );
    let line_no_fg = ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark);

    let add_bg = alpha_over(
        hex(if theme.dark { 0x16341D } else { 0xE6FFEC }).alpha(0.95),
        code_bg,
    );
    let rem_bg = alpha_over(
        hex(if theme.dark { 0x3D181B } else { 0xFFEBE9 }).alpha(0.95),
        code_bg,
    );
    let add_hl = hex(if theme.dark { 0x2EA043 } else { 0xABF2BC }).alpha(if theme.dark { 0.55 } else { 0.85 });
    let rem_hl = hex(if theme.dark { 0xF85149 } else { 0xFF8182 }).alpha(0.45);
    let add_fg = ensure_dev_aa(hex(if theme.dark { 0x56D364 } else { 0x1A7F37 }), bg, theme.dark);
    let rem_fg = ensure_dev_aa(hex(if theme.dark { 0xFF7B72 } else { 0xCF222E }), bg, theme.dark);

    let all_lines = compute_all_diff_lines(&spec.old_text, &spec.new_text, ignore_ws);
    let segments = segment_diff_lines(&all_lines, spec.context_lines);
    let hunk_count = segments
        .iter()
        .filter(|s| matches!(s, DiffSegment::Hunk(_)))
        .count();
    let active_hunk = if hunk_count == 0 {
        0
    } else {
        ui.active_hunk.min(hunk_count - 1)
    };

    // Active counts exclude reverted hunks so Revert Hunk updates stats live.
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut staged_count = 0usize;
    for seg in &segments {
        if let DiffSegment::Hunk(h) = seg {
            if !ui.reverted_hunks.contains(&h.id) {
                added_count += h.added;
                removed_count += h.removed;
            }
            if ui.staged_hunks.contains(&h.id) {
                staged_count += 1;
            }
        }
    }

    let mut hunk_offsets: Vec<f32> = Vec::with_capacity(hunk_count);
    let mut y_acc = 0.0_f32;
    for seg in &segments {
        match seg {
            DiffSegment::Collapsed { id, lines } => {
                y_acc += if ui.expanded_blocks.contains(id) {
                    BAR_H + lines.len() as f32 * LINE_H
                } else {
                    BAR_H
                };
            }
            DiffSegment::Hunk(h) => {
                hunk_offsets.push(y_acc);
                y_acc += BAR_H;
                let row_n = if ui.reverted_hunks.contains(&h.id) {
                    h.lines
                        .iter()
                        .filter(|l| l.kind != DiffLineKind::Added)
                        .count()
                } else if mode == DiffViewMode::Split {
                    split_row_count(&h.lines)
                } else {
                    h.lines.len()
                };
                y_acc += row_n as f32 * LINE_H;
            }
        }
    }

    let scroll_key = format!("{}/scroll", spec.key);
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

    let mut header_left = row().gap(8.0).center_y().flex_wrap().min_w(0.0);
    if let Some(t) = &spec.title {
        let (fic, fcol) = file_type_icon(t, theme.dark);
        header_left = header_left
            .child(AntIcon::new(fic).size(13.0).color(fcol).build(cx).shrink_by(0.0))
            .child(
                text(t.clone())
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
    }
    header_left = header_left
        .child(
            text(format!("+{added_count}"))
                .font(theme.font_tabular(11.0).lh(14.0))
                .color(add_fg),
        )
        .child(
            text(format!("-{removed_count}"))
                .font(theme.font_tabular(11.0).lh(14.0))
                .color(rem_fg),
        )
        .child(render_diffstat_blocks(added_count, removed_count, theme.dark));

    if hunk_count > 0 {
        header_left = header_left.child(
            text(loc.format_hunk(active_hunk + 1, hunk_count))
                .font(theme.font_tabular(10.5).lh(14.0))
                .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark)),
        );
        let staged_bg = if staged_count > 0 {
            alpha_over(theme.success.base.alpha(if theme.dark { 0.22 } else { 0.14 }), bg)
        } else {
            rec
        };
        let staged_fg = if staged_count > 0 {
            ensure_dev_aa(theme.success.text, staged_bg, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text_secondary, staged_bg, theme.dark)
        };
        header_left = header_left.child(
            el().key(format!("{}/staged-count", spec.key))
                .px(6.0)
                .h(18.0)
                .radius(9.0)
                .fill(staged_bg)
                .center()
                .child(
                    text(loc.format_staged(staged_count, hunk_count))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(staged_fg),
                ),
        );
    }

    let mut header_right = row().gap(4.0).center_y().flex_wrap();
    let st_w = store.clone();
    let sc_w = scope.clone();
    let k_w = spec.key.clone();
    header_right = header_right.child(make_btn(
        format!("{}/wrap-btn", spec.key),
        loc.diff_word_wrap.clone(),
        word_wrap,
        TxHandler::from_erased(move |_, _| {
            st_w.update(&sc_w, &k_w, DiffViewerUiState::default, |u| {
                u.word_wrap = Some(!word_wrap);
            });
        }),
    ));
    let st_ws = store.clone();
    let sc_ws = scope.clone();
    let k_ws = spec.key.clone();
    header_right = header_right.child(make_btn(
        format!("{}/ignore-ws-btn", spec.key),
        loc.diff_ignore_ws.clone(),
        ignore_ws,
        TxHandler::from_erased(move |_, _| {
            st_ws.update(&sc_ws, &k_ws, DiffViewerUiState::default, |u| {
                u.ignore_whitespace = Some(!ignore_ws);
                u.active_hunk = 0;
            });
        }),
    ));

    if hunk_count > 0 {
        let st_p = store.clone();
        let sc_p = scope.clone();
        let k_p = spec.key.clone();
        let sk_p = scroll_key.clone();
        let ho_p = hunk_offsets.clone();
        header_right = header_right.child(make_btn(
            format!("{}/prev-hunk", spec.key),
            loc.diff_prev_hunk.clone(),
            false,
            TxHandler::from_erased(move |_, tx| {
                let next_i = if active_hunk == 0 {
                    hunk_count - 1
                } else {
                    active_hunk - 1
                };
                st_p.update(&sc_p, &k_p, DiffViewerUiState::default, |u| {
                    u.active_hunk = next_i;
                });
                if let Some(&y) = ho_p.get(next_i) {
                    tx.scroll_to_y(&sk_p, y);
                }
            }),
        ));

        let st_n = store.clone();
        let sc_n = scope.clone();
        let k_n = spec.key.clone();
        let sk_n = scroll_key.clone();
        let ho_n = hunk_offsets;
        header_right = header_right.child(make_btn(
            format!("{}/next-hunk", spec.key),
            loc.diff_next_hunk.clone(),
            false,
            TxHandler::from_erased(move |_, tx| {
                let next_i = (active_hunk + 1) % hunk_count;
                st_n.update(&sc_n, &k_n, DiffViewerUiState::default, |u| {
                    u.active_hunk = next_i;
                });
                if let Some(&y) = ho_n.get(next_i) {
                    tx.scroll_to_y(&sk_n, y);
                }
            }),
        ));
    }

    for (m, lbl) in [
        (DiffViewMode::Split, loc.diff_split.clone()),
        (DiffViewMode::Unified, loc.diff_unified.clone()),
    ] {
        let st_m = store.clone();
        let sc_m = scope.clone();
        let k_m = spec.key.clone();
        let cb_m = spec.on_mode_change.clone();
        header_right = header_right.child(make_btn(
            format!("{}/mode-{m:?}", spec.key),
            lbl,
            mode == m,
            TxHandler::from_erased(move |sa, tx| {
                if !ctrl_mode {
                    st_m.update(&sc_m, &k_m, DiffViewerUiState::default, |u| {
                        u.mode_override = Some(m);
                    });
                }
                if let Some(f) = &cb_m {
                    f(sa, m, tx);
                }
            }),
        ));
    }

    let header = row()
        .w_full()
        .min_w(0.0)
        .px(10.0)
        .py(7.0)
        .justify_between()
        .center_y()
        .flex_wrap()
        .gap(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
        .child(header_left)
        .child(header_right);
    let header = spec.parts.apply_part(DiffViewerPart::Header, header, theme);

    let mono = TextStyle::new(12.0, 400.0).mono().lh(17.0);
    let num_style = theme.font_tabular(10.5).lh(17.0);

    let mut body = col().w_full().min_w(0.0).fill(code_bg);
    if segments.iter().all(|s| matches!(s, DiffSegment::Collapsed { .. })) {
        body = body.child(
            el().w_full().py(24.0).center().child(
                text(loc.diff_no_changes.clone())
                    .font(theme.font_base())
                    .color(ensure_dev_aa(theme.color_text_secondary, code_bg, theme.dark)),
            ),
        );
    } else {
        if mode == DiffViewMode::Split {
            body = body.child(
                row()
                    .w_full()
                    .h(22.0)
                    .fill(rec)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                    .child(
                        el().grow(1.0).min_w(0.0).px(10.0).center_y().child(
                            text(spec.old_label.unwrap_or_else(|| loc.diff_old_label.clone()))
                                .font(TextStyle::new(10.5, 600.0).lh(13.0))
                                .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark)),
                        ),
                    )
                    .child(el().w(1.0).h_full().fill(theme.color_split))
                    .child(
                        el().grow(1.0).min_w(0.0).px(10.0).center_y().child(
                            text(spec.new_label.unwrap_or_else(|| loc.diff_new_label.clone()))
                                .font(TextStyle::new(10.5, 600.0).lh(13.0))
                                .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark)),
                        ),
                    ),
            );
        }

        for seg in segments {
            match seg {
                DiffSegment::Collapsed { id, lines } => {
                    let is_exp = ui.expanded_blocks.contains(&id);
                    let st_c = store.clone();
                    let sc_c = scope.clone();
                    let k_c = spec.key.clone();
                    let lbl = if is_exp {
                        loc.diff_collapse_context.clone()
                    } else {
                        loc.format_expand_context(lines.len())
                    };
                    let fold_bg = alpha_over(theme.primary.bg.alpha(0.35), code_bg);
                    body = body.child(
                        row()
                            .key(format!("{}/fold-{id}", spec.key))
                            .role("button")
                            .label(lbl.clone())
                            .w_full()
                            .h(BAR_H)
                            .px(10.0)
                            .gap(6.0)
                            .fill(fold_bg)
                            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center_y()
                            .on_press(TxHandler::from_erased(move |_, _| {
                                st_c.update(&sc_c, &k_c, DiffViewerUiState::default, |u| {
                                    if is_exp {
                                        u.expanded_blocks.remove(&id);
                                    } else {
                                        u.expanded_blocks.insert(id);
                                    }
                                });
                            }))
                            .child(
                                AntIcon::new(if is_exp {
                                    &core_icons::UP
                                } else {
                                    &core_icons::DOWN
                                })
                                .size(10.0)
                                .color(line_no_fg)
                                .build(cx),
                            )
                            .child(
                                text(lbl)
                                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                                    .color(ensure_dev_aa(theme.primary.text, fold_bg, theme.dark)),
                            ),
                    );
                    if is_exp {
                        for (ri, dl) in lines.iter().enumerate() {
                            body = body.child(
                                row()
                                    .key(format!("{}/ctx-{id}-{ri}", spec.key))
                                    .w_full()
                                    .min_h(LINE_H)
                                    .px(8.0)
                                    .gap(8.0)
                                    .clip_x()
                                    .center_y()
                                    .child(
                                        text(dl.old_line.map_or("".into(), |n| n.to_string()))
                                            .w(30.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(line_no_fg),
                                    )
                                    .child(
                                        text(dl.new_line.map_or("".into(), |n| n.to_string()))
                                            .w(30.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(line_no_fg),
                                    )
                                    .child(render_code_line_text(
                                        &lang,
                                        &dl.text,
                                        &[],
                                        Color::TRANSPARENT,
                                        code_bg,
                                        word_wrap,
                                        theme,
                                    )),
                            );
                        }
                    }
                }
                DiffSegment::Hunk(h) => {
                    let is_active = h.id == active_hunk;
                    let is_staged = ui.staged_hunks.contains(&h.id);
                    let is_reverted = ui.reverted_hunks.contains(&h.id);
                    let hunk_bg = if is_staged {
                        alpha_over(theme.success.base.alpha(if theme.dark { 0.16 } else { 0.10 }), rec)
                    } else if is_active {
                        alpha_over(theme.primary.bg.alpha(0.55), rec)
                    } else {
                        rec
                    };

                    let hid = h.id;
                    let st_sh = store.clone();
                    let sc_sh = scope.clone();
                    let k_sh = spec.key.clone();
                    let cb_sh = spec.on_hunk_action.clone();
                    let stage_lbl = if is_staged {
                        loc.diff_unstage_hunk.clone()
                    } else {
                        loc.diff_stage_hunk.clone()
                    };
                    let stage_btn = el()
                        .key(format!("{}/stage-hunk-{hid}", spec.key))
                        .role("button")
                        .label(format!("{stage_lbl} #{hid}"))
                        .px(7.0)
                        .h(18.0)
                        .radius(3.0)
                        .fill(if is_staged {
                            alpha_over(theme.success.base.alpha(0.24), hunk_bg)
                        } else {
                            bg
                        })
                        .border(
                            1.0,
                            if is_staged {
                                theme.success.border
                            } else {
                                theme.color_border_secondary
                            },
                        )
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .center()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let act = if is_staged {
                                DiffHunkAction::Unstage
                            } else {
                                DiffHunkAction::Stage
                            };
                            st_sh.update(&sc_sh, &k_sh, DiffViewerUiState::default, |u| {
                                if is_staged {
                                    u.staged_hunks.remove(&hid);
                                } else {
                                    u.staged_hunks.insert(hid);
                                    u.reverted_hunks.remove(&hid);
                                }
                            });
                            if let Some(f) = &cb_sh {
                                f(sa, hid, act, tx);
                            }
                        }))
                        .child(
                            text(stage_lbl)
                                .font(TextStyle::new(10.0, 500.0).lh(12.0))
                                .color(if is_staged {
                                    ensure_dev_aa(theme.success.text, bg, theme.dark)
                                } else {
                                    ensure_dev_aa(theme.color_text, bg, theme.dark)
                                }),
                        );

                    let st_rv = store.clone();
                    let sc_rv = scope.clone();
                    let k_rv = spec.key.clone();
                    let cb_rv = spec.on_hunk_action.clone();
                    let rev_lbl = if is_reverted {
                        loc.diff_restore_hunk.clone()
                    } else {
                        loc.diff_revert_hunk.clone()
                    };
                    let revert_btn = el()
                        .key(format!("{}/revert-hunk-{hid}", spec.key))
                        .role("button")
                        .label(format!("{rev_lbl} #{hid}"))
                        .px(7.0)
                        .h(18.0)
                        .radius(3.0)
                        .fill(if is_reverted {
                            alpha_over(theme.warning.base.alpha(0.24), hunk_bg)
                        } else {
                            bg
                        })
                        .border(
                            1.0,
                            if is_reverted {
                                theme.warning.border
                            } else {
                                theme.color_border_secondary
                            },
                        )
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .center()
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            let act = if is_reverted {
                                DiffHunkAction::Restore
                            } else {
                                DiffHunkAction::Revert
                            };
                            st_rv.update(&sc_rv, &k_rv, DiffViewerUiState::default, |u| {
                                if is_reverted {
                                    u.reverted_hunks.remove(&hid);
                                } else {
                                    u.reverted_hunks.insert(hid);
                                    u.staged_hunks.remove(&hid);
                                }
                            });
                            if let Some(f) = &cb_rv {
                                f(sa, hid, act, tx);
                            }
                        }))
                        .child(
                            text(rev_lbl)
                                .font(TextStyle::new(10.0, 500.0).lh(12.0))
                                .color(if is_reverted {
                                    ensure_dev_aa(theme.warning.text, bg, theme.dark)
                                } else {
                                    ensure_dev_aa(theme.color_text, bg, theme.dark)
                                }),
                        );

                    let mut hunk_meta = row().gap(8.0).center_y().min_w(0.0);
                    hunk_meta = hunk_meta
                        .child(
                            text(format!(
                                "@@ -{},{} +{},{} @@",
                                h.old_start,
                                h.lines.iter().filter(|l| l.old_line.is_some()).count(),
                                h.new_start,
                                h.lines.iter().filter(|l| l.new_line.is_some()).count()
                            ))
                            .font(theme.font_tabular(10.5).lh(13.0))
                            .color(ensure_dev_aa(theme.color_text_secondary, hunk_bg, theme.dark)),
                        )
                        .child(
                            text(format!("+{} -{}", h.added, h.removed))
                                .font(theme.font_tabular(10.0).lh(12.0))
                                .color(ensure_dev_aa(theme.color_text_secondary, hunk_bg, theme.dark)),
                        );
                    if is_reverted {
                        let rb_bg = alpha_over(theme.warning.base.alpha(0.22), hunk_bg);
                        hunk_meta = hunk_meta.child(
                            el().px(5.0)
                                .h(16.0)
                                .radius(3.0)
                                .fill(rb_bg)
                                .center()
                                .child(
                                    text(loc.diff_reverted_badge.clone())
                                        .font(TextStyle::new(9.5, 600.0).lh(11.0))
                                        .color(ensure_dev_aa(theme.warning.text, rb_bg, theme.dark)),
                                ),
                        );
                    }

                    body = body.child(
                        row()
                            .key(format!("{}/hunk-{}", spec.key, h.id))
                            .w_full()
                            .h(BAR_H)
                            .px(10.0)
                            .justify_between()
                            .center_y()
                            .gap(8.0)
                            .fill(hunk_bg)
                            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                            .child(hunk_meta)
                            .child(row().gap(4.0).center_y().shrink_by(0.0).child(stage_btn).child(revert_btn)),
                    );

                    if is_reverted {
                        for (ri, dl) in h.lines.iter().filter(|l| l.kind != DiffLineKind::Added).enumerate() {
                            body = body.child(
                                row()
                                    .key(format!("{}/rev-{}-{ri}", spec.key, h.id))
                                    .w_full()
                                    .min_h(LINE_H)
                                    .px(8.0)
                                    .gap(6.0)
                                    .fill(code_bg)
                                    .opacity(0.86)
                                    .clip_x()
                                    .center_y()
                                    .child(
                                        text(dl.old_line.map_or("".into(), |n| n.to_string()))
                                            .w(28.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(line_no_fg),
                                    )
                                    .child(text(" ").w(10.0).shrink_by(0.0).font(mono).color(line_no_fg))
                                    .child(render_code_line_text(
                                        &lang,
                                        &dl.text,
                                        &[],
                                        Color::TRANSPARENT,
                                        code_bg,
                                        word_wrap,
                                        theme,
                                    )),
                            );
                        }
                    } else if mode == DiffViewMode::Split {
                        let pairs = build_split_pairs(&h.lines);
                        for (pi, (left, right)) in pairs.into_iter().enumerate() {
                            let (l_hl, r_hl) = match (left, right) {
                                (Some(l), Some(r))
                                    if l.kind == DiffLineKind::Removed
                                        && r.kind == DiffLineKind::Added =>
                                {
                                    compute_inline_diff_multi_spans(&l.text, &r.text)
                                }
                                _ => (Vec::new(), Vec::new()),
                            };
                            let render_cell = |dl: Option<&DiffLine>, hl: &[Range<usize>], is_r: bool| -> El {
                                let Some(line_data) = dl else {
                                    return render_hatched_filler(560.0, theme.dark, filler_bg);
                                };
                                let (cell_bg, sign, hl_c, sign_c) = match line_data.kind {
                                    DiffLineKind::Removed => (rem_bg, "-", rem_hl, rem_fg),
                                    DiffLineKind::Added => (add_bg, "+", add_hl, add_fg),
                                    DiffLineKind::Context => (code_bg, " ", Color::TRANSPARENT, line_no_fg),
                                };
                                let ln = if is_r {
                                    line_data.new_line
                                } else {
                                    line_data.old_line
                                };
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .min_h(LINE_H)
                                    .px(6.0)
                                    .gap(6.0)
                                    .fill(cell_bg)
                                    .clip_x()
                                    .center_y()
                                    .child(
                                        text(ln.map_or("".into(), |n| n.to_string()))
                                            .w(28.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(ensure_dev_aa(theme.color_text_tertiary, cell_bg, theme.dark)),
                                    )
                                    .child(
                                        text(sign)
                                            .w(10.0)
                                            .shrink_by(0.0)
                                            .font(mono)
                                            .color(ensure_dev_aa(sign_c, cell_bg, theme.dark)),
                                    )
                                    .child(render_code_line_text(
                                        &lang,
                                        &line_data.text,
                                        hl,
                                        hl_c,
                                        cell_bg,
                                        word_wrap,
                                        theme,
                                    ))
                            };
                            body = body.child(
                                row()
                                    .key(format!("{}/sp-{}-{pi}", spec.key, h.id))
                                    .w_full()
                                    .min_w(0.0)
                                    .child(render_cell(left, &l_hl, false))
                                    .child(el().w(1.0).h_full().fill(theme.color_split))
                                    .child(render_cell(right, &r_hl, true)),
                            );
                        }
                    } else {
                        let pairs_hl = compute_unified_inline_highlights(&h.lines);
                        for (li, (dl, hl)) in h.lines.iter().zip(pairs_hl).enumerate() {
                            let (rbg, sign, hl_c, sign_c) = match dl.kind {
                                DiffLineKind::Added => (add_bg, "+", add_hl, add_fg),
                                DiffLineKind::Removed => (rem_bg, "-", rem_hl, rem_fg),
                                DiffLineKind::Context => (code_bg, " ", Color::TRANSPARENT, line_no_fg),
                            };
                            body = body.child(
                                row()
                                    .key(format!("{}/un-{}-{li}", spec.key, h.id))
                                    .w_full()
                                    .min_h(LINE_H)
                                    .px(8.0)
                                    .gap(6.0)
                                    .fill(rbg)
                                    .clip_x()
                                    .center_y()
                                    .child(
                                        text(dl.old_line.map_or("".into(), |n| n.to_string()))
                                            .w(28.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(ensure_dev_aa(theme.color_text_tertiary, rbg, theme.dark)),
                                    )
                                    .child(
                                        text(dl.new_line.map_or("".into(), |n| n.to_string()))
                                            .w(28.0)
                                            .shrink_by(0.0)
                                            .font(num_style)
                                            .color(ensure_dev_aa(theme.color_text_tertiary, rbg, theme.dark)),
                                    )
                                    .child(
                                        text(sign)
                                            .w(10.0)
                                            .shrink_by(0.0)
                                            .font(mono)
                                            .color(ensure_dev_aa(sign_c, rbg, theme.dark)),
                                    )
                                    .child(render_code_line_text(
                                        &lang,
                                        &dl.text,
                                        &hl,
                                        hl_c,
                                        rbg,
                                        word_wrap,
                                        theme,
                                    )),
                            );
                        }
                    }
                }
            }
        }
    }

    let mut viewport = col()
        .key(scroll_key)
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(body);
    if !word_wrap {
        viewport = viewport.scroll_x();
    }
    viewport = if spec.flex_height {
        viewport.grow(1.0)
    } else {
        viewport.max_h(spec.max_height)
    };
    let viewport = spec
        .parts
        .apply_part(DiffViewerPart::Viewport, viewport, theme);

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(bg)
        .child(header)
        .child(viewport);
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
