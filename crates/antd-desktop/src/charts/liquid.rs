//! Water-wave percentage gauge ([`LiquidChart`]) supporting `Circle`, `Diamond`, `RoundedRect`
//! ([`LiquidShape::RECT`]), `Triangle`, `Pin`, and `Star` silhouettes with dual-layer sine waves
//! rendered by a 4× RGSS WGSL shader ([`shader_spec`]).
//!
//! Strictly **`0 FPS` idle by default** (`animated = false` omits `.clock(true)`). Turning the
//! wave animation toggle ON enables continuous GPU oscillation; turning it OFF immediately drops
//! back to `0 FPS`. Automatically falls back to a CPU vector `Shape` while the shader is
//! `ShaderStatus::Pending | Failed`.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::{contrast_ratio, hex, linear_to_srgb, mix};
use rune::{
    Color, El, ElementShader, LineCap, PointerEvent, PointerHandler, ShaderSpec, ShaderStatus,
    ShaderUniforms, Shape, TextStyle, TxHandler, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip_placed};
use super::theme::chart_surface;
use crate::locale::DesktopLocale;

/// Outer container silhouette for [`LiquidChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LiquidShape {
    #[default]
    Circle,
    Diamond,
    RoundedRect,
    Triangle,
    Pin,
    Star,
}

impl LiquidShape {
    /// Convenience alias for [`LiquidShape::RoundedRect`].
    pub const RECT: LiquidShape = LiquidShape::RoundedRect;
}

const LIQUID_WAVE_WGSL: &str = r#"
fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_equilateral_triangle(p_in: vec2<f32>, r: f32) -> f32 {
    let k = 1.7320508;
    var p = vec2<f32>(abs(p_in.x) - r, -p_in.y + r / k);
    if (p.x + k * p.y > 0.0) {
        p = vec2<f32>(p.x - k * p.y, -k * p.x - p.y) * 0.5;
    }
    p.x = p.x - clamp(p.x, -2.0 * r, 0.0);
    return -length(p) * sign(p.y);
}

fn sd_pin(p_in: vec2<f32>, half_sz: f32) -> f32 {
    // Classic upward-rounded water-drop / pin pointing downward.
    let head_c = vec2<f32>(0.0, -half_sz * 0.18);
    let head_r = half_sz * 0.62;
    let d_head = length(p_in - head_c) - head_r;
    // Lower conical tail bridging cleanly to (0, +half_sz * 0.94).
    let p = vec2<f32>(abs(p_in.x), p_in.y);
    let a = vec2<f32>(head_r * 0.86, head_c.y + head_r * 0.50);
    let b = vec2<f32>(0.0, half_sz * 0.94);
    let ab = b - a;
    let pa = p - a;
    let h = clamp(dot(pa, ab) / max(dot(ab, ab), 1e-5), 0.0, 1.0);
    let seg_d = length(pa - ab * h);
    let inside_cone = (p.y >= a.y) && (p.y <= b.y) && (p.x <= mix(a.x, b.x, h));
    let d_cone = select(seg_d, -seg_d, inside_cone);
    return min(d_head, d_cone);
}

fn sd_star5(p_in: vec2<f32>, r: f32, rf: f32) -> f32 {
    let k1 = vec2<f32>(0.809016994375, -0.587785252292);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var p = vec2<f32>(abs(p_in.x), -p_in.y);
    p = p - 2.0 * max(dot(k1, p), 0.0) * k1;
    p = p - 2.0 * max(dot(k2, p), 0.0) * k2;
    p.x = abs(p.x);
    p.y = p.y - r;
    let ba = rf * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let h = clamp(dot(p, ba) / max(dot(ba, ba), 1e-5), 0.0, r);
    return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}

fn liquid_sdf(p: vec2<f32>, half_sz: f32, shape_kind: u32) -> f32 {
    if (shape_kind == 1u) {
        let rp = vec2<f32>(p.x * 0.70710678 + p.y * 0.70710678, -p.x * 0.70710678 + p.y * 0.70710678);
        return sd_rounded_box(rp, vec2<f32>(half_sz * 0.68), half_sz * 0.14);
    }
    if (shape_kind == 2u) {
        return sd_rounded_box(p, vec2<f32>(half_sz * 0.90), half_sz * 0.24);
    }
    if (shape_kind == 3u) {
        let r = half_sz * 0.86;
        return sd_equilateral_triangle(vec2<f32>(p.x, p.y - half_sz * 0.12), r) - half_sz * 0.05;
    }
    if (shape_kind == 4u) {
        return sd_pin(p, half_sz);
    }
    if (shape_kind == 5u) {
        return sd_star5(vec2<f32>(p.x, p.y - half_sz * 0.06), half_sz * 0.98, 0.44);
    }
    return length(p) - half_sz;
}

fn blend_srgb(dst_rgb: vec3<f32>, dst_a: f32, src: vec4<f32>, cov: f32) -> vec4<f32> {
    let a = clamp(src.a * cov, 0.0, 1.0);
    let out_rgb = src.rgb * a + dst_rgb * (1.0 - a);
    let out_a = a + dst_a * (1.0 - a);
    return vec4<f32>(out_rgb, out_a);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let sc = max(u_rune.scale, 0.1);
    let half_sz = min(u_rune.pixel_size.x, u_rune.pixel_size.y) * 0.46;
    let pct = clamp(u_rune.params[0u].x, 0.0, 1.0);
    let shape_kind = u32(u_rune.params[0u].y + 0.5);
    let anim_on = u_rune.params[0u].z > 0.5;
    let ring_w = max(u_rune.params[0u].w * sc, 2.0);
    let wave_c = u_rune.params[1u];
    let back_c = u_rune.params[2u];
    let bg_c = u_rune.params[3u];

    let t = select(0.65, u_rune.time * 2.2, anim_on);
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * u_rune.pixel_size;

    let inner_half = max(half_sz - ring_w - 3.0 * sc, 8.0);
    var acc_rgb = vec3<f32>(0.0);
    var acc_a = 0.0;

    for (var s = 0u; s < 4u; s = s + 1u) {
        var off = vec2<f32>(-0.125, 0.375);
        if (s == 0u) { off = vec2<f32>(-0.375, -0.125); }
        else if (s == 1u) { off = vec2<f32>(0.125, -0.375); }
        else if (s == 2u) { off = vec2<f32>(0.375, 0.125); }
        let sp = p + off;

        let d_outer = liquid_sdf(sp, half_sz, shape_kind);
        let d_inner = liquid_sdf(sp, inner_half, shape_kind);
        let d_ring = max(d_outer, -(d_outer + ring_w));
        let cov_ring = clamp(0.5 - d_ring * 1.4, 0.0, 1.0);
        let cov_in = clamp(0.5 - d_inner * 1.4, 0.0, 1.0);

        var layer = vec4<f32>(0.0);
        if (cov_in > 0.0) {
            layer = blend_srgb(layer.rgb, layer.a, bg_c, cov_in);
            let norm_x = sp.x / max(inner_half, 1.0);
            let level_y = inner_half * (1.0 - 2.0 * pct);
            let amp = inner_half * 0.065 * select(1.0, 0.0, pct <= 0.005 || pct >= 0.995);
            let wave1_y = level_y + sin(norm_x * 3.14159265 * 1.6 + t) * amp;
            let wave2_y = level_y + sin(norm_x * 3.14159265 * 1.4 - t * 0.8 + 1.5) * (amp * 0.85);
            let cov_w2 = clamp(0.5 + (sp.y - wave2_y) * 1.1, 0.0, 1.0) * cov_in;
            let cov_w1 = clamp(0.5 + (sp.y - wave1_y) * 1.1, 0.0, 1.0) * cov_in;
            layer = blend_srgb(layer.rgb, layer.a, back_c, cov_w2);
            layer = blend_srgb(layer.rgb, layer.a, wave_c, cov_w1);
        }
        layer = blend_srgb(layer.rgb, layer.a, vec4<f32>(wave_c.rgb, 0.92), cov_ring);
        acc_rgb = acc_rgb + layer.rgb;
        acc_a = acc_a + layer.a;
    }

    let avg_a = acc_a * 0.25;
    if (avg_a <= 1e-5) {
        return vec4<f32>(0.0);
    }
    let straight_rgb = clamp((acc_rgb * 0.25) / avg_a, vec3<f32>(0.0), vec3<f32>(1.0));
    return rune_from_srgb(vec4<f32>(straight_rgb, avg_a));
}
"#;

static LIQUID_SHADER: OnceLock<ShaderSpec> = OnceLock::new();

/// Exposes the compiled WGSL [`ShaderSpec`] for [`LiquidChart`] (registered in `builtin_shaders()`).
pub fn shader_spec() -> ShaderSpec {
    LIQUID_SHADER
        .get_or_init(|| ShaderSpec::new(LIQUID_WAVE_WGSL))
        .clone()
}

/// Returns the visual vertical centroid ratio (`0.0..=1.0` of vessel height) for each
/// [`LiquidShape`] so center typography sits inside the widest, visually balanced core.
pub fn liquid_center_y_ratio(shape: LiquidShape) -> f32 {
    match shape {
        LiquidShape::Circle | LiquidShape::RoundedRect | LiquidShape::Diamond => 0.50,
        LiquidShape::Pin => 0.39,
        LiquidShape::Triangle => 0.63,
        LiquidShape::Star => 0.53,
    }
}

/// Returns `(pct_font_size, pct_line_height, sub_font_size, sub_line_height)` scaled per shape
/// so narrow silhouettes (`Star`, `Pin`, `Triangle`) keep typography clear of the outer stroke.
fn liquid_font_metrics(shape: LiquidShape, sz: f32) -> (f32, f32, f32, f32) {
    match shape {
        LiquidShape::Circle | LiquidShape::RoundedRect | LiquidShape::Diamond => {
            let pct_sz = (sz * 0.165).clamp(16.0, 26.0);
            (pct_sz, (pct_sz * 1.12).ceil(), 10.5, 13.0)
        }
        LiquidShape::Pin | LiquidShape::Triangle => {
            let pct_sz = (sz * 0.145).clamp(15.0, 23.0);
            (pct_sz, (pct_sz * 1.12).ceil(), 10.0, 12.5)
        }
        LiquidShape::Star => {
            let pct_sz = (sz * 0.132).clamp(14.0, 21.0);
            (pct_sz, (pct_sz * 1.12).ceil(), 9.5, 11.5)
        }
    }
}

/// Returns `(ink_color, per_glyph_halo_color)` with luminance-aware contrast matching the
/// exact sRGB layer stack rendered by `LIQUID_WAVE_WGSL` (transparent text backdrop).
pub fn liquid_text_ink_and_halo(
    fill: Color,
    bg: Color,
    percent: f32,
    shape: LiquidShape,
) -> (Color, Color) {
    let interior_bg = mix(fill, bg, 0.08);
    let back_wave = mix(fill, interior_bg, 0.36);
    let front_wave = mix(fill, back_wave, 0.78);
    let cy = liquid_center_y_ratio(shape);
    // Approximate fill percentage where the wave meniscus crosses the shape's visual centroid.
    let centroid_pct = (0.5 - (cy - 0.5) * (0.5 / 0.42)).clamp(0.0, 1.0);

    let white = Color::WHITE;
    let dark_ink = hex(0x141414);
    let ink = if percent >= centroid_pct + 0.12 {
        // Predominantly submerged in the front wave.
        if contrast_ratio(white, front_wave) > contrast_ratio(dark_ink, front_wave) {
            white
        } else {
            dark_ink
        }
    } else if percent <= centroid_pct - 0.12 {
        // Predominantly in the unfilled air region above the wave.
        if contrast_ratio(white, interior_bg) > contrast_ratio(dark_ink, interior_bg) {
            white
        } else {
            dark_ink
        }
    } else {
        // Meniscus crosses the text band: maximize the worst-case contrast across air and wave.
        let min_white = contrast_ratio(white, front_wave).min(contrast_ratio(white, interior_bg));
        let min_dark =
            contrast_ratio(dark_ink, front_wave).min(contrast_ratio(dark_ink, interior_bg));
        if min_white > min_dark {
            white
        } else {
            dark_ink
        }
    };
    let halo = if contrast_ratio(ink, Color::BLACK) < contrast_ratio(ink, Color::WHITE) {
        Color::WHITE.alpha(0.72)
    } else {
        hex(0x0A0E14).alpha(0.68)
    };
    (ink, halo)
}

#[derive(Clone, Copy, Debug, Default)]
struct LiquidUiState {
    wave_override: Option<bool>,
    shape_override: Option<LiquidShape>,
    hovered: bool,
    hover_pos: [f32; 2],
}

/// Semantic sub-parts exposed by [`LiquidChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiquidPart {
    Root,
    Header,
    Vessel,
    Center,
    Tooltip,
}

#[inline]
fn srgb4(c: Color, alpha: f32) -> [f32; 4] {
    [
        linear_to_srgb(c.r),
        linear_to_srgb(c.g),
        linear_to_srgb(c.b),
        alpha.clamp(0.0, 1.0),
    ]
}

/// Generates the closed CPU fallback silhouette polyline for every [`LiquidShape`].
pub fn liquid_outline_points(sz: f32, shape_kind: LiquidShape) -> Vec<[f32; 2]> {
    let c = sz * 0.5;
    let r = sz * 0.44;
    match shape_kind {
        LiquidShape::Circle => (0..32)
            .map(|i| {
                let a = std::f32::consts::TAU * (i as f32 / 32.0);
                [c + a.cos() * r, c + a.sin() * r]
            })
            .collect(),
        LiquidShape::Diamond => vec![[c, c - r], [c + r, c], [c, c + r], [c - r, c]],
        LiquidShape::RoundedRect => {
            let w = r * 1.8;
            let hw = w * 0.5;
            let cr = w * 0.18;
            let mut pts = Vec::with_capacity(20);
            for (cx_k, cy_k, a0) in [
                (c + hw - cr, c - hw + cr, -std::f32::consts::FRAC_PI_2),
                (c + hw - cr, c + hw - cr, 0.0),
                (c - hw + cr, c + hw - cr, std::f32::consts::FRAC_PI_2),
                (c - hw + cr, c - hw + cr, std::f32::consts::PI),
            ] {
                for s in 0..=4 {
                    let a = a0 + std::f32::consts::FRAC_PI_2 * (s as f32 / 4.0);
                    pts.push([cx_k + a.cos() * cr, cy_k + a.sin() * cr]);
                }
            }
            pts
        }
        LiquidShape::Triangle => {
            let top = [c, c - r * 0.92];
            let br = [c + r * 0.96, c + r * 0.78];
            let bl = [c - r * 0.96, c + r * 0.78];
            vec![top, br, bl]
        }
        LiquidShape::Pin => {
            let head_cy = c - r * 0.18;
            let head_r = r * 0.62;
            let mut pts = Vec::with_capacity(28);
            // Upper circular arc spanning left tangent -> top -> right tangent.
            let a_start = std::f32::consts::PI * 0.84;
            let a_end = std::f32::consts::TAU + std::f32::consts::PI * 0.16;
            for i in 0..=24 {
                let a = a_start + (a_end - a_start) * (i as f32 / 24.0);
                pts.push([c + a.cos() * head_r, head_cy + a.sin() * head_r]);
            }
            pts.push([c, c + r * 0.94]);
            pts
        }
        LiquidShape::Star => {
            let cy = c + r * 0.06;
            let outer_r = r * 0.98;
            let inner_r = outer_r * 0.44;
            (0..10)
                .map(|i| {
                    let a = -FRAC_PI_2 + TAU * (i as f32 / 10.0);
                    let rad = if i % 2 == 0 { outer_r } else { inner_r };
                    [c + a.cos() * rad, cy + a.sin() * rad]
                })
                .collect()
        }
    }
}

/// Computes all even-odd clipped horizontal `(min_x, max_x)` intervals inside a polygon at `y`.
fn polygon_scanline_spans(y: f32, outline: &[[f32; 2]]) -> Vec<(f32, f32)> {
    let n = outline.len();
    if n < 3 {
        return Vec::new();
    }
    let mut xs = Vec::with_capacity(4);
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
            let t = (y - a[1]) / (b[1] - a[1]);
            xs.push(a[0] + t * (b[0] - a[0]));
        }
    }
    xs.sort_by(f32::total_cmp);
    let mut out = Vec::with_capacity(xs.len() / 2);
    for pair in xs.as_chunks::<2>().0 {
        let lx = pair[0] + 2.0;
        let rx = pair[1] - 2.0;
        if rx - lx > 0.5 {
            out.push((lx, rx));
        }
    }
    out
}

/// Returns the clipped `(min_x, max_x)` horizontal span of the vessel interior at scanline `y`.
#[cfg_attr(not(test), allow(dead_code))]
fn scanline_half_span(y: f32, c: f32, r: f32, shape_kind: LiquidShape) -> Option<(f32, f32)> {
    let dy = y - c;
    let hw = match shape_kind {
        LiquidShape::Circle => {
            if dy.abs() >= r {
                return None;
            }
            (r * r - dy * dy).sqrt()
        }
        LiquidShape::Diamond => {
            let rem = r - dy.abs();
            if rem <= 0.0 {
                return None;
            }
            rem
        }
        LiquidShape::RoundedRect => {
            let b = r * 0.9;
            if dy.abs() >= b {
                return None;
            }
            b
        }
        LiquidShape::Triangle => {
            let y_top = c - r * 0.92;
            let y_bot = c + r * 0.78;
            if y < y_top || y > y_bot {
                return None;
            }
            let t = ((y - y_top) / (y_bot - y_top).max(1.0)).clamp(0.0, 1.0);
            r * 0.96 * t
        }
        LiquidShape::Pin => {
            let head_cy = c - r * 0.18;
            let head_r = r * 0.62;
            let tip_y = c + r * 0.94;
            let join_y = head_cy + head_r * 0.50;
            if y < head_cy - head_r || y > tip_y {
                return None;
            }
            if y <= join_y {
                let ddy = y - head_cy;
                (head_r * head_r - ddy * ddy).max(0.0).sqrt()
            } else {
                let t = ((y - join_y) / (tip_y - join_y).max(1.0)).clamp(0.0, 1.0);
                head_r * 0.86 * (1.0 - t)
            }
        }
        LiquidShape::Star => {
            let outline = liquid_outline_points(c * 2.0, LiquidShape::Star);
            let spans = polygon_scanline_spans(y, &outline);
            let lx = spans.first()?.0;
            let rx = spans.last()?.1;
            return (rx - lx > 0.5).then_some((lx, rx));
        }
    };
    let clamped = (hw - 2.0).max(0.0);
    (clamped > 0.5).then_some((c - clamped, c + clamped))
}

fn build_liquid_fallback(
    sz: f32,
    pct: f32,
    shape_kind: LiquidShape,
    color: Color,
    bg: Color,
) -> Shape {
    let c = sz * 0.5;
    let r = sz * 0.44;
    let outline = liquid_outline_points(sz, shape_kind);
    let mut sh = Shape::with_capacity(24).view_box(sz, sz);
    sh = sh.fill(outline.clone(), bg.alpha(0.95));

    let pct_c = pct.clamp(0.0, 1.0);
    let (y_top, y_bot) = match shape_kind {
        LiquidShape::Triangle => (c - r * 0.92, c + r * 0.78),
        LiquidShape::Pin => (c - r * 0.80, c + r * 0.94),
        LiquidShape::Star => {
            let mn = outline.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            let mx = outline.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
            (mn, mx)
        }
        _ => (c - r * 0.92, c + r * 0.92),
    };
    let level_y = y_bot - (y_bot - y_top) * pct_c;

    // Clipped horizontal scanline strips keep fallback wave fill strictly inside all 6 silhouettes
    // (including both concave arms of `LiquidShape::Star`).
    let bands = 14usize;
    let band_h = ((y_bot - level_y) / bands as f32).max(0.0);
    if band_h > 0.25 {
        for i in 0..bands {
            let sy = level_y + (i as f32 + 0.5) * band_h;
            let spans = if shape_kind == LiquidShape::Star {
                polygon_scanline_spans(sy, &outline)
            } else {
                scanline_half_span(sy, c, r, shape_kind).into_iter().collect()
            };
            for (lx, rx) in spans {
                let mid = (lx + rx) * 0.5;
                let y0 = level_y + i as f32 * band_h;
                let y1 = y0 + band_h + 0.6;
                let crest = if i == 0 {
                    (r * 0.045) * (1.0 - (pct_c - 0.5).abs() * 1.6).max(0.0)
                } else {
                    0.0
                };
                sh = sh.fill(
                    vec![
                        [lx, y0 - crest],
                        [mid, y0 + crest],
                        [rx, y0 - crest * 0.6],
                        [rx, y1],
                        [lx, y1],
                    ],
                    color.alpha(if i < 2 { 0.78 } else { 0.66 }),
                );
            }
        }
    }

    sh.stroke_with(outline, true, 3.0, LineCap::Round, color)
}

/// Percentage water-wave fill gauge (`@ant-design/plots` `Liquid`). Static `0 FPS` by default.
pub struct LiquidChart {
    key: String,
    title: Option<String>,
    subtitle: Option<String>,
    percent: f64,
    size: f32,
    shape: Option<LiquidShape>,
    default_shape: LiquidShape,
    color: Option<Color>,
    animated: Option<bool>,
    default_animated: bool,
    show_wave_toggle: bool,
    show_shape_toggle: bool,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<LiquidPart>,
}

impl LiquidChart {
    pub fn new(key: impl Into<String>, percent: f64) -> Self {
        let p = if !percent.is_finite() {
            0.0
        } else if percent > 1.0 {
            (percent / 100.0).clamp(0.0, 1.0)
        } else {
            percent.clamp(0.0, 1.0)
        };
        Self {
            key: key.into(),
            title: None,
            subtitle: None,
            percent: p,
            size: 168.0,
            shape: None,
            default_shape: LiquidShape::Circle,
            color: None,
            animated: None,
            default_animated: false,
            show_wave_toggle: false,
            show_shape_toggle: false,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(112.0, 280.0);
        self
    }

    pub fn shape(mut self, shape: LiquidShape) -> Self {
        self.shape = Some(shape);
        self
    }

    pub fn default_shape(mut self, shape: LiquidShape) -> Self {
        self.default_shape = shape;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = Some(animated);
        self
    }

    pub fn default_animated(mut self, animated: bool) -> Self {
        self.default_animated = animated;
        self
    }

    pub fn show_wave_toggle(mut self, show: bool) -> Self {
        self.show_wave_toggle = show;
        self
    }

    pub fn show_shape_toggle(mut self, show: bool) -> Self {
        self.show_shape_toggle = show;
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = animate;
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<LiquidPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<LiquidUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let ctrl_anim = self.animated.is_some();
        let ctrl_shape = self.shape.is_some();
        let is_anim = self
            .animated
            .unwrap_or_else(|| ui.wave_override.unwrap_or(self.default_animated));
        let active_shape = self
            .shape
            .unwrap_or_else(|| ui.shape_override.unwrap_or(self.default_shape));

        let bg = chart_surface(theme);
        let color = self.color.unwrap_or(theme.primary.base);
        let spec = shader_spec();
        let status = cx.shader_status(&spec);
        let ready_bit = if status == Some(ShaderStatus::Ready) {
            1.0_f32
        } else {
            0.0_f32
        };
        let shape_id = match active_shape {
            LiquidShape::Circle => 0.0_f32,
            LiquidShape::Diamond => 1.0_f32,
            LiquidShape::RoundedRect => 2.0_f32,
            LiquidShape::Triangle => 3.0_f32,
            LiquidShape::Pin => 4.0_f32,
            LiquidShape::Star => 5.0_f32,
        };
        let interior_bg = mix(color, bg, 0.08);
        let uniforms = ShaderUniforms::new()
            .vec4([self.percent as f32, shape_id, if is_anim { 1.0 } else { 0.0 }, 3.5])
            .vec4(srgb4(color, 0.78))
            .vec4(srgb4(color, 0.36))
            .vec4(srgb4(interior_bg, 0.96))
            .vec4([ready_bit, 0.0, 0.0, 0.0]);

        let mut shader_desc = ElementShader::new(spec).uniforms(uniforms);
        if is_anim {
            shader_desc = shader_desc.clock(true);
        }

        let sz = self.size;
        let mut vessel_el = el()
            .key(format!("{}/vessel", self.key))
            .size(sz, sz)
            .shrink_by(0.0)
            .role("img")
            .label(format!("Liquid {:.0}%", self.percent * 100.0))
            .shader(shader_desc);
        if matches!(status, Some(ShaderStatus::Pending | ShaderStatus::Failed)) {
            vessel_el = vessel_el.shape(build_liquid_fallback(
                sz,
                self.percent as f32,
                active_shape,
                color,
                bg,
            ));
        }

        let (ink, halo) =
            liquid_text_ink_and_halo(color, bg, self.percent as f32, active_shape);
        let (pct_sz, pct_lh, sub_sz, sub_lh) = liquid_font_metrics(active_shape, sz);
        let has_sub = self.subtitle.is_some();
        let center_box_h = pct_lh + if has_sub { sub_lh + 1.0 } else { 0.0 };
        let center_y = sz * liquid_center_y_ratio(active_shape);
        let max_label_w = match active_shape {
            LiquidShape::Star => (sz * 0.46).max(52.0),
            LiquidShape::Pin => (sz * 0.50).max(58.0),
            LiquidShape::Triangle => (sz * 0.58).max(64.0),
            _ => (sz * 0.72).max(76.0),
        };
        let mut center_label = col()
            .key(format!("{}/center", self.key))
            .pin(
                Some(0.0),
                Some(center_y - center_box_h * 0.5),
                Some(0.0),
                None,
            )
            .h(center_box_h)
            .gap(1.0)
            .center()
            .inert()
            .child(
                text(format!("{:.0}%", self.percent * 100.0))
                    .font(theme.font_tabular(pct_sz).lh(pct_lh))
                    .color(ink)
                    .text_stroke(0.9, halo),
            );
        if let Some(sub) = self.subtitle {
            center_label = center_label.child(
                text(sub)
                    .max_w(max_label_w)
                    .font(TextStyle::new(sub_sz, 500.0).lh(sub_lh))
                    .color(ink)
                    .text_stroke(0.6, halo)
                    .truncate(),
            );
        }
        let center_label = self.parts.apply_part(LiquidPart::Center, center_label, theme);

        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let vessel_clipped = el()
            .size(sz, sz)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let cur = st_mv
                        .get::<LiquidUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = (ev.x - cur.hover_pos[0]).abs() > 2.0
                        || (ev.y - cur.hover_pos[1]).abs() > 2.0;
                    if !cur.hovered || moved {
                        st_mv.update(&sc_mv, &k_mv, LiquidUiState::default, |u| {
                            u.hovered = true;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<LiquidUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hovered;
                    if cur {
                        st_ex.update(&sc_ex, &k_ex, LiquidUiState::default, |u| {
                            u.hovered = false;
                        });
                    }
                }
            })
            .child(enter.wrap_plot(
                &self.key,
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .inert()
                    .child(vessel_el.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
                    .child(center_label),
            ));

        let shape_label = match active_shape {
            LiquidShape::Circle => loc.shape_circle.as_str(),
            LiquidShape::Diamond => loc.shape_diamond.as_str(),
            LiquidShape::RoundedRect => loc.shape_rect.as_str(),
            LiquidShape::Triangle => if is_zh { "三角形" } else { "Triangle" },
            LiquidShape::Pin => if is_zh { "水滴" } else { "Pin" },
            LiquidShape::Star => if is_zh { "星形" } else { "Star" },
        };
        let tip_content = ui.hovered.then(|| {
            (
                self.title
                    .clone()
                    .unwrap_or_else(|| if is_zh { "水球图" } else { "Liquid" }.into()),
                vec![
                    ChartTooltipRow::new(
                        if is_zh { "占比" } else { "Percent" },
                        format!("{:.1}%", self.percent * 100.0),
                        Some(color),
                    ),
                    ChartTooltipRow::new(
                        if is_zh { "形状" } else { "Shape" },
                        shape_label.to_owned(),
                        None,
                    ),
                ],
                ui.hover_pos,
            )
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [sz, sz]);
        let tip = self.parts.apply_part(LiquidPart::Tooltip, tip, theme);

        let vessel = el()
            .size(sz, sz)
            .shrink_by(0.0)
            .child(vessel_clipped)
            .child(tip);
        let vessel = self.parts.apply_part(LiquidPart::Vessel, vessel, theme);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(6.0);
        if let Some(t) = self.title {
            header = header.child(
                text(t)
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut ctrls = row().w_full().min_w(0.0).gap(4.0).flex_wrap().center_y();
        if self.show_shape_toggle {
            for (sh, lbl) in [
                (LiquidShape::Circle, loc.shape_circle.as_str()),
                (LiquidShape::Diamond, loc.shape_diamond.as_str()),
                (LiquidShape::RoundedRect, loc.shape_rect.as_str()),
                (LiquidShape::Triangle, if is_zh { "三角形" } else { "Triangle" }),
                (LiquidShape::Pin, if is_zh { "水滴" } else { "Pin" }),
                (LiquidShape::Star, if is_zh { "星形" } else { "Star" }),
            ] {
                let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
                ctrls = ctrls.child(build_chip_button(
                    format!("{}/shape-{sh:?}", self.key),
                    lbl,
                    active_shape == sh,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_shape {
                            st_s.update(&sc_s, &k_s, LiquidUiState::default, |u| {
                                u.shape_override = Some(sh);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_wave_toggle {
            let (st_w, sc_w, k_w) = (store, scope, self.key.clone());
            let lbl = if is_anim {
                loc.wave_on.as_str()
            } else {
                loc.wave_off.as_str()
            };
            ctrls = ctrls.child(build_chip_button(
                format!("{}/wave-toggle", self.key),
                lbl,
                is_anim,
                theme,
                TxHandler::from_erased(move |_, _| {
                    if !ctrl_anim {
                        st_w.update(&sc_w, &k_w, LiquidUiState::default, |u| {
                            u.wave_override = Some(!is_anim);
                        });
                    }
                }),
            ));
        }
        header = header.child(ctrls);
        let header = self.parts.apply_part(LiquidPart::Header, header, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(row().w_full().center().child(vessel));

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::AntTheme;

    #[test]
    fn all_liquid_shapes_have_valid_outlines_and_rect_alias() {
        assert_eq!(LiquidShape::RECT, LiquidShape::RoundedRect);
        let all = [
            LiquidShape::Circle,
            LiquidShape::Diamond,
            LiquidShape::RoundedRect,
            LiquidShape::Triangle,
            LiquidShape::Pin,
            LiquidShape::Star,
        ];
        for sh in all {
            let pts = liquid_outline_points(160.0, sh);
            assert!(pts.len() >= 3);
            for p in &pts {
                assert!(p[0].is_finite() && p[1].is_finite());
                assert!(p[0] >= 0.0 && p[0] <= 160.0);
                assert!(p[1] >= 0.0 && p[1] <= 160.0);
            }
            let _ = build_liquid_fallback(160.0, 0.62, sh, Color::WHITE, Color::BLACK);
            let _ = build_liquid_fallback(160.0, 0.0, sh, Color::WHITE, Color::BLACK);
            let _ = build_liquid_fallback(160.0, 1.0, sh, Color::WHITE, Color::BLACK);
        }
    }

    #[test]
    fn shader_spec_contains_triangle_and_pin_and_builds_all_modes() {
        let _spec = shader_spec();
        assert!(LIQUID_WAVE_WGSL.contains("sd_equilateral_triangle"));
        assert!(LIQUID_WAVE_WGSL.contains("sd_pin"));
        assert!(LIQUID_WAVE_WGSL.contains("sd_star5"));
        let star_spans = polygon_scanline_spans(84.0, &liquid_outline_points(160.0, LiquidShape::Star));
        assert!(!star_spans.is_empty());
        for (theme, loc) in [
            (AntTheme::light(), AntLocale::en_us()),
            (AntTheme::dark(), AntLocale::zh_cn()),
        ] {
            let cx = UiCtx::standalone_with(&theme, &loc);
            let _ = LiquidChart::new("lq-tri", 0.55)
                .default_shape(LiquidShape::Triangle)
                .show_shape_toggle(true)
                .show_wave_toggle(true)
                .build(&cx);
            let _ = LiquidChart::new("lq-pin", f64::NAN)
                .default_shape(LiquidShape::Pin)
                .build(&cx);
            let _ = LiquidChart::new("lq-star", 0.72)
                .default_shape(LiquidShape::Star)
                .show_shape_toggle(true)
                .build(&cx);
        }
    }

    #[test]
    fn sprint35_liquid_centroids_and_adaptive_contrast_all_shapes() {
        let expected_y = [
            (LiquidShape::Circle, 0.50),
            (LiquidShape::RoundedRect, 0.50),
            (LiquidShape::Diamond, 0.50),
            (LiquidShape::Pin, 0.39),
            (LiquidShape::Triangle, 0.63),
            (LiquidShape::Star, 0.53),
        ];
        for (shape, cy) in expected_y {
            assert!((liquid_center_y_ratio(shape) - cy).abs() < 1e-4);
        }
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let bg = chart_surface(&theme);
            for fill in [theme.primary.base, theme.success.base, theme.warning.base] {
                let interior = mix(fill, bg, 0.08);
                let back = mix(fill, interior, 0.36);
                let front = mix(fill, back, 0.78);
                for pct in [0.20, 0.54, 0.58, 0.61, 0.68, 0.72, 0.90] {
                    let (ink, halo) =
                        liquid_text_ink_and_halo(fill, bg, pct, LiquidShape::Circle);
                    assert!(halo.a > 0.6, "per-glyph halo must remain visible");
                    // High contrast against either air or front wave (and crisp halo for meniscus split).
                    let best_r = contrast_ratio(ink, front).max(contrast_ratio(ink, interior));
                    assert!(
                        best_r >= 4.5,
                        "expected adaptive ink contrast >= 4.5 (dark={} pct={pct:.2} best={best_r:.2})",
                        theme.dark
                    );
                }
            }
            // Very dark custom wave deeply submerging text flips cleanly to crisp white ink.
            let (dark_wave_ink, _) =
                liquid_text_ink_and_halo(hex(0x001B4D), bg, 0.90, LiquidShape::Circle);
            assert_eq!(dark_wave_ink, Color::WHITE);
        }
    }
}
