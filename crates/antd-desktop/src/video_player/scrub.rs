//! Zero-drift timeline scrub bar and out-of-flow `PopupFrame` hover preview card for
//! [`VideoPlayer`](super::VideoPlayer).

use rune::{
    Anim, BoolHandler, Color, Cursor, Drag, DragHandler, El, Phase, Player, PointerEvent,
    PointerHandler, Spring, StepHandler, SurfaceFit, TextStyle, Tx, ValueHandler, col, el, row,
    text,
};

use antd_primitives::primitives::{ConcentricRing, PopupFrame};

use super::VideoPlayerPart;
use super::controls::ControlsContext;
use super::state::{
    VideoPlayerStoreState, VideoPopupKind, clamp_seek_time, find_active_chapter,
    format_video_time, state_store_key,
};

/// Builds the interactive scrub bar with chapter notches, fixed-topology hover anchor,
/// zero-drift drag (`Phase::Down` save + `Escape` rollback), and `ConcentricRing` thumb.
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
                        .grow(progress)
                        .flex_basis(0.0)
                        .min_w(0.0)
                        .h(track_h)
                        .radius(track_h * 0.5)
                        .fill(if progress > 0.0005 {
                            c.pal.track_fill
                        } else {
                            Color::TRANSPARENT
                        }),
                )
                .child(
                    el().grow((1.0 - progress).max(0.0))
                        .flex_basis(0.0)
                        .min_w(0.0)
                        .h(track_h),
                ),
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
                    .child(el().grow(frac).flex_basis(0.0).min_w(0.0).h(track_h))
                    .child(
                        el().w(2.0)
                            .h(track_h)
                            .fill(c.pal.surface_bg.alpha(0.85))
                            .shrink_by(0.0),
                    )
                    .child(
                        el().grow((1.0 - frac).max(0.0))
                            .flex_basis(0.0)
                            .min_w(0.0)
                            .h(track_h),
                    ),
            );
        }
    }

    // Fixed-topology hover hairline + zero-width PopupFrame anchor positioned along the rail.
    let hover_active = !c.disabled && c.store_state.hover_time.is_some() && duration > 0.0;
    let h_frac = c
        .store_state
        .hover_time
        .filter(|_| duration > 0.0)
        .map_or(progress, |ht| (ht / duration).clamp(0.0, 1.0) as f32);
    let hover_anchor = el()
        .key(format!("{}/scrub-hover-anchor", c.key))
        .pin(Some(-1.0), Some(0.0), None, Some(0.0))
        .w(2.0)
        .a11y_hidden()
        .inert()
        .frame_motion(Anim::INSTANT);
    let hover_line = el()
        .key(format!("{}/scrub-hover-line", c.key))
        .pin(Some(-1.0), Some(3.0), None, None)
        .w(2.0)
        .h(bar_h - 6.0)
        .radius(1.0)
        .fill(if hover_active {
            c.pal.fg.alpha(0.75)
        } else {
            Color::TRANSPARENT
        })
        .a11y_hidden()
        .inert()
        .frame_motion(Anim::INSTANT);
    track_layers = track_layers.child(
        row()
            .key(format!("{}/scrub-hover-layer", c.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .a11y_hidden()
            .inert()
            .child(el().grow(h_frac).flex_basis(0.0).min_w(0.0).h_full())
            .child(
                el().w(0.0)
                    .h_full()
                    .frame_motion(Anim::INSTANT)
                    .child(hover_anchor)
                    .child(hover_line),
            )
            .child(
                el().grow((1.0 - h_frac).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full(),
            ),
    );

    // Anti-aliased ConcentricRing scrub thumb positioned proportionally along the rail.
    let thumb_ring_color = if interactive {
        c.pal.knob_ring
    } else {
        c.pal.fg_muted.alpha(0.45)
    };
    let thumb = ConcentricRing::new(thumb_d, thumb_ring_t, thumb_ring_color, c.pal.knob_inner)
        .key(format!("{}/scrub-thumb", c.key))
        .build()
        .pin(Some(-thumb_d * 0.5), Some((bar_h - thumb_d) * 0.5), None, None)
        .a11y_hidden()
        .inert()
        .frame_motion(Anim::INSTANT);
    track_layers = track_layers.child(
        row()
            .key(format!("{}/scrub-thumb-row", c.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .a11y_hidden()
            .inert()
            .child(el().grow(progress).flex_basis(0.0).min_w(0.0).h_full())
            .child(el().w(0.0).h_full().frame_motion(Anim::INSTANT).child(thumb))
            .child(
                el().grow((1.0 - progress).max(0.0))
                    .flex_basis(0.0)
                    .min_w(0.0)
                    .h_full(),
            ),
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

        // Hover tracking for out-of-flow preview popup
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
                let dur = p_d
                    .duration()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(duration);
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
                        let inside = d.x >= 0.0
                            && d.x <= d.w.max(1.0)
                            && d.y >= 0.0
                            && d.y <= d.h.max(1.0);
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
            let dur = p_s
                .duration()
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(duration);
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

/// Pushes an out-of-flow `PopupFrame` hover preview card anchored above `scrub-hover-anchor`.
///
/// Rendering through `cx.push_popup(...)` guarantees zero layout shift (`Δy == 0`) on
/// `control-bar`, `scrub`, `timecode`, and `filmstrip` in both Docked and Overlay modes.
pub(crate) fn push_hover_preview_popup(c: &ControlsContext<'_>) {
    if c.disabled || c.is_live || c.store_state.active_popup != VideoPopupKind::None {
        return;
    }
    let Some(hover_t) = c.store_state.hover_time else {
        return;
    };
    let Some(player) = c.player else {
        return;
    };
    let Some(duration) = player.duration().filter(|d| d.is_finite() && *d > 0.0) else {
        return;
    };
    let norm = (hover_t / duration).clamp(0.0, 1.0) as f32;
    let chapter = find_active_chapter(c.chapters, hover_t);

    let thumb_pixels = c.store_state.filmstrip.as_ref().and_then(|strip| {
        if strip.is_empty() {
            return None;
        }
        let idx = ((norm * strip.len() as f32).floor() as usize).min(strip.len() - 1);
        strip.frame(idx).and_then(|f| f.is_ready().then(|| f.pixels().clone()))
    });

    let mut content = col().gap(3.0).items_center();

    if let Some(px) = thumb_pixels {
        content = content.child(
            el().w(120.0)
                .h(68.0)
                .radius(4.0)
                .fill(Color::srgb(0x0B0F17))
                .clip_soft(0.0)
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    }

    content = content.child(
        text(format_video_time(hover_t))
            .font(c.theme.font_tabular(11.5))
            .color(Color::WHITE),
    );
    if let Some(ch) = chapter {
        content = content.child(
            text(ch.title.clone())
                .font(TextStyle::new(11.0, 500.0).lh(14.0))
                .color(Color::srgb(0xCBD5E1))
                .max_w(136.0)
                .truncate(),
        );
    }

    let web_cpu_dock = super::local_media::is_web_software_cpu_video(
        cfg!(target_arch = "wasm32"),
        c.cx.renderer_kind(),
        c.cx.render_tier(),
    );
    let (preview_placement, preview_gap) =
        super::local_media::resolve_hover_preview_placement(web_cpu_dock);
    let pop = PopupFrame::new(
        format!("{}/preview-card", c.key),
        format!("{}/scrub-hover-anchor", c.key),
    )
    .placement(preview_placement)
    .gap(preview_gap)
    .bg(Color::srgb(0x0F172A))
    .border(1.0, Color::WHITE.alpha(0.18))
    .radius(6.0)
    .padding(5.0)
    .arrow(!web_cpu_dock)
    .role("status")
    .label(c.loc.preview_aria.clone())
    .no_focus_return()
    .motion(false)
    .child(content)
    .build(c.cx)
    .inert()
    .a11y_hidden()
    .frame_motion(Anim::INSTANT);

    c.cx.push_popup(c.parts.apply_part(VideoPlayerPart::PreviewCard, pop, c.theme));
}
