//! Elevated `PopupFrame` + `PopupDismiss` + `MenuRow` selector menus (Speed, Subtitles,
//! Audio Tracks, Chapters, and Aspect Fit) for [`VideoPlayer`](super::VideoPlayer).

use rune::{El, Player, SurfaceFit, TextStyle, TxHandler, el, text};

use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{
    MenuRow, MenuRowPalette, PopupDismiss, PopupFrame, PopupWidthMode,
};

use super::VideoPlayerPart;
use super::controls::ControlsContext;
use super::state::{
    VideoPlayerStoreState, VideoPopupKind, find_active_chapter, format_rate_label,
    format_video_time, state_store_key,
};

/// Returns whether the trigger button for `kind` is currently mounted and interactive.
pub(crate) fn is_popup_eligible(
    kind: VideoPopupKind,
    disabled: bool,
    has_player: bool,
    compact: bool,
    has_subtitles: bool,
    has_chapters: bool,
    audio_track_count: usize,
    show_fit_toggle: bool,
) -> bool {
    if disabled {
        return false;
    }
    let can_control = has_player;
    match kind {
        VideoPopupKind::None => false,
        VideoPopupKind::Speed => can_control,
        VideoPopupKind::Subtitles => can_control && has_subtitles,
        VideoPopupKind::Chapters => can_control && has_chapters && !compact,
        VideoPopupKind::AudioTracks => can_control && audio_track_count > 1 && !compact,
        VideoPopupKind::Fit => show_fit_toggle && !compact,
    }
}

/// Pushes the active selector menu (`PopupFrame` + `PopupDismiss` + `MenuRow`) into `cx.push_popup`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_active_popup(
    c: &ControlsContext<'_>,
    speed_key: &str,
    sub_key: &str,
    audio_key: &str,
    ch_key: &str,
    fit_key: &str,
    audio_tracks: &[rune::AudioTrackInfo],
) {
    let kind = c.store_state.active_popup;
    if !is_popup_eligible(
        kind,
        c.disabled,
        c.player.is_some(),
        c.compact,
        !c.store_state.bound_subtitles.is_empty(),
        !c.chapters.is_empty(),
        audio_tracks.len(),
        c.show_fit_toggle,
    ) {
        return;
    }

    let store = c.cx.store().clone();
    let scope = c.scope.to_owned();
    let skey = state_store_key(c.key);
    let close_handler = {
        let (st, sc, sk) = (store.clone(), scope.clone(), skey.clone());
        TxHandler::any(move |_| {
            st.update_in_place::<VideoPlayerStoreState>(
                &sc,
                &sk,
                VideoPlayerStoreState::default,
                |s| s.active_popup = VideoPopupKind::None,
            );
        })
    };

    let (anchor_key, popup_label, rows): (&str, String, Vec<El>) = match kind {
        VideoPopupKind::None => return,
        VideoPopupKind::Speed => {
            let cur_rate = c.player.map_or(1.0, Player::rate);
            let mut items = Vec::with_capacity(c.rates.len());
            for (idx, &r) in c.rates.iter().enumerate() {
                let selected = (cur_rate - r).abs() < 0.01;
                let pal = MenuRowPalette::dropdown(c.theme, selected, false, false);
                let label = if (r - 1.0).abs() < 0.01 {
                    format!("{} ({})", format_rate_label(r), c.loc.speed_normal)
                } else {
                    format_rate_label(r)
                };
                let (p_opt, st, sc, sk, cb) = (
                    c.player.cloned(),
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    c.callbacks.on_rate_change.clone(),
                );
                let item_el = MenuRow::new(format!("{}/speed-opt-{idx}", c.key), pal)
                    .role("menuitemradio")
                    .label(label.clone())
                    .checked(selected)
                    .px(10.0)
                    .py(5.0)
                    .justify_between(true)
                    .child(
                        text(label)
                            .font(
                                TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0),
                            )
                            .color(pal.resolved_fg(selected)),
                    )
                    .child(check_slot(selected, c))
                    .build(c.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        if let Some(ref p) = p_opt {
                            p.set_rate(r);
                        }
                        st.update_in_place::<VideoPlayerStoreState>(
                            &sc,
                            &sk,
                            VideoPlayerStoreState::default,
                            |s| s.active_popup = VideoPopupKind::None,
                        );
                        if let Some(f) = &cb {
                            f(sa, r, tx);
                        }
                    }));
                items.push(item_el);
            }
            (speed_key, c.loc.speed.clone(), items)
        }
        VideoPopupKind::Subtitles => {
            let mut items = Vec::with_capacity(c.store_state.bound_subtitles.len() + 1);
            let off_selected = c.store_state.active_subtitle_id.is_none();
            let off_pal = MenuRowPalette::dropdown(c.theme, off_selected, false, false);
            let (p_off, st_off, sc_off, sk_off, cb_off) = (
                c.player.cloned(),
                store.clone(),
                scope.clone(),
                skey.clone(),
                c.callbacks.on_subtitle_change.clone(),
            );
            items.push(
                MenuRow::new(format!("{}/sub-opt-off", c.key), off_pal)
                    .role("menuitemradio")
                    .label(c.loc.subtitles_off.clone())
                    .checked(off_selected)
                    .px(10.0)
                    .py(5.0)
                    .justify_between(true)
                    .child(
                        text(c.loc.subtitles_off.clone())
                            .font(
                                TextStyle::new(12.5, if off_selected { 600.0 } else { 400.0 })
                                    .lh(18.0),
                            )
                            .color(off_pal.resolved_fg(off_selected)),
                    )
                    .child(check_slot(off_selected, c))
                    .build(c.theme)
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        if let Some(ref p) = p_off {
                            p.select_text_track(None);
                        }
                        st_off.update_in_place::<VideoPlayerStoreState>(
                            &sc_off,
                            &sk_off,
                            VideoPlayerStoreState::default,
                            |s| {
                                s.active_subtitle_id = None;
                                s.active_popup = VideoPopupKind::None;
                            },
                        );
                        if let Some(f) = &cb_off {
                            f(sa, None, tx);
                        }
                    })),
            );
            for (idx, b) in c.store_state.bound_subtitles.iter().enumerate() {
                let selected =
                    c.store_state.active_subtitle_id.as_deref() == Some(b.user_id.as_str());
                let pal = MenuRowPalette::dropdown(c.theme, selected, false, false);
                let uid = b.user_id.clone();
                let rid = b.rune_track_id;
                let (p_s, st_s, sc_s, sk_s, cb_s) = (
                    c.player.cloned(),
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    c.callbacks.on_subtitle_change.clone(),
                );
                items.push(
                    MenuRow::new(format!("{}/sub-opt-{idx}", c.key), pal)
                        .role("menuitemradio")
                        .label(b.label.clone())
                        .checked(selected)
                        .px(10.0)
                        .py(5.0)
                        .justify_between(true)
                        .child(
                            text(b.label.clone())
                                .font(
                                    TextStyle::new(12.5, if selected { 600.0 } else { 400.0 })
                                        .lh(18.0),
                                )
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(check_slot(selected, c))
                        .build(c.theme)
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            if let Some(ref p) = p_s {
                                p.select_text_track(Some(rid));
                            }
                            st_s.update_in_place::<VideoPlayerStoreState>(
                                &sc_s,
                                &sk_s,
                                VideoPlayerStoreState::default,
                                |s| {
                                    s.active_subtitle_id = Some(uid.clone());
                                    s.active_popup = VideoPopupKind::None;
                                },
                            );
                            if let Some(f) = &cb_s {
                                f(sa, Some(uid.clone()), tx);
                            }
                        })),
                );
            }
            (sub_key, c.loc.subtitles.clone(), items)
        }
        VideoPopupKind::AudioTracks => {
            let active_id = c.player.and_then(Player::active_audio_track);
            let mut items = Vec::with_capacity(audio_tracks.len());
            for (idx, tr) in audio_tracks.iter().enumerate() {
                let selected = active_id == Some(tr.id);
                let pal = MenuRowPalette::dropdown(c.theme, selected, false, false);
                let label = tr
                    .label
                    .clone()
                    .or_else(|| tr.language.clone())
                    .unwrap_or_else(|| format!("{} #{}", c.loc.audio_track_default, idx + 1));
                let tid = tr.id;
                let (p_a, st_a, sc_a, sk_a, cb_a) = (
                    c.player.cloned(),
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    c.callbacks.on_audio_track_change.clone(),
                );
                items.push(
                    MenuRow::new(format!("{}/audio-opt-{idx}", c.key), pal)
                        .role("menuitemradio")
                        .label(label.clone())
                        .checked(selected)
                        .px(10.0)
                        .py(5.0)
                        .justify_between(true)
                        .child(
                            text(label)
                                .font(
                                    TextStyle::new(12.5, if selected { 600.0 } else { 400.0 })
                                        .lh(18.0),
                                )
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(check_slot(selected, c))
                        .build(c.theme)
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            if let Some(ref p) = p_a {
                                let _ = p.select_audio_track(tid);
                            }
                            st_a.update_in_place::<VideoPlayerStoreState>(
                                &sc_a,
                                &sk_a,
                                VideoPlayerStoreState::default,
                                |s| s.active_popup = VideoPopupKind::None,
                            );
                            if let Some(f) = &cb_a {
                                f(sa, tid, tx);
                            }
                        })),
                );
            }
            (audio_key, c.loc.audio_tracks.clone(), items)
        }
        VideoPopupKind::Chapters => {
            let cur_t = c.player.map_or(0.0, Player::time);
            let active_ch = find_active_chapter(c.chapters, cur_t).map(|ch| ch.start_secs);
            let mut items = Vec::with_capacity(c.chapters.len());
            for (idx, ch) in c.chapters.iter().enumerate() {
                let selected = active_ch.is_some_and(|s| (s - ch.start_secs).abs() < 1e-3);
                let pal = MenuRowPalette::dropdown(c.theme, selected, false, false);
                let time_str = format_video_time(ch.start_secs);
                let ch_clone = ch.clone();
                let (p_c, st_c, sc_c, sk_c, cb_ch, cb_seek) = (
                    c.player.cloned(),
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    c.callbacks.on_chapter_select.clone(),
                    c.callbacks.on_seek.clone(),
                );
                items.push(
                    MenuRow::new(format!("{}/chapter-opt-{idx}", c.key), pal)
                        .role("menuitem")
                        .label(format!("{} {}", time_str, ch.title))
                        .px(10.0)
                        .py(5.0)
                        .justify_between(true)
                        .child(
                            text(ch.title.clone())
                                .font(
                                    TextStyle::new(12.5, if selected { 600.0 } else { 400.0 })
                                        .lh(18.0),
                                )
                                .color(pal.resolved_fg(selected))
                                .truncate()
                                .max_w(168.0),
                        )
                        .child(
                            text(time_str)
                                .font(c.theme.font_tabular(11.5))
                                .color(c.theme.color_text_secondary)
                                .shrink_by(0.0),
                        )
                        .build(c.theme)
                        .on_press(TxHandler::from_erased(move |mut sa, tx| {
                            if let Some(ref p) = p_c {
                                p.seek(ch_clone.start_secs);
                            }
                            st_c.update_in_place::<VideoPlayerStoreState>(
                                &sc_c,
                                &sk_c,
                                VideoPlayerStoreState::default,
                                |s| s.active_popup = VideoPopupKind::None,
                            );
                            if let Some(f) = &cb_seek {
                                f(sa.reborrow(), ch_clone.start_secs, tx);
                            }
                            if let Some(f) = &cb_ch {
                                f(sa, ch_clone.clone(), tx);
                            }
                        })),
                );
            }
            (ch_key, c.loc.chapters.clone(), items)
        }
        VideoPopupKind::Fit => {
            let options = [
                (SurfaceFit::Fit, c.loc.fit_contain.clone(), "fit"),
                (SurfaceFit::Fill, c.loc.fit_cover.clone(), "fill"),
                (SurfaceFit::Stretch, c.loc.fit_stretch.clone(), "stretch"),
            ];
            let mut items = Vec::with_capacity(options.len());
            for (fit_val, lbl, id) in options {
                let selected = c.store_state.fit == fit_val;
                let pal = MenuRowPalette::dropdown(c.theme, selected, false, false);
                let (st_f, sc_f, sk_f, cb_f) = (
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    c.callbacks.on_fit_change.clone(),
                );
                items.push(
                    MenuRow::new(format!("{}/fit-opt-{id}", c.key), pal)
                        .role("menuitemradio")
                        .label(lbl.clone())
                        .checked(selected)
                        .px(10.0)
                        .py(5.0)
                        .justify_between(true)
                        .child(
                            text(lbl)
                                .font(
                                    TextStyle::new(12.5, if selected { 600.0 } else { 400.0 })
                                        .lh(18.0),
                                )
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(check_slot(selected, c))
                        .build(c.theme)
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            st_f.update_in_place::<VideoPlayerStoreState>(
                                &sc_f,
                                &sk_f,
                                VideoPlayerStoreState::default,
                                |s| {
                                    s.fit = fit_val;
                                    s.active_popup = VideoPopupKind::None;
                                },
                            );
                            if let Some(f) = &cb_f {
                                f(sa, fit_val, tx);
                            }
                        })),
                );
            }
            (fit_key, c.loc.fit_mode.clone(), items)
        }
    };

    if rows.is_empty() {
        return;
    }

    let popup_key = format!("{}/popup", c.key);
    PopupDismiss::new(format!("{}/popup-dismiss", c.key), close_handler.clone())
        .protect_popup(popup_key.clone())
        .protect_trigger(anchor_key.to_owned())
        .push(c.cx);

    let web_cpu_dock = super::local_media::is_web_software_cpu_video(
        cfg!(target_arch = "wasm32"),
        c.cx.renderer_kind(),
        c.cx.render_tier(),
    );
    let (popup_placement, popup_gap) =
        super::local_media::resolve_selector_popup_placement(web_cpu_dock, c.is_live);
    let popup = PopupFrame::new(popup_key, anchor_key)
        .placement(popup_placement)
        .gap(popup_gap)
        .width_mode(PopupWidthMode::FitContent)
        .min_width(132.0)
        .max_height(240.0)
        .role("menu")
        .label(popup_label)
        .focus_return(anchor_key)
        .swallow_press(true)
        .on_close(close_handler)
        .children(rows)
        .build(c.cx);

    let popup = c.parts.apply_part(VideoPlayerPart::PopupMenu, popup, c.theme);
    c.cx.push_popup(popup);
}

fn check_slot(selected: bool, c: &ControlsContext<'_>) -> El {
    if selected {
        AntIcon::new(&core_icons::CHECK)
            .size(12.0)
            .color(c.theme.primary.base)
            .build(c.cx)
    } else {
        el().w(12.0).h(12.0)
    }
}
