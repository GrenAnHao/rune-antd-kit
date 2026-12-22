use rune::{
    Anim, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, PointerEvent, PointerHandler,
    Transition, WheelEvent, WheelHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::ConcentricRing;
use antd_tokens::locale::is_zh_cn_tag;

use crate::locale::DesktopLocale;

use super::math::{
    clamp_window, format_span_badge, format_timestamp, step_span, tick_intervals,
};
use super::{TimeBar, TimeBarPart};

#[derive(Clone, Copy, Debug)]
struct TimeBarState {
    window_start_ms: i64,
    window_span_ms: i64,
    selected_ms: i64,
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
}

fn state_key(key: &str) -> String {
    format!("{key}::state")
}

fn hover_key(key: &str) -> String {
    format!("{key}::hover")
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

    let fallback_w = tb.width.unwrap_or(560.0);
    let (init_w_start, init_w_span) = clamp_window(
        tb.default_window_ms.0,
        tb.default_window_ms.1.clamp(tb.min_span_ms, tb.max_span_ms),
        tb.bounds_ms,
    );
    let state = store.get_or_insert_with(&scope, &st_key, || TimeBarState {
        window_start_ms: init_w_start,
        window_span_ms: init_w_span,
        selected_ms: tb.default_selected_ms,
        track_width: fallback_w,
        measured: false,
        pan_anchor_window: None,
        pan_moved: false,
        cursor_anchor_ms: None,
    });
    let (win_start, win_span) = tb.window_ms.map_or(
        (state.window_start_ms, state.window_span_ms),
        |(s, sp)| clamp_window(s, sp.clamp(tb.min_span_ms, tb.max_span_ms), tb.bounds_ms),
    );
    let win_end = win_start.saturating_add(win_span);
    let selected_ms = tb.selected_ms.unwrap_or(state.selected_ms);
    let eff_w = if state.measured {
        state.track_width
    } else {
        tb.width.unwrap_or(state.track_width)
    }
    .max(120.0);

    let hover = store.get::<TimeBarHoverState>(&scope, &hv_key).unwrap_or_default();
    let is_dragging =
        (state.pan_anchor_window.is_some() && state.pan_moved) || state.cursor_anchor_ms.is_some();
    let show_hover = hover.active && !is_dragging && !tb.disabled;
    let (major_step, minor_step, show_secs, show_date) = tick_intervals(win_span);
    let utc_off = tb.utc_offset_minutes;

    let mut children: Vec<El> = Vec::new();
    if tb.show_header {
        let selected_str = format_timestamp(selected_ms, utc_off, true, show_date, is_zh);
        let selected_readout = tb.parts.apply_part(
            TimeBarPart::Readout,
            text(selected_str)
                .key(format!("{}/selected-readout", tb.key))
                .font(theme.font_tabular(theme.font_size))
                .color(theme.primary.base),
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
            left_info = left_info.child(
                row()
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
                    )
                    .child(hover_readout),
            );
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
                el()
                    .px(6.0)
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

    // Clipped visible hotspots using proportional Frame-1-accurate flex bands
    let track_h = tb.track_height;
    let band_top = 23.0_f32;
    let band_h = (track_h - band_top - 3.0).max(18.0);
    let compact_font = theme
        .font_tabular((theme.font_size_sm - 1.0).max(10.0))
        .lh(14.0);
    let mut hotspot_nodes: Vec<El> = Vec::new();
    for (idx, hs) in tb.hotspots.iter().enumerate() {
        let clip_start = hs.start_ms.max(win_start);
        let clip_end = hs.end_ms.min(win_end);
        if clip_end <= clip_start {
            continue;
        }
        let u0 = (((clip_start - win_start) as f64 / win_span as f64) as f32).clamp(0.0, 1.0);
        let u1 = (((clip_end - win_start) as f64 / win_span as f64) as f32).clamp(u0, 1.0);
        let du = (u1 - u0).max(0.002);
        let mut seg = el()
            .key(format!("{}/hotspot-{idx}", tb.key))
            .grow(du)
            .flex_basis(0.0)
            .min_w(2.0)
            .h(band_h)
            .radius(theme.border_radius_xs)
            .fill(hs.color.alpha(0.28))
            .border_sides([2.0, 0.0, 0.0, 0.0], hs.color)
            .border_layout()
            .clip_soft(0.0)
            .center_y()
            .inert()
            .frame_motion(Anim::INSTANT)
            .transition(Transition::none());
        if let Some(lbl) = &hs.label
            && du * eff_w >= 40.0
        {
            seg = seg.px(5.0).child(
                text(lbl)
                    .font(compact_font.clone())
                    .color(theme.color_text)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );
        }
        let band_row = row()
            .key(format!("{}/hotspot-row-{idx}-{}", tb.key, hs.id))
            .pin(Some(0.0), Some(band_top), Some(0.0), None)
            .h(band_h)
            .inert()
            .transition(Transition::none())
            .child(el().grow(u0).flex_basis(0.0).min_w(0.0).frame_motion(Anim::INSTANT))
            .child(tb.parts.apply_part(TimeBarPart::Hotspot, seg, theme))
            .child(el().grow((1.0 - u1).max(0.0)).flex_basis(0.0).min_w(0.0).frame_motion(Anim::INSTANT));
        hotspot_nodes.push(band_row);
    }
    if tb.hotspots.is_empty() {
        hotspot_nodes.push(
            el()
                .key(format!("{}/no-hotspots", tb.key))
                .pin(Some(8.0), Some(band_top + 2.0), None, None)
                .inert()
                .child(
                    text(&tl.no_hotspots)
                        .font(theme.font_sm())
                        .color(theme.color_text_quaternary),
                ),
        );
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
                .fill(if is_major { theme.color_text_quaternary } else { theme.color_border })
                .inert();
            let mut anchor = el()
                .key(format!("{}/tick-anchor-{cur_t}", tb.key))
                .w(0.0)
                .h(22.0)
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
                                .font(compact_font.clone())
                                .color(theme.color_text_tertiary),
                        ),
                );
            }
            tick_nodes.push(
                row()
                    .key(format!("{}/tick-row-{cur_t}", tb.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(22.0)
                    .inert()
                    .transition(Transition::none())
                    .child(el().grow(u).flex_basis(0.0).min_w(0.0).h_full().frame_motion(Anim::INSTANT))
                    .child(anchor)
                    .child(
                        el().grow((1.0 - u).max(0.0))
                            .flex_basis(0.0)
                            .min_w(0.0)
                            .h_full()
                            .frame_motion(Anim::INSTANT),
                    ),
            );
        }
        cur_t = cur_t.saturating_add(minor_step);
    }
    let ruler = el()
        .key(format!("{}/ruler", tb.key))
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(22.0)
        .fill(theme.color_bg_layout.alpha(0.65))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .inert()
        .children(tick_nodes);
    let ruler = tb.parts.apply_part(TimeBarPart::Ruler, ruler, theme);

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
            .child(el().grow(hu).flex_basis(0.0).min_w(0.0).h_full().frame_motion(Anim::INSTANT))
            .child(el().w(0.0).h_full().frame_motion(Anim::INSTANT).child(hover_part))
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
    let mut track = el()
        .key(format!("{}/track", tb.key))
        .role("slider")
        .label(tl.ruler_aria.clone())
        .pin(Some(0.0), Some(cap_pad), Some(0.0), Some(0.0))
        .w_full()
        .h(track_h)
        .radius(theme.border_radius_sm)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border)
        .clip_rounded(theme.border_radius_sm)
        .focusable(!tb.disabled)
        .keyboard_focus_only()
        .cursor(if tb.disabled { Cursor::NotAllowed } else { Cursor::Move })
        .child(ruler)
        .children(hotspot_nodes)
        .children(overlays);

    if !tb.disabled {
        let (st_l, sc_l, sk_l) = (store.clone(), scope.clone(), st_key.clone());
        track = track.on_layout_any(move |rect, tx| {
            if let Some(prev) = st_l.get::<TimeBarState>(&sc_l, &sk_l) {
                if rect[2].is_finite() && rect[2] > 10.0 && (!prev.measured || (prev.track_width - rect[2]).abs() > 0.5) {
                    st_l.set(&sc_l, &sk_l, TimeBarState { track_width: rect[2], measured: true, ..prev });
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });

        let (st_pm, sc_pm, sk_pm, hk_pm, ctrl_w_pm) = (store.clone(), scope.clone(), st_key.clone(), hv_key.clone(), tb.window_ms);
        track = track.on_pointer_move_local_handler(PointerHandler::from_erased(
            move |_, ev: PointerEvent, tx| {
                let Some(st) = st_pm.get::<TimeBarState>(&sc_pm, &sk_pm) else { tx.live_only(); return };
                if st.pan_anchor_window.is_some() || st.cursor_anchor_ms.is_some() { tx.live_only(); return; }
                let inside = ev.w > 0.0 && ev.h > 0.0 && ev.x >= 0.0 && ev.x <= ev.w && ev.y >= 0.0 && ev.y <= ev.h;
                if !inside {
                    if st_pm.get::<TimeBarHoverState>(&sc_pm, &hk_pm).is_some() {
                        st_pm.remove::<TimeBarHoverState>(&sc_pm, &hk_pm);
                    } else {
                        tx.live_only();
                    }
                    return;
                }
                let (w_start, w_span) = ctrl_w_pm.unwrap_or((st.window_start_ms, st.window_span_ms));
                let w = ev.w.max(st.track_width).max(1.0);
                let u = (ev.x / w).clamp(0.0, 1.0);
                let hover_ms = (w_start as f64 + f64::from(u) * (w_span as f64)).round() as i64;
                st_pm.set(&sc_pm, &hk_pm, TimeBarHoverState { active: true, hover_u: u, hover_ms });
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
        let hs_list = tb.hotspots.clone();
        let bnd_d = tb.bounds_ms;
        track = track.on_drag_handler(DragHandler::from_erased(move |mut sa, d: &mut Drag, tx| {
            let Some(cur) = st_d.get::<TimeBarState>(&sc_d, &sk_d) else { return };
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
                    let Some((orig_s, orig_sp)) = cur.pan_anchor_window else { return };
                    if cur.pan_moved || d.dx.abs() > 3.0 {
                        let w = f64::from(d.w.max(cur.track_width).max(1.0));
                        let delta_ms = -((f64::from(d.dx) / w) * (orig_sp as f64)).round() as i64;
                        let (next_s, next_sp) = clamp_window(orig_s.saturating_add(delta_ms), orig_sp, bnd_d);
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
                            st_d.set(&sc_d, &sk_d, TimeBarState { pan_moved: true, ..cur });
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
                            let (w_start, w_span) = ctrl_w_d.unwrap_or((cur.window_start_ms, cur.window_span_ms));
                            let w = f64::from(d.w.max(cur.track_width).max(1.0));
                            let u = (f64::from(d.x) / w).clamp(0.0, 1.0);
                            let click_ms = (w_start as f64 + u * (w_span as f64)).round() as i64;
                            if ctrl_sel_d.is_none()
                                && let Some(latest) = st_d.get::<TimeBarState>(&sc_d, &sk_d)
                            {
                                st_d.set(&sc_d, &sk_d, TimeBarState { selected_ms: click_ms, ..latest });
                            }
                            if let Some(cb) = &cb_time {
                                cb(sa.reborrow(), click_ms, tx);
                            }
                            if let Some(cb) = &cb_hs
                                && let Some(hit) = hs_list.iter().find(|hs| click_ms >= hs.start_ms && click_ms <= hs.end_ms)
                            {
                                cb(sa, hit.clone(), tx);
                            }
                        }
                    }
                }
            }
        }));

        let (st_k, sc_k, sk_k, cb_tk, ctrl_sel_k) = (
            store.clone(),
            scope.clone(),
            st_key.clone(),
            tb.on_time_change.clone(),
            tb.selected_ms,
        );
        track = track.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            let Some(cur) = st_k.get::<TimeBarState>(&sc_k, &sk_k) else { return false };
            let step = if ev.mods.shift { major_step } else { minor_step };
            let cur_sel = ctrl_sel_k.unwrap_or(cur.selected_ms);
            let next_sel = match &ev.key {
                Key::Left => cur_sel.saturating_sub(step),
                Key::Right => cur_sel.saturating_add(step),
                Key::Home => cur.window_start_ms,
                Key::End => cur.window_start_ms.saturating_add(cur.window_span_ms),
                _ => return false,
            };
            if ctrl_sel_k.is_none() {
                st_k.set(&sc_k, &sk_k, TimeBarState { selected_ms: next_sel, ..cur });
            }
            if let Some(cb) = &cb_tk {
                cb(sa, next_sel, tx);
            }
            true
        }));
    }

    let mut track_stack = el()
        .key(format!("{}/stack", tb.key))
        .w_full()
        .h(track_h + cap_pad)
        .child(tb.parts.apply_part(TimeBarPart::Track, track, theme));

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
                let (cur_start, cur_span) = ctrl_win.unwrap_or((prev.window_start_ms, prev.window_span_ms));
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
                    let next_hover_ms =
                        (new_start as f64 + f64::from(u as f32) * (final_span as f64)).round() as i64;
                    st_w.set(
                        &sc_w,
                        &hk_w,
                        TimeBarHoverState {
                            active: true,
                            hover_u: u as f32,
                            hover_ms: next_hover_ms,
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

        let cursor_ring = ConcentricRing::new(12.0, 2.5, theme.primary.base, theme.color_bg_container)
            .key(format!("{}/cursor-ring", tb.key))
            .group_outer_color(theme.primary.hover)
            .build()
            .pin(Some(1.0), Some(0.0), None, None);

        let mut cursor_thumb = el()
            .key(format!("{}/cursor-thumb", tb.key))
            .pin(Some(cu * eff_w - 7.0), Some(0.0), None, Some(0.0))
            .w(14.0)
            .hover_group_pointer()
            .frame_motion(Anim::INSTANT)
            .cursor(if tb.disabled { Cursor::NotAllowed } else { Cursor::ResizeEw })
            .child(cursor_line_el)
            .child(cursor_ring);

        if !tb.disabled {
            let (st_c, sc_c, sk_c, hk_c, ctrl_w_c, ctrl_sel_c, cb_tc) = (
                store,
                scope,
                st_key,
                hv_key,
                tb.window_ms,
                tb.selected_ms,
                tb.on_time_change,
            );
            cursor_thumb = cursor_thumb.on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx| {
                    let Some(cur) = st_c.get::<TimeBarState>(&sc_c, &sk_c) else { return };
                    let (w_start, w_span) = ctrl_w_c.unwrap_or((cur.window_start_ms, cur.window_span_ms));
                    match d.phase {
                        Phase::Down => {
                            let cur_s = ctrl_sel_c.unwrap_or(cur.selected_ms);
                            st_c.set(&sc_c, &sk_c, TimeBarState { cursor_anchor_ms: Some(cur_s), ..cur });
                            st_c.remove::<TimeBarHoverState>(&sc_c, &hk_c);
                            tx.instant();
                        }
                        Phase::Move => {
                            let Some(anchor) = cur.cursor_anchor_ms else { return };
                            let delta_ms = ((f64::from(d.dx) / f64::from(cur.track_width.max(1.0))) * (w_span as f64)).round() as i64;
                            let next = anchor.saturating_add(delta_ms).clamp(w_start, w_start.saturating_add(w_span));
                            if ctrl_sel_c.is_none() {
                                st_c.set(&sc_c, &sk_c, TimeBarState { selected_ms: next, ..cur });
                            }
                            tx.instant();
                            if let Some(cb) = &cb_tc { cb(sa, next, tx); }
                        }
                        Phase::Up => {
                            let anchor = cur.cursor_anchor_ms;
                            st_c.remove::<TimeBarHoverState>(&sc_c, &hk_c);
                            if d.cancelled() {
                                if let Some(orig) = anchor {
                                    let next = if ctrl_sel_c.is_none() {
                                        TimeBarState { selected_ms: orig, cursor_anchor_ms: None, ..cur }
                                    } else {
                                        TimeBarState { cursor_anchor_ms: None, ..cur }
                                    };
                                    st_c.set(&sc_c, &sk_c, next);
                                    tx.instant();
                                    if let Some(cb) = &cb_tc { cb(sa, orig, tx); }
                                }
                            } else {
                                st_c.set(&sc_c, &sk_c, TimeBarState { cursor_anchor_ms: None, ..cur });
                                tx.instant();
                            }
                        }
                    }
                },
            ));
        }

        track_stack = track_stack.child(cursor_thumb);
    }

    children.push(track_stack);
    let mut root = col().key(tb.key.clone()).gap(theme.padding_xxs).children(children);
    root = if let Some(w) = tb.width { root.w(w) } else { root.w_full() };
    let root = tb.parts.apply_part(TimeBarPart::Root, root, theme);
    tb.parts.apply_root(root, theme)
}
