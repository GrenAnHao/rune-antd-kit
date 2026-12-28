//! Built-in reusable custom node renderers (`nodeTypes`) for flagship FlowCanvas scenarios.
//!
//! All previews are drawn with pure [`rune::Shape`] geometry and native typography (zero custom
//! WGSL shaders, zero external bitmaps, strict `0 FPS` idle). Every interactive embedded control
//! isolates gestures via [`NodeRenderContext::nopan`] (`nodrag` + `nowheel`), scales cleanly
//! across `0.25x..=2.5x` zoom, and provides accessible roles and labels.

pub mod creative_ops;
pub mod modeling3d;
pub mod video;

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::rc::Rc;

use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{Anim, Color, Cursor, El, TextStyle, Transition, TxHandler, el, row, text};

use super::chrome::ensure_aa;
use super::custom::{NodeRenderContext, NodeRendererFn};

/// Returns all 19 built-in creative custom node renderers ready to register via
/// [`NodeGraph::with_node_renderers`](super::NodeGraph::with_node_renderers).
pub fn default_custom_node_renderers() -> HashMap<String, NodeRendererFn> {
    let mut map: HashMap<String, NodeRendererFn> = HashMap::with_capacity(19);
    // AI Video Pipeline (6)
    map.insert("video_prompt".into(), Rc::new(video::render_video_prompt));
    map.insert(
        "video_storyboard".into(),
        Rc::new(video::render_video_storyboard),
    );
    map.insert(
        "video_diffusion".into(),
        Rc::new(video::render_video_diffusion),
    );
    map.insert("video_camera".into(), Rc::new(video::render_video_camera));
    map.insert("video_audio".into(), Rc::new(video::render_video_audio));
    map.insert(
        "video_filmstrip".into(),
        Rc::new(video::render_video_filmstrip),
    );
    // 3D Procedural Modeling & PBR Shader (5)
    map.insert(
        "mesh_primitive".into(),
        Rc::new(modeling3d::render_mesh_primitive),
    );
    map.insert(
        "noise_displace".into(),
        Rc::new(modeling3d::render_noise_displace),
    );
    map.insert(
        "csg_boolean".into(),
        Rc::new(modeling3d::render_csg_boolean),
    );
    map.insert(
        "principled_bsdf".into(),
        Rc::new(modeling3d::render_principled_bsdf),
    );
    map.insert(
        "render_output".into(),
        Rc::new(modeling3d::render_render_output),
    );
    // Infinite Whiteboard, AI Agent, Game Logic Blueprint, SCADA (8)
    map.insert(
        "wb_sticky".into(),
        Rc::new(creative_ops::render_wb_sticky),
    );
    map.insert(
        "wb_checklist".into(),
        Rc::new(creative_ops::render_wb_checklist),
    );
    map.insert(
        "wb_doc_card".into(),
        Rc::new(creative_ops::render_wb_doc_card),
    );
    map.insert(
        "ai_llm_chip".into(),
        Rc::new(creative_ops::render_ai_llm_chip),
    );
    map.insert(
        "bp_const_chip".into(),
        Rc::new(creative_ops::render_bp_const_chip),
    );
    map.insert(
        "scada_pid_bar".into(),
        Rc::new(creative_ops::render_scada_pid_bar),
    );
    map.insert(
        "scada_valve_ctrl".into(),
        Rc::new(creative_ops::render_scada_valve_ctrl),
    );
    map.insert(
        "scada_alarm_bar".into(),
        Rc::new(creative_ops::render_scada_alarm_bar),
    );
    map
}

/// Resolves the exact opaque background color used by standard node cards in `canvas.rs`.
pub(crate) fn node_surface_bg(rctx: &NodeRenderContext<'_>) -> Color {
    let theme = rctx.theme;
    Color {
        a: 1.0,
        ..alpha_over(
            if rctx.dark {
                theme.color_bg_elevated
            } else {
                theme.color_bg_container
            },
            if rctx.dark { hex(0x141414) } else { Color::WHITE },
        )
    }
}

/// Resolves a recessed control background inside a node card.
pub(crate) fn recessed_bg(rctx: &NodeRenderContext<'_>) -> Color {
    let base = node_surface_bg(rctx);
    Color {
        a: 1.0,
        ..alpha_over(rctx.theme.color_fill_tertiary, base)
    }
}

/// Parses an `f32` parameter value (stripping optional trailing non-numeric unit chars).
pub(crate) fn parse_f32_param(rctx: &NodeRenderContext<'_>, key: &str, default: f32) -> f32 {
    let Some(raw) = rctx.param(key) else {
        return default;
    };
    let trimmed = raw.trim();
    let num_end = trimmed
        .char_indices()
        .take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+')))
        .last()
        .map_or(0, |(i, c)| i + c.len_utf8());
    if num_end == 0 {
        default
    } else {
        trimmed[..num_end].parse::<f32>().unwrap_or(default)
    }
}

/// Parses an `i32` parameter value (stripping optional trailing units such as `%`, `s`, `Hz`).
pub(crate) fn parse_i32_param(rctx: &NodeRenderContext<'_>, key: &str, default: i32) -> i32 {
    parse_f32_param(rctx, key, default as f32).round() as i32
}

/// Compact clickable chip wrapped in `nopan` (`nodrag` + `nowheel`) with zoom-proportional sizing.
pub(crate) fn chip_btn(
    rctx: &NodeRenderContext<'_>,
    key: String,
    aria_label: String,
    label: impl Into<String>,
    active: bool,
    accent: Color,
    on_press: TxHandler,
) -> El {
    let surf = node_surface_bg(rctx);
    let fill = if active {
        Color {
            a: 1.0,
            ..alpha_over(accent.alpha(if rctx.dark { 0.28 } else { 0.14 }), surf)
        }
    } else {
        recessed_bg(rctx)
    };
    let fg_raw = if active {
        accent
    } else {
        rctx.theme.color_text_secondary
    };
    let fg = ensure_aa(fg_raw, fill, rctx.dark);
    let border_col = if active {
        accent.alpha(if rctx.dark { 0.72 } else { 0.55 })
    } else {
        rctx.theme.color_border_secondary
    };
    let enabled = !rctx.locked;
    let mut b = el()
        .key(key)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .role("button")
        .label(aria_label)
        .h(rctx.scale_px(18.0))
        .px(rctx.scale_px(5.0))
        .radius(rctx.scale_px(4.0))
        .fill(fill)
        .border(rctx.scale_px(0.8).max(0.5), border_col)
        .cursor(if enabled {
            Cursor::Pointer
        } else {
            Cursor::NotAllowed
        })
        .focusable(enabled)
        .keyboard_focus_only()
        .press_on_return()
        .shrink_by(0.0)
        .center()
        .child(
            text(label.into())
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(
                    TextStyle::new(rctx.scale_font(8.8), if active { 600.0 } else { 500.0 })
                        .lh(rctx.scale_lh(10.5)),
                )
                .color(fg),
        );
    b = if enabled {
        b.on_press(on_press)
    } else {
        b.aria_disabled(true).opacity(0.62)
    };
    rctx.nopan(b)
}

/// Compact mini `-`/`+` button wrapped in `nopan` (`nodrag` + `nowheel`).
pub(crate) fn mini_step_btn(
    rctx: &NodeRenderContext<'_>,
    key: String,
    aria_label: String,
    glyph: &'static str,
    on_press: TxHandler,
) -> El {
    let fill = recessed_bg(rctx);
    let fg = ensure_aa(rctx.theme.color_text, fill, rctx.dark);
    let enabled = !rctx.locked;
    let mut b = el()
        .key(key)
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .role("button")
        .label(aria_label)
        .size(rctx.scale_px(16.0), rctx.scale_px(15.0))
        .radius(rctx.scale_px(3.0))
        .fill(fill)
        .border(
            rctx.scale_px(0.8).max(0.5),
            rctx.theme.color_border_secondary,
        )
        .cursor(if enabled {
            Cursor::Pointer
        } else {
            Cursor::NotAllowed
        })
        .focusable(enabled)
        .keyboard_focus_only()
        .press_on_return()
        .shrink_by(0.0)
        .center()
        .child(
            text(glyph)
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(TextStyle::new(rctx.scale_font(10.0), 700.0).lh(rctx.scale_lh(11.0)))
                .color(fg),
        );
    b = if enabled {
        b.on_press(on_press)
    } else {
        b.aria_disabled(true).opacity(0.62)
    };
    rctx.nopan(b)
}

/// Interactive stepper row with label, micro fill bar, tabular readout, and `-`/`+` buttons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stepper_row(
    rctx: &NodeRenderContext<'_>,
    dec_key: String,
    inc_key: String,
    label: &str,
    value_display: String,
    fill_ratio: f32,
    accent: Color,
    on_dec: TxHandler,
    on_inc: TxHandler,
) -> El {
    let surf = node_surface_bg(rctx);
    let track = recessed_bg(rctx);
    let frac = fill_ratio.clamp(0.0, 1.0);
    let bar_w = rctx.scale_px(44.0);
    let bar_h = rctx.scale_px(4.0).max(1.5);
    let lbl_fg = ensure_aa(rctx.theme.color_text_secondary, surf, rctx.dark);
    let val_fg = ensure_aa(rctx.theme.color_text, surf, rctx.dark);

    row()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h(rctx.scale_px(18.0))
        .gap(rctx.scale_px(4.0))
        .center_y()
        .justify_between()
        .child(
            text(label.to_owned())
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(TextStyle::new(rctx.scale_font(8.8), 600.0).lh(rctx.scale_lh(10.5)))
                .color(lbl_fg)
                .w(rctx.scale_px(30.0))
                .shrink_by(0.0)
                .truncate(),
        )
        .child(
            el().transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .w(bar_w)
                .h(bar_h)
                .radius(bar_h * 0.5)
                .fill(track)
                .clip_rounded(bar_h * 0.5)
                .shrink_by(0.0)
                .child(
                    el().transition(Transition::none())
                        .frame_motion(Anim::INSTANT)
                        .w((bar_w * frac).max(0.0))
                        .h(bar_h)
                        .radius(bar_h * 0.5)
                        .fill(accent),
                ),
        )
        .child(
            text(value_display)
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
                .font(
                    rctx.theme
                        .font_tabular(rctx.scale_font(8.8))
                        .lh(rctx.scale_lh(10.5)),
                )
                .color(val_fg)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            row()
                .gap(rctx.scale_px(2.5))
                .shrink_by(0.0)
                .center_y()
                .child(mini_step_btn(
                    rctx,
                    dec_key,
                    format!("Decrease {label}"),
                    "−",
                    on_dec,
                ))
                .child(mini_step_btn(
                    rctx,
                    inc_key,
                    format!("Increase {label}"),
                    "+",
                    on_inc,
                )),
        )
}

/// Samples a circle polygon for pure `rune::Shape` fills and strokes.
pub(crate) fn circle_pts(cx: f32, cy: f32, r: f32, segs: usize) -> Vec<[f32; 2]> {
    ellipse_pts(cx, cy, r, r, segs)
}

/// Samples an axis-aligned ellipse polygon for pure `rune::Shape` fills and strokes.
pub(crate) fn ellipse_pts(cx: f32, cy: f32, rx: f32, ry: f32, segs: usize) -> Vec<[f32; 2]> {
    let n = segs.max(8);
    (0..n)
        .map(|i| {
            let a = (i as f32 / n as f32) * TAU;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}
