//! Custom node renderers for the **3D Procedural Modeling & PBR Shader Graph**
//! (procedural geometry & shader graph style).
//!
//! Includes `mesh_primitive`, `noise_displace`, `csg_boolean`, `principled_bsdf` (with interactive
//! material color swatches), and `render_output`.

use std::f32::consts::TAU;

use antd_tokens::alpha_over;
use antd_tokens::types::{hex, mix, parse_hex};
use rune::{
    Anim, Color, Cursor, El, LineCap, Shape, StrokeStyle, Transition, canvas_with, col, el, row,
    text,
};

use super::super::chrome::ensure_aa;
use super::super::custom::NodeRenderContext;
use super::{
    chip_btn, circle_pts, ellipse_pts, node_surface_bg, parse_f32_param, recessed_bg, stepper_row,
};

const BSDF_SWATCHES: [&str; 6] = [
    "#1677FF", "#FF4D4F", "#52C41A", "#FAAD14", "#722ED1", "#13C2C2",
];

fn iso_project(p: [f32; 3], cx: f32, cy: f32, scale: f32) -> [f32; 2] {
    let sx = (p[0] - p[2]) * 0.866;
    let sy = (p[0] + p[2]) * 0.42 - p[1] * 0.90;
    [cx + sx * scale, cy + sy * scale]
}

/// **Mesh Primitive** (`mesh_primitive`): isometric wireframe cube / octahedron / torus + subdiv.
pub fn render_mesh_primitive(rctx: &NodeRenderContext<'_>) -> El {
    let shape_kind = rctx.param("shape").unwrap_or("Cube").to_owned();
    let subdiv = rctx.param("subdiv").unwrap_or("Med").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let shape_draw = shape_kind.clone();
    let subdiv_n = match subdiv.as_str() {
        "Low" => 1usize,
        "High" => 3usize,
        _ => 2usize,
    };

    let preview = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cx = w * 0.5;
        let cy = h * 0.52;
        let s = (w.min(h) * 0.34).max(6.0);
        let mut shape = Shape::with_capacity(48);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0F131A) } else { hex(0xEEF1F6) },
        );
        let wire = accent;
        let wire_dim = accent.alpha(0.45);
        match shape_draw.as_str() {
            "Octa" => {
                let top = iso_project([0.0, 1.15, 0.0], cx, cy, s);
                let bot = iso_project([0.0, -1.15, 0.0], cx, cy, s);
                let eq = [
                    iso_project([1.0, 0.0, 0.0], cx, cy, s),
                    iso_project([0.0, 0.0, 1.0], cx, cy, s),
                    iso_project([-1.0, 0.0, 0.0], cx, cy, s),
                    iso_project([0.0, 0.0, -1.0], cx, cy, s),
                ];
                // Front shaded faces
                shape = shape.fill(vec![top, eq[0], eq[1]], accent.alpha(0.24));
                shape = shape.fill(vec![top, eq[1], eq[2]], accent.alpha(0.14));
                shape = shape.fill(vec![bot, eq[0], eq[1]], accent.alpha(0.10));
                // Back dashed edges
                let dash = StrokeStyle::new()
                    .with_cap(LineCap::Butt)
                    .with_dash_array([2.5, 2.5]);
                shape = shape.stroke_styled([eq[2], eq[3]], false, 0.9, dash.clone(), wire_dim);
                shape = shape.stroke_styled([eq[3], eq[0]], false, 0.9, dash.clone(), wire_dim);
                shape = shape.stroke_styled([top, eq[3]], false, 0.9, dash.clone(), wire_dim);
                shape = shape.stroke_styled([bot, eq[3]], false, 0.9, dash, wire_dim);
                // Front solid edges
                for i in [0, 1, 2] {
                    shape = shape.segment(top, eq[i], 1.25, LineCap::Round, wire);
                    shape = shape.segment(bot, eq[i], 1.25, LineCap::Round, wire);
                }
                shape = shape.stroke_with([eq[0], eq[1], eq[2]], false, 1.25, LineCap::Round, wire);
                // Subdivision latitude lines
                if subdiv_n >= 2 {
                    for lv in 1..subdiv_n {
                        let f = lv as f32 / subdiv_n as f32;
                        let lerp = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                        let ring = vec![
                            lerp(top, eq[0]),
                            lerp(top, eq[1]),
                            lerp(top, eq[2]),
                        ];
                        shape = shape.stroke(ring, 0.8, wire_dim);
                        let ring_b = vec![
                            lerp(bot, eq[0]),
                            lerp(bot, eq[1]),
                            lerp(bot, eq[2]),
                        ];
                        shape = shape.stroke(ring_b, 0.8, wire_dim);
                    }
                }
            }
            "Torus" => {
                let big_r = 0.78_f32;
                let small_r = 0.30_f32;
                let rings = 6 + subdiv_n * 4;
                let segs = 14 + subdiv_n * 4;
                for ri in 0..rings {
                    let u = (ri as f32 / rings as f32) * TAU;
                    let loop_pts: Vec<[f32; 2]> = (0..=segs)
                        .map(|si| {
                            let v = (si as f32 / segs as f32) * TAU;
                            let r = big_r + small_r * v.cos();
                            iso_project([r * u.cos(), small_r * v.sin(), r * u.sin()], cx, cy, s)
                        })
                        .collect();
                    shape = shape.stroke(loop_pts, 0.9, accent.alpha(0.55));
                }
                for li in [0.0_f32, 0.25, 0.5, 0.75] {
                    let v = li * TAU;
                    let r = big_r + small_r * v.cos();
                    let lat: Vec<[f32; 2]> = (0..=28)
                        .map(|si| {
                            let u = (si as f32 / 28.0) * TAU;
                            iso_project([r * u.cos(), small_r * v.sin(), r * u.sin()], cx, cy, s)
                        })
                        .collect();
                    shape = shape.stroke(lat, 1.05, wire);
                }
            }
            _ => {
                // Cube with 3 visible shaded faces and subdivision grid
                let p = |x: f32, y: f32, z: f32| iso_project([x, y, z], cx, cy, s * 0.95);
                let top_f = vec![p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0)];
                let left_f = vec![p(-1.0, 1.0, 1.0), p(1.0, 1.0, 1.0), p(1.0, -1.0, 1.0), p(-1.0, -1.0, 1.0)];
                let right_f = vec![p(1.0, 1.0, 1.0), p(1.0, 1.0, -1.0), p(1.0, -1.0, -1.0), p(1.0, -1.0, 1.0)];
                shape = shape.fill(top_f.clone(), accent.alpha(0.28));
                shape = shape.fill(left_f.clone(), accent.alpha(0.16));
                shape = shape.fill(right_f.clone(), accent.alpha(0.09));
                // Inner subdivision lines
                for i in 1..subdiv_n {
                    let t = -1.0 + 2.0 * (i as f32 / subdiv_n as f32);
                    shape = shape.segment(p(t, 1.0, -1.0), p(t, 1.0, 1.0), 0.7, LineCap::Butt, wire_dim);
                    shape = shape.segment(p(-1.0, 1.0, t), p(1.0, 1.0, t), 0.7, LineCap::Butt, wire_dim);
                    shape = shape.segment(p(t, 1.0, 1.0), p(t, -1.0, 1.0), 0.7, LineCap::Butt, wire_dim);
                    shape = shape.segment(p(-1.0, t, 1.0), p(1.0, t, 1.0), 0.7, LineCap::Butt, wire_dim);
                    shape = shape.segment(p(1.0, 1.0, t), p(1.0, -1.0, t), 0.7, LineCap::Butt, wire_dim);
                    shape = shape.segment(p(1.0, t, -1.0), p(1.0, t, 1.0), 0.7, LineCap::Butt, wire_dim);
                }
                shape = shape.stroke_with(top_f, true, 1.25, LineCap::Round, wire);
                shape = shape.stroke_with(left_f, true, 1.25, LineCap::Round, wire);
                shape = shape.stroke_with(right_f, true, 1.25, LineCap::Round, wire);
            }
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(64.0))
    .inert();

    let mut shape_row = row().w_full().gap(rctx.scale_px(3.0)).center_y();
    for (i, sp) in ["Cube", "Octa", "Torus"].iter().enumerate() {
        shape_row = shape_row.child(
            chip_btn(
                rctx,
                format!("{}/m3p-{}-shape-{i}", rctx.graph_key, rctx.node.id),
                format!("Mesh shape {sp}"),
                *sp,
                shape_kind == *sp,
                accent,
                rctx.update_param_handler("shape", *sp),
            )
            .grow(1.0)
            .min_w(0.0),
        );
    }

    let mut sub_row = row().w_full().gap(rctx.scale_px(3.0)).center_y();
    for (i, lv) in ["Low", "Med", "High"].iter().enumerate() {
        sub_row = sub_row.child(
            chip_btn(
                rctx,
                format!("{}/m3p-{}-subdiv-{i}", rctx.graph_key, rctx.node.id),
                format!("Subdivision {lv}"),
                *lv,
                subdiv == *lv,
                accent,
                rctx.update_param_handler("subdiv", *lv),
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
        .gap(rctx.scale_px(4.0))
        .child(preview)
        .child(shape_row)
        .child(sub_row)
}

/// **Noise Displace** (`noise_displace`): 8×5 procedural value-noise grid + Scale/Strength steppers.
pub fn render_noise_displace(rctx: &NodeRenderContext<'_>) -> El {
    let scale = parse_f32_param(rctx, "scale", 4.0).clamp(1.0, 10.0);
    let strength = parse_f32_param(rctx, "strength", 0.45).clamp(0.05, 1.0);
    let accent = rctx.node.accent;
    let dark = rctx.dark;

    let grid = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cols = 8usize;
        let rows = 5usize;
        let mut shape = Shape::with_capacity(cols * rows + 2);
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0D1117) } else { hex(0x1E222A) },
        );
        let cw = (w - 4.0) / cols as f32;
        let ch = (h - 4.0) / rows as f32;
        for ry in 0..rows {
            for rx in 0..cols {
                let u = rx as f32 * 0.42 * scale * 0.35;
                let v = ry as f32 * 0.57 * scale * 0.35;
                let raw = ((u.sin() * v.cos() + (u * 1.7 + v * 1.3).sin() * 0.5) * 0.5 + 0.5).clamp(0.0, 1.0);
                let luma = (0.5 + (raw - 0.5) * strength * 1.4).clamp(0.08, 0.96);
                let tile = mix(hex(0x121826), mix(accent, Color::WHITE, 0.55), luma);
                shape = shape.rounded_rect(
                    [2.0 + rx as f32 * cw + 0.6, 2.0 + ry as f32 * ch + 0.6, (cw - 1.2).max(1.0), (ch - 1.2).max(1.0)],
                    1.0,
                    tile,
                );
            }
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(48.0))
    .inert();

    let gk = rctx.graph_key;
    let nid = &rctx.node.id;
    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(4.0))
        .child(grid)
        .child(stepper_row(
            rctx,
            format!("{gk}/m3n-{nid}-scale-dec"),
            format!("{gk}/m3n-{nid}-scale-inc"),
            "Scale",
            format!("{scale:.1}"),
            (scale - 1.0) / 9.0,
            accent,
            rctx.update_param_handler("scale", format!("{:.1}", (scale - 0.5).clamp(1.0, 10.0))),
            rctx.update_param_handler("scale", format!("{:.1}", (scale + 0.5).clamp(1.0, 10.0))),
        ))
        .child(stepper_row(
            rctx,
            format!("{gk}/m3n-{nid}-strength-dec"),
            format!("{gk}/m3n-{nid}-strength-inc"),
            "Str",
            format!("{strength:.2}"),
            strength,
            accent,
            rctx.update_param_handler("strength", format!("{:.2}", (strength - 0.10).clamp(0.05, 1.0))),
            rctx.update_param_handler("strength", format!("{:.2}", (strength + 0.10).clamp(0.05, 1.0))),
        ))
}

/// **CSG Boolean** (`csg_boolean`): dual-circle Venn diagram + `Union` / `Diff` / `Intersect` chips.
pub fn render_csg_boolean(rctx: &NodeRenderContext<'_>) -> El {
    let op = rctx.param("operation").unwrap_or("Diff").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;
    let op_draw = op.clone();

    let venn = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cy = h * 0.5;
        let r = (h * 0.36).max(6.0);
        let off = r * 0.56;
        let c1 = [w * 0.5 - off, cy];
        let c2 = [w * 0.5 + off, cy];
        let bg = if dark { hex(0x0F131A) } else { hex(0xEEF2F6) };
        let mut shape = Shape::with_capacity(24);
        shape = shape.rounded_rect([0.0, 0.0, w, h], 3.0, bg);

        let p1 = circle_pts(c1[0], c1[1], r, 24);
        let p2 = circle_pts(c2[0], c2[1], r, 24);
        let dash = StrokeStyle::new()
            .with_cap(LineCap::Butt)
            .with_dash_array([3.0, 2.5]);

        match op_draw.as_str() {
            "Union" => {
                shape = shape.fill(p1.clone(), accent.alpha(0.32));
                shape = shape.fill(p2.clone(), accent.alpha(0.32));
                shape = shape.stroke_with(p1, true, 1.5, LineCap::Round, accent);
                shape = shape.stroke_with(p2, true, 1.5, LineCap::Round, accent);
            }
            "Intersect" => {
                shape = shape.stroke_with(p1, true, 1.0, LineCap::Round, accent.alpha(0.35));
                shape = shape.stroke_with(p2, true, 1.0, LineCap::Round, accent.alpha(0.35));
                // Analytical lens polygon where both disks overlap.
                let half_angle = (off / r).clamp(-1.0, 1.0).acos();
                let mut lens = Vec::with_capacity(24);
                for i in 0..=10 {
                    let t = i as f32 / 10.0;
                    let a = -half_angle + 2.0 * half_angle * t;
                    lens.push([c1[0] + r * a.cos(), c1[1] + r * a.sin()]);
                }
                for i in 0..=10 {
                    let t = i as f32 / 10.0;
                    let a = std::f32::consts::PI - half_angle + 2.0 * half_angle * t;
                    lens.push([c2[0] + r * a.cos(), c2[1] + r * a.sin()]);
                }
                shape = shape.fill(lens.clone(), accent.alpha(0.55));
                shape = shape.stroke_with(lens, true, 1.5, LineCap::Round, accent);
            }
            _ => {
                // Difference: A minus B
                shape = shape.fill(p1.clone(), accent.alpha(0.36));
                shape = shape.stroke_with(p1, true, 1.4, LineCap::Round, accent);
                shape = shape.fill(p2.clone(), bg);
                shape = shape.stroke_styled(p2, true, 1.2, dash, accent.alpha(0.85));
            }
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(54.0))
    .inert();

    let mut chips = row().w_full().gap(rctx.scale_px(3.0)).center_y();
    for (i, mode) in ["Union", "Diff", "Intersect"].iter().enumerate() {
        let short = if *mode == "Intersect" { "Inter" } else { *mode };
        chips = chips.child(
            chip_btn(
                rctx,
                format!("{}/m3b-{}-op-{i}", rctx.graph_key, rctx.node.id),
                format!("Boolean mode {mode}"),
                short,
                op == *mode,
                accent,
                rctx.update_param_handler("operation", *mode),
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
        .child(venn)
        .child(chips)
}

/// **Principled BSDF** (`principled_bsdf`): vector shaded material sphere + 6 live color swatches
/// + interactive `Metallic` / `Roughness` steppers.
pub fn render_principled_bsdf(rctx: &NodeRenderContext<'_>) -> El {
    let base_hex = rctx.param("base_color").unwrap_or("#1677FF").to_owned();
    let base_color = parse_hex(&base_hex).unwrap_or_else(|| hex(0x1677FF));
    let metallic = parse_f32_param(rctx, "metallic", 0.70).clamp(0.0, 1.0);
    let roughness = parse_f32_param(rctx, "roughness", 0.25).clamp(0.05, 1.0);
    let dark = rctx.dark;
    let accent = base_color;

    let sphere = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cx = w * 0.5;
        let cy = h * 0.48;
        let r = (h * 0.40).max(8.0);
        let mut shape = Shape::with_capacity(24);
        // Studio backdrop with subtle horizon strip
        shape = shape.rounded_rect(
            [0.0, 0.0, w, h],
            3.0,
            if dark { hex(0x0D1117) } else { hex(0x1B222C) },
        );
        shape = shape.rect([0.0, h * 0.66, w, h * 0.34], hex(0x141922));
        // Contact shadow ellipse
        shape = shape.fill(
            ellipse_pts(cx, cy + r * 0.94, r * 1.08, r * 0.22, 18),
            Color::BLACK.alpha(0.45),
        );
        // Base shadow core -> diffuse dome -> lit dome -> Fresnel rim -> glossy highlight
        let dark_core = mix(Color::BLACK, base_color, 0.32 + (1.0 - metallic) * 0.14);
        shape = shape.fill(circle_pts(cx, cy, r, 28), dark_core);
        shape = shape.fill(
            circle_pts(cx - r * 0.06, cy - r * 0.07, r * 0.90, 26),
            mix(dark_core, base_color, 0.85),
        );
        let mid_lit = mix(base_color, Color::WHITE, 0.16 + (1.0 - roughness) * 0.12);
        shape = shape.fill(
            circle_pts(cx - r * 0.16, cy - r * 0.18, r * 0.68, 22),
            mid_lit.alpha(0.85),
        );
        // Subtle Fresnel rim reflection arc
        let rim = circle_pts(cx, cy, r - 0.8, 28);
        shape = shape.stroke_with(
            rim,
            true,
            1.1,
            LineCap::Round,
            mix(base_color, Color::WHITE, 0.45).alpha(0.32 + metallic * 0.28),
        );
        // Specular spot shrinks & brightens as roughness decreases; metallic tints toward base.
        let spec_r = (r * (0.14 + roughness * 0.24)).max(2.0);
        let spec_col = mix(Color::WHITE, base_color, metallic * 0.55)
            .alpha((0.88 - roughness * 0.55).clamp(0.22, 0.92));
        shape = shape.fill(
            ellipse_pts(cx - r * 0.30, cy - r * 0.34, spec_r * 1.15, spec_r * 0.78, 14),
            spec_col,
        );
        if roughness < 0.45 {
            shape = shape.fill(
                circle_pts(cx - r * 0.33, cy - r * 0.37, (spec_r * 0.38).max(1.2), 10),
                Color::WHITE.alpha(0.92),
            );
        }
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(66.0))
    .inert();

    let surf = node_surface_bg(rctx);
    let enabled = !rctx.locked;
    let gk = rctx.graph_key;
    let nid = &rctx.node.id;
    let mut swatches = row().w_full().justify_between().center_y().px(rctx.scale_px(4.0));
    for (i, hex_str) in BSDF_SWATCHES.iter().enumerate() {
        let sw_col = parse_hex(hex_str).unwrap_or_else(|| hex(0x1677FF));
        let is_active = base_hex.eq_ignore_ascii_case(hex_str);
        let outer_sz = rctx.scale_px(17.0);
        let gap_sz = rctx.scale_px(13.0);
        let core_sz = rctx.scale_px(10.0);
        // Concentric borderless disks for anti-aliased circular active ring (no `.border()`!).
        let mut dot = el()
            .key(format!("{gk}/bsdf-{nid}-swatch-{i}"))
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT)
            .role("button")
            .label(format!("Base color {hex_str}"))
            .size(outer_sz, outer_sz)
            .radius(outer_sz * 0.5)
            .fill(if is_active { sw_col } else { Color::TRANSPARENT })
            .cursor(if enabled {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .focusable(enabled)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .child(
                el().size(gap_sz, gap_sz)
                    .radius(gap_sz * 0.5)
                    .fill(if is_active { surf } else { Color::TRANSPARENT })
                    .center()
                    .child(
                        el().size(core_sz, core_sz)
                            .radius(core_sz * 0.5)
                            .fill(sw_col),
                    ),
            );
        dot = if enabled {
            dot.on_press(rctx.update_param_handler("base_color", *hex_str))
        } else {
            dot.aria_disabled(true).opacity(0.62)
        };
        swatches = swatches.child(rctx.nopan(dot));
    }

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(5.0))
        .gap(rctx.scale_px(4.0))
        .child(sphere)
        .child(swatches)
        .child(stepper_row(
            rctx,
            format!("{gk}/bsdf-{nid}-metallic-dec"),
            format!("{gk}/bsdf-{nid}-metallic-inc"),
            "Metal",
            format!("{metallic:.2}"),
            metallic,
            accent,
            rctx.update_param_handler("metallic", format!("{:.2}", (metallic - 0.10).clamp(0.0, 1.0))),
            rctx.update_param_handler("metallic", format!("{:.2}", (metallic + 0.10).clamp(0.0, 1.0))),
        ))
        .child(stepper_row(
            rctx,
            format!("{gk}/bsdf-{nid}-roughness-dec"),
            format!("{gk}/bsdf-{nid}-roughness-inc"),
            "Rough",
            format!("{roughness:.2}"),
            roughness,
            accent,
            rctx.update_param_handler("roughness", format!("{:.2}", (roughness - 0.10).clamp(0.05, 1.0))),
            rctx.update_param_handler("roughness", format!("{:.2}", (roughness + 0.10).clamp(0.05, 1.0))),
        ))
}

/// **Render Output** (`render_output`): studio composite sculpture preview + spp & tris chips.
pub fn render_render_output(rctx: &NodeRenderContext<'_>) -> El {
    let samples = rctx.param("samples").unwrap_or("128 spp").to_owned();
    let tris = rctx.param("tris").unwrap_or("24.6k tris").to_owned();
    let accent = rctx.node.accent;
    let dark = rctx.dark;

    let preview = canvas_with(move |sz, _| {
        let w = sz[0].max(1.0);
        let h = sz[1].max(1.0);
        let cx = w * 0.5;
        let cy = h * 0.52;
        let s = (w.min(h) * 0.34).max(7.0);
        let mut shape = Shape::with_capacity(28);
        shape = shape.rounded_rect([0.0, 0.0, w, h], 3.0, hex(0x0B0F17));
        // Studio horizon floor grid
        let floor_y = h * 0.70;
        shape = shape.rect([0.0, floor_y, w, h - floor_y], hex(0x131926));
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let bx = w * (0.06 + t * 0.88);
            shape = shape.segment(
                [cx + (bx - cx) * 0.45, floor_y],
                [bx, h],
                0.7,
                LineCap::Butt,
                Color::WHITE.alpha(0.09),
            );
        }
        // Key-light glow halo
        shape = shape.fill(circle_pts(cx - s * 0.55, cy - s * 0.55, s * 1.1, 18), accent.alpha(0.22));
        // Faceted composite gem sculpture
        let top = [cx, cy - s * 1.05];
        let bot = [cx, cy + s * 0.86];
        let l = [cx - s * 0.92, cy - s * 0.08];
        let m = [cx, cy + s * 0.14];
        let r = [cx + s * 0.92, cy - s * 0.08];
        shape = shape.fill(vec![top, l, m], mix(accent, Color::WHITE, 0.32));
        shape = shape.fill(vec![top, m, r], mix(accent, hex(0x141B29), 0.25));
        shape = shape.fill(vec![l, bot, m], mix(accent, hex(0x0B0E17), 0.42));
        shape = shape.fill(vec![m, bot, r], mix(accent, hex(0x05080F), 0.62));
        shape = shape.stroke_with([top, r, bot, l], true, 1.1, LineCap::Round, Color::WHITE.alpha(0.45));
        shape
    })
    .transition(Transition::none())
    .frame_motion(Anim::INSTANT)
    .w_full()
    .h(rctx.scale_px(62.0))
    .inert();

    let next_spp = match samples.as_str() {
        "64 spp" => "128 spp",
        "128 spp" => "256 spp",
        _ => "64 spp",
    };
    let rec = recessed_bg(rctx);
    let badge_fg = ensure_aa(rctx.theme.color_text_secondary, rec, dark);
    let tint_bg = Color {
        a: 1.0,
        ..alpha_over(accent.alpha(if dark { 0.14 } else { 0.08 }), node_surface_bg(rctx))
    };

    col()
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .w_full()
        .h_full()
        .px(rctx.scale_px(8.0))
        .py(rctx.scale_px(6.0))
        .gap(rctx.scale_px(5.0))
        .child(preview)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(rctx.scale_px(4.0))
                .child(chip_btn(
                    rctx,
                    format!("{}/m3r-{}-spp", rctx.graph_key, rctx.node.id),
                    "Cycle render samples".into(),
                    samples,
                    true,
                    accent,
                    rctx.update_param_handler("samples", next_spp),
                ))
                .child(
                    el().h(rctx.scale_px(18.0))
                        .px(rctx.scale_px(5.0))
                        .radius(rctx.scale_px(4.0))
                        .fill(tint_bg)
                        .center()
                        .shrink_by(0.0)
                        .child(
                            text(tris)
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
