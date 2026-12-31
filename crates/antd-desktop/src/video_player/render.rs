//! Stage layout, native `El::video` surface, top HUD bar, subtitle overlay, loading/error/empty
//! states, and root assembly for [`VideoPlayer`].

use std::f32::consts::PI;
use std::rc::Rc;

use rune::{
    Align, Anim, Color, Cursor, DecodePath, El, LiveRegion, Player, PlayerState, Spring, TextStyle,
    TxHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{CircularArc, ConcentricRing};
use antd_tokens::theme::AntTheme;

use crate::locale::{DesktopLocale, VideoPlayerLocale};

use super::controls::{
    ControlCallbacks, ControlsContext, ControlsPalette, build_control_bar,
    build_player_key_handler, trigger_open_video_file,
};
use super::filmstrip::build_filmstrip;
use super::local_media::{is_web_software_cpu_video, should_defer_web_video_mount};
use super::popups::is_popup_eligible;
use super::state::{
    VideoChapter, VideoPlayerStoreState, VideoPopupKind, find_active_chapter, merge_chapters,
    resolve_stage_height, state_store_key, sync_player_state,
};
use super::{VideoControlsLayout, VideoPlayer, VideoPlayerPart, is_loading_state};

#[inline]
fn stage_bg() -> Color {
    Color::srgb(0x0B0F17)
}

/// Builds the complete [`VideoPlayer`] element tree under `cx`.
pub(crate) fn build_video_player(vp: VideoPlayer, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let desktop_loc = cx.locale_ext::<DesktopLocale>();
    let loc = &desktop_loc.video_player;
    let store = cx.store();
    let scope = cx.scope();

    let mut store_state = sync_player_state(
        store,
        scope,
        &vp.key,
        &vp.backing,
        vp.autoplay,
        vp.muted,
        vp.default_muted,
        vp.volume,
        vp.default_volume,
        vp.looping,
        vp.default_looping,
        vp.playback_rate,
        vp.default_playback_rate,
        vp.fit,
        vp.default_fit,
        vp.fullscreen,
        vp.default_fullscreen,
        &vp.subtitle_tracks,
        vp.show_filmstrip,
        vp.filmstrip_count,
        cx.renderer_kind(),
        cx.render_tier(),
        loc,
        cx.locale().lang_tag(),
    );

    let effective_width = vp.width.unwrap_or(store_state.stage_width).max(240.0);
    let compact = effective_width < 460.0;
    let embedded_chapters = store_state
        .player
        .as_ref()
        .map_or_else(Vec::new, Player::chapters);
    let chapters = merge_chapters(&embedded_chapters, &vp.chapters);
    let audio_track_count = store_state
        .player
        .as_ref()
        .map_or(0, |p| p.audio_tracks().len());

    // Clear stale popups (or hover/scrub states when disabled) when the player becomes disabled
    // or resizes into compact mode where the popup's trigger button is unmounted.
    let popup_invalid = store_state.active_popup != VideoPopupKind::None
        && !is_popup_eligible(
            store_state.active_popup,
            vp.disabled,
            store_state.player.is_some(),
            compact,
            !store_state.bound_subtitles.is_empty(),
            !chapters.is_empty(),
            audio_track_count,
            vp.show_fit_toggle,
        );
    let disabled_hover_dirty =
        vp.disabled && (store_state.hover_time.is_some() || store_state.scrub_target.is_some());
    if popup_invalid || disabled_hover_dirty {
        let skey = state_store_key(&vp.key);
        store.update_in_place_silent::<VideoPlayerStoreState>(
            scope,
            &skey,
            VideoPlayerStoreState::default,
            |st| {
                if popup_invalid {
                    st.active_popup = VideoPopupKind::None;
                }
                if vp.disabled {
                    st.hover_time = None;
                    st.scrub_target = None;
                }
            },
        );
        if popup_invalid {
            store_state.active_popup = VideoPopupKind::None;
        }
        if vp.disabled {
            store_state.hover_time = None;
            store_state.scrub_target = None;
        }
    }

    let defer_web_video = should_defer_web_video_mount(
        cfg!(target_arch = "wasm32"),
        cx.renderer_kind(),
        cx.render_tier(),
    );
    let player = store_state.player.as_ref();
    let player_state = player.map(Player::state);
    let is_playing = player.is_some_and(Player::is_playing);
    let is_ended = matches!(player_state, Some(PlayerState::Ended));
    let failed_msg = match &player_state {
        Some(PlayerState::Failed(msg)) => Some(
            store_state
                .failed_diagnostic
                .as_ref()
                .map_or_else(|| msg.clone(), |(_, diag)| diag.clone()),
        ),
        _ => None,
    };
    let is_loading = player_state.as_ref().is_some_and(is_loading_state)
        || (player.is_some() && defer_web_video && failed_msg.is_none());
    let is_buffering = player.is_some_and(Player::is_buffering);
    let is_live = player.is_some_and(|p| {
        p.duration().is_none() && matches!(p.state(), PlayerState::Playing | PlayerState::Ready)
    });
    let cur_time = store_state
        .scrub_target
        .unwrap_or_else(|| player.map_or(0.0, Player::time));
    let active_chapter = find_active_chapter(&chapters, cur_time);

    let stage_h = resolve_stage_height(
        vp.height,
        vp.aspect_ratio,
        player.and_then(Player::natural_size),
        effective_width,
        store_state.fullscreen,
    );
    let radius = vp.radius.unwrap_or(theme.border_radius_lg);
    let web_cpu_dock = is_web_software_cpu_video(
        cfg!(target_arch = "wasm32"),
        cx.renderer_kind(),
        cx.render_tier(),
    );
    let effective_layout = if web_cpu_dock {
        VideoControlsLayout::Docked
    } else {
        vp.controls_layout
    };
    let pal = ControlsPalette::resolve(effective_layout, theme);

    let callbacks = ControlCallbacks {
        on_play_toggle: vp.on_play_toggle.clone(),
        on_seek: vp.on_seek.clone(),
        on_volume_change: vp.on_volume_change.clone(),
        on_mute_change: vp.on_mute_change.clone(),
        on_rate_change: vp.on_rate_change.clone(),
        on_loop_change: vp.on_loop_change.clone(),
        on_fit_change: vp.on_fit_change.clone(),
        on_fullscreen_change: vp.on_fullscreen_change.clone(),
        on_subtitle_change: vp.on_subtitle_change.clone(),
        on_audio_track_change: vp.on_audio_track_change.clone(),
        on_chapter_select: vp.on_chapter_select.clone(),
        on_source_open: vp.on_source_open.clone(),
    };

    let ctrl_ctx = ControlsContext {
        key: &vp.key,
        scope,
        cx,
        theme,
        loc,
        pal,
        player,
        store_state: &store_state,
        chapters: &chapters,
        rates: &vp.rates,
        compact,
        disabled: vp.disabled,
        is_live,
        show_frame_controls: vp.show_frame_controls,
        show_file_open: vp.show_file_open,
        show_pip: vp.show_pip,
        show_fit_toggle: vp.show_fit_toggle,
        show_fullscreen: vp.show_fullscreen,
        callbacks: &callbacks,
        parts: &vp.parts,
    };

    let effective_title = store_state
        .local_override_title
        .clone()
        .or_else(|| vp.title.clone());

    let mut top_bar = if vp.show_top_bar {
        build_top_bar(
            &vp,
            effective_title.as_deref(),
            active_chapter,
            player,
            is_live,
            is_playing,
            is_loading,
            is_buffering,
            is_ended,
            failed_msg.is_some(),
            compact,
            pal,
            loc,
            theme,
        )
    } else {
        None
    };

    let mut control_bar = vp.show_controls.then(|| build_control_bar(&ctrl_ctx));
    let filmstrip = vp.show_filmstrip.then(|| build_filmstrip(&ctrl_ctx)).flatten();

    // ── Build Stage Layers (fixed topology) ──────────────────────────────────
    let mut stage = el()
        .key(format!("{}/stage", vp.key))
        .w_full()
        .h(stage_h)
        .fill(stage_bg())
        .clip_soft(0.0)
        .motion(Spring::NONE);

    // Track stage width silently for responsive aspect-ratio sizing.
    {
        let st_l = store.clone();
        let sc_l = scope.to_owned();
        let sk_l = state_store_key(&vp.key);
        stage = stage.on_layout_any(move |rect, tx| {
            let w = rect[2];
            if w.is_finite() && w >= 200.0 {
                let mut changed = false;
                st_l.update_in_place_silent::<VideoPlayerStoreState>(
                    &sc_l,
                    &sk_l,
                    VideoPlayerStoreState::default,
                    |s| {
                        if (s.stage_width - w).abs() > 2.0 {
                            s.stage_width = w;
                            changed = true;
                        }
                    },
                );
                if !changed {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        });
    }

    // Layer 1: Native GPU Video surface (zero-copy `El::video`) + optional poster fallback
    if let Some(p) = player {
        if !defer_web_video {
            let video_el = el()
                .key(format!("{}/video", vp.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .video(p, store_state.fit)
                .a11y_hidden()
                .inert();
            let video_el = vp.parts.apply_part(VideoPlayerPart::Video, video_el, theme);
            stage = stage.child(video_el);
        }

        // Show poster until first frame is presented (or while ended if poster is supplied and paused)
        if let Some(ref poster_px) = vp.poster
            && (defer_web_video || (p.presented_time().is_none() && !is_playing))
        {
            stage = stage.child(
                el().key(format!("{}/poster", vp.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .pixels_fit(poster_px, store_state.fit)
                    .a11y_hidden()
                    .inert(),
            );
        }
    } else if let Some(ref poster_px) = vp.poster {
        stage = stage.child(
            el().key(format!("{}/poster", vp.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(poster_px, store_state.fit)
                .a11y_hidden()
                .inert(),
        );
    }

    // Layer 2: Stage click-to-toggle play/pause surface
    if let Some(p) = player
        && failed_msg.is_none()
    {
        let stage_toggle_label = if is_playing {
            loc.pause.clone()
        } else if is_ended {
            loc.replay.clone()
        } else {
            loc.play.clone()
        };
        let mut hit = el()
            .key(format!("{}/stage-hit", vp.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .role("button")
            .label(stage_toggle_label)
            .focusable(false)
            .keyboard_focus_only()
            .motion(Spring::NONE);
        if !vp.disabled {
            let p_c = p.clone();
            let cb_play = vp.on_play_toggle.clone();
            hit = hit
                .cursor(Cursor::Pointer)
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let next_playing = if p_c.is_playing() {
                        p_c.pause();
                        false
                    } else {
                        if matches!(p_c.state(), PlayerState::Ended) {
                            p_c.seek(0.0);
                        }
                        p_c.play();
                        true
                    };
                    if let Some(f) = &cb_play {
                        f(sa, next_playing, tx);
                    }
                }));
        }
        stage = stage.child(hit);
    }

    // Layer 3: Active subtitle/caption cue pill (overlaid on GPU/native, docked on Web SoftwareCpu)
    let mut docked_subtitle: Option<El> = None;
    let active_cue = player
        .and_then(Player::active_text_cue)
        .filter(|s| !s.trim().is_empty());
    let captions_enabled = store_state.active_subtitle_id.is_some()
        || player.is_some_and(|p| p.active_text_track().is_some());
    if web_cpu_dock && (captions_enabled || active_cue.is_some()) {
        let narrow = effective_width < 560.0;
        let mut sub_strip = row()
            .key(format!("{}/subtitle-overlay", vp.key))
            .w_full()
            .min_h(38.0)
            .px(12.0)
            .py(6.0)
            .fill(stage_bg())
            .center()
            .live_region(LiveRegion::Polite)
            .inert();
        if let Some(cue_text) = active_cue {
            let sub_pill = el()
                .key(format!("{}/subtitle-pill", vp.key))
                .px(if narrow { 9.0 } else { 12.0 })
                .py(if narrow { 3.0 } else { 4.0 })
                .radius(6.0)
                .fill(stage_bg().alpha(0.88))
                .border(1.0, Color::WHITE.alpha(0.16))
                .max_w((effective_width - 32.0).max(160.0))
                .child(
                    text(cue_text)
                        .font(TextStyle::new(if narrow { 12.0 } else { 13.0 }, 500.0).lh(if narrow { 16.0 } else { 18.0 }))
                        .color(Color::WHITE)
                        .align(Align::Center)
                        .wrap(),
                );
            sub_strip = sub_strip.child(sub_pill);
        }
        docked_subtitle = Some(vp.parts.apply_part(
            VideoPlayerPart::SubtitleOverlay,
            sub_strip,
            theme,
        ));
    } else if let Some(cue_text) = active_cue {
        let narrow = effective_width < 560.0;
        let preview_floating = !vp.disabled
            && !is_live
            && store_state.hover_time.is_some()
            && store_state.active_popup == VideoPopupKind::None;
        let bottom_offset = match (effective_layout, vp.show_controls) {
            (VideoControlsLayout::Overlay, true) => {
                if preview_floating && !narrow && store_state.filmstrip.is_none() {
                    122.0
                } else {
                    68.0
                }
            }
            _ => 12.0,
        };
        let sub_pill = el()
            .key(format!("{}/subtitle-pill", vp.key))
            .px(if narrow { 9.0 } else { 12.0 })
            .py(if narrow { 3.0 } else { 4.0 })
            .radius(6.0)
            .fill(stage_bg().alpha(0.88))
            .border(1.0, Color::WHITE.alpha(0.16))
            .max_w((effective_width - 32.0).max(160.0))
            .child(
                text(cue_text)
                    .font(TextStyle::new(if narrow { 12.0 } else { 13.0 }, 500.0).lh(if narrow { 16.0 } else { 18.0 }))
                    .color(Color::WHITE)
                    .align(Align::Center)
                    .wrap(),
            );
        let sub_box = row()
            .key(format!("{}/subtitle-overlay", vp.key))
            .pin(Some(12.0), None, Some(12.0), Some(bottom_offset))
            .justify_center()
            .live_region(LiveRegion::Polite)
            .inert()
            .child(sub_pill);
        stage = stage.child(vp.parts.apply_part(VideoPlayerPart::SubtitleOverlay, sub_box, theme));
    }

    // Layer 4: Centered Play/Replay button (shown when paused/ended and not loading/failed;
    // omitted on Web SoftwareCpu where Canvas2D video draws above stage children)
    if vp.show_center_play
        && !web_cpu_dock
        && let Some(p) = player
        && !is_playing
        && !is_loading
        && !is_buffering
        && failed_msg.is_none()
    {
        let center_icon = if is_ended {
            &core_icons::RELOAD
        } else {
            &core_icons::CARET_RIGHT
        };
        let center_label = if is_ended {
            loc.replay.clone()
        } else {
            loc.play.clone()
        };
        let icon_el = AntIcon::new(center_icon)
            .size(if is_ended { 24.0 } else { 26.0 })
            .color(Color::WHITE)
            .build(cx);
        let icon_wrap = if is_ended {
            icon_el
        } else {
            el().pl(3.0).child(icon_el)
        };
        let ring = ConcentricRing::new(56.0, 2.0, Color::WHITE.alpha(0.42), Color::srgb(0x111827))
            .key(format!("{}/center-play-ring", vp.key))
            .child(icon_wrap)
            .build();
        let mut center_btn = el()
            .key(format!("{}/center-play", vp.key))
            .role("button")
            .label(center_label)
            .w(56.0)
            .h(56.0)
            .radius(28.0)
            .center()
            .focusable(!vp.disabled)
            .keyboard_focus_only()
            .press_on_return()
            .motion(Spring::NONE)
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .child(ring);
        if !vp.disabled {
            let p_c = p.clone();
            let cb_play = vp.on_play_toggle.clone();
            center_btn = center_btn
                .cursor(Cursor::Pointer)
                .hover_scale(1.06)
                .press_scale(0.96)
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    if matches!(p_c.state(), PlayerState::Ended) {
                        p_c.seek(0.0);
                    }
                    p_c.play();
                    if let Some(f) = &cb_play {
                        f(sa, true, tx);
                    }
                }));
        } else {
            center_btn = center_btn.disabled(true);
        }
        let center_btn = vp.parts.apply_part(VideoPlayerPart::CenterPlayButton, center_btn, theme);
        stage = stage.child(
            el().key(format!("{}/center-play-wrap", vp.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(center_btn),
        );
    }

    // Layer 5: Overlay-mode Top HUD Bar & Overlay-mode Bottom Control Bar
    let (overlay_top_inset, overlay_bottom_inset) =
        if effective_layout == VideoControlsLayout::Overlay {
            let top_in = if top_bar.is_some() { 36.0 } else { 0.0 };
            let bot_in = if control_bar.is_some() { 54.0 } else { 0.0 };
            if let Some(tb) = top_bar.take() {
                let pinned_top = el()
                    .key(format!("{}/top-bar-pin", vp.key))
                    .pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .child(tb);
                stage = stage.child(pinned_top);
            }
            if let Some(cb) = control_bar.take() {
                let pinned_bot = el()
                    .key(format!("{}/control-bar-pin", vp.key))
                    .pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .child(cb);
                stage = stage.child(pinned_bot);
            }
            (top_in, bot_in)
        } else {
            (0.0, 0.0)
        };

    // Layer 6: Status Overlays (Empty / Loading / Buffering / Failed)
    // Centered inside the clear area between overlay HUD bars and placed above them so CTA
    // buttons (`empty-open-btn`, `retry-btn`, `error-open-btn`) are never occluded or click-
    // swallowed on compact overlay stages.
    let compact_status = (stage_h - overlay_top_inset - overlay_bottom_inset) < 190.0;
    if let Some(status_el) = build_status_overlay(
        &vp,
        player.is_some(),
        is_loading,
        is_buffering,
        failed_msg.as_deref(),
        overlay_top_inset,
        overlay_bottom_inset,
        compact_status,
        loc,
        cx,
        theme,
    ) {
        stage = stage.child(vp.parts.apply_part(VideoPlayerPart::StatusOverlay, status_el, theme));
    }

    let stage = vp.parts.apply_part(VideoPlayerPart::Stage, stage, theme);

    // ── Assemble Outer Root Container ────────────────────────────────────────
    let mut root = col()
        .key(vp.key.clone())
        .role("region")
        .label(
            effective_title
                .unwrap_or_else(|| loc.player_aria.clone()),
        )
        .min_w(0.0)
        .radius(radius)
        .fill(if effective_layout == VideoControlsLayout::Docked {
            theme.color_bg_container
        } else {
            stage_bg()
        })
        .clip_soft(0.0)
        .focusable(!vp.disabled)
        .keyboard_focus_only()
        .motion(Spring::NONE);

    if let Some(w) = vp.width {
        root = root.w(w);
    } else {
        root = root.w_full();
    }
    if vp.bordered {
        root = root.border(1.0, theme.color_border_secondary).border_layout();
    }
    if !vp.disabled {
        root = root.on_key_handler(build_player_key_handler(
            store.clone(),
            scope.to_owned(),
            vp.key.clone(),
            callbacks,
        ));
    }

    if effective_layout == VideoControlsLayout::Docked
        && let Some(tb) = top_bar
    {
        root = root.child(tb);
    }

    root = root.child(stage);

    if let Some(sub_strip) = docked_subtitle {
        root = root.child(sub_strip);
    }

    if effective_layout == VideoControlsLayout::Docked
        && let Some(cb) = control_bar
    {
        root = root.child(cb);
    }

    if let Some(strip) = filmstrip {
        root = root.child(strip);
    }

    let root = vp.parts.apply_part(VideoPlayerPart::Root, root, theme);
    vp.parts.apply_root(root, theme)
}

#[allow(clippy::too_many_arguments)]
fn build_top_bar(
    vp: &VideoPlayer,
    title: Option<&str>,
    active_chapter: Option<&VideoChapter>,
    player: Option<&Player>,
    is_live: bool,
    is_playing: bool,
    is_loading: bool,
    is_buffering: bool,
    is_ended: bool,
    is_failed: bool,
    compact: bool,
    pal: ControlsPalette,
    loc: &VideoPlayerLocale,
    theme: &AntTheme,
) -> Option<El> {
    let has_title = title.is_some() || vp.subtitle.is_some();
    let has_chapter = active_chapter.is_some();
    let has_stats = vp.show_stats_badge && player.is_some();
    if !has_title && !has_chapter && !has_stats {
        return None;
    }

    let mut left = row()
        .key(format!("{}/top-left", vp.key))
        .center_y()
        .gap(8.0)
        .min_w(0.0)
        .grow(1.0);

    if let Some(t) = title {
        left = left.child(
            text(t.to_owned())
                .font(TextStyle::new(13.0, 600.0).lh(18.0))
                .color(pal.fg)
                .truncate()
                .min_w(0.0),
        );
    }
    if let Some(ref sub) = vp.subtitle
        && !compact
    {
        left = left.child(
            text(sub.clone())
                .font(TextStyle::new(12.0, 400.0).lh(16.0))
                .color(pal.fg_muted)
                .truncate()
                .min_w(0.0),
        );
    }
    if let Some(ch) = active_chapter
        && !compact
    {
        let pill_bg = if pal.is_overlay {
            Color::srgb(0x1E293B)
        } else {
            theme.color_fill_tertiary
        };
        let pill_fg = if pal.is_overlay {
            Color::srgb(0xE2E8F0)
        } else {
            theme.color_text_secondary
        };
        left = left.child(
            el().key(format!("{}/top-chapter-pill", vp.key))
                .px(7.0)
                .py(2.0)
                .radius(4.0)
                .fill(pill_bg)
                .shrink_by(0.0)
                .child(
                    text(ch.title.clone())
                        .font(TextStyle::new(11.0, 500.0).lh(15.0))
                        .color(pill_fg)
                        .truncate()
                        .max_w(160.0),
                ),
        );
    }

    let mut right = row()
        .key(format!("{}/top-right", vp.key))
        .center_y()
        .gap(6.0)
        .shrink_by(0.0);

    if has_stats && let Some(p) = player {
        if let Some((w, h)) = p.natural_size()
            && !compact
        {
            right = right.child(top_badge(
                format!("{}/res-badge", vp.key),
                format!("{w}×{h}"),
                pal,
                theme,
            ));
        }
        if let Some(dp) = p.decode_path()
            && !compact
        {
            let dp_label = match dp {
                DecodePath::Direct | DecodePath::GpuCopy => "HW GPU",
                DecodePath::CpuUpload => "GPU UP",
                DecodePath::Software => "SW",
                _ => "MEDIA",
            };
            right = right.child(top_badge(
                format!("{}/dp-badge", vp.key),
                dp_label.to_owned(),
                pal,
                theme,
            ));
        }
        let status_label = if is_failed {
            loc.status_error.clone()
        } else if is_loading {
            loc.status_loading.clone()
        } else if is_buffering {
            loc.status_buffering.clone()
        } else if is_live {
            loc.status_live.clone()
        } else if is_playing {
            loc.status_playing.clone()
        } else if is_ended {
            loc.status_ended.clone()
        } else {
            loc.status_idle.clone()
        };
        right = right.child(top_badge(
            format!("{}/state-badge", vp.key),
            status_label,
            pal,
            theme,
        ));
    }

    let mut bar = row()
        .key(format!("{}/top-bar", vp.key))
        .role("toolbar")
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .child(left)
        .child(right);

    if pal.is_overlay {
        bar = bar
            .fill(stage_bg().alpha(0.70))
            .linear_gradient(
                PI,
                [
                    (0.0, stage_bg().alpha(0.84)),
                    (1.0, stage_bg().alpha(0.08)),
                ],
            )
            .hit()
            .on_press(TxHandler::from_erased(|_, tx| tx.live_only()));
    } else {
        bar = bar
            .fill(pal.surface_bg)
            .border_sides([0.0, 0.0, 1.0, 0.0], pal.border);
    }

    Some(vp.parts.apply_part(VideoPlayerPart::TopBar, bar, theme))
}

fn top_badge(key: String, label: String, pal: ControlsPalette, theme: &AntTheme) -> El {
    let (bg, fg) = if pal.is_overlay {
        (Color::srgb(0x1E293B), Color::srgb(0xE2E8F0))
    } else {
        (theme.color_fill_tertiary, theme.color_text_secondary)
    };
    el().key(key)
        .px(6.0)
        .py(2.0)
        .radius(4.0)
        .fill(bg)
        .shrink_by(0.0)
        .child(
            text(label)
                .font(theme.font_tabular(11.0))
                .color(fg),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_status_overlay(
    vp: &VideoPlayer,
    has_player: bool,
    is_loading: bool,
    is_buffering: bool,
    failed_msg: Option<&str>,
    overlay_top_inset: f32,
    overlay_bottom_inset: f32,
    compact_status: bool,
    loc: &VideoPlayerLocale,
    cx: &UiCtx,
    theme: &AntTheme,
) -> Option<El> {
    let card_pad = if compact_status { 12.0 } else { 16.0 };
    let card_gap = if compact_status { 6.0 } else { 8.0 };
    if !has_player {
        let mut empty_card = col()
            .key(format!("{}/empty-state", vp.key))
            .padding(if compact_status { 12.0 } else { 18.0 })
            .gap(card_gap)
            .radius(10.0)
            .fill(stage_bg().alpha(0.88))
            .border(1.0, Color::WHITE.alpha(0.14))
            .center()
            .max_w(320.0)
            .child(
                AntIcon::new(&core_icons::VIDEO_CAMERA)
                    .size(if compact_status { 22.0 } else { 28.0 })
                    .color(Color::srgb(0x94A3B8))
                    .build(cx),
            )
            .child(
                text(loc.empty_title.clone())
                    .font(TextStyle::new(14.0, 600.0).lh(20.0))
                    .color(Color::WHITE)
                    .align(Align::Center),
            )
            .child(
                text(loc.empty_hint.clone())
                    .font(TextStyle::new(12.0, 400.0).lh(18.0))
                    .color(Color::srgb(0xCBD5E1))
                    .align(Align::Center)
                    .max_w(284.0)
                    .wrap(),
            );

        if vp.show_file_open && !vp.disabled {
            let host = Rc::clone(cx.host());
            let store = cx.store().clone();
            let scope = cx.scope().to_owned();
            let skey = state_store_key(&vp.key);
            let cb_open = vp.on_source_open.clone();
            let dialog_title = loc.open_file_title.clone();
            let open_btn = row()
                .key(format!("{}/empty-open-btn", vp.key))
                .role("button")
                .label(loc.open_file.clone())
                .h(30.0)
                .px(12.0)
                .gap(6.0)
                .radius(6.0)
                .fill(theme.primary.base)
                .hover_fill(theme.primary.hover)
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .motion(Spring::NONE)
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .child(
                    AntIcon::new(&core_icons::FOLDER_OPEN)
                        .size(14.0)
                        .color(Color::WHITE)
                        .build(cx),
                )
                .child(
                    text(loc.open_file.clone())
                        .font(TextStyle::new(12.5, 500.0).lh(18.0))
                        .color(Color::WHITE),
                )
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    trigger_open_video_file(
                        &host,
                        sa,
                        tx,
                        dialog_title.clone(),
                        store.clone(),
                        scope.clone(),
                        skey.clone(),
                        cb_open.clone(),
                    );
                }));
            empty_card = empty_card.child(open_btn);
        }

        return Some(
            el().key(format!("{}/status-overlay", vp.key))
                .pin(
                    Some(0.0),
                    Some(overlay_top_inset),
                    Some(0.0),
                    Some(overlay_bottom_inset),
                )
                .center()
                .child(empty_card),
        );
    }

    if let Some(err) = failed_msg {
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let skey = state_store_key(&vp.key);
        let mut retry_btn = row()
            .key(format!("{}/retry-btn", vp.key))
            .role("button")
            .label(loc.retry.clone())
            .h(28.0)
            .px(12.0)
            .gap(6.0)
            .radius(6.0)
            .fill(if vp.disabled {
                theme.color_fill_secondary
            } else {
                theme.primary.base
            })
            .center()
            .cursor(if vp.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
            .focusable(!vp.disabled)
            .keyboard_focus_only()
            .press_on_return()
            .motion(Spring::NONE)
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .child(
                AntIcon::new(&core_icons::RELOAD)
                    .size(13.0)
                    .color(if vp.disabled {
                        Color::WHITE.alpha(0.58)
                    } else {
                        Color::WHITE
                    })
                    .build(cx),
            )
            .child(
                text(loc.retry.clone())
                    .font(TextStyle::new(12.0, 500.0).lh(16.0))
                    .color(if vp.disabled {
                        Color::WHITE.alpha(0.58)
                    } else {
                        Color::WHITE
                    }),
            );
        if vp.disabled {
            retry_btn = retry_btn.disabled(true);
        } else {
            let st_retry = store.clone();
            let sc_retry = scope.clone();
            let sk_retry = skey.clone();
            retry_btn = retry_btn
                .hover_fill(theme.primary.hover)
                .on_press(TxHandler::any(move |_| {
                    st_retry.update_in_place::<VideoPlayerStoreState>(
                        &sc_retry,
                        &sk_retry,
                        VideoPlayerStoreState::default,
                        |s| {
                            s.fingerprint = super::state::SourceFingerprint::None;
                            s.failed_diagnostic = None;
                            s.sharing_fallback_attempted = false;
                            s.web_probe_recovered = false;
                        },
                    );
                }));
        }

        let mut actions_row = row()
            .key(format!("{}/error-actions", vp.key))
            .gap(8.0)
            .center()
            .child(retry_btn);

        if vp.show_file_open && !vp.disabled {
            let host = Rc::clone(cx.host());
            let cb_open = vp.on_source_open.clone();
            let dialog_title = loc.open_file_title.clone();
            let open_other_btn = row()
                .key(format!("{}/error-open-btn", vp.key))
                .role("button")
                .label(loc.open_file.clone())
                .h(28.0)
                .px(12.0)
                .gap(6.0)
                .radius(6.0)
                .fill(Color::WHITE.alpha(0.12))
                .hover_fill(Color::WHITE.alpha(0.20))
                .border(1.0, Color::WHITE.alpha(0.22))
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .motion(Spring::NONE)
                .hover_motion(Anim::INSTANT, Anim::INSTANT)
                .child(
                    AntIcon::new(&core_icons::FOLDER_OPEN)
                        .size(13.0)
                        .color(Color::WHITE)
                        .build(cx),
                )
                .child(
                    text(loc.open_file.clone())
                        .font(TextStyle::new(12.0, 500.0).lh(16.0))
                        .color(Color::WHITE),
                )
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    trigger_open_video_file(
                        &host,
                        sa,
                        tx,
                        dialog_title.clone(),
                        store.clone(),
                        scope.clone(),
                        skey.clone(),
                        cb_open.clone(),
                    );
                }));
            actions_row = actions_row.child(open_other_btn);
        }

        let err_card = col()
            .key(format!("{}/error-card", vp.key))
            .padding(card_pad)
            .gap(card_gap)
            .radius(10.0)
            .fill(stage_bg().alpha(0.90))
            .border(1.0, theme.error.base.alpha(0.6))
            .center()
            .max_w(360.0)
            .child(
                AntIcon::new(&core_icons::CLOSE_CIRCLE)
                    .size(if compact_status { 20.0 } else { 24.0 })
                    .color(theme.error.hover)
                    .build(cx),
            )
            .child(
                text(loc.status_error.clone())
                    .font(TextStyle::new(14.0, 600.0).lh(20.0))
                    .color(Color::WHITE),
            )
            .child(
                text(err.to_owned())
                    .font(TextStyle::new(12.0, 400.0).lh(17.0))
                    .color(Color::srgb(0xCBD5E1))
                    .align(Align::Center)
                    .max_w(328.0)
                    .wrap(),
            )
            .child(actions_row);

        return Some(
            el().key(format!("{}/status-overlay", vp.key))
                .pin(
                    Some(0.0),
                    Some(overlay_top_inset),
                    Some(0.0),
                    Some(overlay_bottom_inset),
                )
                .center()
                .child(err_card),
        );
    }

    if is_loading || is_buffering {
        let msg = if is_buffering {
            loc.status_buffering.clone()
        } else {
            loc.status_loading.clone()
        };
        let spinner = CircularArc::new(26.0, 0.28)
            .key(format!("{}/loading-arc", vp.key))
            .stroke_width(3.0)
            .trail_color(Color::WHITE.alpha(0.22))
            .active_color(Color::WHITE)
            .build(theme);
        let pill = row()
            .key(format!("{}/loading-pill", vp.key))
            .px(14.0)
            .py(8.0)
            .gap(10.0)
            .radius(8.0)
            .fill(stage_bg().alpha(0.84))
            .border(1.0, Color::WHITE.alpha(0.14))
            .center_y()
            .child(spinner)
            .child(
                text(msg)
                    .font(TextStyle::new(12.5, 500.0).lh(18.0))
                    .color(Color::WHITE),
            );
        return Some(
            el().key(format!("{}/status-overlay", vp.key))
                .pin(
                    Some(0.0),
                    Some(overlay_top_inset),
                    Some(0.0),
                    Some(overlay_bottom_inset),
                )
                .center()
                .inert()
                .child(pill),
        );
    }

    None
}
