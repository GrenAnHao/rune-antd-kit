use rune::{
    Anim, Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, PointerEvent,
    PointerHandler, TextStyle, Transition, TxHandler, WheelEvent, WheelHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{ConcentricRing, PartModifiers};
use antd_tokens::alpha_over;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;

use crate::locale::DesktopLocale;

use super::math::{
    RULER_HEIGHT, TrackRowSpan, clamp_window, compute_track_rows, format_span_badge,
    format_timestamp, hotspot_label_span, step_span, tick_intervals, track_index_at_y,
};
use super::{TimeBar, TimeBarPart, TimeHotspot, TimeTrack, TimeTrackHit};

#[derive(Clone, Copy, Debug)]
struct TimeBarState {
    window_start_ms: i64,
    window_span_ms: i64,
    selected_ms: i64,
    selected_track_idx: Option<usize>,
    track_width: f32,
    measured: bool,
    pan_anchor_window: Option<(i64, i64)>,
    pan_moved: bool,
    cursor_anchor_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default)]
struct TimeBarHoverState {
    active: bool,
    hover_u: f32,
    hover_ms: i64,
    hover_track_idx: Option<usize>,
}

fn state_key(key: &str) -> String {
    format!("{key}::state")
}

fn hover_key(key: &str) -> String {
    format!("{key}::hover")
}

#[allow(clippy::too_many_arguments)]
fn build_hotspot_band(
    seg_key: String,
    row_key: String,
    hs: &TimeHotspot,
    win_start: i64,
    win_end: i64,
    win_span: i64,
    eff_w: f32,
    band_top: f32,
    band_h: f32,
    is_multi: bool,
    muted: bool,
    label_span: Option<(i64, i64)>,
    compact_font: &TextStyle,
    theme: &AntTheme,
    parts: &PartModifiers<TimeBarPart>,
) -> Option<(El, Option<El>)> {
    let clip_start = hs.start_ms.max(win_start);
    let clip_end = hs.end_ms.min(win_end);
    if clip_end <= clip_start {
        return None;
    }
    let u0 = (((clip_start - win_start) as f64 / win_span as f64) as f32).clamp(0.0, 1.0);
    let u1 = (((clip_end - win_start) as f64 / win_span as f64) as f32).clamp(u0, 1.0);
    let du = (u1 - u0).max(0.002);
    let fill_alpha = if muted {
        0.14
    } else if theme.dark {
        0.34
    } else {
        0.28
    };
    let bdr_sides = if is_multi {
        [2.5, 1.0, 1.0, 1.0]
    } else {
        [2.0, 0.0, 0.0, 0.0]
    };
    let bdr_color = if is_multi {
        hs.color.alpha(if muted { 0.35 } else { 0.78 })
    } else {
        hs.color
    };
    let seg = el()
        .key(seg_key.clone())
        .grow(du)
        .flex_basis(0.0)
        .min_w(2.0)
        .h(band_h)
        .radius(theme.border_radius_xs)
        .fill(hs.color.alpha(fill_alpha))
        .border_sides(bdr_sides, bdr_color)
        .clip_soft(0.0)
        .inert()
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none());

    // Labels live in a separate layer above every band of the row and are placed only inside the
    // widest span NOT occluded by later hotspots, so overlapping bands never overdraw text.
    let u_of = |t: i64| (((t - win_start) as f64 / win_span as f64) as f32).clamp(0.0, 1.0);
    let label_row = match (&hs.label, label_span) {
        (Some(lbl), Some((ls, le))) => {
            let lu0 = u_of(ls);
            let lu1 = u_of(le).max(lu0);
            if (lu1 - lu0) * eff_w >= 38.0 {
                Some(
                    row()
                        .key(format!("{seg_key}-label-row"))
                        .pin(Some(0.0), Some(band_top), Some(0.0), None)
                        .h(band_h)
                        .inert()
                        .transition(Transition::none())
                        .child(
                            el().grow(lu0)
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .frame_motion(Anim::INSTANT),
                        )
                        .child(
                            // Zero-padding proportional slot: any padding/border on a `grow` item
                            // would be subtracted before flex distribution and drift the label.
                            el().key(format!("{seg_key}-label"))
                                .grow(lu1 - lu0)
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .h_full()
                                .clip_x()
                                .inert()
                                .frame_motion(Anim::INSTANT)
                                .transition(Transition::none())
                                .child(
                                    row()
                                        .pin(Some(5.0), Some(bdr_sides[0]), Some(4.0), Some(0.0))
                                        .center_y()
                                        .inert()
                                        .transition(Transition::none())
                                        .child(
                                            text(lbl)
                                                .font(*compact_font)
                                                .color(if muted {
                                                    theme.color_text_tertiary
                                                } else {
                                                    theme.color_text
                                                })
                                                .truncate()
                                                .grow(1.0)
                                                .min_w(0.0),
                                        ),
                                ),
                        )
                        .child(
                            el().grow((1.0 - lu1).max(0.0))
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .frame_motion(Anim::INSTANT),
                        ),
                )
            } else {
                None
            }
        }
        _ => None,
    };
    let band_row = row()
        .key(row_key)
        .pin(Some(0.0), Some(band_top), Some(0.0), None)
        .h(band_h)
        .inert()
        .transition(Transition::none())
        .child(
            el().grow(u0)
                .flex_basis(0.0)
                .min_w(0.0)
                .frame_motion(Anim::INSTANT),
        )
        .child(parts.apply_part(TimeBarPart::Hotspot, seg, theme))
        .child(
            el().grow((1.0 - u1).max(0.0))
                .flex_basis(0.0)
                .min_w(0.0)
                .frame_motion(Anim::INSTANT),
        );
    Some((band_row, label_row))
}

#[allow(clippy::too_many_arguments)]
fn build_track_sidebar(
    tb: &TimeBar,
    cx: &UiCtx,
    theme: &AntTheme,
    tracks: &[TimeTrack],
    track_rows: &[TrackRowSpan],
    track_h: f32,
    cap_pad: f32,
    sidebar_w: f32,
    active_track_idx: Option<usize>,
    hovered_track_idx: Option<usize>,
    compact_font: &TextStyle,
    default_col_title: &str,
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    st_key: &str,
) -> El {
    let r = theme.border_radius_sm;
    let is_mobile = theme.screens().is_mobile();
    let col_title = tb
        .track_column_title
        .as_deref()
        .unwrap_or(default_col_title);

    let corner = row()
        .key(format!("{}/sidebar-corner", tb.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(RULER_HEIGHT)
        .px(10.0)
        .gap(4.0)
        .justify_between()
        .items_center()
        .fill(alpha_over(theme.color_bg_layout.alpha(0.65), theme.color_bg_container))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .border_layout()
        .child(
            text(col_title)
                .font(*compact_font)
                .color(theme.color_text_tertiary)
                .truncate()
                .min_w(0.0),
        )
        .child(
            text(format!("{}", tracks.len()))
                .font(*compact_font)
                .color(theme.color_text_quaternary),
        );

    let mut hdr_cells: Vec<El> = Vec::with_capacity(tracks.len() + 1);
    hdr_cells.push(corner);

    let title_font = TextStyle::new(theme.font_size_sm, 500.0).lh(16.0);
    let sub_font = TextStyle::new((theme.font_size_sm - 1.5).max(10.0), 400.0).lh(13.0);

    for (idx, (tr, span)) in tracks.iter().zip(track_rows.iter()).enumerate() {
        let is_selected = active_track_idx == Some(idx) && !tr.disabled;
        let is_hovered = hovered_track_idx == Some(idx) && !tr.disabled;
        let row_bg = if is_selected {
            theme.primary.bg.alpha(if theme.dark { 0.24 } else { 0.42 })
        } else if is_hovered || tr.disabled {
            theme.color_fill_tertiary
        } else if idx % 2 == 1 {
            theme.color_fill_quaternary
        } else {
            Color::TRANSPARENT
        };

        let accent_color = tr.accent.unwrap_or(theme.primary.base);
        let fg_title = if tr.disabled {
            theme.color_text_disabled
        } else if is_selected {
            theme.primary.text
        } else {
            theme.color_text
        };

        let mut leading = row().gap(6.0).items_center().grow(1.0).min_w(0.0);
        if let Some(ic) = &tr.icon {
            let ic_color = if tr.disabled {
                theme.color_text_disabled
            } else {
                tr.accent.unwrap_or(if is_selected {
                    theme.primary.text
                } else {
                    theme.color_text_secondary
                })
            };
            leading = leading.child(ic.render(cx, 13.0, ic_color).shrink_by(0.0));
        } else if let Some(acc) = tr.accent {
            leading = leading.child(
                el().w(7.0)
                    .h(7.0)
                    .radius(3.5)
                    .fill(if tr.disabled { acc.alpha(0.38) } else { acc })
                    .shrink_by(0.0),
            );
        }

        let label_block = if let Some(sub) = &tr.subtitle
            && span.height >= 34.0
            && !is_mobile
        {
            col()
                .grow(1.0)
                .min_w(0.0)
                .justify_center()
                .child(
                    text(&tr.title)
                        .font(title_font)
                        .color(fg_title)
                        .truncate()
                        .min_w(0.0),
                )
                .child(
                    text(sub)
                        .font(sub_font)
                        .color(if tr.disabled {
                            theme.color_text_disabled
                        } else {
                            theme.color_text_tertiary
                        })
                        .truncate()
                        .min_w(0.0),
                )
        } else {
            text(&tr.title)
                .font(title_font)
                .color(fg_title)
                .truncate()
                .grow(1.0)
                .min_w(0.0)
        };
        leading = leading.child(label_block);

        let mut inner_row = row()
            .w_full()
            .h_full()
            .px(10.0)
            .gap(6.0)
            .justify_between()
            .items_center()
            .child(leading);

        if let Some(badge) = &tr.badge
            && !is_mobile
        {
            inner_row = inner_row.child(el().shrink_by(0.0).child(badge.render_styled(
                cx,
                *compact_font,
                if tr.disabled {
                    theme.color_text_disabled
                } else {
                    theme.color_text_tertiary
                },
            )));
        }

        let bottom_bdr = if idx + 1 < tracks.len() { 1.0 } else { 0.0 };
        let mut cell = el()
            .key(format!("{}/track-hdr-{idx}-{}", tb.key, tr.id))
            .pin(Some(0.0), Some(span.top), Some(0.0), None)
            .h(span.height)
            .fill(row_bg)
            .border_sides(
                [0.0, 0.0, bottom_bdr, 0.0],
                theme.color_border_secondary.alpha(0.75),
            )
            .border_layout()
            .transition(Transition::none())
            .child(inner_row);

        if is_selected {
            cell = cell.child(
                el().key(format!("{}/track-hdr-bar-{idx}", tb.key))
                    .pin(Some(0.0), Some(4.0), None, Some(4.0))
                    .w(3.0)
                    .radius(1.5)
                    .fill(accent_color)
                    .inert(),
            );
        }

        if !tb.disabled && !tr.disabled {
            let (st_h, sc_h, sk_h) = (store.clone(), scope.to_owned(), st_key.to_owned());
            let ctrl_trk = tb.selected_track.is_some();
            let cb_sel = tb.on_track_select.clone();
            let tr_id = tr.id.clone();
            let hover_bg = if is_selected {
                row_bg
            } else {
                theme.color_fill_tertiary
            };
            cell = cell
                .role("button")
                .label(tr.title.clone())
                .focusable(true)
                .keyboard_focus_only()
                .cursor(Cursor::Pointer)
                .hover_fill(hover_bg)
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    if !ctrl_trk && let Some(cur) = st_h.get::<TimeBarState>(&sc_h, &sk_h) {
                        st_h.set(
                            &sc_h,
                            &sk_h,
                            TimeBarState {
                                selected_track_idx: Some(idx),
                                ..cur
                            },
                        );
                    }
                    tx.instant();
                    if let Some(cb) = &cb_sel {
                        cb(sa, tr_id.clone(), tx);
                    }
                }));
        } else {
            cell = cell.cursor(Cursor::NotAllowed);
        }

        hdr_cells.push(tb.parts.apply_part(TimeBarPart::TrackHeader, cell, theme));
    }

    let sidebar_card = el()
        .key(format!("{}/sidebar", tb.key))
        .pin(Some(0.0), Some(cap_pad), Some(0.0), Some(0.0))
        .corners([r, 0.0, 0.0, r])
        .fill(theme.color_bg_container)
        .border_sides([1.0, 0.0, 1.0, 1.0], theme.color_border)
        .clip_x()
        .clip_y()
        .children(hdr_cells);
    let sidebar_card = tb
        .parts
        .apply_part(TimeBarPart::TrackSidebar, sidebar_card, theme);

    el().key(format!("{}/sidebar-wrap", tb.key))
        .w(sidebar_w)
        .h(track_h + cap_pad)
        .shrink_by(0.0)
        .child(sidebar_card)
}

pub(crate) fn build_time_bar(tb: TimeBar, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let locale = cx.locale_ext::<DesktopLocale>();
    let tl = &locale.time_bar;
    let is_zh = is_zh_cn_tag(&cx.locale().lang_tag);
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let st_key = state_key(&tb.key);
    let hv_key = hover_key(&tb.key);

    let is_multi = !tb.tracks.is_empty();
    let show_sidebar = is_multi && tb.show_track_headers;
    let scr = theme.screens();
    let eff_sidebar_w = if show_sidebar {
        if scr.is_mobile() {
            tb.track_header_width
                .min((scr.width * 0.36).clamp(96.0, 168.0))
        } else {
            tb.track_header_width
        }
    } else {
        0.0
    };

    let default_row_h = tb
        .row_height
        .unwrap_or_else(|| (theme.control_height + 4.0).max(28.0));
    let (track_rows, track_h) = if is_multi {
        compute_track_rows(&tb.tracks, default_row_h)
    } else {
        (Vec::new(), tb.track_height)
    };

    let fallback_w = (tb.width.unwrap_or(560.0) - eff_sidebar_w).max(120.0);
    let init_track_idx = if is_multi {
        tb.default_selected_track
            .as_ref()
            .and_then(|def_id| tb.tracks.iter().position(|t| t.id == *def_id))
            .or_else(|| tb.tracks.iter().position(|t| !t.disabled))
    } else {
        None
    };
    let (init_w_start, init_w_span) = clamp_window(
        tb.default_window_ms.0,
        tb.default_window_ms.1.clamp(tb.min_span_ms, tb.max_span_ms),
        tb.bounds_ms,
    );
    let state = store.get_or_insert_with(&scope, &st_key, || TimeBarState {
        window_start_ms: init_w_start,
        window_span_ms: init_w_span,
        selected_ms: tb.default_selected_ms,
        selected_track_idx: init_track_idx,
        track_width: fallback_w,
        measured: false,
        pan_anchor_window: None,
        pan_moved: false,
        cursor_anchor_ms: None,
    });
    let (win_start, win_span) = tb
        .window_ms
        .map_or((state.window_start_ms, state.window_span_ms), |(s, sp)| {
            clamp_window(s, sp.clamp(tb.min_span_ms, tb.max_span_ms), tb.bounds_ms)
        });
    let win_end = win_start.saturating_add(win_span);
    let selected_ms = tb.selected_ms.unwrap_or(state.selected_ms);
    let active_track_idx = if !is_multi {
        None
    } else if let Some(ref ctrl_id) = tb.selected_track {
        tb.tracks.iter().position(|t| t.id == *ctrl_id)
    } else {
        state.selected_track_idx.filter(|&i| i < tb.tracks.len())
    };
    let eff_w = if state.measured {
        state.track_width
    } else {
        tb.width
            .map_or(state.track_width, |w| (w - eff_sidebar_w).max(120.0))
    }
    .max(120.0);

    let hover = store
        .get::<TimeBarHoverState>(&scope, &hv_key)
        .unwrap_or_default();
    let is_dragging =
        (state.pan_anchor_window.is_some() && state.pan_moved) || state.cursor_anchor_ms.is_some();
    let show_hover = hover.active && !is_dragging && !tb.disabled;
    let hovered_track_idx = if show_hover && is_multi {
        hover.hover_track_idx.filter(|&i| i < tb.tracks.len())
    } else {
        None
    };
    let (major_step, minor_step, show_secs, show_date) = tick_intervals(win_span);
    let utc_off = tb.utc_offset_minutes;

    let compact_font = theme
        .font_tabular((theme.font_size_sm - 1.0).max(10.0))
        .lh(14.0);

    let mut children: Vec<El> = Vec::new();
    if tb.show_header {
        let selected_str = format_timestamp(selected_ms, utc_off, true, show_date, is_zh);
        let selected_readout = tb.parts.apply_part(
            TimeBarPart::Readout,
            text(selected_str)
                .key(format!("{}/selected-readout", tb.key))
                .font(theme.font_tabular(theme.font_size))
                .color(theme.primary.text),
            theme,
        );
        let mut left_info = row()
            .gap(theme.padding_xs)
            .items_center()
            .shrink_by(0.0)
            .child(
                text(format!("{}:", tl.selected_time_label))
                    .font(theme.font_sm())
                    .color(theme.color_text_secondary),
            )
            .child(selected_readout);
        if let Some(a_idx) = active_track_idx
            && let Some(active_tr) = tb.tracks.get(a_idx)
        {
            left_info = left_info.child(
                el().key(format!("{}/active-track-chip", tb.key))
                    .px(6.0)
                    .py(1.0)
                    .radius(theme.border_radius_xs)
                    .fill(theme.color_fill_tertiary)
                    .child(
                        text(&active_tr.title)
                            .font(theme.font_sm())
                            .color(theme.color_text_secondary),
                    ),
            );
        }
        if show_hover {
            let hover_str = format_timestamp(hover.hover_ms, utc_off, true, show_date, is_zh);
            let hover_readout = tb.parts.apply_part(
                TimeBarPart::Readout,
                text(hover_str)
                    .key(format!("{}/hover-readout", tb.key))
                    .font(theme.font_tabular(theme.font_size_sm))
                    .color(theme.color_text)
                    .transition(Transition::none()),
                theme,
            );
            let mut hover_row = row()
                .key(format!("{}/hover-info", tb.key))
                .gap(theme.padding_xs)
                .items_center()
                .transition(Transition::none())
                .child(
                    text("·")
                        .font(theme.font_sm())
                        .color(theme.color_text_quaternary)
                        .transition(Transition::none()),
                )
                .child(
                    text(format!("{}:", tl.hover_time_label))
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary)
                        .transition(Transition::none()),
                );
            if let Some(h_idx) = hovered_track_idx
                && let Some(h_tr) = tb.tracks.get(h_idx)
            {
                hover_row = hover_row.child(
                    text(format!("[{}]", h_tr.title))
                        .key(format!("{}/hover-track-label", tb.key))
                        .font(theme.font_sm())
                        .color(theme.color_text_tertiary)
                        .transition(Transition::none()),
                );
            }
            hover_row = hover_row.child(hover_readout);
            left_info = left_info.child(hover_row);
        }
        let span_str = format_span_badge(win_span, tl);
        let right_info = row()
            .gap(theme.padding_xs)
            .items_center()
            .justify_end()
            .grow(1.0)
            .min_w(0.0)
            .child(
                text(&tl.zoom_hint)
                    .font(theme.font_sm())
                    .color(theme.color_text_tertiary)
                    .truncate()
                    .min_w(0.0),
            )
            .child(
                el().px(8.0)
                    .py(2.0)
                    .shrink_by(0.0)
                    .radius(theme.border_radius_sm)
                    .fill(theme.color_fill_tertiary)
                    .child(
                        text(span_str)
                            .key(format!("{}/span-badge", tb.key))
                            .font(theme.font_tabular(theme.font_size_sm))
                            .color(theme.color_text_secondary),
                    ),
            );
        // Fixed single-line height prevents hover readouts from wrapping the header and shifting
        // the track vertically out from under the pointer on narrow widths.
        let header = row()
            .key(format!("{}/header", tb.key))
            .w_full()
            .h(24.0)
            .justify_between()
            .items_center()
            .gap(theme.padding_sm)
            .clip_x()
            .child(left_info)
            .child(right_info);
        children.push(tb.parts.apply_part(TimeBarPart::Header, header, theme));
    }

    // Zero-drift ruler ticks & timestamp labels anchored on 0px flex split lines
    let min_right_px: f32 = if show_date {
        78.0
    } else if show_secs {
        54.0
    } else {
        36.0
    };
    let mut tick_nodes: Vec<El> = Vec::new();
    let mut major_guides: Vec<El> = Vec::new();
    let first_minor = win_start.div_euclid(minor_step) * minor_step;
    let mut cur_t = first_minor;
    let mut guard = 0usize;
    while cur_t <= win_end && guard < 160 {
        guard += 1;
        if cur_t >= win_start {
            let u = (((cur_t - win_start) as f64 / win_span as f64) as f32).clamp(0.0, 1.0);
            let is_major = cur_t.rem_euclid(major_step) == 0;
            let tick_mark = el()
                .pin(Some(-0.5), Some(0.0), None, None)
                .w(1.0)
                .h(if is_major { 12.0 } else { 5.0 })
                .fill(if is_major {
                    theme.color_text_quaternary
                } else {
                    theme.color_border
                })
                .inert();
            let mut anchor = el()
                .key(format!("{}/tick-anchor-{cur_t}", tb.key))
                .w(0.0)
                .h(RULER_HEIGHT)
                .inert()
                .frame_motion(Anim::INSTANT)
                .transition(Transition::none())
                .child(tick_mark);
            if is_major && (1.0 - u) * eff_w >= min_right_px {
                let lbl = format_timestamp(cur_t, utc_off, show_secs, show_date, is_zh);
                anchor = anchor.child(
                    el().key(format!("{}/tick-lbl-{cur_t}", tb.key))
                        .pin(Some(4.0), Some(5.0), None, None)
                        .w(min_right_px + 24.0)
                        .inert()
                        .child(
                            text(lbl)
                                .font(compact_font)
                                .color(theme.color_text_tertiary),
                        ),
                );
            }
            tick_nodes.push(
                row()
                    .key(format!("{}/tick-row-{cur_t}", tb.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(RULER_HEIGHT)
                    .inert()
                    .transition(Transition::none())
                    .child(
                        el().grow(u)
                            .flex_basis(0.0)
                            .min_w(0.0)
                            .h_full()
                            .frame_motion(Anim::INSTANT),
                    )
                    .child(anchor)
                    .child(
                        el().grow((1.0 - u).max(0.0))
                            .flex_basis(0.0)
                            .min_w(0.0)
                            .h_full()
                            .frame_motion(Anim::INSTANT),
                    ),
            );
            if is_multi && is_major && u > 0.002 && u < 0.998 {
                major_guides.push(
                    row()
                        .key(format!("{}/grid-guide-{cur_t}", tb.key))
                        .pin(Some(0.0), Some(RULER_HEIGHT), Some(0.0), Some(0.0))
                        .inert()
                        .transition(Transition::none())
                        .child(
                            el().grow(u)
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .h_full()
                                .frame_motion(Anim::INSTANT),
                        )
                        .child(
                            el().w(0.0).h_full().frame_motion(Anim::INSTANT).child(
                                el().pin(Some(-0.5), Some(0.0), None, Some(0.0))
                                    .w(1.0)
                                    .fill(theme.color_border_secondary.alpha(0.45))
                                    .inert(),
                            ),
                        )
                        .child(
                            el().grow((1.0 - u).max(0.0))
                                .flex_basis(0.0)
                                .min_w(0.0)
                                .h_full()
                                .frame_motion(Anim::INSTANT),
                        ),
                );
            }
        }
        cur_t = cur_t.saturating_add(minor_step);
    }
    let ruler = el()
        .key(format!("{}/ruler", tb.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(RULER_HEIGHT)
        .fill(alpha_over(theme.color_bg_layout.alpha(0.65), theme.color_bg_container))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .border_layout()
        .inert()
        .children(tick_nodes);
    let ruler = tb.parts.apply_part(TimeBarPart::Ruler, ruler, theme);

    // Clipped visible lanes & hotspots using proportional Frame-1-accurate flex bands
    let mut lane_nodes: Vec<El> = Vec::new();
    let mut hotspot_nodes: Vec<El> = Vec::new();
    let mut label_nodes: Vec<El> = Vec::new();
    if is_multi {
        let mut any_hotspots = false;
        for (tr_idx, (tr, span)) in tb.tracks.iter().zip(track_rows.iter()).enumerate() {
            let is_selected = active_track_idx == Some(tr_idx) && !tr.disabled;
            let is_hovered = hovered_track_idx == Some(tr_idx) && !tr.disabled;
            let lane_bg = if is_selected {
                theme.primary.bg.alpha(if theme.dark { 0.20 } else { 0.34 })
            } else if is_hovered || tr.disabled {
                theme.color_fill_tertiary
            } else if tr_idx % 2 == 1 {
                theme.color_fill_quaternary
            } else {
                Color::TRANSPARENT
            };
            let bottom_bdr = if tr_idx + 1 < tb.tracks.len() {
                1.0
            } else {
                0.0
            };
            let lane = el()
                .key(format!("{}/lane-{tr_idx}-{}", tb.key, tr.id))
                .pin(Some(0.0), Some(span.top), Some(0.0), None)
                .h(span.height)
                .fill(lane_bg)
                .border_sides(
                    [0.0, 0.0, bottom_bdr, 0.0],
                    theme.color_border_secondary.alpha(0.75),
                )
                .border_layout()
                .inert()
                .transition(Transition::none());
            lane_nodes.push(tb.parts.apply_part(TimeBarPart::TrackLane, lane, theme));

            let pad_y = if span.height >= 30.0 { 4.0 } else { 3.0 };
            let band_top = span.top + pad_y;
            let band_h = (span.height - pad_y * 2.0).max(14.0);
            for (hs_idx, hs) in tr.hotspots.iter().enumerate() {
                any_hotspots = true;
                if let Some((band, label)) = build_hotspot_band(
                    format!("{}/track-{tr_idx}-hotspot-{hs_idx}", tb.key),
                    format!("{}/track-{tr_idx}-hotspot-row-{hs_idx}-{}", tb.key, hs.id),
                    hs,
                    win_start,
                    win_end,
                    win_span,
                    eff_w,
                    band_top,
                    band_h,
                    true,
                    tr.disabled,
                    hotspot_label_span(&tr.hotspots, hs_idx, win_start, win_end),
                    &compact_font,
                    theme,
                    &tb.parts,
                ) {
                    hotspot_nodes.push(band);
                    label_nodes.extend(label);
                }
            }
        }
        if !any_hotspots {
            hotspot_nodes.push(
                el().key(format!("{}/no-hotspots", tb.key))
                    .pin(Some(8.0), Some(RULER_HEIGHT + 4.0), None, None)
                    .inert()
                    .child(
                        text(&tl.no_hotspots)
                            .font(theme.font_sm())
                            .color(theme.color_text_quaternary),
                    ),
            );
        }
    } else {
        let band_top = 23.0_f32;
        let band_h = (track_h - band_top - 3.0).max(18.0);
        for (idx, hs) in tb.hotspots.iter().enumerate() {
            if let Some((band, label)) = build_hotspot_band(
                format!("{}/hotspot-{idx}", tb.key),
                format!("{}/hotspot-row-{idx}-{}", tb.key, hs.id),
                hs,
                win_start,
                win_end,
                win_span,
                eff_w,
                band_top,
                band_h,
                false,
                false,
                hotspot_label_span(&tb.hotspots, idx, win_start, win_end),
                &compact_font,
                theme,
                &tb.parts,
            ) {
                hotspot_nodes.push(band);
                label_nodes.extend(label);
            }
        }
        if tb.hotspots.is_empty() {
            hotspot_nodes.push(
                el().key(format!("{}/no-hotspots", tb.key))
                    .pin(Some(8.0), Some(band_top + 2.0), None, None)
                    .inert()
                    .child(
                        text(&tl.no_hotspots)
                            .font(theme.font_sm())
                            .color(theme.color_text_quaternary),
                    ),
            );
        }
    }

    let mut overlays: Vec<El> = Vec::new();
    if show_hover {
        let hu = hover.hover_u.clamp(0.0, 1.0);
        let hover_raw = el()
            .key(format!("{}/hover-line", tb.key))
            .w(1.0)
            .h_full()
            .fill(theme.color_text_tertiary.alpha(0.6))
            .inert()
            .frame_motion(Anim::INSTANT);
        let hover_part = tb
            .parts
            .apply_part(TimeBarPart::HoverLine, hover_raw, theme)
            .pin(Some(-0.5), Some(0.0), None, Some(0.0));
        let hover_line = row()
            .key(format!("{}/hover-line-row", tb.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .transition(Transition::none())
            .child(
                el().grow(hu)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full()
                    .frame_motion(Anim::INSTANT),
            )
            .child(
                el().w(0.0)
                    .h_full()
                    .frame_motion(Anim::INSTANT)
                    .child(hover_part),
            )
            .child(
                el().grow((1.0 - hu).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full()
                    .frame_motion(Anim::INSTANT),
            );
        overlays.push(hover_line);
    }

    let cap_pad = 6.0_f32;
    let r = theme.border_radius_sm;
    let mut track = el()
        .key(format!("{}/track", tb.key))
        .role("slider")
        .label(tl.ruler_aria.clone())
        .pin(Some(0.0), Some(cap_pad), Some(0.0), Some(0.0))
        .w_full()
        .h(track_h)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border)
        .focusable(!tb.disabled)
        .keyboard_focus_only()
        .cursor(if tb.disabled {
            Cursor::NotAllowed
        } else {
            Cursor::Move
        })
        .children(lane_nodes)
        .children(major_guides)
        .child(ruler)
        .children(hotspot_nodes)
        .children(label_nodes)
        .children(overlays);

    track = if show_sidebar {
        track.corners([0.0, r, r, 0.0]).clip_x().clip_y()
    } else {
        track.radius(r).clip_rounded(r)
    };

    if !tb.disabled {
        let (st_l, sc_l, sk_l) = (store.clone(), scope.clone(), st_key.clone());
        track = track.on_layout_any(move |rect, tx| {
            if let Some(prev) = st_l.get::<TimeBarState>(&sc_l, &sk_l) {
                if rect[2].is_finite()
                    && rect[2] > 10.0
                    && (!prev.measured || (prev.track_width - rect[2]).abs() > 0.5)
                {
                    st_l.set(
                        &sc_l,
                        &sk_l,
                        TimeBarState {
                            track_width: rect[2],
                            measured: true,
                            ..prev
                        },
                    );
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });

        let (st_pm, sc_pm, sk_pm, hk_pm, ctrl_w_pm) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            hv_key.clone(),
            tb.window_ms,
        );
        let rows_pm = track_rows.clone();
        track = track.on_pointer_move_local_handler(PointerHandler::from_erased(
            move |_, ev: PointerEvent, tx| {
                let Some(st) = st_pm.get::<TimeBarState>(&sc_pm, &sk_pm) else {
                    tx.live_only();
                    return;
                };
                if st.pan_anchor_window.is_some() || st.cursor_anchor_ms.is_some() {
                    tx.live_only();
                    return;
                }
                let inside = ev.w > 0.0
                    && ev.h > 0.0
                    && ev.x >= 0.0
                    && ev.x <= ev.w
                    && ev.y >= 0.0
                    && ev.y <= ev.h;
                if !inside {
                    if st_pm.get::<TimeBarHoverState>(&sc_pm, &hk_pm).is_some() {
                        st_pm.remove::<TimeBarHoverState>(&sc_pm, &hk_pm);
                    } else {
                        tx.live_only();
                    }
                    return;
                }
                let (w_start, w_span) =
                    ctrl_w_pm.unwrap_or((st.window_start_ms, st.window_span_ms));
                let w = ev.w.max(st.track_width).max(1.0);
                let u = (ev.x / w).clamp(0.0, 1.0);
                let hover_ms = (w_start as f64 + f64::from(u) * (w_span as f64)).round() as i64;
                let hover_track_idx = track_index_at_y(&rows_pm, ev.y);
                st_pm.set(
                    &sc_pm,
                    &hk_pm,
                    TimeBarHoverState {
                        active: true,
                        hover_u: u,
                        hover_ms,
                        hover_track_idx,
                    },
                );
                tx.instant();
            },
        ));
        let (st_hv, sc_hv, hk_hv) = (store.clone(), scope.clone(), hv_key.clone());
        track = track.on_hover_change_any(move |entered, tx| {
            if !entered && st_hv.remove::<TimeBarHoverState>(&sc_hv, &hk_hv) {
                tx.instant();
            } else {
                tx.live_only();
            }
        });

        let (st_d, sc_d, sk_d, hk_d, ctrl_w_d, ctrl_sel_d, cb_win, cb_time, cb_hs) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            hv_key.clone(),
            tb.window_ms,
            tb.selected_ms,
            tb.on_window_change.clone(),
            tb.on_time_change.clone(),
            tb.on_hotspot_click.clone(),
        );
        let ctrl_trk_d = tb.selected_track.is_some();
        let cb_trk_click = tb.on_track_click.clone();
        let cb_trk_sel = tb.on_track_select.clone();
        let hs_list = tb.hotspots.clone();
        let tracks_d = tb.tracks.clone();
        let rows_d = track_rows.clone();
        let bnd_d = tb.bounds_ms;
        track = track.on_drag_handler(DragHandler::from_erased(move |mut sa, d: &mut Drag, tx| {
            let Some(cur) = st_d.get::<TimeBarState>(&sc_d, &sk_d) else {
                return;
            };
            match d.phase {
                Phase::Down => {
                    let anchor = ctrl_w_d.unwrap_or((cur.window_start_ms, cur.window_span_ms));
                    st_d.set(
                        &sc_d,
                        &sk_d,
                        TimeBarState {
                            pan_anchor_window: Some(anchor),
                            pan_moved: false,
                            ..cur
                        },
                    );
                    tx.live_only();
                }
                Phase::Move => {
                    let Some((orig_s, orig_sp)) = cur.pan_anchor_window else {
                        return;
                    };
                    if cur.pan_moved || d.dx.abs() > 3.0 {
                        let w = f64::from(d.w.max(cur.track_width).max(1.0));
                        let delta_ms = -((f64::from(d.dx) / w) * (orig_sp as f64)).round() as i64;
                        let (next_s, next_sp) =
                            clamp_window(orig_s.saturating_add(delta_ms), orig_sp, bnd_d);
                        if ctrl_w_d.is_none() {
                            st_d.set(
                                &sc_d,
                                &sk_d,
                                TimeBarState {
                                    window_start_ms: next_s,
                                    window_span_ms: next_sp,
                                    pan_moved: true,
                                    ..cur
                                },
                            );
                        } else {
                            st_d.set(
                                &sc_d,
                                &sk_d,
                                TimeBarState {
                                    pan_moved: true,
                                    ..cur
                                },
                            );
                        }
                        tx.instant();
                        if let Some(cb) = &cb_win {
                            cb(sa.reborrow(), (next_s, next_sp), tx);
                        }
                    } else {
                        tx.live_only();
                    }
                }
                Phase::Up => {
                    let anchor = cur.pan_anchor_window;
                    let moved = cur.pan_moved;
                    let inside = d.w > 0.0
                        && d.h > 0.0
                        && d.x >= 0.0
                        && d.x <= d.w
                        && d.y >= 0.0
                        && d.y <= d.h;
                    if !inside {
                        st_d.remove::<TimeBarHoverState>(&sc_d, &hk_d);
                    }
                    if d.cancelled() {
                        if let Some((orig_s, orig_sp)) = anchor {
                            let next = if ctrl_w_d.is_none() {
                                TimeBarState {
                                    window_start_ms: orig_s,
                                    window_span_ms: orig_sp,
                                    pan_anchor_window: None,
                                    pan_moved: false,
                                    ..cur
                                }
                            } else {
                                TimeBarState {
                                    pan_anchor_window: None,
                                    pan_moved: false,
                                    ..cur
                                }
                            };
                            st_d.set(&sc_d, &sk_d, next);
                            tx.instant();
                            if let Some(cb) = &cb_win {
                                cb(sa.reborrow(), (orig_s, orig_sp), tx);
                            }
                        }
                    } else {
                        st_d.set(
                            &sc_d,
                            &sk_d,
                            TimeBarState {
                                pan_anchor_window: None,
                                pan_moved: false,
                                ..cur
                            },
                        );
                        tx.instant();
                        if !moved {
                            let (w_start, w_span) =
                                ctrl_w_d.unwrap_or((cur.window_start_ms, cur.window_span_ms));
                            let w = f64::from(d.w.max(cur.track_width).max(1.0));
                            let u = (f64::from(d.x) / w).clamp(0.0, 1.0);
                            let click_ms = (w_start as f64 + u * (w_span as f64)).round() as i64;

                            if tracks_d.is_empty() {
                                if ctrl_sel_d.is_none()
                                    && let Some(latest) = st_d.get::<TimeBarState>(&sc_d, &sk_d)
                                {
                                    st_d.set(
                                        &sc_d,
                                        &sk_d,
                                        TimeBarState {
                                            selected_ms: click_ms,
                                            ..latest
                                        },
                                    );
                                }
                                if let Some(cb) = &cb_time {
                                    cb(sa.reborrow(), click_ms, tx);
                                }
                                if let Some(cb) = &cb_hs
                                    && let Some(hit) = hs_list.iter().rfind(|hs| {
                                        click_ms >= hs.start_ms && click_ms <= hs.end_ms
                                    })
                                {
                                    cb(sa, hit.clone(), tx);
                                }
                            } else {
                                let clicked_row = track_index_at_y(&rows_d, d.y);
                                if let Some(r_idx) = clicked_row
                                    && tracks_d.get(r_idx).is_some_and(|t| t.disabled)
                                {
                                    return;
                                }
                                if let Some(latest) = st_d.get::<TimeBarState>(&sc_d, &sk_d) {
                                    let next_ms = if ctrl_sel_d.is_none() {
                                        click_ms
                                    } else {
                                        latest.selected_ms
                                    };
                                    let next_trk = if !ctrl_trk_d && clicked_row.is_some() {
                                        clicked_row
                                    } else {
                                        latest.selected_track_idx
                                    };
                                    st_d.set(
                                        &sc_d,
                                        &sk_d,
                                        TimeBarState {
                                            selected_ms: next_ms,
                                            selected_track_idx: next_trk,
                                            ..latest
                                        },
                                    );
                                }
                                if let Some(cb) = &cb_time {
                                    cb(sa.reborrow(), click_ms, tx);
                                }
                                if let Some(r_idx) = clicked_row
                                    && let Some(tr) = tracks_d.get(r_idx)
                                {
                                    if let Some(cb) = &cb_trk_sel {
                                        cb(sa.reborrow(), tr.id.clone(), tx);
                                    }
                                    let hit_hs = tr
                                        .hotspots
                                        .iter()
                                        .rfind(|hs| {
                                            click_ms >= hs.start_ms && click_ms <= hs.end_ms
                                        })
                                        .cloned();
                                    if let (Some(cb), Some(hs)) = (&cb_hs, &hit_hs) {
                                        cb(sa.reborrow(), hs.clone(), tx);
                                    }
                                    if let Some(cb) = &cb_trk_click {
                                        cb(
                                            sa,
                                            TimeTrackHit {
                                                track_id: tr.id.clone(),
                                                track_index: r_idx,
                                                timestamp_ms: click_ms,
                                                hotspot: hit_hs,
                                            },
                                            tx,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }));

        let (st_k, sc_k, sk_k, cb_tk, ctrl_sel_k, ctrl_w_k) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            tb.on_time_change.clone(),
            tb.selected_ms,
            tb.window_ms,
        );
        let ctrl_trk_k = tb.selected_track.clone();
        let cb_trk_sel_k = tb.on_track_select.clone();
        let tracks_k = tb.tracks.clone();
        track = track.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            let Some(cur) = st_k.get::<TimeBarState>(&sc_k, &sk_k) else {
                return false;
            };
            let (w_start, w_span) = ctrl_w_k.unwrap_or((cur.window_start_ms, cur.window_span_ms));
            let step = if ev.mods.shift {
                major_step
            } else {
                minor_step
            };
            let cur_sel = ctrl_sel_k.unwrap_or(cur.selected_ms);
            match &ev.key {
                Key::Left | Key::Right | Key::Home | Key::End => {
                    let next_sel = match &ev.key {
                        Key::Left => cur_sel.saturating_sub(step),
                        Key::Right => cur_sel.saturating_add(step),
                        Key::Home => w_start,
                        Key::End => w_start.saturating_add(w_span),
                        _ => unreachable!(),
                    };
                    if ctrl_sel_k.is_none() {
                        st_k.set(
                            &sc_k,
                            &sk_k,
                            TimeBarState {
                                selected_ms: next_sel,
                                ..cur
                            },
                        );
                    }
                    if let Some(cb) = &cb_tk {
                        cb(sa, next_sel, tx);
                    }
                    true
                }
                Key::Up | Key::Down if !tracks_k.is_empty() => {
                    let enabled: Vec<usize> = tracks_k
                        .iter()
                        .enumerate()
                        .filter_map(|(i, t)| (!t.disabled).then_some(i))
                        .collect();
                    if enabled.is_empty() {
                        return false;
                    }
                    let cur_idx = if let Some(ref cid) = ctrl_trk_k {
                        tracks_k.iter().position(|t| t.id == *cid)
                    } else {
                        cur.selected_track_idx
                    };
                    let next_idx = match (&ev.key, cur_idx) {
                        (Key::Up, Some(ci)) => enabled
                            .iter()
                            .rev()
                            .copied()
                            .find(|&i| i < ci)
                            .unwrap_or(ci),
                        (Key::Down, Some(ci)) => {
                            enabled.iter().copied().find(|&i| i > ci).unwrap_or(ci)
                        }
                        (Key::Up, None) => *enabled.last().unwrap(),
                        (Key::Down, None) => enabled[0],
                        _ => unreachable!(),
                    };
                    if ctrl_trk_k.is_none() {
                        st_k.set(
                            &sc_k,
                            &sk_k,
                            TimeBarState {
                                selected_track_idx: Some(next_idx),
                                ..cur
                            },
                        );
                    }
                    tx.instant();
                    if let Some(cb) = &cb_trk_sel_k {
                        cb(sa, tracks_k[next_idx].id.clone(), tx);
                    }
                    true
                }
                _ => false,
            }
        }));
    }

    let mut track_stack = el()
        .key(format!("{}/stack", tb.key))
        .h(track_h + cap_pad)
        .child(tb.parts.apply_part(TimeBarPart::Track, track, theme));
    track_stack = if show_sidebar {
        track_stack.grow(1.0).min_w(0.0)
    } else {
        track_stack.w_full()
    };

    if !tb.disabled {
        let (st_w, sc_w, sk_w, hk_w, ctrl_win, cb_w) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            hv_key.clone(),
            tb.window_ms,
            tb.on_window_change.clone(),
        );
        let (min_sp, max_sp, bnd) = (tb.min_span_ms, tb.max_span_ms, tb.bounds_ms);
        track_stack = track_stack.on_wheel_handler(WheelHandler::from_erased(
            move |sa, ev: WheelEvent, tx| {
                let Some(prev) = st_w.get::<TimeBarState>(&sc_w, &sk_w) else {
                    return false;
                };
                if !ev.dy.is_finite() || ev.dy.abs() < 1e-4 {
                    return false;
                }
                let (cur_start, cur_span) =
                    ctrl_win.unwrap_or((prev.window_start_ms, prev.window_span_ms));
                let track_w = f64::from(prev.track_width.max(120.0));
                // Rune dispatches `WheelEvent.x` already in `track_stack`-local coordinates.
                let u = (f64::from(ev.x) / track_w).clamp(0.0, 1.0);
                let t_anchor = cur_start as f64 + u * (cur_span as f64);
                // Rune/winit wheel convention: positive `ev.dy` = wheel up (zoom in / narrow span).
                let new_span = step_span(cur_span, ev.dy > 0.0, min_sp, max_sp);
                let raw_start = (t_anchor - u * (new_span as f64)).round() as i64;
                let (new_start, final_span) = clamp_window(raw_start, new_span, bnd);
                if ctrl_win.is_none() {
                    st_w.set(
                        &sc_w,
                        &sk_w,
                        TimeBarState {
                            window_start_ms: new_start,
                            window_span_ms: final_span,
                            ..prev
                        },
                    );
                }
                if let Some(hv) = st_w.get::<TimeBarHoverState>(&sc_w, &hk_w)
                    && hv.active
                {
                    let next_hover_ms = (new_start as f64
                        + f64::from(u as f32) * (final_span as f64))
                        .round() as i64;
                    st_w.set(
                        &sc_w,
                        &hk_w,
                        TimeBarHoverState {
                            active: true,
                            hover_u: u as f32,
                            hover_ms: next_hover_ms,
                            hover_track_idx: hv.hover_track_idx,
                        },
                    );
                }
                tx.instant();
                if let Some(cb) = &cb_w {
                    cb(sa, (new_start, final_span), tx);
                }
                true
            },
        ));
    }

    if selected_ms >= win_start && selected_ms <= win_end {
        let cu = (((selected_ms - win_start) as f64 / win_span as f64) as f32).clamp(0.0, 1.0);
        let cursor_line_raw = el()
            .key(format!("{}/cursor-line", tb.key))
            .w(2.0)
            .h(track_h)
            .fill(theme.primary.base)
            .inert()
            .frame_motion(Anim::INSTANT);
        let cursor_line_el = tb
            .parts
            .apply_part(TimeBarPart::Cursor, cursor_line_raw, theme)
            .pin(Some(6.0), Some(cap_pad), None, Some(0.0));

        let cursor_ring =
            ConcentricRing::new(12.0, 2.5, theme.primary.base, theme.color_bg_container)
                .key(format!("{}/cursor-ring", tb.key))
                .group_outer_color(theme.primary.hover)
                .build()
                .pin(Some(1.0), Some(0.0), None, None);

        let mut cursor_thumb = el()
            .key(format!("{}/cursor-thumb", tb.key))
            .pin(Some(-7.0), Some(0.0), None, Some(0.0))
            .w(14.0)
            .hover_group_pointer()
            .frame_motion(Anim::INSTANT)
            .cursor(if tb.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::ResizeEw
            })
            .child(cursor_line_el)
            .child(cursor_ring);

        if !tb.disabled {
            let (st_c, sc_c, sk_c, hk_c, ctrl_w_c, ctrl_sel_c, cb_tc) = (
                store.clone(),
                scope.clone(),
                st_key.clone(),
                hv_key,
                tb.window_ms,
                tb.selected_ms,
                tb.on_time_change.clone(),
            );
            cursor_thumb = cursor_thumb.on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx| {
                    let Some(cur) = st_c.get::<TimeBarState>(&sc_c, &sk_c) else {
                        return;
                    };
                    let (w_start, w_span) =
                        ctrl_w_c.unwrap_or((cur.window_start_ms, cur.window_span_ms));
                    match d.phase {
                        Phase::Down => {
                            let cur_s = ctrl_sel_c.unwrap_or(cur.selected_ms);
                            st_c.set(
                                &sc_c,
                                &sk_c,
                                TimeBarState {
                                    cursor_anchor_ms: Some(cur_s),
                                    ..cur
                                },
                            );
                            st_c.remove::<TimeBarHoverState>(&sc_c, &hk_c);
                            tx.instant();
                        }
                        Phase::Move => {
                            let Some(anchor) = cur.cursor_anchor_ms else {
                                return;
                            };
                            let delta_ms = ((f64::from(d.dx) / f64::from(cur.track_width.max(1.0)))
                                * (w_span as f64))
                                .round() as i64;
                            let next = anchor
                                .saturating_add(delta_ms)
                                .clamp(w_start, w_start.saturating_add(w_span));
                            if ctrl_sel_c.is_none() {
                                st_c.set(
                                    &sc_c,
                                    &sk_c,
                                    TimeBarState {
                                        selected_ms: next,
                                        ..cur
                                    },
                                );
                            }
                            tx.instant();
                            if let Some(cb) = &cb_tc {
                                cb(sa, next, tx);
                            }
                        }
                        Phase::Up => {
                            let anchor = cur.cursor_anchor_ms;
                            st_c.remove::<TimeBarHoverState>(&sc_c, &hk_c);
                            if d.cancelled() {
                                if let Some(orig) = anchor {
                                    let next = if ctrl_sel_c.is_none() {
                                        TimeBarState {
                                            selected_ms: orig,
                                            cursor_anchor_ms: None,
                                            ..cur
                                        }
                                    } else {
                                        TimeBarState {
                                            cursor_anchor_ms: None,
                                            ..cur
                                        }
                                    };
                                    st_c.set(&sc_c, &sk_c, next);
                                    tx.instant();
                                    if let Some(cb) = &cb_tc {
                                        cb(sa, orig, tx);
                                    }
                                }
                            } else {
                                st_c.set(
                                    &sc_c,
                                    &sk_c,
                                    TimeBarState {
                                        cursor_anchor_ms: None,
                                        ..cur
                                    },
                                );
                                tx.instant();
                            }
                        }
                    }
                },
            ));
        }

        let cursor_layer = row()
            .key(format!("{}/cursor-row", tb.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .transition(Transition::none())
            .child(
                el().grow(cu)
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full()
                    .inert()
                    .frame_motion(Anim::INSTANT),
            )
            .child(
                el().w(0.0)
                    .h_full()
                    .frame_motion(Anim::INSTANT)
                    .child(cursor_thumb),
            )
            .child(
                el().grow((1.0 - cu).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full()
                    .inert()
                    .frame_motion(Anim::INSTANT),
            );
        track_stack = track_stack.child(cursor_layer);
    }

    if show_sidebar {
        let sidebar = build_track_sidebar(
            &tb,
            cx,
            theme,
            &tb.tracks,
            &track_rows,
            track_h,
            cap_pad,
            eff_sidebar_w,
            active_track_idx,
            hovered_track_idx,
            &compact_font,
            &tl.tracks_column_label,
            &store,
            &scope,
            &st_key,
        );
        let body_row = row()
            .key(format!("{}/body-row", tb.key))
            .w_full()
            .min_w(0.0)
            .items_start()
            .child(sidebar)
            .child(track_stack);
        children.push(body_row);
    } else {
        children.push(track_stack);
    }

    let mut root = col()
        .key(tb.key.clone())
        .gap(theme.padding_xxs)
        .children(children);
    root = if let Some(w) = tb.width {
        root.w(w)
    } else {
        root.w_full()
    };
    let root = tb.parts.apply_part(TimeBarPart::Root, root, theme);
    tb.parts.apply_root(root, theme)
}
