//! Official Ant Design v6 watercolor ink-flow frosted progress placeholder for `AntImage`
//! (`.ref/ant-design/components/image/Progress.tsx`, `style/index.ts`, `style/progressAnimation.ts`).

use std::f32::consts::FRAC_PI_2;
use std::sync::OnceLock;

use rune::{Color, El, ElementShader, ShaderSpec, ShaderUniforms, col, el, row, text};

use crate::context::UiCtx;
use crate::types::{hex, linear_to_srgb, rgba};

const WATERCOLOR_PROGRESS_WGSL: &str = r#"
fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

fn radial_cloud(uv: vec2<f32>, center: vec2<f32>, rx: f32, ry: f32, col: vec3<f32>, peak: f32) -> vec4<f32> {
    let d = vec2<f32>((uv.x - center.x) / max(rx, 0.05), (uv.y - center.y) / max(ry, 0.05));
    let w = smoothstep(1.0, 0.0, length(d));
    let soft = w * w * peak;
    return vec4<f32>(col * soft, soft);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let sc = max(u_rune.scale, 0.1);
    let sz = u_rune.pixel_size / sc;
    let w = sz.x;
    let h = sz.y;
    if (w < 2.0 || h < 2.0) {
        return vec4<f32>(0.0);
    }

    let base_col = u_rune.params[0u].rgb;
    let is_dark = u_rune.params[0u].w > 0.5;
    let rad = clamp(u_rune.params[1u].x, 0.0, min(w, h) * 0.5);
    let motion_on = u_rune.params[1u].y > 0.5;
    let t = select(0.0, u_rune.time, motion_on);

    let pt = in.uv * sz;
    let sd = sd_rounded_box(pt - sz * 0.5, sz * 0.5, rad);
    let mask = clamp(0.5 - sd * sc, 0.0, 1.0);
    if (mask <= 0.001) {
        return vec4<f32>(0.0);
    }

    let uv = in.uv;
    // 5 soft pastel watercolor clouds drifting over 10s-16s loops matching progressAnimation.ts.
    let c1 = radial_cloud(
        uv,
        vec2<f32>(0.18 + 0.06 * sin(t * 0.45), 0.16 + 0.05 * cos(t * 0.45)),
        0.72,
        0.68,
        vec3<f32>(0.392, 0.706, 1.0),
        0.58,
    );
    let c2 = radial_cloud(
        uv,
        vec2<f32>(0.84 - 0.07 * sin(t * 0.57), 0.24 + 0.06 * cos(t * 0.57)),
        0.65,
        0.72,
        vec3<f32>(0.706, 0.549, 1.0),
        0.52,
    );
    let c3 = radial_cloud(
        uv,
        vec2<f32>(0.32 + 0.08 * cos(t * 0.39), 0.86 - 0.06 * sin(t * 0.39)),
        0.78,
        0.64,
        vec3<f32>(0.392, 0.863, 0.863),
        0.48,
    );
    let c4 = radial_cloud(
        uv,
        vec2<f32>(0.82 - 0.05 * cos(t * 0.63), 0.78 - 0.05 * sin(t * 0.63)),
        0.58,
        0.66,
        vec3<f32>(1.0, 0.588, 0.784),
        0.44,
    );
    let c5 = radial_cloud(
        uv,
        vec2<f32>(0.50 + 0.04 * sin(t * 0.48), 0.48 + 0.04 * cos(t * 0.48)),
        0.70,
        0.70,
        vec3<f32>(0.627, 0.745, 1.0),
        0.38,
    );

    var acc = base_col;
    acc = mix(acc, c1.rgb / max(c1.a, 1e-4), clamp(c1.a, 0.0, 0.85));
    acc = mix(acc, c2.rgb / max(c2.a, 1e-4), clamp(c2.a, 0.0, 0.85));
    acc = mix(acc, c3.rgb / max(c3.a, 1e-4), clamp(c3.a, 0.0, 0.85));
    acc = mix(acc, c4.rgb / max(c4.a, 1e-4), clamp(c4.a, 0.0, 0.85));
    acc = mix(acc, c5.rgb / max(c5.a, 1e-4), clamp(c5.a, 0.0, 0.75));

    // Frosted glass veil (`rgba(255,255,255,0.28)` light, deep cool veil in dark).
    let veil_col = select(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.08, 0.09, 0.12), is_dark);
    let veil_a = select(0.28, 0.42, is_dark);
    let final_rgb = mix(acc, veil_col, veil_a);
    return rune_from_srgb(vec4<f32>(clamp(final_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), mask));
}
"#;

static WATERCOLOR_SHADER: OnceLock<ShaderSpec> = OnceLock::new();

pub(crate) fn shader_spec() -> ShaderSpec {
    WATERCOLOR_SHADER
        .get_or_init(|| ShaderSpec::new(WATERCOLOR_PROGRESS_WGSL))
        .clone()
}

#[inline]
fn srgb_rgb(c: Color) -> [f32; 3] {
    [
        linear_to_srgb(c.r).clamp(0.0, 1.0),
        linear_to_srgb(c.g).clamp(0.0, 1.0),
        linear_to_srgb(c.b).clamp(0.0, 1.0),
    ]
}

/// Builds the official Ant Design v6 watercolor ink-flow frosted glass placeholder card.
pub(crate) fn build_watercolor_progress(
    cx: &UiCtx,
    percent: Option<f32>,
    label: Option<String>,
    radius: f32,
) -> El {
    let theme = cx.theme();
    let base_rgb = srgb_rgb(theme.color_bg_base);
    let uniforms = ShaderUniforms::new()
        .vec4([
            base_rgb[0],
            base_rgb[1],
            base_rgb[2],
            if theme.dark { 1.0 } else { 0.0 },
        ])
        .vec4([
            radius,
            if theme.motion { 1.0 } else { 0.0 },
            0.0,
            0.0,
        ]);

    let spec = shader_spec();

    let backdrop = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert()
        .a11y_hidden()
        .shader(
            ElementShader::new(spec)
                .uniforms(uniforms)
                .clock(theme.motion),
        );

    let mut content = col().w_full().px(16.0).center().gap(8.0);
    if let Some(raw_pct) = percent {
        let p = raw_pct.clamp(0.0, 100.0);
        let frac = p / 100.0;
        let rail_fill = if theme.dark {
            rgba(255, 255, 255, 0.22)
        } else {
            rgba(255, 255, 255, 0.50)
        };
        let fill_bar = el().w_frac(frac).h_full().radius(2.0).linear_gradient(
            FRAC_PI_2,
            [
                (0.0, hex(0x78AAFF)),
                (0.5, hex(0xA096F5)),
                (1.0, hex(0x82C8DC)),
            ],
        );
        let rail = row()
            .w_full()
            .max_w(160.0)
            .h(6.0)
            .radius(2.0)
            .clip_rounded(2.0)
            .fill(rail_fill)
            .child(fill_bar);
        let text_str = label.unwrap_or_else(|| format!("{:.0}%", p));
        content = content.child(rail).child(
            text(text_str)
                .font(theme.font_tabular(theme.font_size))
                .color(theme.color_text),
        );
    } else if let Some(lbl) = label {
        content = content.child(
            text(lbl)
                .font(theme.font_base())
                .color(theme.color_text),
        );
    }

    col()
        .w_full()
        .h_full()
        .center()
        .child(backdrop)
        .child(content)
}
