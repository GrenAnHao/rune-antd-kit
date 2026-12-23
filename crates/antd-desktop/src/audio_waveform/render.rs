use rune::{
    Align, Color, Cursor, El, Shape, TxHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::plot::{
    AxisConfig, AxisRange, AxisUnit, ChannelLane, CursorOverlayLayer, GridLayer, GridStyle,
    PlotBounds, PlotCanvas, PlotController, PlotDragMode, PlotInteraction, PlotLayerEntry,
    PlotRegion, PlotTheme, PlotViewport, RegionLayer, WaveformEnvelopeLayer, WaveformSource,
    WaveformStyle,
};
use antd_tokens::theme::AntTheme;

use crate::locale::DesktopLocale;

use super::{
    AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode, AudioWaveformPart,
    AudioWaveformSource,
};

#[derive(Clone, Copy, Debug, Default)]
struct InitSeeded;

#[derive(Clone, Copy, Debug, Default)]
struct UncontrolledPlaying(bool);

fn icon_glyph_btn(
    key: String,
    icon_el: El,
    aria: String,
    theme: &AntTheme,
    disabled: bool,
    on_press: impl Fn(rune::StateAccess<'_>, &mut rune::Tx) + 'static,
) -> El {
    let btn_sz = (theme.control_height - 6.0).clamp(22.0, 28.0);
    let mut b = el()
        .key(key)
        .role("button")
        .label(aria)
        .w(btn_sz)
        .h(btn_sz)
        .shrink_by(0.0)
        .radius(theme.border_radius_sm)
        .fill(theme.color_fill_tertiary)
        .center()
        .focusable(!disabled)
        .keyboard_focus_only()
        .cursor(if disabled { Cursor::NotAllowed } else { Cursor::Pointer })
        .opacity(if disabled { 0.45 } else { 1.0 })
        .child(icon_el);
    if !disabled {
        b = b
            .hover_fill(theme.color_fill_secondary)
            .press_fill(theme.color_fill)
            .on_press(TxHandler::from_erased(on_press));
    }
    b
}

fn play_pause_glyph(playing: bool, color: Color) -> El {
    let shape = if playing {
        Shape::with_capacity(2)
            .view_box(12.0, 12.0)
            .rounded_rect([2.0, 1.5, 3.0, 9.0], 0.8, color)
            .rounded_rect([7.0, 1.5, 3.0, 9.0], 0.8, color)
    } else {
        Shape::with_capacity(1)
            .view_box(12.0, 12.0)
            .fill(vec![[2.5, 1.5], [10.5, 6.0], [2.5, 10.5]], color)
    };
    el().w(12.0).h(12.0).inert().shape(shape)
}

pub(crate) fn build_audio_waveform(aw: AudioWaveform, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let dl = cx.locale_ext::<DesktopLocale>();
    let loc = &dl.audio_waveform;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let plot_theme = PlotTheme::from_ant(theme, aw.preset);

    let (is_live, channel_count, duration_secs) = match &aw.source {
        AudioWaveformSource::Static(channels) => {
            let max_d = channels
                .iter()
                .map(|c| c.x_range().max)
                .fold(0.0_f64, f64::max)
                .max(0.01);
            (false, channels.len(), max_d)
        }
        AudioWaveformSource::Live { ring, window_secs } => {
            (true, ring.channel_count(), (*window_secs).max(0.05))
        }
    };

    let init_vp = PlotViewport::new(AxisRange::new(0.0, duration_secs), AxisRange::new(-1.0, 1.0));
    let has_ext_ctrl = aw.controller.is_some();
    let ctrl = aw
        .controller
        .clone()
        .unwrap_or_else(|| PlotController::for_key(cx, &aw.key, init_vp));

    let seed_key = format!("{}::aw_seeded", aw.key);
    let first_mount = store.get::<InitSeeded>(&scope, &seed_key).is_none();
    if first_mount {
        store.set(&scope, &seed_key, InitSeeded);
        if !has_ext_ctrl {
            ctrl.set_viewport(init_vp);
        }
        ctrl.set_default_viewport(init_vp);
        if !is_live {
            if let Some(ph) = aw.playhead_secs.or(aw.default_playhead_secs) {
                ctrl.set_playhead(Some(ph));
            } else if !has_ext_ctrl && ctrl.playhead_x().is_none() {
                ctrl.set_playhead(Some(0.0));
            }
        }
        if let Some(sel) = aw.selection_secs.flatten().or(aw.default_selection_secs) {
            ctrl.set_selection(Some(sel));
        }
    }

    let bounds = if is_live {
        PlotBounds::default()
            .x_bounds(AxisRange::new(0.0, duration_secs))
            .x_span_limits(duration_secs * 0.05, duration_secs)
            .y_bounds(AxisRange::new(-1.0, 1.0))
            .y_span_limits(0.2, 2.0)
    } else {
        PlotBounds::default()
            .x_bounds(AxisRange::new(0.0, duration_secs))
            .x_span_limits((duration_secs / 2000.0).max(0.002), duration_secs)
            .y_bounds(AxisRange::new(-1.0, 1.0))
            .y_span_limits(0.2, 2.0)
    };
    ctrl.set_bounds(bounds);
    ctrl.set_default_viewport(init_vp);
    ctrl.set_units(AxisUnit::Timecode, AxisUnit::Plain);
    ctrl.set_playhead_tints_data(!is_live);

    if let Some(ph) = aw.playhead_secs {
        ctrl.set_playhead(Some(ph.clamp(0.0, duration_secs)));
    }
    if let Some(sel) = aw.selection_secs {
        ctrl.set_selection(sel);
    }

    let playing_key = format!("{}::aw_playing", aw.key);
    let is_playing = aw.playing.unwrap_or_else(|| {
        store
            .get::<UncontrolledPlaying>(&scope, &playing_key)
            .is_some_and(|p| p.0)
    });

    let wf_style = match aw.mode {
        AudioWaveformMode::Mirror => WaveformStyle::MirrorEnvelope,
        AudioWaveformMode::Bars => WaveformStyle::Bars {
            bar_width: aw.bar_width,
            bar_gap: aw.bar_gap,
            bar_radius: aw.bar_radius,
        },
        AudioWaveformMode::Line => WaveformStyle::Line { stroke_width: 1.5 },
    };

    let mut layers: Vec<PlotLayerEntry> = Vec::new();
    if aw.show_grid || (aw.channel_layout == AudioWaveformChannelLayout::Stacked && channel_count > 1) {
        let mut grid = GridLayer::new(
            format!("{}-grid", aw.key),
            if aw.show_grid {
                GridStyle::Standard {
                    x_lines: 5,
                    y_lines: if channel_count > 1 && aw.channel_layout == AudioWaveformChannelLayout::Stacked {
                        0
                    } else {
                        2
                    },
                }
            } else {
                GridStyle::None
            },
        );
        if aw.channel_layout == AudioWaveformChannelLayout::Stacked && channel_count > 1 {
            let mut splits = Vec::with_capacity(channel_count - 1);
            for i in 1..channel_count {
                let l_prev = ChannelLane::split(i - 1, channel_count, 0.06);
                let l_cur = ChannelLane::split(i, channel_count, 0.06);
                splits.push(0.5 * (l_prev.bottom_frac + l_cur.top_frac));
            }
            grid = grid.lane_splits(splits);
        }
        layers.push(PlotLayerEntry::vector(grid));
    }

    if !aw.regions.is_empty() {
        let plot_regions: Vec<PlotRegion> = aw
            .regions
            .iter()
            .map(|r| {
                PlotRegion::new(&r.id, r.start_secs, r.end_secs, r.color.alpha(0.14))
                    .border_color(r.color.alpha(0.55))
            })
            .collect();
        layers.push(PlotLayerEntry::vector(RegionLayer::new(
            format!("{}-regions", aw.key),
            plot_regions,
        )));
    }

    let base_wave = aw.wave_color.unwrap_or_else(|| plot_theme.channel_palette[0].alpha(0.42));
    let base_prog = aw.progress_color.unwrap_or(plot_theme.playhead);
    let base_rms = aw.rms_color.unwrap_or_else(|| base_prog.alpha(0.32));

    match &aw.source {
        AudioWaveformSource::Static(channels) => {
            for (ch_idx, series) in channels.iter().enumerate() {
                let lane = match aw.channel_layout {
                    AudioWaveformChannelLayout::Stacked => {
                        ChannelLane::split(ch_idx, channels.len(), 0.06)
                    }
                    AudioWaveformChannelLayout::Overlay => ChannelLane::full(),
                };
                let (wc, pc, rc) =
                    if aw.channel_layout == AudioWaveformChannelLayout::Overlay && ch_idx > 0 {
                        let alt = plot_theme.channel_palette[ch_idx % plot_theme.channel_palette.len()];
                        (alt.alpha(0.38), alt, alt.alpha(0.28))
                    } else {
                        (base_wave, base_prog, base_rms)
                    };
                let env = WaveformEnvelopeLayer::new(
                    format!("{}-ch-{ch_idx}", aw.key),
                    WaveformSource::Mipmap(series.clone()),
                )
                .style(wf_style)
                .lane(lane)
                .y_range(AxisRange::new(-1.0, 1.0))
                .wave_color(wc)
                .played_color(pc)
                .rms_color(rc)
                .show_rms(aw.show_rms && aw.channel_layout == AudioWaveformChannelLayout::Stacked)
                .show_center_line(true);
                layers.push(PlotLayerEntry::vector(env));
            }
        }
        AudioWaveformSource::Live { ring, window_secs } => {
            let win_samples =
                ((ring.sample_rate() * window_secs).round() as usize).clamp(32, ring.capacity());
            let ch_n = ring.channel_count();
            for ch_idx in 0..ch_n {
                let lane = match aw.channel_layout {
                    AudioWaveformChannelLayout::Stacked => ChannelLane::split(ch_idx, ch_n, 0.06),
                    AudioWaveformChannelLayout::Overlay => ChannelLane::full(),
                };
                let ch_c = if ch_idx == 0 {
                    base_prog
                } else {
                    plot_theme.channel_palette[ch_idx % plot_theme.channel_palette.len()]
                };
                let env = WaveformEnvelopeLayer::new(
                    format!("{}-live-ch-{ch_idx}", aw.key),
                    WaveformSource::MultiRingChannel {
                        ring: ring.clone(),
                        channel: ch_idx,
                        window_samples: win_samples,
                    },
                )
                .style(wf_style)
                .lane(lane)
                .y_range(AxisRange::new(-1.0, 1.0))
                .wave_color(if aw.channel_layout == AudioWaveformChannelLayout::Overlay {
                    ch_c.alpha(0.68)
                } else {
                    ch_c.alpha(0.88)
                })
                .played_color(ch_c)
                .rms_color(ch_c.alpha(0.35))
                .show_rms(aw.show_rms && aw.channel_layout == AudioWaveformChannelLayout::Stacked)
                .show_center_line(true);
                layers.push(PlotLayerEntry::vector(env));
            }
        }
    }

    layers.extend(aw.extra_layers);
    layers.push(PlotLayerEntry::vector(
        CursorOverlayLayer::new(format!("{}-overlay", aw.key))
            .show_crosshair(true)
            .show_playhead(!is_live)
            .show_selection(!is_live)
            .show_cursors(false)
            .show_trigger(false),
    ));

    let inter = PlotInteraction {
        primary_drag: if is_live {
            PlotDragMode::None
        } else {
            PlotDragMode::ScrubPlayhead
        },
        shift_drag: if is_live {
            PlotDragMode::None
        } else {
            PlotDragMode::SelectRange
        },
        wheel_zoom_x: !is_live,
        ctrl_wheel_zoom_y: false,
        double_click_reset: !is_live,
        enable_crosshair: true,
        enable_cursor_drag: false,
        keyboard_nav: !is_live,
    };

    let mut canvas = PlotCanvas::new(format!("{}-plot", aw.key))
        .controller(ctrl.clone())
        .viewport(init_vp)
        .bounds(bounds)
        .height(aw.height)
        .preset(aw.preset)
        .x_axis(AxisConfig::default().unit(AxisUnit::Timecode).visible(aw.show_ruler))
        .y_axis(AxisConfig::hidden())
        .interaction(inter)
        .playhead_tints_data(!is_live)
        .aria_label(loc.waveform_aria.clone())
        .disabled(aw.disabled)
        .layers(layers);

    if let Some(cb) = aw.on_seek.clone() {
        canvas = canvas.on_playhead_change_any(cb);
    }
    if let Some(cb) = aw.on_selection_change.clone() {
        canvas = canvas.on_selection_change_any(cb);
    }
    if let Some(cb) = aw.on_viewport_change.clone() {
        canvas = canvas.on_viewport_change_any(cb);
    }

    let canvas_el = aw
        .parts
        .apply_part(AudioWaveformPart::Canvas, canvas.build(cx), theme);

    // Optional stacked channel badge strip (`L` / `R` or `M` / `C1..`)
    let body_el = if channel_count > 1 && aw.channel_layout == AudioWaveformChannelLayout::Stacked {
        let label_col = col()
            .key(format!("{}-ch-labels", aw.key))
            .w(20.0)
            .h(aw.height)
            .justify_around()
            .items_center()
            .shrink_by(0.0)
            .children((0..channel_count).map(|i| {
                let lbl = match (channel_count, i) {
                    (2, 0) => loc.channel_left.clone(),
                    (2, 1) => loc.channel_right.clone(),
                    _ => format!("{}", i + 1),
                };
                text(lbl)
                    .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                    .color(theme.color_text_tertiary)
            }));
        row()
            .w_full()
            .min_w(0.0)
            .gap(4.0)
            .items_start()
            .child(label_col)
            .child(el().grow(1.0).flex_basis(0.0).min_w(0.0).child(canvas_el))
    } else if channel_count == 0 {
        el()
            .key(format!("{}-empty", aw.key))
            .w_full()
            .h(aw.height)
            .radius(theme.border_radius_sm)
            .fill(plot_theme.surface_bg)
            .border(1.0, plot_theme.border)
            .center()
            .child(
                text(&loc.empty_text)
                    .font(theme.font_base())
                    .color(theme.color_text_quaternary),
            )
    } else {
        canvas_el
    };

    let mut root_children: Vec<El> = Vec::with_capacity(2);
    if aw.show_toolbar {
        let btn_sz = (theme.control_height - 6.0).clamp(22.0, 28.0);
        let (st_p, sc_p, pk_p, ctrl_play_cb, cur_playing) =
            (store.clone(), scope.clone(), playing_key.clone(), aw.on_play_toggle.clone(), is_playing);
        let mut play_btn = el()
            .key(format!("{}-play-btn", aw.key))
            .role("button")
            .label(if is_playing { loc.pause.clone() } else { loc.play.clone() })
            .w(btn_sz)
            .h(btn_sz)
            .shrink_by(0.0)
            .radius(theme.border_radius_sm)
            .fill(if is_playing { theme.primary.base } else { theme.color_fill_tertiary })
            .center()
            .focusable(!aw.disabled)
            .keyboard_focus_only()
            .cursor(if aw.disabled { Cursor::NotAllowed } else { Cursor::Pointer })
            .child(play_pause_glyph(
                is_playing,
                if is_playing { Color::WHITE } else { theme.color_text },
            ));
        if !aw.disabled {
            play_btn = play_btn
                .hover_fill(if is_playing { theme.primary.hover } else { theme.color_fill_secondary })
                .press_fill(if is_playing { theme.primary.active } else { theme.color_fill })
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    let next = !cur_playing;
                    if let Some(cb) = &ctrl_play_cb {
                        cb(sa, next, tx);
                    } else {
                        st_p.set(&sc_p, &pk_p, UncontrolledPlaying(next));
                    }
                }));
        }

        let mut left_group = row()
            .gap(8.0)
            .items_center()
            .min_w(0.0)
            .shrink_by(0.0)
            .child(play_btn);

        if is_live {
            let badge_bg = if is_playing {
                theme.success.bg
            } else {
                theme.color_fill_tertiary
            };
            let badge_fg = if is_playing {
                theme.success.base
            } else {
                theme.color_text_tertiary
            };
            left_group = left_group.child(
                el()
                    .key(format!("{}-live-badge", aw.key))
                    .px(7.0)
                    .h(20.0)
                    .radius(10.0)
                    .fill(badge_bg)
                    .center()
                    .child(
                        text(if is_playing { &loc.live_badge } else { &loc.paused_badge })
                            .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
                            .color(badge_fg),
                    ),
            );
        } else {
            let tc_readout = aw.parts.apply_part(
                AudioWaveformPart::Readout,
                text("")
                    .key(format!("{}-timecode", aw.key))
                    .w(152.0)
                    .font(theme.font_tabular(theme.font_size_sm))
                    .color(theme.color_text)
                    .truncate()
                    .live_text(ctrl.playhead_readout()),
                theme,
            );
            left_group = left_group.child(tc_readout);
        }

        let delta_el = text("")
            .key(format!("{}-delta", aw.key))
            .min_w(0.0)
            .grow(1.0)
            .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
            .color(theme.primary.base)
            .truncate()
            .live_text(ctrl.delta_readout());

        let hover_el = text("")
            .key(format!("{}-hover", aw.key))
            .w(136.0)
            .font(theme.font_tabular((theme.font_size_sm - 1.0).max(10.0)))
            .color(theme.color_text_tertiary)
            .align(Align::End)
            .truncate()
            .live_text(ctrl.hover_readout());

        let mut right_group = row()
            .gap(4.0)
            .items_center()
            .shrink_by(0.0)
            .child(hover_el);

        if !is_live {
            let (ctrl_zi, cb_vp_zi) = (ctrl.clone(), aw.on_viewport_change.clone());
            let (ctrl_zo, cb_vp_zo) = (ctrl.clone(), aw.on_viewport_change.clone());
            let (ctrl_zr, cb_vp_zr) = (ctrl.clone(), aw.on_viewport_change);
            let icon_c = theme.color_text_secondary;
            right_group = right_group
                .child(icon_glyph_btn(
                    format!("{}-zoom-out", aw.key),
                    AntIcon::new(&core_icons::MINUS).size(12.0).color(icon_c).build(cx),
                    loc.zoom_out.clone(),
                    theme,
                    aw.disabled,
                    move |sa, tx| {
                        let vp = ctrl_zo.zoom_x_around(ctrl_zo.viewport().x.center(), 1.0 / 1.5);
                        if let Some(cb) = &cb_vp_zo {
                            cb(sa, vp, tx);
                        } else {
                            tx.live_only();
                        }
                    },
                ))
                .child(icon_glyph_btn(
                    format!("{}-zoom-in", aw.key),
                    AntIcon::new(&core_icons::PLUS).size(12.0).color(icon_c).build(cx),
                    loc.zoom_in.clone(),
                    theme,
                    aw.disabled,
                    move |sa, tx| {
                        let vp = ctrl_zi.zoom_x_around(ctrl_zi.viewport().x.center(), 1.5);
                        if let Some(cb) = &cb_vp_zi {
                            cb(sa, vp, tx);
                        } else {
                            tx.live_only();
                        }
                    },
                ))
                .child(icon_glyph_btn(
                    format!("{}-zoom-reset", aw.key),
                    AntIcon::new(&core_icons::RELOAD).size(12.0).color(icon_c).build(cx),
                    loc.reset_zoom.clone(),
                    theme,
                    aw.disabled,
                    move |sa, tx| {
                        let vp = ctrl_zr.reset_viewport();
                        if let Some(cb) = &cb_vp_zr {
                            cb(sa, vp, tx);
                        } else {
                            tx.live_only();
                        }
                    },
                ));
        }

        let toolbar = row()
            .key(format!("{}-toolbar", aw.key))
            .w_full()
            .h(btn_sz + 4.0)
            .gap(8.0)
            .items_center()
            .justify_between()
            .clip_x()
            .child(left_group)
            .child(delta_el)
            .child(right_group);
        root_children.push(aw.parts.apply_part(AudioWaveformPart::Toolbar, toolbar, theme));
    }

    root_children.push(body_el);

    let mut root = col()
        .key(aw.key.clone())
        .gap(6.0)
        .children(root_children);
    root = if let Some(w) = aw.width {
        root.w(w)
    } else {
        root.w_full().min_w(0.0)
    };
    let root = aw.parts.apply_part(AudioWaveformPart::Root, root, theme);
    aw.parts.apply_root(root, theme)
}
