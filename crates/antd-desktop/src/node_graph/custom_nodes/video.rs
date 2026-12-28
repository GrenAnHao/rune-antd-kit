//! Custom node renderers for the **AI Video Pipeline** preset.
//!
//! Includes `video_prompt`, `video_storyboard`, `video_diffusion`, `video_camera`, `video_audio`,
//! and `video_filmstrip` — pure `rune::Shape` vector previews with zero bitmaps or custom shaders.

use std::f32::consts::{PI, TAU};

use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Anim, Color, El, LineCap, Shape, StrokeStyle, TextStyle, Transition, canvas_with, col, el,
    row, text,
};

use super::super::chrome::ensure_aa;
use super::super::custom::NodeRenderContext;
use super::{
    chip_btn, circle_pts, ellipse_pts, mini_step_btn, node_surface_bg, parse_f32_param,
    parse_i32_param, recessed_bg, stepper_row,
};

fn style_accent(style: &str, fallback: Color) -> Color {
    match style {
        "Cinematic" => hex(0x1677FF),
        "Cyberpunk" => hex(0xEB2F96),
        "Anime" => hex(0x722ED1),
        "Studio" => hex(0x13C2C2),
        _ => fallback,
    }
}

/// **Prompt Director** (`video_prompt`): clickable style chips + tinted prompt summary box.
pub fn render_video_prompt(rctx: &NodeRenderContext<'_>) -> El {
    let active_style = rctx.param("style").unwrap_or("Cinematic");
    let prompt_txt = rctx
        .param("prompt")
        .unwrap_or("Neon rain alley, slow push-in dolly, dramatic rim light");
    let accent = style_accent(active_style, rctx.node.accent);
    let surf = node_surface_bg(rctx);
    let box_bg = Color {
        a: 1.0,
        ..alpha_over(accent.alpha(if rctx.dark { 0.16 } else { 0.08 }), surf)
    };
    let fg = ensure_aa(rctx.theme.color_text, box_bg, rctx.dark);

    let mut chips = row().w_full().gap(rctx.scale_px(3.0)).center_y();
    for s in ["Cinematic", "Cyberpunk", "Anime", "Studio"] {
        let short = match s {
            "Cinematic" => "Cinema",
            "Cyberpunk" => "Cyber",
            other => other,
        };
        chips = chips.child(
            chip_btn(
                rctx,
                format!("{}/vp-{}-style-{s}", rctx.graph_key, rctx.node.id),
                format!("Select style {s}"),
                short,
                active_style == s,
                style_accent(s, rctx.node.accent),
                rctx.update_param_handler("style", s),
            )
            .grow(1.0)
            .min_w(0.0),
        );
    }

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(chips)
        .child(
            row()
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .radius(rctx.scale_px(4.0))
                .fill(box_bg)
                .clip_rounded(rctx.scale_px(4.0))
                .child(
                    el().w(rctx.scale_px(3.0).max(1.5))
                        .h_full()
                        .fill(accent)
                        .shrink_by(0.0),
                )
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .px(rctx.scale_px(6.0))
                        .py(rctx.scale_px(4.0))
                        .child(
                            text(prompt_txt.to_owned())
                                .transition(Transition::none())
                                .frame_motion(Anim::INSTANT)
                                .font(
                                    TextStyle::new(rctx.scale_font(8.8), 400.0)
                                        .lh(rctx.scale_lh(12.0)),
                                )
                                .color(fg)
                                .wrap(),
                        ),
                ),
        )
}

/// **Storyboard Ref** (`video_storyboard`): vector rule-of-thirds frame + silhouette + aspect chips.
pub fn render_video_storyboard(rctx: &NodeRenderContext<'_>) -> El {
    let aspect = rctx.param("aspect").unwrap_or("16:9").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let aspect_ratio = match aspect.as_str() {
        "9:16" => 9.0_f32 / 16.0,
        "2.39:1" => 2.39_f32,
        _ => 16.0_f32 / 9.0,
    };

    let preview = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let pad = 3.0_f32.min(h * 0.08);
        let avail_w = (w - pad * 2.0).max(1.0);
        let avail_h = (h - pad * 2.0).max(1.0);
        let (fw, fh) = if avail_w / avail_h > aspect_ratio {
            (avail_h * aspect_ratio, avail_h)
        } else {
            (avail_w, avail_w / aspect_ratio)
        };
        let fx = (w - fw) * 0.5;
        let fy = (h - fh) * 0.5;

        let mut shape = Shape::with_capacity(28);
        // Cinema backdrop
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0B0F17) } else { hex(0x161D29) },
        );
        // Inner active aspect frame
        shape = shape.rect([fx, fy, fw, fh], hex(0x1E2A3D));
        // Subtle sky-horizon band
        let horizon = fy + fh * 0.62;
        shape = shape.rect([fx, horizon, fw, fh * 0.38], hex(0x141C2A));
        // Soft backlit moon/sun disk
        let sun_r = (fw.min(fh) * 0.16).max(2.0);
        shape = shape.fill(
            circle_pts(fx + fw * 0.67, fy + fh * 0.35, sun_r, 14),
            accent.alpha(0.32),
        );
        // City/mountain ridge silhouette
        let ridge = vec![
            [fx, horizon],
            [fx + fw * 0.16, fy + fh * 0.44],
            [fx + fw * 0.30, fy + fh * 0.54],
            [fx + fw * 0.48, fy + fh * 0.38],
            [fx + fw * 0.66, fy + fh * 0.52],
            [fx + fw * 0.84, fy + fh * 0.42],
            [fx + fw, horizon],
            [fx + fw, fy + fh],
            [fx, fy + fh],
        ];
        shape = shape.fill(ridge, hex(0x0E1420));
        // Central hero silhouette (head + cloak shoulders)
        let sx = fx + fw * 0.36;
        let head_r = (fh * 0.11).max(1.8);
        let head_cy = fy + fh * 0.48;
        shape = shape.fill(circle_pts(sx, head_cy, head_r, 12), hex(0xD8E4F8).alpha(0.86));
        let torso = vec![
            [sx - head_r * 1.4, head_cy + head_r * 1.25],
            [sx + head_r * 1.4, head_cy + head_r * 1.25],
            [sx + head_r * 2.1, fy + fh],
            [sx - head_r * 2.1, fy + fh],
        ];
        shape = shape.fill(torso, hex(0xC0D2EE).alpha(0.80));
        // Dashed rule-of-thirds grid
        let dash = StrokeStyle::new()
            .with_cap(LineCap::Butt)
            .with_dash_array([2.5, 2.5]);
        let grid_col = Color::WHITE.alpha(0.28);
        for t in [1.0_f32 / 3.0, 2.0 / 3.0] {
            let gx = fx + fw * t;
            let gy = fy + fh * t;
            shape = shape.stroke_styled([[gx, fy], [gx, fy + fh]], false, 0.7, dash.clone(), grid_col);
            shape = shape.stroke_styled([[fx, gy], [fx + fw, gy]], false, 0.7, dash.clone(), grid_col);
        }
        // Viewfinder corner brackets
        let bl = (fw.min(fh) * 0.18).max(3.5);
        let bc = accent.alpha(0.95);
        let sw = 1.2;
        for (cx, cy, dx, dy) in [
            (fx, fy, 1.0, 1.0),
            (fx + fw, fy, -1.0, 1.0),
            (fx, fy + fh, 1.0, -1.0),
            (fx + fw, fy + fh, -1.0, -1.0),
        ] {
            shape = shape.stroke_with(
                [[cx + dx * bl, cy], [cx, cy], [cx, cy + dy * bl]],
                false,
                sw,
                LineCap::Square,
                bc,
            );
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(68.0))
    .inert();

    let mut aspect_row = row().w_full().gap(rctx.scale_px(4.0)).center_y();
    for (i, asp) in ["16:9", "9:16", "2.39:1"].iter().enumerate() {
        aspect_row = aspect_row.child(
            chip_btn(
                rctx,
                format!("{}/vs-{}-aspect-{i}", rctx.graph_key, rctx.node.id),
                format!("Aspect ratio {asp}"),
                *asp,
                aspect == *asp,
                accent,
                rctx.update_param_handler("aspect", *asp),
            )
            .grow(1.0)
            .min_w(0.0),
        );
    }

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(preview)
        .child(aspect_row)
}

/// **Video Diffusion** (`video_diffusion`): 4 real interactive `-`/`+` parameter steppers.
pub fn render_video_diffusion(rctx: &NodeRenderContext<'_>) -> El {
    let accent = rctx.node.accent;
    let cfg = parse_f32_param(rctx, "cfg", 7.5).clamp(1.0, 15.0);
    let steps = parse_i32_param(rctx, "steps", 30).clamp(10, 60);
    let fps = parse_i32_param(rctx, "fps", 24);
    let dur = parse_i32_param(rctx, "duration", 6).clamp(2, 16);

    let cfg_dec = format!("{:.1}", (cfg - 0.5).clamp(1.0, 15.0));
    let cfg_inc = format!("{:.1}", (cfg + 0.5).clamp(1.0, 15.0));
    let steps_dec = ((steps - 5).clamp(10, 60)).to_string();
    let steps_inc = ((steps + 5).clamp(10, 60)).to_string();

    let fps_choices = [12, 24, 30, 60];
    let fps_idx = fps_choices
        .iter()
        .position(|&v| v == fps)
        .unwrap_or(1);
    let fps_dec = fps_choices[fps_idx.saturating_sub(1)].to_string();
    let fps_inc = fps_choices[(fps_idx + 1).min(fps_choices.len() - 1)].to_string();
    let fps_ratio = (fps_idx as f32 + 1.0) / fps_choices.len() as f32;

    let dur_dec = format!("{}s", (dur - 2).clamp(2, 16));
    let dur_inc = format!("{}s", (dur + 2).clamp(2, 16));
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(5.0))
        .gap(rctx.scale_px(3.5))
        .justify_center()
        .child(stepper_row(
            rctx,
            format!("{gk}/vd-{nid}-cfg-dec"),
            format!("{gk}/vd-{nid}-cfg-inc"),
            "CFG",
            format!("{cfg:.1}"),
            (cfg - 1.0) / 14.0,
            accent,
            rctx.update_param_handler("cfg", cfg_dec),
            rctx.update_param_handler("cfg", cfg_inc),
        ))
        .child(stepper_row(
            rctx,
            format!("{gk}/vd-{nid}-steps-dec"),
            format!("{gk}/vd-{nid}-steps-inc"),
            "Steps",
            steps.to_string(),
            (steps - 10) as f32 / 50.0,
            accent,
            rctx.update_param_handler("steps", steps_dec),
            rctx.update_param_handler("steps", steps_inc),
        ))
        .child(stepper_row(
            rctx,
            format!("{gk}/vd-{nid}-fps-dec"),
            format!("{gk}/vd-{nid}-fps-inc"),
            "FPS",
            fps_choices[fps_idx].to_string(),
            fps_ratio,
            accent,
            rctx.update_param_handler("fps", fps_dec),
            rctx.update_param_handler("fps", fps_inc),
        ))
        .child(stepper_row(
            rctx,
            format!("{gk}/vd-{nid}-duration-dec"),
            format!("{gk}/vd-{nid}-duration-inc"),
            "Dur",
            format!("{dur}s"),
            (dur - 2) as f32 / 14.0,
            accent,
            rctx.update_param_handler("duration", dur_dec),
            rctx.update_param_handler("duration", dur_inc),
        ))
}

/// **Camera Motion** (`video_camera`): vector ground grid + selectable motion trajectory curve.
pub fn render_video_camera(rctx: &NodeRenderContext<'_>) -> El {
    let traj = rctx.param("trajectory").unwrap_or("Orbit").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let traj_draw = traj.clone();

    let preview = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cx = w * 0.5;
        let cy = h * 0.54;
        let mut shape = Shape::with_capacity(28);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0F1520) } else { hex(0xEEF2F8) },
        );
        // Perspective ground grid
        let grid_col = if dark {
            Color::WHITE.alpha(0.09)
        } else {
            Color::BLACK.alpha(0.09)
        };
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let gy = h * (0.28 + t * 0.62);
            shape = shape.segment([w * 0.12, gy], [w * 0.88, gy], 0.7, LineCap::Butt, grid_col);
            let bx = w * (0.14 + t * 0.72);
            let tx = cx + (bx - cx) * 0.55;
            shape = shape.segment([tx, h * 0.28], [bx, h * 0.90], 0.7, LineCap::Butt, grid_col);
        }
        // Center subject marker
        shape = shape.fill(circle_pts(cx, cy - 2.0, (h * 0.075).max(2.0), 12), if dark {
            Color::WHITE.alpha(0.75)
        } else {
            hex(0x262626).alpha(0.75)
        });
        // Trajectory curve
        let curve: Vec<[f32; 2]> = match traj_draw.as_str() {
            "Dolly In" => vec![
                [w * 0.18, h * 0.82],
                [w * 0.34, h * 0.68],
                [w * 0.45, h * 0.58],
            ],
            "Pan" => (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    [w * (0.14 + 0.72 * t), cy + (t * PI).sin() * h * 0.20]
                })
                .collect(),
            "Crane" => (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let ease = t * t * (3.0 - 2.0 * t);
                    [w * (0.20 + 0.56 * t), h * (0.82 - 0.60 * ease)]
                })
                .collect(),
            _ => (0..=20)
                .map(|i| {
                    let a = PI * 0.12 + (i as f32 / 20.0) * TAU * 0.78;
                    [cx + a.cos() * w * 0.34, cy + a.sin() * h * 0.27]
                })
                .collect(),
        };
        if curve.len() >= 2 {
            shape = shape.stroke(curve.clone(), 1.8, accent);
            let p_end = curve[curve.len() - 1];
            let p_prev = curve[curve.len() - 2];
            let dx = p_end[0] - p_prev[0];
            let dy = p_end[1] - p_prev[1];
            let len = dx.hypot(dy).max(1.0);
            let (ux, uy) = (dx / len, dy / len);
            let (nx, ny) = (-uy, ux);
            let ar = (h * 0.095).max(3.5);
            shape = shape.fill(
                vec![
                    p_end,
                    [p_end[0] - ux * ar * 1.4 + nx * ar * 0.7, p_end[1] - uy * ar * 1.4 + ny * ar * 0.7],
                    [p_end[0] - ux * ar * 1.4 - nx * ar * 0.7, p_end[1] - uy * ar * 1.4 - ny * ar * 0.7],
                ],
                accent,
            );
            // Camera marker at start
            let p0 = curve[0];
            shape = shape.fill(circle_pts(p0[0], p0[1], 3.0, 10), accent);
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(62.0))
    .inert();

    let mut chips = row().w_full().gap(rctx.scale_px(3.0)).center_y();
    for (i, t) in ["Orbit", "Dolly In", "Pan", "Crane"].iter().enumerate() {
        let short = if *t == "Dolly In" { "Dolly" } else { *t };
        chips = chips.child(
            chip_btn(
                rctx,
                format!("{}/vc-{}-traj-{i}", rctx.graph_key, rctx.node.id),
                format!("Camera motion {t}"),
                short,
                traj == *t,
                accent,
                rctx.update_param_handler("trajectory", *t),
            )
            .grow(1.0)
            .min_w(0.0),
        );
    }

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(preview)
        .child(chips)
}

/// **Audio & Foley** (`video_audio`): 24-bar symmetrical waveform plot + sync cycle & dB gain.
pub fn render_video_audio(rctx: &NodeRenderContext<'_>) -> El {
    let sync_mode = rctx.param("sync_mode").unwrap_or("Beat Sync").to_owned();
    let gain_db = parse_i32_param(rctx, "gain_db", 0).clamp(-12, 6);
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let gain_scale = ((gain_db + 12) as f32 / 18.0).clamp(0.18, 1.0);

    let wave = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let mid_y = h * 0.5;
        let mut shape = Shape::with_capacity(32);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0E161B) } else { hex(0xEEF5F7) },
        );
        // -3dB reference dashed lines
        let dash = StrokeStyle::new()
            .with_cap(LineCap::Butt)
            .with_dash_array([2.5, 2.5]);
        let ref_off = h * 0.30;
        let ref_col = accent.alpha(0.28);
        shape = shape.stroke_styled([[4.0, mid_y - ref_off], [w - 4.0, mid_y - ref_off]], false, 0.7, dash.clone(), ref_col);
        shape = shape.stroke_styled([[4.0, mid_y + ref_off], [w - 4.0, mid_y + ref_off]], false, 0.7, dash, ref_col);

        // 24 symmetrical bars
        let bars = 24usize;
        let pad_x = 5.0;
        let usable_w = (w - pad_x * 2.0).max(8.0);
        let slot_w = usable_w / bars as f32;
        let bw = (slot_w * 0.58).max(1.2);
        for i in 0..bars {
            let t = i as f32 / (bars - 1) as f32;
            let env = (0.35 + 0.65 * ((t * 3.1 * PI).sin().abs() * 0.65 + (t * 7.7).cos().abs() * 0.35))
                * gain_scale;
            let half = (env * h * 0.44).max(1.5);
            let x = pad_x + i as f32 * slot_w + (slot_w - bw) * 0.5;
            let bar_col = if env > 0.78 { hex(0xFAAD14) } else { accent };
            shape = shape.rounded_rect([x, mid_y - half, bw, half * 2.0], bw * 0.45, bar_col);
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(44.0))
    .inert();

    let next_sync = match sync_mode.as_str() {
        "Beat Sync" => "Lip Sync",
        "Lip Sync" => "Ambience",
        _ => "Beat Sync",
    };
    let dec_db = format!("{:+}dB", (gain_db - 2).clamp(-12, 6));
    let inc_db = format!("{:+}dB", (gain_db + 2).clamp(-12, 6));
    let surf = node_surface_bg(rctx);
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(wave)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(rctx.scale_px(4.0))
                .child(chip_btn(
                    rctx,
                    format!("{gk}/va-{nid}-sync"),
                    "Cycle audio sync mode".into(),
                    sync_mode,
                    true,
                    accent,
                    rctx.update_param_handler("sync_mode", next_sync),
                ))
                .child(
                    row()
                        .gap(rctx.scale_px(3.0))
                        .center_y()
                        .shrink_by(0.0)
                        .child(mini_step_btn(
                            rctx,
                            format!("{gk}/va-{nid}-gain-dec"),
                            "Decrease gain".into(),
                            "−",
                            rctx.update_param_handler("gain_db", dec_db),
                        ))
                        .child(
                            text(format!("{gain_db:+}dB"))
                                .transition(Transition::none())
                                .frame_motion(Anim::INSTANT)
                                .font(
                                    rctx.theme
                                        .font_tabular(rctx.scale_font(8.6))
                                        .lh(rctx.scale_lh(10.5)),
                                )
                                .color(ensure_aa(rctx.theme.color_text, surf, dark)),
                        )
                        .child(mini_step_btn(
                            rctx,
                            format!("{gk}/va-{nid}-gain-inc"),
                            "Increase gain".into(),
                            "+",
                            rctx.update_param_handler("gain_db", inc_db),
                        )),
                ),
        )
}

/// **4K Upscale & Render Out** (`video_filmstrip`): sprocket filmstrip with 3 keyframe panels.
pub fn render_video_filmstrip(rctx: &NodeRenderContext<'_>) -> El {
    let codec = rctx.param("codec").unwrap_or("ProRes 422").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;

    let strip = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let mut shape = Shape::with_capacity(42);
        // Dark cinema film bar
        shape = shape.rounded_rect([0.0, 0.0, w, h], 3.0, hex(0x0A0D12));
        // Sprocket holes top & bottom
        let hole_count = 10usize;
        let hole_h = (h * 0.11).max(3.0);
        let hole_w = (w / hole_count as f32 * 0.48).max(3.0);
        let hole_col = if dark { hex(0x2B3340) } else { hex(0x465161) };
        for i in 0..hole_count {
            let hx = (i as f32 + 0.5) * (w / hole_count as f32) - hole_w * 0.5;
            shape = shape.rounded_rect([hx, 3.0, hole_w, hole_h], 1.2, hole_col);
            shape = shape.rounded_rect([hx, h - hole_h - 3.0, hole_w, hole_h], 1.2, hole_col);
        }
        // 3 keyframe progression panels
        let fy = hole_h + 6.0;
        let fh = (h - (hole_h + 6.0) * 2.0).max(8.0);
        let gap = 4.0;
        let fw = ((w - gap * 4.0) / 3.0).max(6.0);
        let sky_cols = [hex(0x1D3557), hex(0x284B7A), hex(0x3E2F5B)];
        for (idx, &sky_col) in sky_cols.iter().enumerate() {
            let fx = gap + idx as f32 * (fw + gap);
            shape = shape.rounded_rect([fx, fy, fw, fh], 1.5, sky_col);
            // Rising/setting sun progression
            let sx = fx + fw * (0.30 + idx as f32 * 0.22);
            let sy = fy + fh * (0.48 - idx as f32 * 0.08);
            shape = shape.fill(ellipse_pts(sx, sy, fw * 0.16, fw * 0.16, 10), accent.alpha(0.55 + idx as f32 * 0.12));
            // Foreground ridge
            let ridge = vec![
                [fx, fy + fh * 0.72],
                [fx + fw * 0.35, fy + fh * (0.58 - idx as f32 * 0.05)],
                [fx + fw * 0.72, fy + fh * 0.66],
                [fx + fw, fy + fh * 0.54],
                [fx + fw, fy + fh],
                [fx, fy + fh],
            ];
            shape = shape.fill(ridge, hex(0x0D1119));
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(68.0))
    .inert();

    let next_codec = match codec.as_str() {
        "ProRes 422" => "H.265 10b",
        "H.265 10b" => "AV1 4K",
        _ => "ProRes 422",
    };
    let rec = recessed_bg(rctx);
    let badge_fg = ensure_aa(rctx.theme.color_text_secondary, rec, dark);

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(strip)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(rctx.scale_px(4.0))
                .child(chip_btn(
                    rctx,
                    format!("{}/vf-{}-codec", rctx.graph_key, rctx.node.id),
                    "Cycle output codec".into(),
                    codec,
                    true,
                    accent,
                    rctx.update_param_handler("codec", next_codec),
                ))
                .child(
                    el().h(rctx.scale_px(18.0))
                        .px(rctx.scale_px(5.0))
                        .radius(rctx.scale_px(4.0))
                        .fill(rec)
                        .center()
                        .shrink_by(0.0)
                        .child(
                            text("3840×2160")
                                .transition(Transition::none())
                                .frame_motion(Anim::INSTANT)
                                .font(
                                    rctx.theme
                                        .font_tabular(rctx.scale_font(8.2))
                                        .lh(rctx.scale_lh(10.0)),
                                )
                                .color(badge_fg),
                        ),
                ),
        )
}
