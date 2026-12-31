//! Off-UI-thread `rune::Thumbnails` filmstrip timeline for [`VideoPlayer`](super::VideoPlayer).

use rune::{Anim, BoolHandler, Color, Cursor, El, Spring, SurfaceFit, TxHandler, el, row, text};

use super::VideoPlayerPart;
use super::controls::ControlsContext;
use super::state::{VideoPlayerStoreState, format_video_time, state_store_key};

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
            .cursor(if c.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            })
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

        if c.disabled {
            tile = tile.disabled(true);
        } else {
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
                let mut changed = false;
                st_h.update_in_place_silent::<VideoPlayerStoreState>(
                    &sc_h,
                    &sk_h,
                    VideoPlayerStoreState::default,
                    |s| {
                        if inside {
                            if s.hover_time.is_none_or(|ht| (ht - t).abs() >= 1e-3) {
                                s.hover_time = Some(t);
                                s.hover_norm = (t / dur_h).clamp(0.0, 1.0) as f32;
                                changed = true;
                            }
                        } else if s.hover_time.is_some_and(|ht| (ht - t).abs() < 1e-3) {
                            s.hover_time = None;
                            changed = true;
                        }
                    },
                );
                if changed {
                    tx.instant();
                } else {
                    tx.live_only();
                }
            }));
        }

        tiles = tiles.child(tile);
    }

    Some(c.parts.apply_part(VideoPlayerPart::Filmstrip, tiles, c.theme))
}
