//! Transport control bar, zero-drift timeline scrub bar, volume slider, filmstrip strip, and
//! `PopupFrame` selector menus (Speed, Subtitles, Audio Tracks, Chapters, Aspect Fit) for
//! [`VideoPlayer`](super::VideoPlayer).

use std::f32::consts::PI;
use std::rc::Rc;

use rune::{
    Anim, BoolHandler, Color, Cursor, Drag, DragHandler, El, HasPopup, Key, KeyHandler, Phase,
    Player, PointerEvent, PointerHandler, Spring, StepHandler, SurfaceFit, TextStyle, Tx,
    TxHandler, ValueHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::host::{FileDialogOptions, FileFilter, HostState};
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{
    ConcentricRing, MenuRow, MenuRowPalette, PartModifiers, PopupDismiss, PopupFrame,
    PopupWidthMode,
};
use antd_tokens::theme::AntTheme;
use antd_tokens::types::{Placement, alpha_over, contrast_ratio, hex};

use crate::locale::VideoPlayerLocale;

use super::state::{
    VideoChapter, VideoPlayerStoreState, VideoPopupKind, clamp_seek_time, find_active_chapter,
    format_rate_label, format_video_time, state_store_key,
};
use super::{
    VideoAudioTrackChangeFn, VideoChapterSelectFn, VideoControlsLayout, VideoFitChangeFn,
    VideoFullscreenChangeFn, VideoLoopChangeFn, VideoMuteChangeFn, VideoPlayToggleFn,
    VideoPlayerPart, VideoRateChangeFn, VideoSeekFn, VideoSourceOpenFn, VideoSubtitleChangeFn,
    VideoVolumeChangeFn,
};

pub(crate) const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv", "avi", "ts"];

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

/// Builds the interactive scrub bar with chapter notches, hover preview tracking, zero-drift drag,
/// and `ConcentricRing` thumb.
pub(crate) fn build_scrub_bar(c: &ControlsContext<'_>) -> El {
    let player = c.player;
    let duration = player
        .and_then(|p| p.duration())
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(0.0);
    let current_time = c
        .store_state
        .scrub_target
        .unwrap_or_else(|| player.map_or(0.0, Player::time))
        .clamp(0.0, duration.max(0.0));
    let progress = if duration > 0.0 {
        (current_time / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let interactive = !c.disabled && !c.is_live && player.is_some() && duration > 0.0;
    let step = if duration > 0.0 {
        (duration / 20.0).clamp(0.1, 5.0)
    } else {
        1.0
    };

    let track_h = 4.0_f32;
    let bar_h = 18.0_f32;
    let thumb_d = 12.0_f32;
    let thumb_ring_t = 2.5_f32;

    let value_text = if duration > 0.0 {
        format!(
            "{} / {}",
            format_video_time(current_time),
            format_video_time(duration)
        )
    } else {
        format_video_time(current_time)
    };

    // Hover indicator & floating preview card when hovering over the scrub bar.
    let mut track_layers = el()
        .key(format!("{}/scrub-layers", c.key))
        .w_full()
        .h(bar_h)
        .child(
            // Unfilled rail
            el().key(format!("{}/scrub-rail", c.key))
                .pin(Some(0.0), Some((bar_h - track_h) * 0.5), Some(0.0), None)
                .h(track_h)
                .radius(track_h * 0.5)
                .fill(c.pal.track_bg)
                .a11y_hidden()
                .inert(),
        )
        .child(
            // Filled progress bar (percent width via flex row)
            row()
                .key(format!("{}/scrub-fill-row", c.key))
                .pin(Some(0.0), Some((bar_h - track_h) * 0.5), Some(0.0), None)
                .h(track_h)
                .a11y_hidden()
                .inert()
                .child(
                    el().key(format!("{}/scrub-fill", c.key))
                        .grow(progress.max(0.0001))
                        .h(track_h)
                        .radius(track_h * 0.5)
                        .fill(if progress > 0.0005 {
                            c.pal.track_fill
                        } else {
                            Color::TRANSPARENT
                        }),
                )
                .child(el().grow((1.0 - progress).max(0.0001)).h(track_h)),
        );

    // Chapter notch markers along the scrub rail.
    if duration > 0.0 && !c.chapters.is_empty() {
        for (idx, ch) in c.chapters.iter().enumerate() {
            if ch.start_secs <= 0.05 || ch.start_secs >= duration - 0.05 {
                continue;
            }
            let frac = (ch.start_secs / duration).clamp(0.01, 0.99) as f32;
            track_layers = track_layers.child(
                row()
                    .key(format!("{}/ch-mark-{idx}", c.key))
                    .pin(Some(0.0), Some((bar_h - track_h) * 0.5), Some(0.0), None)
                    .h(track_h)
                    .a11y_hidden()
                    .inert()
                    .child(el().grow(frac).h(track_h))
                    .child(
                        el().w(2.0)
                            .h(track_h)
                            .fill(c.pal.surface_bg.alpha(0.85))
                            .shrink_by(0.0),
                    )
                    .child(el().grow((1.0 - frac).max(0.001)).h(track_h)),
            );
        }
    }

    // Hover hairline indicator
    if let Some(hover_t) = c.store_state.hover_time
        && duration > 0.0
    {
        let h_frac = (hover_t / duration).clamp(0.0, 1.0) as f32;
        track_layers = track_layers.child(
            row()
                .key(format!("{}/scrub-hover-line", c.key))
                .pin(Some(0.0), Some(3.0), Some(0.0), None)
                .h(bar_h - 6.0)
                .a11y_hidden()
                .inert()
                .child(el().grow(h_frac.max(0.0001)).h(1.0))
                .child(
                    el().w(2.0)
                        .h(bar_h - 6.0)
                        .radius(1.0)
                        .fill(c.pal.fg.alpha(0.75))
                        .shrink_by(0.0),
                )
                .child(el().grow((1.0 - h_frac).max(0.0001)).h(1.0)),
        );
    }

    // Anti-aliased ConcentricRing scrub thumb positioned proportionally along the rail.
    let thumb_ring_color = if interactive {
        c.pal.knob_ring
    } else {
        c.pal.fg_muted.alpha(0.45)
    };
    let thumb = ConcentricRing::new(thumb_d, thumb_ring_t, thumb_ring_color, c.pal.knob_inner)
        .key(format!("{}/scrub-thumb", c.key))
        .build()
        .a11y_hidden()
        .inert();
    track_layers = track_layers.child(
        row()
            .key(format!("{}/scrub-thumb-row", c.key))
            .pin(Some(0.0), Some((bar_h - thumb_d) * 0.5), Some(0.0), None)
            .h(thumb_d)
            .center_y()
            .a11y_hidden()
            .inert()
            .child(el().grow(progress.max(0.0001)).h(1.0))
            .child(thumb.shrink_by(0.0))
            .child(el().grow((1.0 - progress).max(0.0001)).h(1.0)),
    );

    let mut scrub = el()
        .key(format!("{}/scrub", c.key))
        .role("slider")
        .label(c.loc.seek_aria.clone())
        .range_value(current_time, 0.0, duration.max(1e-6))
        .range_step(step)
        .a11y_value(value_text)
        .w_full()
        .h(bar_h)
        .focusable(interactive)
        .keyboard_focus_only()
        .motion(Spring::NONE)
        .child(track_layers);

    if interactive {
        let p = player.expect("interactive implies player").clone();
        let store = c.cx.store().clone();
        let scope = c.scope.to_owned();
        let skey = state_store_key(c.key);

        // Hover tracking for preview popup
        let (st_m, sc_m, sk_m, dur_m) = (store.clone(), scope.clone(), skey.clone(), duration);
        scrub = scrub
            .cursor(Cursor::Pointer)
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, tx: &mut Tx| {
                    let w = ev.w.max(1.0);
                    let inside = ev.x >= 0.0 && ev.x <= w && ev.y >= 0.0 && ev.y <= ev.h.max(1.0);
                    if !inside {
                        tx.live_only();
                        return;
                    }
                    let norm = (ev.x / w).clamp(0.0, 1.0);
                    let target = f64::from(norm) * dur_m;
                    let mut changed = false;
                    st_m.update_in_place_silent::<VideoPlayerStoreState>(
                        &sc_m,
                        &sk_m,
                        VideoPlayerStoreState::default,
                        |s| {
                            if s.hover_time.is_none_or(|prev| (prev - target).abs() > 0.04) {
                                s.hover_time = Some(target);
                                s.hover_norm = norm;
                                changed = true;
                            }
                        },
                    );
                    if changed {
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                },
            ));

        let (st_h, sc_h, sk_h) = (store.clone(), scope.clone(), skey.clone());
        scrub = scrub.on_hover_change_handler(BoolHandler::from_erased(move |_, inside, tx| {
            if !inside {
                let mut cleared = false;
                st_h.update_in_place_silent::<VideoPlayerStoreState>(
                    &sc_h,
                    &sk_h,
                    VideoPlayerStoreState::default,
                    |s| {
                        if s.hover_time.is_some() && s.scrub_target.is_none() {
                            s.hover_time = None;
                            cleared = true;
                        }
                    },
                );
                if cleared {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            } else {
                tx.live_only();
            }
        }));

        // Zero-drift drag scrubbing: Phase::Down saves start time in d.data; Move uses seek_fast;
        // Escape restores saved start time; Up commits exact seek.
        let (st_d, sc_d, sk_d, p_d, cb_d) = (
            store.clone(),
            scope.clone(),
            skey.clone(),
            p.clone(),
            c.callbacks.on_seek.clone(),
        );
        scrub = scrub.on_drag_handler(DragHandler::from_erased(
            move |sa, d: &mut Drag, tx: &mut Tx| {
                let dur = p_d.duration().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(duration);
                if dur <= 0.0 {
                    return;
                }
                let norm = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
                let target = f64::from(norm) * dur;
                match d.phase {
                    Phase::Down => {
                        d.data = p_d.time() as f32;
                        st_d.update_in_place::<VideoPlayerStoreState>(
                            &sc_d,
                            &sk_d,
                            VideoPlayerStoreState::default,
                            |s| {
                                s.scrub_target = Some(target);
                                s.hover_time = Some(target);
                                s.hover_norm = norm;
                            },
                        );
                        p_d.seek_fast(target);
                        tx.instant();
                    }
                    Phase::Move => {
                        st_d.update_in_place::<VideoPlayerStoreState>(
                            &sc_d,
                            &sk_d,
                            VideoPlayerStoreState::default,
                            |s| {
                                s.scrub_target = Some(target);
                                s.hover_time = Some(target);
                                s.hover_norm = norm;
                            },
                        );
                        p_d.seek_fast(target);
                        tx.instant();
                    }
                    Phase::Up => {
                        let final_t = if d.cancelled() {
                            clamp_seek_time(f64::from(d.data), Some(dur))
                        } else {
                            clamp_seek_time(target, Some(dur))
                        };
                        let inside = d.x >= 0.0 && d.x <= d.w.max(1.0) && d.y >= 0.0 && d.y <= d.h.max(1.0);
                        st_d.update_in_place::<VideoPlayerStoreState>(
                            &sc_d,
                            &sk_d,
                            VideoPlayerStoreState::default,
                            |s| {
                                s.scrub_target = None;
                                if !inside {
                                    s.hover_time = None;
                                }
                            },
                        );
                        p_d.seek(final_t);
                        if !d.cancelled()
                            && let Some(cb) = &cb_d
                        {
                            cb(sa, final_t, tx);
                        }
                    }
                }
            },
        ));

        // Assistive technology Step / SetValue handlers
        let (p_s, cb_s) = (p.clone(), c.callbacks.on_seek.clone());
        scrub = scrub.on_step_handler(StepHandler::from_erased(move |sa, delta, tx| {
            let dur = p_s.duration().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(duration);
            if dur > 0.0 {
                let next = (p_s.time() + f64::from(delta) * step).clamp(0.0, dur);
                p_s.seek(next);
                if let Some(cb) = &cb_s {
                    cb(sa, next, tx);
                }
            }
        }));

        let (p_v, cb_v) = (p.clone(), c.callbacks.on_seek.clone());
        scrub = scrub.on_set_value_handler(ValueHandler::from_erased(move |sa, val, tx| {
            let next = clamp_seek_time(val, p_v.duration().or(Some(duration)));
            p_v.seek(next);
            if let Some(cb) = &cb_v {
                cb(sa, next, tx);
            }
        }));
    } else {
        scrub = scrub.disabled(true);
    }

    c.parts.apply_part(VideoPlayerPart::ScrubBar, scrub, c.theme)
}

/// Builds the floating hover preview card positioned above the scrub bar when hovering a timestamp.
pub(crate) fn build_hover_preview_card(c: &ControlsContext<'_>) -> Option<El> {
    let hover_t = c.store_state.hover_time?;
    let player = c.player?;
    let duration = player.duration().filter(|d| d.is_finite() && *d > 0.0)?;
    let norm = (hover_t / duration).clamp(0.0, 1.0) as f32;
    let chapter = find_active_chapter(c.chapters, hover_t);

    let thumb_pixels = c.store_state.filmstrip.as_ref().and_then(|strip| {
        if strip.is_empty() {
            return None;
        }
        let idx = ((norm * strip.len() as f32).floor() as usize).min(strip.len() - 1);
        strip.frame(idx).and_then(|f| f.is_ready().then(|| f.pixels().clone()))
    });

    let mut card = col()
        .key(format!("{}/preview-card", c.key))
        .role("status")
        .label(c.loc.preview_aria.clone())
        .padding(4.0)
        .gap(3.0)
        .radius(6.0)
        .fill(Color::srgb(0x0F172A))
        .border(1.0, Color::WHITE.alpha(0.18))
        .items_center()
        .inert()
        .motion(Spring::NONE);

    if let Some(px) = thumb_pixels {
        card = card.child(
            el().w(120.0)
                .h(68.0)
                .radius(4.0)
                .fill(Color::BLACK)
                .clip_soft(0.0)
                .pixels_fit(&px, SurfaceFit::Fill),
        );
    }

    card = card.child(
        text(format_video_time(hover_t))
            .font(c.theme.font_tabular(11.5))
            .color(Color::WHITE),
    );
    if let Some(ch) = chapter {
        card = card.child(
            text(ch.title.clone())
                .font(TextStyle::new(11.0, 500.0).lh(14.0))
                .color(Color::srgb(0xCBD5E1))
                .max_w(136.0)
                .truncate(),
        );
    }

    let card = c.parts.apply_part(VideoPlayerPart::PreviewCard, card, c.theme);
    let left_grow = norm.clamp(0.02, 0.98);
    let right_grow = (1.0 - left_grow).max(0.02);

    Some(
        row()
            .key(format!("{}/preview-row", c.key))
            .w_full()
            .px(8.0)
            .inert()
            .child(el().grow(left_grow))
            .child(card.shrink_by(0.0))
            .child(el().grow(right_grow)),
    )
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
                            apply_volume(&p_d, &store_d, &scope_d, &skey_d, target, &mut sa, &cb_vol, &cb_mute, tx);
                            tx.instant();
                        }
                        Phase::Move => {
                            apply_volume(&p_d, &store_d, &scope_d, &skey_d, target, &mut sa, &cb_vol, &cb_mute, tx);
                            tx.instant();
                        }
                        Phase::Up => {
                            let final_v = if d.cancelled() { d.data } else { target };
                            apply_volume(&p_d, &store_d, &scope_d, &skey_d, final_v, &mut sa, &cb_vol, &cb_mute, tx);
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
            vol_slider = vol_slider.on_step_handler(StepHandler::from_erased(move |mut sa, delta, tx| {
                let cur = if p_st.muted() { 0.0 } else { p_st.volume() };
                let next = (cur + delta as f32 * 0.05).clamp(0.0, 1.0);
                apply_volume(&p_st, &store_st, &scope_st, &skey_st, next, &mut sa, &cb_v_st, &cb_m_st, tx);
            }));

            let (p_sv, store_sv, scope_sv, skey_sv, cb_v_sv, cb_m_sv) = (
                p,
                store,
                scope,
                skey,
                c.callbacks.on_volume_change.clone(),
                c.callbacks.on_mute_change.clone(),
            );
            vol_slider = vol_slider.on_set_value_handler(ValueHandler::from_erased(move |mut sa, val, tx| {
                let next = (val as f32).clamp(0.0, 1.0);
                apply_volume(&p_sv, &store_sv, &scope_sv, &skey_sv, next, &mut sa, &cb_v_sv, &cb_m_sv, tx);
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

/// Builds the full transport control bar (Overlay or Docked) and pushes any active selector
/// popup into `cx.push_popup(...)`.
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
        let dur_opt = player.and_then(|p| p.duration()).filter(|d| d.is_finite() && *d > 0.0);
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
                    let opts = FileDialogOptions::new()
                        .title(dialog_title.clone())
                        .multiple(false)
                        .filter(FileFilter::new("Video", VIDEO_EXTENSIONS.iter().copied()));
                    let st_cb = st_open.clone();
                    let sc_cb = sc_open.clone();
                    let sk_cb = sk_open.clone();
                    let cb_cb = cb_open.clone();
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
                                st_cb.update_in_place::<VideoPlayerStoreState>(
                                    &sc_cb,
                                    &sk_cb,
                                    VideoPlayerStoreState::default,
                                    |s| {
                                        s.local_override_source =
                                            Some(rune::MediaSource::File(path.clone()));
                                        s.local_override_title = title;
                                        s.active_popup = VideoPopupKind::None;
                                    },
                                );
                                if let Some(f) = &cb_cb
                                    && let HostState::Access(sa) = hs
                                {
                                    f(sa, path, tx);
                                }
                            }
                        }),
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

    // Push any active floating selector popup into UiCtx's overlay collector.
    push_active_popup(
        c,
        &speed_trigger_key,
        &sub_trigger_key,
        &audio_trigger_key,
        &ch_trigger_key,
        &fit_trigger_key,
        &audio_tracks,
    );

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
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(if c.pal.is_overlay { 8.0 } else { 8.0 })
        .gap(4.0);

    if let Some(preview) = build_hover_preview_card(c) {
        bar = bar.child(preview);
    }
    if !c.is_live {
        bar = bar.child(build_scrub_bar(c));
    }
    bar = bar.child(actions_row);

    if c.pal.is_overlay {
        bar = bar
            .fill(Color::srgb(0x0B0F17).alpha(0.76))
            .linear_gradient(
                PI,
                [
                    (0.0, Color::srgb(0x0B0F17).alpha(0.18)),
                    (0.35, Color::srgb(0x0B0F17).alpha(0.72)),
                    (1.0, Color::srgb(0x0B0F17).alpha(0.92)),
                ],
            );
    } else {
        bar = bar
            .fill(c.pal.surface_bg)
            .border_sides([1.0, 0.0, 0.0, 0.0], c.pal.border);
    }

    c.parts.apply_part(VideoPlayerPart::ControlBar, bar, c.theme)
}

/// Pushes the active selector menu (`PopupFrame` + `PopupDismiss` + `MenuRow`) into `cx.push_popup`.
#[allow(clippy::too_many_arguments)]
fn push_active_popup(
    c: &ControlsContext<'_>,
    speed_key: &str,
    sub_key: &str,
    audio_key: &str,
    ch_key: &str,
    fit_key: &str,
    audio_tracks: &[rune::AudioTrackInfo],
) {
    let kind = c.store_state.active_popup;
    if kind == VideoPopupKind::None {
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
                            .font(TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0))
                            .color(pal.resolved_fg(selected)),
                    )
                    .child(if selected {
                        AntIcon::new(&core_icons::CHECK)
                            .size(12.0)
                            .color(c.theme.primary.base)
                            .build(c.cx)
                    } else {
                        el().w(12.0).h(12.0)
                    })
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
                            .font(TextStyle::new(12.5, if off_selected { 600.0 } else { 400.0 }).lh(18.0))
                            .color(off_pal.resolved_fg(off_selected)),
                    )
                    .child(if off_selected {
                        AntIcon::new(&core_icons::CHECK)
                            .size(12.0)
                            .color(c.theme.primary.base)
                            .build(c.cx)
                    } else {
                        el().w(12.0).h(12.0)
                    })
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
                let selected = c.store_state.active_subtitle_id.as_deref() == Some(b.user_id.as_str());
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
                                .font(TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0))
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(if selected {
                            AntIcon::new(&core_icons::CHECK)
                                .size(12.0)
                                .color(c.theme.primary.base)
                                .build(c.cx)
                        } else {
                            el().w(12.0).h(12.0)
                        })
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
                                .font(TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0))
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(if selected {
                            AntIcon::new(&core_icons::CHECK)
                                .size(12.0)
                                .color(c.theme.primary.base)
                                .build(c.cx)
                        } else {
                            el().w(12.0).h(12.0)
                        })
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
                                .font(TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0))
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
                                .font(TextStyle::new(12.5, if selected { 600.0 } else { 400.0 }).lh(18.0))
                                .color(pal.resolved_fg(selected)),
                        )
                        .child(if selected {
                            AntIcon::new(&core_icons::CHECK)
                                .size(12.0)
                                .color(c.theme.primary.base)
                                .build(c.cx)
                        } else {
                            el().w(12.0).h(12.0)
                        })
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

    let popup_gap = if c.is_live { 8.0 } else { 28.0 };
    let popup = PopupFrame::new(popup_key, anchor_key)
        .placement(Placement::TopRight)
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

/// Builds the optional off-UI-thread filmstrip thumbnail timeline below the control bar.
pub(crate) fn build_filmstrip(c: &ControlsContext<'_>) -> Option<El> {
    let strip = c.store_state.filmstrip.as_ref()?;
    if strip.is_empty() {
        return None;
    }
    let player = c.player?;
    let duration = player.duration().filter(|d| d.is_finite() && *d > 0.0)?;
    let cur_t = c.store_state.scrub_target.unwrap_or_else(|| player.time());
    let active_idx = ((cur_t / duration).clamp(0.0, 0.9999) * strip.len() as f64) as usize;

    let strip_h = if c.compact { 52.0 } else { 76.0 };
    let mut tiles = row()
        .key(format!("{}/filmstrip", c.key))
        .role("group")
        .label(c.loc.filmstrip_aria.clone())
        .w_full()
        .h(strip_h)
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .fill(c.theme.color_bg_layout)
        .border_sides([1.0, 0.0, 0.0, 0.0], c.theme.color_border_secondary);

    let store = c.cx.store().clone();
    let scope = c.scope.to_owned();
    let skey = state_store_key(c.key);

    for (idx, frame) in strip.frames().iter().enumerate() {
        let t = frame.requested_time();
        let active = idx == active_idx;
        let ts_text = format_video_time(t);
        let label = c.loc.format_seek_to(&ts_text);
        let mut tile = el()
            .key(format!("{}/filmstrip-tile-{idx}", c.key))
            .role("button")
            .label(label)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .radius(5.0)
            .fill(Color::srgb(0x0B0F17))
            .border(
                if active { 2.0 } else { 1.0 },
                if active {
                    c.theme.primary.base
                } else {
                    c.theme.color_border_secondary
                },
            )
            .clip_soft(0.0)
            .cursor(Cursor::Pointer)
            .focusable(!c.disabled)
            .keyboard_focus_only()
            .press_on_return()
            .motion(Spring::NONE)
            .hover_motion(Anim::INSTANT, Anim::INSTANT);

        // Always attach `pixels_fit(frame.pixels())` so Rune's native Pixels observer wakes the
        // window the moment each background thumbnail lands without changing tree topology.
        tile = tile.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(frame.pixels(), SurfaceFit::Fit)
                .a11y_hidden()
                .inert(),
        );
        if frame.is_ready() {
            tile = tile.child(
                el().pin(None, None, Some(4.0), Some(3.0))
                    .px(4.0)
                    .py(1.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x0B0F17).alpha(0.84))
                    .a11y_hidden()
                    .inert()
                    .child(
                        text(ts_text)
                            .font(c.theme.font_tabular(9.5))
                            .color(Color::WHITE),
                    ),
            );
        } else {
            tile = tile.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .a11y_hidden()
                    .inert()
                    .child(
                        text(ts_text)
                            .font(c.theme.font_tabular(10.5))
                            .color(Color::srgb(0xCBD5E1)),
                    ),
            );
        }

        if active {
            tile = tile.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(2.5)
                    .fill(Color::WHITE)
                    .a11y_hidden()
                    .inert(),
            );
        }

        if !c.disabled {
            let p_c = player.clone();
            let cb_seek = c.callbacks.on_seek.clone();
            tile = tile.on_press(TxHandler::from_erased(move |sa, tx| {
                p_c.seek(t);
                if let Some(f) = &cb_seek {
                    f(sa, t, tx);
                }
            }));

            let (st_h, sc_h, sk_h, dur_h) = (store.clone(), scope.clone(), skey.clone(), duration);
            tile = tile.on_hover_change_handler(BoolHandler::from_erased(move |_, inside, tx| {
                st_h.update_in_place_silent::<VideoPlayerStoreState>(
                    &sc_h,
                    &sk_h,
                    VideoPlayerStoreState::default,
                    |s| {
                        if inside {
                            s.hover_time = Some(t);
                            s.hover_norm = (t / dur_h).clamp(0.0, 1.0) as f32;
                        } else if s.hover_time.is_some_and(|ht| (ht - t).abs() < 1e-3) {
                            s.hover_time = None;
                        }
                    },
                );
                tx.instant();
            }));
        }

        tiles = tiles.child(tile);
    }

    Some(c.parts.apply_part(VideoPlayerPart::Filmstrip, tiles, c.theme))
}

/// Builds the root keyboard shortcut handler attached to the player container.
pub(crate) fn build_player_key_handler(
    store: antd_primitives::store::WidgetStore,
    scope: String,
    key: String,
    callbacks: ControlCallbacks,
) -> KeyHandler {
    KeyHandler::from_erased(move |mut sa, ev: &rune::KeyEvent, tx: &mut Tx| {
        let ctrl = super::state::VideoPlayerController::new(store.clone(), scope.clone(), key.clone());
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
