//! Transport control bar, volume slider, shared HUD buttons, and keyboard handler for
//! [`VideoPlayer`](super::VideoPlayer).
//!
//! Specialized control sub-surfaces live in sibling modules:
//! - [`super::scrub`] — zero-drift timeline scrub bar and out-of-flow `PopupFrame` preview card
//! - [`super::popups`] — elevated `PopupFrame` + `MenuRow` selector menus
//! - [`super::filmstrip`] — off-UI-thread `rune::Thumbnails` filmstrip strip

use std::f32::consts::PI;
use std::rc::Rc;

use rune::{
    Anim, Color, Cursor, Drag, DragHandler, El, HasPopup, Key, KeyHandler, Phase, Player, Spring,
    StepHandler, SurfaceFit, TextStyle, Tx, TxHandler, ValueHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::host::{DesktopHost, FileDialogOptions, FileFilter, HostState};
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{ConcentricRing, PartModifiers};
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{alpha_over, contrast_ratio, hex};

use crate::locale::VideoPlayerLocale;

use super::popups::push_active_popup;
use super::scrub::{build_scrub_bar, push_hover_preview_popup};
use super::state::{
    SourceFingerprint, VideoChapter, VideoPlayerStoreState, VideoPopupKind, format_rate_label,
    format_video_time, state_store_key,
};
use super::{
    VideoAudioTrackChangeFn, VideoChapterSelectFn, VideoControlsLayout, VideoFitChangeFn,
    VideoFullscreenChangeFn, VideoLoopChangeFn, VideoMuteChangeFn, VideoPlayToggleFn,
    VideoPlayerPart, VideoRateChangeFn, VideoSeekFn, VideoSourceOpenFn, VideoSubtitleChangeFn,
    VideoVolumeChangeFn,
};

pub(crate) const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "m4v", "webm", "mkv", "avi", "wmv", "ts", "m2ts", "mts", "mpg", "mpeg", "3gp",
    "ogv",
];

/// Dispatches a `DesktopHost` file-open request for a video file, resolving browser `blob:` URLs
/// via [`antd_primitives::host::FileDialogProvider::resolve_file_url`] on `wasm32` or normalizing
/// and sniffing native local paths on desktop, then storing the override and invoking `on_source_open`.
pub(crate) fn trigger_open_video_file(
    host: &Rc<dyn DesktopHost>,
    sa: rune::StateAccess<'_>,
    tx: &mut Tx,
    dialog_title: String,
    store: WidgetStore,
    scope: String,
    skey: String,
    on_source_open: Option<VideoSourceOpenFn>,
) {
    let opts = FileDialogOptions::new()
        .title(dialog_title)
        .multiple(false)
        .filter(FileFilter::new("Video", VIDEO_EXTENSIONS.iter().copied()));
    let host_cb = Rc::clone(host);
    host.request_files(
        HostState::Access(sa),
        &opts,
        tx,
        Box::new(move |hs, picked, tx| {
            if let Some(path) = picked.into_iter().next() {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_owned);
                let resolved_source = if let Some(url) = host_cb.resolve_file_url(&path) {
                    rune::MediaSource::Url(url)
                } else {
                    rune::MediaSource::File(path.clone())
                };
                store.update_in_place::<VideoPlayerStoreState>(
                    &scope,
                    &skey,
                    VideoPlayerStoreState::default,
                    |s| {
                        s.local_override_source = Some(resolved_source);
                        s.local_override_raw_path = Some(path.clone());
                        s.local_override_title = title;
                        s.fingerprint = SourceFingerprint::None;
                        s.active_popup = VideoPopupKind::None;
                        s.failed_diagnostic = None;
                        s.sharing_fallback_attempted = false;
                        s.web_probe_recovered = false;
                    },
                );
                if let Some(f) = &on_source_open
                    && let HostState::Access(sa) = hs
                {
                    f(sa, path, tx);
                }
            }
        }),
    );
}

/// Resolved color tokens for the control bar in either Overlay (cinema dark) or Docked (themed) mode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ControlsPalette {
    pub(crate) is_overlay: bool,
    pub(crate) surface_bg: Color,
    pub(crate) border: Color,
    pub(crate) fg: Color,
    pub(crate) fg_muted: Color,
    pub(crate) hover_bg: Color,
    pub(crate) press_bg: Color,
    pub(crate) active_bg: Color,
    pub(crate) active_fg: Color,
    pub(crate) track_bg: Color,
    pub(crate) track_fill: Color,
    pub(crate) knob_inner: Color,
    pub(crate) knob_ring: Color,
}

impl ControlsPalette {
    pub(crate) fn resolve(layout: VideoControlsLayout, theme: &AntTheme) -> Self {
        match layout {
            VideoControlsLayout::Overlay => {
                let surface_bg = Color::srgb(0x0B0F17);
                let active_bg = hex(0x0958D9);
                Self {
                    is_overlay: true,
                    surface_bg,
                    border: Color::WHITE.alpha(0.14),
                    fg: Color::WHITE,
                    fg_muted: Color::srgb(0xCBD5E1),
                    hover_bg: Color::WHITE.alpha(0.16),
                    press_bg: Color::WHITE.alpha(0.24),
                    active_bg,
                    active_fg: Color::WHITE,
                    track_bg: Color::WHITE.alpha(0.28),
                    track_fill: theme.primary.base,
                    knob_inner: Color::WHITE,
                    knob_ring: theme.primary.base,
                }
            }
            VideoControlsLayout::Docked => {
                let surface_bg = theme.color_bg_container;
                let active_bg = theme.primary.bg;
                let active_fg = ensure_aa_fg(theme.primary.text, active_bg, theme);
                Self {
                    is_overlay: false,
                    surface_bg,
                    border: theme.color_border_secondary,
                    fg: theme.color_text,
                    fg_muted: theme.color_text_secondary,
                    hover_bg: theme.color_fill_tertiary,
                    press_bg: theme.color_fill_secondary,
                    active_bg,
                    active_fg,
                    track_bg: theme.color_border,
                    track_fill: theme.primary.base,
                    knob_inner: surface_bg,
                    knob_ring: theme.primary.base,
                }
            }
        }
    }
}

pub(crate) fn ensure_aa_fg(fg: Color, bg: Color, theme: &AntTheme) -> Color {
    let resolved_bg = if bg.a < 0.99 {
        alpha_over(bg, theme.color_bg_container)
    } else {
        bg
    };
    let resolved_fg = alpha_over(fg, resolved_bg);
    if contrast_ratio(resolved_fg, resolved_bg) >= 4.5 {
        return fg;
    }
    let light = Color::WHITE;
    let dark = hex(0x141414);
    if contrast_ratio(light, resolved_bg) >= contrast_ratio(dark, resolved_bg) {
        light
    } else {
        dark
    }
}

/// Callbacks and options forwarded into control bar builders.
#[derive(Clone)]
pub(crate) struct ControlCallbacks {
    pub(crate) on_play_toggle: Option<VideoPlayToggleFn>,
    pub(crate) on_seek: Option<VideoSeekFn>,
    pub(crate) on_volume_change: Option<VideoVolumeChangeFn>,
    pub(crate) on_mute_change: Option<VideoMuteChangeFn>,
    pub(crate) on_rate_change: Option<VideoRateChangeFn>,
    pub(crate) on_loop_change: Option<VideoLoopChangeFn>,
    pub(crate) on_fit_change: Option<VideoFitChangeFn>,
    pub(crate) on_fullscreen_change: Option<VideoFullscreenChangeFn>,
    pub(crate) on_subtitle_change: Option<VideoSubtitleChangeFn>,
    pub(crate) on_audio_track_change: Option<VideoAudioTrackChangeFn>,
    pub(crate) on_chapter_select: Option<VideoChapterSelectFn>,
    pub(crate) on_source_open: Option<VideoSourceOpenFn>,
}

/// Shared read-only view parameters for building controls and floating popups.
pub(crate) struct ControlsContext<'a> {
    pub(crate) key: &'a str,
    pub(crate) scope: &'a str,
    pub(crate) cx: &'a UiCtx,
    pub(crate) theme: &'a AntTheme,
    pub(crate) loc: &'a VideoPlayerLocale,
    pub(crate) pal: ControlsPalette,
    pub(crate) player: Option<&'a Player>,
    pub(crate) store_state: &'a VideoPlayerStoreState,
    pub(crate) chapters: &'a [VideoChapter],
    pub(crate) rates: &'a [f32],
    pub(crate) compact: bool,
    pub(crate) disabled: bool,
    pub(crate) is_live: bool,
    pub(crate) show_frame_controls: bool,
    pub(crate) show_file_open: bool,
    pub(crate) show_pip: bool,
    pub(crate) show_fit_toggle: bool,
    pub(crate) show_fullscreen: bool,
    pub(crate) callbacks: &'a ControlCallbacks,
    pub(crate) parts: &'a PartModifiers<VideoPlayerPart>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ctrl_icon_btn(
    key: String,
    icon: &'static rune::Icon,
    aria_label: String,
    active: bool,
    disabled: bool,
    pal: ControlsPalette,
    cx: &UiCtx,
    on_press: Option<TxHandler>,
) -> El {
    let fg = if disabled {
        pal.fg_muted.alpha(0.58)
    } else if active {
        pal.active_fg
    } else {
        pal.fg
    };
    let bg = if active && !disabled {
        pal.active_bg
    } else {
        Color::TRANSPARENT
    };
    let mut btn = el()
        .key(key)
        .role("button")
        .label(aria_label)
        .w(28.0)
        .h(28.0)
        .radius(6.0)
        .center()
        .fill(bg)
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .focusable(!disabled)
        .keyboard_focus_only()
        .press_on_return()
        .child(AntIcon::new(icon).size(15.0).color(fg).build(cx));
    if disabled {
        btn = btn.disabled(true).cursor(Cursor::NotAllowed);
    } else {
        btn = btn
            .cursor(Cursor::Pointer)
            .hover_fill(if active { pal.active_bg } else { pal.hover_bg })
            .press_fill(pal.press_bg);
        if let Some(h) = on_press {
            btn = btn.on_press(h);
        }
    }
    btn
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ctrl_pill_btn(
    key: String,
    text_label: String,
    aria_label: String,
    active: bool,
    has_popup: bool,
    disabled: bool,
    pal: ControlsPalette,
    theme: &AntTheme,
    on_press: Option<TxHandler>,
) -> El {
    let fg = if disabled {
        pal.fg_muted.alpha(0.58)
    } else if active {
        pal.active_fg
    } else {
        pal.fg
    };
    let bg = if active && !disabled {
        pal.active_bg
    } else {
        Color::TRANSPARENT
    };
    let mut btn = row()
        .key(key)
        .role("button")
        .label(aria_label)
        .w_fit()
        .h(26.0)
        .px(7.0)
        .radius(5.0)
        .center()
        .gap(4.0)
        .fill(bg)
        .shrink_by(0.0)
        .motion(Spring::NONE)
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .press_motion(Anim::INSTANT, Anim::INSTANT)
        .focusable(!disabled)
        .keyboard_focus_only()
        .press_on_return()
        .child(
            text(text_label)
                .font(TextStyle::new(12.0, if active { 600.0 } else { 500.0 }).lh(16.0))
                .color(fg),
        );
    if has_popup {
        btn = btn.has_popup(HasPopup::Menu).expanded(active);
    }
    if disabled {
        btn = btn.disabled(true).cursor(Cursor::NotAllowed);
    } else {
        let hover = if active {
            pal.active_bg
        } else if pal.is_overlay {
            pal.hover_bg
        } else {
            theme.color_fill_tertiary
        };
        btn = btn
            .cursor(Cursor::Pointer)
            .hover_fill(hover)
            .press_fill(pal.press_bg);
        if let Some(h) = on_press {
            btn = btn.on_press(h);
        }
    }
    btn
}

/// Builds the mute button + horizontal volume slider cluster.
fn build_volume_control(c: &ControlsContext<'_>) -> El {
    let player = c.player;
    let has_audio = player.and_then(Player::has_sound).unwrap_or(false);
    let muted = player.map_or(true, |p| p.muted() || p.volume() <= 0.001);
    let vol = if muted {
        0.0
    } else {
        player.map_or(0.0, Player::volume).clamp(0.0, 1.0)
    };
    let disabled = c.disabled || player.is_none() || !has_audio;
    let icon = if muted || !has_audio {
        &core_icons::MUTED
    } else {
        &core_icons::SOUND
    };
    let mute_label = if !has_audio {
        c.loc.no_audio_track.clone()
    } else if muted {
        c.loc.unmute.clone()
    } else {
        c.loc.mute.clone()
    };

    let mute_handler = (!disabled).then(|| {
        let p = player.expect("enabled implies player").clone();
        let store = c.cx.store().clone();
        let scope = c.scope.to_owned();
        let skey = state_store_key(c.key);
        let cb_mute = c.callbacks.on_mute_change.clone();
        let cb_vol = c.callbacks.on_volume_change.clone();
        TxHandler::from_erased(move |mut sa, tx| {
            let next_muted = !(p.muted() || p.volume() <= 0.001);
            p.set_muted(next_muted);
            if !next_muted && p.volume() <= 0.001 {
                let restore = store
                    .get::<VideoPlayerStoreState>(&scope, &skey)
                    .map_or(1.0, |s| s.last_non_zero_volume.max(0.2));
                p.set_volume(restore);
                if let Some(cb) = &cb_vol {
                    cb(sa.reborrow(), restore, tx);
                }
            }
            if let Some(cb) = &cb_mute {
                cb(sa, next_muted, tx);
            }
        })
    });

    let mute_btn = ctrl_icon_btn(
        format!("{}/mute-btn", c.key),
        icon,
        mute_label,
        false,
        disabled,
        c.pal,
        c.cx,
        mute_handler,
    );

    let mut group = row()
        .key(format!("{}/volume-group", c.key))
        .center_y()
        .gap(4.0)
        .shrink_by(0.0)
        .child(mute_btn);

    if !c.compact && has_audio {
        let slider_w = 58.0_f32;
        let slider_h = 18.0_f32;
        let track_h = 3.0_f32;
        let thumb_d = 10.0_f32;
        let pct = (vol * 100.0).round() as i32;

        let mut vol_slider = el()
            .key(format!("{}/volume-slider", c.key))
            .role("slider")
            .label(c.loc.volume_aria.clone())
            .range_value(f64::from(vol), 0.0, 1.0)
            .range_step(0.05)
            .a11y_value(format!("{pct}%"))
            .w(slider_w)
            .h(slider_h)
            .focusable(!disabled)
            .keyboard_focus_only()
            .motion(Spring::NONE)
            .child(
                el().pin(Some(0.0), Some((slider_h - track_h) * 0.5), Some(0.0), None)
                    .h(track_h)
                    .radius(track_h * 0.5)
                    .fill(c.pal.track_bg)
                    .a11y_hidden()
                    .inert(),
            )
            .child(
                el().pin(Some(0.0), Some((slider_h - track_h) * 0.5), None, None)
                    .w((vol * slider_w).max(0.0))
                    .h(track_h)
                    .radius(track_h * 0.5)
                    .fill(c.pal.track_fill)
                    .a11y_hidden()
                    .inert(),
            )
            .child(
                ConcentricRing::new(
                    thumb_d,
                    2.0,
                    if disabled {
                        c.pal.fg_muted.alpha(0.45)
                    } else {
                        c.pal.knob_ring
                    },
                    c.pal.knob_inner,
                )
                .key(format!("{}/volume-thumb", c.key))
                .build()
                .absolute(
                    (vol * (slider_w - thumb_d)).clamp(0.0, slider_w - thumb_d),
                    (slider_h - thumb_d) * 0.5,
                )
                .a11y_hidden()
                .inert(),
            );

        if !disabled {
            let p = player.expect("enabled implies player").clone();
            let store = c.cx.store().clone();
            let scope = c.scope.to_owned();
            let skey = state_store_key(c.key);
            let (p_d, store_d, scope_d, skey_d, cb_vol, cb_mute) = (
                p.clone(),
                store.clone(),
                scope.clone(),
                skey.clone(),
                c.callbacks.on_volume_change.clone(),
                c.callbacks.on_mute_change.clone(),
            );
            vol_slider = vol_slider
                .cursor(Cursor::Pointer)
                .on_drag_handler(DragHandler::from_erased(move |mut sa, d: &mut Drag, tx| {
                    let target = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
                    match d.phase {
                        Phase::Down => {
                            d.data = if p_d.muted() { 0.0 } else { p_d.volume() };
                            apply_volume(
                                &p_d,
                                &store_d,
                                &scope_d,
                                &skey_d,
                                target,
                                &mut sa,
                                &cb_vol,
                                &cb_mute,
                                tx,
                            );
                            tx.instant();
                        }
                        Phase::Move => {
                            apply_volume(
                                &p_d,
                                &store_d,
                                &scope_d,
                                &skey_d,
                                target,
                                &mut sa,
                                &cb_vol,
                                &cb_mute,
                                tx,
                            );
                            tx.instant();
                        }
                        Phase::Up => {
                            let final_v = if d.cancelled() { d.data } else { target };
                            apply_volume(
                                &p_d,
                                &store_d,
                                &scope_d,
                                &skey_d,
                                final_v,
                                &mut sa,
                                &cb_vol,
                                &cb_mute,
                                tx,
                            );
                        }
                    }
                }));

            let (p_st, store_st, scope_st, skey_st, cb_v_st, cb_m_st) = (
                p.clone(),
                store.clone(),
                scope.clone(),
                skey.clone(),
                c.callbacks.on_volume_change.clone(),
                c.callbacks.on_mute_change.clone(),
            );
            vol_slider =
                vol_slider.on_step_handler(StepHandler::from_erased(move |mut sa, delta, tx| {
                    let cur = if p_st.muted() { 0.0 } else { p_st.volume() };
                    let next = (cur + delta as f32 * 0.05).clamp(0.0, 1.0);
                    apply_volume(
                        &p_st,
                        &store_st,
                        &scope_st,
                        &skey_st,
                        next,
                        &mut sa,
                        &cb_v_st,
                        &cb_m_st,
                        tx,
                    );
                }));

            let (p_sv, store_sv, scope_sv, skey_sv, cb_v_sv, cb_m_sv) = (
                p,
                store,
                scope,
                skey,
                c.callbacks.on_volume_change.clone(),
                c.callbacks.on_mute_change.clone(),
            );
            vol_slider =
                vol_slider.on_set_value_handler(ValueHandler::from_erased(move |mut sa, val, tx| {
                    let next = (val as f32).clamp(0.0, 1.0);
                    apply_volume(
                        &p_sv,
                        &store_sv,
                        &scope_sv,
                        &skey_sv,
                        next,
                        &mut sa,
                        &cb_v_sv,
                        &cb_m_sv,
                        tx,
                    );
                }));
        } else {
            vol_slider = vol_slider.disabled(true);
        }

        group = group.child(vol_slider);
    }

    c.parts.apply_part(VideoPlayerPart::VolumeControl, group, c.theme)
}

#[allow(clippy::too_many_arguments)]
fn apply_volume(
    p: &Player,
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    skey: &str,
    vol: f32,
    sa: &mut rune::StateAccess<'_>,
    cb_vol: &Option<VideoVolumeChangeFn>,
    cb_mute: &Option<VideoMuteChangeFn>,
    tx: &mut Tx,
) {
    let v = vol.clamp(0.0, 1.0);
    let was_muted = p.muted();
    let now_muted = v <= 0.001;
    p.set_volume(v);
    p.set_muted(now_muted);
    if v > 0.01 {
        store.update_in_place_silent::<VideoPlayerStoreState>(
            scope,
            skey,
            VideoPlayerStoreState::default,
            |st| st.last_non_zero_volume = v,
        );
    }
    if let Some(cb) = cb_vol {
        cb(sa.reborrow(), v, tx);
    }
    if was_muted != now_muted
        && let Some(cb) = cb_mute
    {
        cb(sa.reborrow(), now_muted, tx);
    }
}

fn toggle_popup_handler(
    store: antd_primitives::store::WidgetStore,
    scope: String,
    skey: String,
    kind: VideoPopupKind,
) -> TxHandler {
    TxHandler::any(move |_| {
        store.update_in_place::<VideoPlayerStoreState>(
            &scope,
            &skey,
            VideoPlayerStoreState::default,
            |st| {
                st.active_popup = if st.active_popup == kind {
                    VideoPopupKind::None
                } else {
                    kind
                };
            },
        );
    })
}

/// Builds the full transport control bar (Overlay or Docked) and pushes any active floating
/// popups (selector menu or out-of-flow hover preview card) into `cx.push_popup(...)`.
pub(crate) fn build_control_bar(c: &ControlsContext<'_>) -> El {
    let player = c.player;
    let is_playing = player.is_some_and(Player::is_playing);
    let is_ended = player.is_some_and(|p| matches!(p.state(), rune::PlayerState::Ended));
    let can_control = !c.disabled && player.is_some();

    let store = c.cx.store().clone();
    let scope = c.scope.to_owned();
    let skey = state_store_key(c.key);

    // 1. Play / Pause / Replay button
    let play_icon = if is_playing {
        &core_icons::PAUSE
    } else if is_ended {
        &core_icons::RELOAD
    } else {
        &core_icons::CARET_RIGHT
    };
    let play_label = if is_playing {
        c.loc.pause.clone()
    } else if is_ended {
        c.loc.replay.clone()
    } else {
        c.loc.play.clone()
    };
    let play_handler = can_control.then(|| {
        let p = player.expect("can_control implies player").clone();
        let cb = c.callbacks.on_play_toggle.clone();
        TxHandler::from_erased(move |sa, tx| {
            let next_playing = if p.is_playing() {
                p.pause();
                false
            } else {
                if matches!(p.state(), rune::PlayerState::Ended) {
                    p.seek(0.0);
                }
                p.play();
                true
            };
            if let Some(f) = &cb {
                f(sa, next_playing, tx);
            }
        })
    });
    let play_btn = ctrl_icon_btn(
        format!("{}/play-btn", c.key),
        play_icon,
        play_label,
        false,
        !can_control,
        c.pal,
        c.cx,
        play_handler,
    );

    let mut left_cluster = row()
        .key(format!("{}/ctrl-left", c.key))
        .center_y()
        .gap(4.0)
        .shrink_by(0.0)
        .child(play_btn);

    // Optional frame stepping (-1f / +1f)
    if c.show_frame_controls && !c.is_live {
        let step_back_h = can_control.then(|| {
            let p = player.expect("can_control implies player").clone();
            let cb = c.callbacks.on_seek.clone();
            TxHandler::from_erased(move |sa, tx| {
                p.step(-1);
                if let Some(f) = &cb {
                    f(sa, p.time(), tx);
                }
            })
        });
        let step_fwd_h = can_control.then(|| {
            let p = player.expect("can_control implies player").clone();
            let cb = c.callbacks.on_seek.clone();
            TxHandler::from_erased(move |sa, tx| {
                p.step(1);
                if let Some(f) = &cb {
                    f(sa, p.time(), tx);
                }
            })
        });
        left_cluster = left_cluster
            .child(ctrl_icon_btn(
                format!("{}/step-back-btn", c.key),
                &core_icons::STEP_BACKWARD,
                c.loc.step_backward.clone(),
                false,
                !can_control,
                c.pal,
                c.cx,
                step_back_h,
            ))
            .child(ctrl_icon_btn(
                format!("{}/step-fwd-btn", c.key),
                &core_icons::STEP_FORWARD,
                c.loc.step_forward.clone(),
                false,
                !can_control,
                c.pal,
                c.cx,
                step_fwd_h,
            ));
    }

    // Volume control
    left_cluster = left_cluster.child(build_volume_control(c));

    // Timecode / Live pill readout
    if c.is_live {
        let live_pill = row()
            .key(format!("{}/live-pill", c.key))
            .h(20.0)
            .px(7.0)
            .radius(10.0)
            .gap(5.0)
            .center_y()
            .fill(c.theme.error.base)
            .child(el().w(6.0).h(6.0).radius(3.0).fill(Color::WHITE))
            .child(
                text(c.loc.status_live.clone())
                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                    .color(Color::WHITE),
            );
        left_cluster = left_cluster.child(live_pill);
    } else {
        let cur_t = c
            .store_state
            .scrub_target
            .unwrap_or_else(|| player.map_or(0.0, Player::time));
        let dur_opt = player
            .and_then(|p| p.duration())
            .filter(|d| d.is_finite() && *d > 0.0);
        let mut tc = match dur_opt {
            Some(dur) => format!("{} / {}", format_video_time(cur_t), format_video_time(dur)),
            None => format_video_time(cur_t),
        };
        if c.show_frame_controls
            && !c.compact
            && let Some(p) = player
            && let (Some(pts), Some(fd)) = (p.presented_time(), p.frame_duration())
            && fd > 0.0
        {
            let frame_idx = (pts / fd).round().max(0.0) as u64;
            tc.push_str(&format!(" · {} #{frame_idx}", c.loc.frame_prefix));
        }
        left_cluster = left_cluster.child(
            text(tc)
                .key(format!("{}/timecode", c.key))
                .font(c.theme.font_tabular(12.0))
                .color(c.pal.fg_muted)
                .px(4.0)
                .shrink_by(0.0),
        );
    }

    // 2. Right cluster controls
    let mut right_cluster = row()
        .key(format!("{}/ctrl-right", c.key))
        .center_y()
        .gap(3.0)
        .shrink_by(0.0);

    // Loop toggle
    if !c.is_live {
        let looping = player.is_some_and(Player::looping);
        let loop_h = can_control.then(|| {
            let p = player.expect("can_control implies player").clone();
            let cb = c.callbacks.on_loop_change.clone();
            TxHandler::from_erased(move |sa, tx| {
                let next = !p.looping();
                p.set_looping(next);
                if let Some(f) = &cb {
                    f(sa, next, tx);
                }
            })
        });
        right_cluster = right_cluster.child(ctrl_icon_btn(
            format!("{}/loop-btn", c.key),
            &core_icons::RETWEET,
            if looping {
                c.loc.loop_on.clone()
            } else {
                c.loc.loop_off.clone()
            },
            looping,
            !can_control,
            c.pal,
            c.cx,
            loop_h,
        ));
    }

    // Playback speed selector trigger
    let rate = player.map_or(1.0, Player::rate);
    let speed_open = c.store_state.active_popup == VideoPopupKind::Speed;
    let speed_trigger_key = format!("{}/speed-btn", c.key);
    right_cluster = right_cluster.child(ctrl_pill_btn(
        speed_trigger_key.clone(),
        format_rate_label(rate),
        format!("{}: {}", c.loc.speed, format_rate_label(rate)),
        speed_open || (rate - 1.0).abs() > 0.01,
        true,
        !can_control,
        c.pal,
        c.theme,
        can_control.then(|| {
            toggle_popup_handler(store.clone(), scope.clone(), skey.clone(), VideoPopupKind::Speed)
        }),
    ));

    // Subtitles selector trigger (when tracks are bound)
    let sub_trigger_key = format!("{}/subtitle-btn", c.key);
    if !c.store_state.bound_subtitles.is_empty() {
        let sub_open = c.store_state.active_popup == VideoPopupKind::Subtitles;
        let sub_on = c.store_state.active_subtitle_id.is_some();
        right_cluster = right_cluster.child(ctrl_pill_btn(
            sub_trigger_key.clone(),
            "CC".into(),
            c.loc.subtitles.clone(),
            sub_open || sub_on,
            true,
            !can_control,
            c.pal,
            c.theme,
            can_control.then(|| {
                toggle_popup_handler(
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    VideoPopupKind::Subtitles,
                )
            }),
        ));
    }

    // Chapters selector trigger (when chapters exist and not too cramped)
    let ch_trigger_key = format!("{}/chapters-btn", c.key);
    if !c.chapters.is_empty() && !c.compact {
        let ch_open = c.store_state.active_popup == VideoPopupKind::Chapters;
        right_cluster = right_cluster.child(ctrl_pill_btn(
            ch_trigger_key.clone(),
            c.loc.chapters.clone(),
            c.loc.chapters.clone(),
            ch_open,
            true,
            !can_control,
            c.pal,
            c.theme,
            can_control.then(|| {
                toggle_popup_handler(
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    VideoPopupKind::Chapters,
                )
            }),
        ));
    }

    // Multi-audio track selector trigger (when container exposes >1 audio tracks)
    let audio_tracks = player.map_or_else(Vec::new, Player::audio_tracks);
    let audio_trigger_key = format!("{}/audio-btn", c.key);
    if audio_tracks.len() > 1 && !c.compact {
        let audio_open = c.store_state.active_popup == VideoPopupKind::AudioTracks;
        right_cluster = right_cluster.child(ctrl_pill_btn(
            audio_trigger_key.clone(),
            c.loc.audio_tracks.clone(),
            c.loc.audio_tracks.clone(),
            audio_open,
            true,
            !can_control,
            c.pal,
            c.theme,
            can_control.then(|| {
                toggle_popup_handler(
                    store.clone(),
                    scope.clone(),
                    skey.clone(),
                    VideoPopupKind::AudioTracks,
                )
            }),
        ));
    }

    // Aspect fit selector trigger
    let fit_trigger_key = format!("{}/fit-btn", c.key);
    if c.show_fit_toggle && !c.compact {
        let fit_open = c.store_state.active_popup == VideoPopupKind::Fit;
        let fit_short = match c.store_state.fit {
            SurfaceFit::Fit => c.loc.fit_contain.clone(),
            SurfaceFit::Fill => c.loc.fit_cover.clone(),
            SurfaceFit::Stretch => c.loc.fit_stretch.clone(),
        };
        right_cluster = right_cluster.child(ctrl_pill_btn(
            fit_trigger_key.clone(),
            fit_short,
            c.loc.fit_mode.clone(),
            fit_open,
            true,
            c.disabled,
            c.pal,
            c.theme,
            (!c.disabled).then(|| {
                toggle_popup_handler(store.clone(), scope.clone(), skey.clone(), VideoPopupKind::Fit)
            }),
        ));
    }

    // Picture-in-Picture toggle (shown when platform supports PiP)
    if c.show_pip
        && let Some(p) = player
        && p.can_enter_picture_in_picture()
    {
        let pip_active = p.is_picture_in_picture();
        let p_pip = p.clone();
        right_cluster = right_cluster.child(ctrl_icon_btn(
            format!("{}/pip-btn", c.key),
            &core_icons::COMPRESS,
            if pip_active {
                c.loc.pip_exit.clone()
            } else {
                c.loc.pip_enter.clone()
            },
            pip_active,
            c.disabled,
            c.pal,
            c.cx,
            (!c.disabled).then(|| {
                TxHandler::any(move |_| {
                    if p_pip.is_picture_in_picture() {
                        p_pip.exit_picture_in_picture();
                    } else {
                        p_pip.request_picture_in_picture();
                    }
                })
            }),
        ));
    }

    // Open local video file via pure-Rust DesktopHost
    if c.show_file_open {
        let host = Rc::clone(c.cx.host());
        let st_open = store.clone();
        let sc_open = scope.clone();
        let sk_open = skey.clone();
        let cb_open = c.callbacks.on_source_open.clone();
        let dialog_title = c.loc.open_file_title.clone();
        right_cluster = right_cluster.child(ctrl_icon_btn(
            format!("{}/open-file-btn", c.key),
            &core_icons::FOLDER_OPEN,
            c.loc.open_file.clone(),
            false,
            c.disabled,
            c.pal,
            c.cx,
            (!c.disabled).then(|| {
                TxHandler::from_erased(move |sa, tx| {
                    trigger_open_video_file(
                        &host,
                        sa,
                        tx,
                        dialog_title.clone(),
                        st_open.clone(),
                        sc_open.clone(),
                        sk_open.clone(),
                        cb_open.clone(),
                    );
                })
            }),
        ));
    }

    // Fullscreen / Expand toggle
    if c.show_fullscreen {
        let fs = c.store_state.fullscreen;
        let st_fs = store.clone();
        let sc_fs = scope.clone();
        let sk_fs = skey.clone();
        let cb_fs = c.callbacks.on_fullscreen_change.clone();
        right_cluster = right_cluster.child(ctrl_icon_btn(
            format!("{}/fullscreen-btn", c.key),
            if fs {
                &core_icons::FULLSCREEN_EXIT
            } else {
                &core_icons::FULLSCREEN
            },
            if fs {
                c.loc.fullscreen_exit.clone()
            } else {
                c.loc.fullscreen_enter.clone()
            },
            fs,
            c.disabled,
            c.pal,
            c.cx,
            (!c.disabled).then(|| {
                TxHandler::from_erased(move |sa, tx| {
                    let next = !fs;
                    st_fs.update_in_place::<VideoPlayerStoreState>(
                        &sc_fs,
                        &sk_fs,
                        VideoPlayerStoreState::default,
                        |s| s.fullscreen = next,
                    );
                    if let Some(f) = &cb_fs {
                        f(sa, next, tx);
                    }
                })
            }),
        ));
    }

    // Push any active floating selector menu or out-of-flow scrub preview into UiCtx's overlay layer.
    push_active_popup(
        c,
        &speed_trigger_key,
        &sub_trigger_key,
        &audio_trigger_key,
        &ch_trigger_key,
        &fit_trigger_key,
        &audio_tracks,
    );
    push_hover_preview_popup(c);

    let actions_row = row()
        .key(format!("{}/ctrl-actions", c.key))
        .w_full()
        .min_w(0.0)
        .justify_between()
        .center_y()
        .gap(8.0)
        .flex_wrap()
        .child(left_cluster)
        .child(right_cluster);

    let mut bar = col()
        .key(format!("{}/control-bar", c.key))
        .role("toolbar")
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(8.0)
        .gap(4.0);

    if !c.is_live {
        bar = bar.child(build_scrub_bar(c));
    }
    bar = bar.child(actions_row);

    if c.pal.is_overlay {
        // Swallow non-button pointer presses so clicks on timecode/padding never fall through
        // to the underlying `stage-hit` play/pause toggle surface.
        bar = bar
            .fill(Color::srgb(0x0B0F17).alpha(0.76))
            .linear_gradient(
                PI,
                [
                    (0.0, Color::srgb(0x0B0F17).alpha(0.18)),
                    (0.35, Color::srgb(0x0B0F17).alpha(0.72)),
                    (1.0, Color::srgb(0x0B0F17).alpha(0.92)),
                ],
            )
            .hit()
            .on_press(TxHandler::from_erased(|_, tx| tx.live_only()));
    } else {
        bar = bar
            .fill(c.pal.surface_bg)
            .border_sides([1.0, 0.0, 0.0, 0.0], c.pal.border);
    }

    c.parts.apply_part(VideoPlayerPart::ControlBar, bar, c.theme)
}

/// Builds the root keyboard shortcut handler attached to the player container.
pub(crate) fn build_player_key_handler(
    store: antd_primitives::store::WidgetStore,
    scope: String,
    key: String,
    callbacks: ControlCallbacks,
) -> KeyHandler {
    KeyHandler::from_erased(move |mut sa, ev: &rune::KeyEvent, tx: &mut Tx| {
        let ctrl =
            super::state::VideoPlayerController::new(store.clone(), scope.clone(), key.clone());
        let before = ctrl.snapshot();
        let handled = ctrl.handle_key(ev, tx);
        if handled {
            let after = ctrl.snapshot();
            if let (Some(b), Some(a)) = (before, after) {
                if b.playing != a.playing
                    && let Some(f) = &callbacks.on_play_toggle
                {
                    f(sa.reborrow(), a.playing, tx);
                }
                if (b.time - a.time).abs() > 1e-3
                    && let Some(f) = &callbacks.on_seek
                {
                    f(sa.reborrow(), a.time, tx);
                }
                if b.muted != a.muted
                    && let Some(f) = &callbacks.on_mute_change
                {
                    f(sa.reborrow(), a.muted, tx);
                }
                if (b.volume - a.volume).abs() > 1e-3
                    && let Some(f) = &callbacks.on_volume_change
                {
                    f(sa.reborrow(), a.volume, tx);
                }
                if b.looping != a.looping
                    && let Some(f) = &callbacks.on_loop_change
                {
                    f(sa.reborrow(), a.looping, tx);
                }
                if b.fullscreen != a.fullscreen
                    && let Some(f) = &callbacks.on_fullscreen_change
                {
                    f(sa.reborrow(), a.fullscreen, tx);
                }
                if b.active_subtitle_id != a.active_subtitle_id
                    && let Some(f) = &callbacks.on_subtitle_change
                {
                    f(sa, a.active_subtitle_id, tx);
                }
            }
            true
        } else {
            if matches!(ev.key, Key::Escape) {
                tx.live_only();
            }
            false
        }
    })
}
