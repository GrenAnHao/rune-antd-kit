//! Business KPI Gauge chart ([`GaugeChart`]) with true circular 240° sweep arc drawn 1:1 via
//! `canvas_with`, color-segmented range bands, major/minor radial ticks, tapered anti-aliased
//! needle, even-parity concentric pivot hub, optional `Standard` / `Meter` style toggle chips,
//! center tabular KPI readout + status badge, and hover tooltip. Strict `0-FPS` idle.

use std::f32::consts::PI;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::mix;
use rune::{
    Color, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, TxHandler, canvas_with,
    col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, paint_disc};
use super::plot_kit::{ChartAnimate, chart_enter_progress, render_gliding_tooltip_placed};
use super::theme::{chart_surface, ensure_chart_aa_contrast, format_chart_number};
use antd_tokens::types::hex;

const START_RAD: f32 = 150.0 * PI / 180.0;
const SWEEP_RAD: f32 = 240.0 * PI / 180.0;
const METER_SEGMENTS: usize = 24;

/// Visual arc style for [`GaugeChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GaugeStyle {
    #[default]
    Standard,
    Meter,
    /// Smooth multi-stop spectral gradient arc across the full sweep progress.
    Gradient,
}

/// Indicator pointer style for [`GaugeChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GaugePointerStyle {
    /// Traditional center-pivoted tapered needle with concentric hub.
    #[default]
    ClassicNeedle,
    /// Modern center-anchored tapered triangle pointer extending smoothly from the hub to the arc.
    ModernTriangle,
    /// Minimalist concentric dot marker anchored directly on the active band.
    MinimalDot,
    /// Faceted tapered diamond pointer extending through the pivot hub with rear counter-tail.
    Diamond,
}

/// One qualitative range band rendered along the arc of [`GaugeChart`].
#[derive(Clone, Debug)]
pub struct GaugeRange {
    pub label: String,
    pub to: f64,
    pub color: Option<Color>,
}

impl GaugeRange {
    pub fn new(label: impl Into<String>, to: f64) -> Self {
        Self {
            label: label.into(),
            to,
            color: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Semantic sub-parts exposed by [`GaugeChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GaugePart {
    Root,
    Header,
    Plot,
    Center,
    Tooltip,
}

#[derive(Clone, Debug)]
struct ResolvedBand {
    from: f64,
    to: f64,
    label: String,
    color: Color,
}

#[derive(Clone, Copy, Debug)]
struct GaugeUiState {
    style_override: Option<GaugeStyle>,
    pointer_override: Option<GaugePointerStyle>,
    hovered: bool,
    hover_pos: [f32; 2],
    measured_w: f32,
}

impl Default for GaugeUiState {
    fn default() -> Self {
        Self {
            style_override: None,
            pointer_override: None,
            hovered: false,
            hover_pos: [0.0, 0.0],
            measured_w: 280.0,
        }
    }
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

/// True circular geometry computed identically for canvas drawing and overlay positioning.
#[derive(Clone, Copy, Debug)]
struct GaugeGeometry {
    cx: f32,
    cy: f32,
    outer_r: f32,
    inner_band_r: f32,
    tick_outer_r: f32,
    tick_inner_major_r: f32,
    num_r: f32,
}

fn gauge_geometry(cw: f32, ch: f32) -> GaugeGeometry {
    let w = cw.max(1.0);
    let h = ch.max(1.0);
    let outer_r = ((w - 28.0) * 0.5).min((h - 18.0) / 1.72).clamp(40.0, 178.0);
    let top = ((h - outer_r * 1.66) * 0.5).max(6.0);
    let band_w = (outer_r * 0.115).clamp(8.0, 14.0);
    let inner_band_r = (outer_r - band_w).max(20.0);
    let tick_gap = (outer_r * 0.055).clamp(5.0, 8.0);
    let tick_outer_r = (inner_band_r - tick_gap).max(14.0);
    let major_len = (outer_r * 0.09).clamp(5.5, 9.5);
    let tick_inner_major_r = (tick_outer_r - major_len).max(10.0);
    let num_r = (tick_inner_major_r - 11.5).max(8.0);
    GaugeGeometry {
        cx: w * 0.5,
        cy: top + outer_r,
        outer_r,
        inner_band_r,
        tick_outer_r,
        tick_inner_major_r,
        num_r,
    }
}

#[cfg(test)]
const GAUGE_TOOLTIP_EST_W: f32 = 168.0;
#[cfg(test)]
const GAUGE_TOOLTIP_EST_H: f32 = 96.0;

#[inline]
fn gauge_hub_radius(outer_r: f32) -> f32 {
    (outer_r * 0.088).clamp(6.2, 9.5)
}

#[derive(Clone, Copy, Debug)]
struct TriangleNeedleGeom {
    #[cfg(test)]
    hub_r: f32,
    poly: [[f32; 2]; 4],
}

fn triangle_needle_geometry(geom: GaugeGeometry, val_angle: f32) -> TriangleNeedleGeom {
    let dir = [val_angle.cos(), val_angle.sin()];
    let perp = [-dir[1], dir[0]];
    let hub_r = gauge_hub_radius(geom.outer_r);
    let tip_r = (geom.inner_band_r * 0.78).max(20.0);
    let base_hw = (hub_r * 0.78).clamp(4.4, 7.6).min(hub_r * 0.90);
    let tip_hw = 0.65_f32;
    let tip = [geom.cx + dir[0] * tip_r, geom.cy + dir[1] * tip_r];
    let base = [geom.cx, geom.cy];
    let poly = [
        [tip[0] + perp[0] * tip_hw, tip[1] + perp[1] * tip_hw],
        [base[0] + perp[0] * base_hw, base[1] + perp[1] * base_hw],
        [base[0] - perp[0] * base_hw, base[1] - perp[1] * base_hw],
        [tip[0] - perp[0] * tip_hw, tip[1] - perp[1] * tip_hw],
    ];
    TriangleNeedleGeom {
        #[cfg(test)]
        hub_r,
        poly,
    }
}

fn gauge_center_kpi_rect(
    geom: GaugeGeometry,
    plot_w: f32,
    plot_h: f32,
    has_subtitle: bool,
) -> [f32; 4] {
    let center_w = (geom.outer_r * 1.15).max(96.0).min((plot_w - 8.0).max(96.0));
    let center_h = if has_subtitle { 65.0 } else { 49.0 };
    let hub_r = gauge_hub_radius(geom.outer_r);
    let center_top = (geom.cy + hub_r + 10.0).min((plot_h - center_h - 2.0).max(8.0));
    let center_x = ((plot_w - center_w) * 0.5).max(4.0);
    [center_x, center_top, center_w, center_h]
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct GaugeTooltipPlacement {
    x: f32,
    y: f32,
    anchor_right: bool,
}

#[cfg(test)]
#[inline]
fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
}

#[cfg(test)]
fn place_gauge_tooltip(
    hover_pos: [f32; 2],
    plot_w: f32,
    plot_h: f32,
    kpi_rect: [f32; 4],
    tip_size: [f32; 2],
) -> GaugeTooltipPlacement {
    let [tip_w, tip_h] = tip_size;
    let pad = 6.0_f32;
    let top_pad = 4.0_f32;
    let max_x = (plot_w - tip_w - pad).max(pad);
    let max_y = (plot_h - tip_h - top_pad).max(top_pad);

    let prefer_right = hover_pos[0] <= plot_w * 0.5;
    let primary_x = if prefer_right { max_x } else { pad };
    let alt_x = if prefer_right { pad } else { max_x };
    let y = if top_pad + tip_h + 4.0 <= kpi_rect[1] {
        top_pad
    } else {
        (kpi_rect[1] - tip_h - 4.0).clamp(top_pad, max_y)
    };

    let primary_rect = [primary_x, y, tip_w, tip_h];
    let alt_rect = [alt_x, y, tip_w, tip_h];
    let (x, anchor_right) = if !rects_overlap(primary_rect, kpi_rect) {
        (primary_x, prefer_right)
    } else if !rects_overlap(alt_rect, kpi_rect) {
        (alt_x, !prefer_right)
    } else {
        (primary_x, prefer_right)
    };

    GaugeTooltipPlacement {
        x: x.clamp(pad, max_x),
        y: y.clamp(top_pad, max_y),
        anchor_right: anchor_right && plot_w >= tip_w + pad * 2.0,
    }
}

fn sanitize_bounds(min_raw: f64, max_raw: f64) -> (f64, f64) {
    let mut lo = if min_raw.is_finite() { min_raw } else { 0.0 };
    let mut hi = if max_raw.is_finite() { max_raw } else { 100.0 };
    if hi < lo {
        std::mem::swap(&mut lo, &mut hi);
    }
    if (hi - lo).abs() < 1e-9 {
        hi = lo + 1.0;
    }
    (lo, hi)
}

fn resolve_bands(
    custom: &[GaugeRange],
    lo: f64,
    hi: f64,
    theme: &AntTheme,
    is_zh: bool,
) -> Vec<ResolvedBand> {
    let span = (hi - lo).max(1e-9);
    if custom.is_empty() {
        let p1 = lo + span * 0.40;
        let p2 = lo + span * 0.75;
        return vec![
            ResolvedBand {
                from: lo,
                to: p1,
                label: if is_zh { "偏低" } else { "Low" }.into(),
                color: theme.error.base,
            },
            ResolvedBand {
                from: p1,
                to: p2,
                label: if is_zh { "良好" } else { "Mid" }.into(),
                color: theme.warning.base,
            },
            ResolvedBand {
                from: p2,
                to: hi,
                label: if is_zh { "优秀" } else { "High" }.into(),
                color: theme.success.base,
            },
        ];
    }

    let fallback_colors = [
        theme.error.base,
        theme.warning.base,
        theme.success.base,
        theme.primary.base,
    ];
    let mut sorted: Vec<&GaugeRange> = custom.iter().filter(|r| r.to.is_finite()).collect();
    sorted.sort_by(|a, b| a.to.total_cmp(&b.to));

    let mut out = Vec::with_capacity(sorted.len() + 1);
    let mut cursor = lo;
    for (idx, r) in sorted.iter().enumerate() {
        let upper = r.to.clamp(lo, hi);
        if upper - cursor <= 1e-9 {
            continue;
        }
        out.push(ResolvedBand {
            from: cursor,
            to: upper,
            label: r.label.clone(),
            color: r.color.unwrap_or(fallback_colors[idx % fallback_colors.len()]),
        });
        cursor = upper;
    }
    if out.is_empty() {
        return resolve_bands(&[], lo, hi, theme, is_zh);
    }
    if hi - cursor > 1e-9 {
        let last_color = out.last().map_or(theme.success.base, |b| b.color);
        out.push(ResolvedBand {
            from: cursor,
            to: hi,
            label: if is_zh { "上限" } else { "Max" }.into(),
            color: last_color,
        });
    }
    out
}

fn find_active_band(bands: &[ResolvedBand], value: Option<f64>) -> Option<&ResolvedBand> {
    let v = value?;
    bands
        .iter()
        .find(|b| v <= b.to + 1e-9)
        .or_else(|| bands.last())
}

fn annular_sector_poly(
    cx: f32,
    cy: f32,
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
) -> Vec<[f32; 2]> {
    let sweep = (a1 - a0).abs();
    let steps = ((sweep / 0.08).ceil() as usize).clamp(4, 48);
    let mut pts = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
    }
    for i in (0..=steps).rev() {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push([cx + a.cos() * r0, cy + a.sin() * r0]);
    }
    pts
}

fn band_color_at_frac(bands: &[ResolvedBand], lo: f64, span: f64, frac: f32) -> Color {
    let v = lo + span * f64::from(frac.clamp(0.0, 1.0));
    bands
        .iter()
        .find(|b| v <= b.to + 1e-9)
        .or_else(|| bands.last())
        .map_or(Color::WHITE, |b| b.color)
}

#[derive(Clone)]
struct GaugeDrawSpec {
    bands: Vec<ResolvedBand>,
    lo: f64,
    hi: f64,
    frac: f32,
    style: GaugeStyle,
    pointer_style: GaugePointerStyle,
    show_ticks: bool,
    bg: Color,
    track_bg: Color,
    tick_major: Color,
    tick_minor: Color,
    needle_ink: Color,
    active_color: Color,
    hub_dot: Color,
}

fn stroke_arc_rounded(
    shape: Shape,
    center: [f32; 2],
    r_mid: f32,
    width: f32,
    a0: f32,
    a1: f32,
    color: Color,
) -> Shape {
    let [cx, cy] = center;
    let sweep = (a1 - a0).abs();
    if sweep <= 1e-4 {
        return shape;
    }
    let steps = ((sweep / 0.05).ceil() as usize).clamp(4, 72);
    let pts: Vec<[f32; 2]> = (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            [cx + a.cos() * r_mid, cy + a.sin() * r_mid]
        })
        .collect();
    shape.stroke_with(pts, false, width, LineCap::Round, color)
}

fn paint_gauge_track(mut shape: Shape, geom: GaugeGeometry, spec: &GaugeDrawSpec) -> Shape {
    let band_w = (geom.outer_r - geom.inner_band_r).max(6.0);
    let r_mid = (geom.outer_r + geom.inner_band_r) * 0.5;
    match spec.style {
        GaugeStyle::Standard | GaugeStyle::Gradient => {
            shape = stroke_arc_rounded(
                shape,
                [geom.cx, geom.cy],
                r_mid,
                band_w,
                START_RAD,
                START_RAD + SWEEP_RAD,
                spec.track_bg,
            );
        }
        GaugeStyle::Meter => {
            let slot = SWEEP_RAD / METER_SEGMENTS as f32;
            let gap = slot * 0.26;
            for i in 0..METER_SEGMENTS {
                let a0 = START_RAD + i as f32 * slot + gap * 0.5;
                let a1 = START_RAD + (i + 1) as f32 * slot - gap * 0.5;
                let seg = annular_sector_poly(
                    geom.cx,
                    geom.cy,
                    geom.inner_band_r,
                    geom.outer_r,
                    a0,
                    a1,
                );
                shape = shape.fill(seg, spec.track_bg);
            }
        }
    }
    shape
}

fn paint_gauge_active_arcs(mut shape: Shape, geom: GaugeGeometry, spec: &GaugeDrawSpec) -> Shape {
    let span = (spec.hi - spec.lo).max(1e-9);
    let val_angle = START_RAD + SWEEP_RAD * spec.frac.clamp(0.0, 1.0);
    let band_w = (geom.outer_r - geom.inner_band_r).max(6.0);
    let r_mid = (geom.outer_r + geom.inner_band_r) * 0.5;

    match spec.style {
        GaugeStyle::Standard => {
            // Smooth multi-stop semantic/gradient rounded-cap active progress arc.
            if spec.frac > 0.004 {
                let segs = ((spec.frac * 24.0).ceil() as usize).clamp(2, 24);
                let step_a = (val_angle - START_RAD) / segs as f32;
                let start_c = spec.bands.first().map_or(spec.active_color, |b| b.color);
                for s in 0..segs {
                    let f_mid = (s as f32 + 0.5) / segs as f32;
                    let c = if spec.bands.len() >= 2 {
                        let band_c = band_color_at_frac(
                            &spec.bands,
                            spec.lo,
                            span,
                            f_mid * spec.frac,
                        );
                        mix(band_c, start_c, 0.28 + 0.72 * f_mid)
                    } else {
                        spec.active_color
                    };
                    let sa0 = START_RAD + s as f32 * step_a;
                    let sa1 = sa0 + step_a + 0.015;
                    shape = stroke_arc_rounded(
                        shape,
                        [geom.cx, geom.cy],
                        r_mid,
                        band_w,
                        sa0,
                        sa1.min(val_angle),
                        c,
                    );
                }
            }
            // Subtle outer qualitative range ring ticks showing threshold boundaries cleanly.
            for b in spec.bands.iter().skip(1) {
                let f = ((b.from - spec.lo) / span).clamp(0.0, 1.0) as f32;
                let a = START_RAD + SWEEP_RAD * f;
                let p0 = [
                    geom.cx + a.cos() * (geom.outer_r - 1.5),
                    geom.cy + a.sin() * (geom.outer_r - 1.5),
                ];
                let p1 = [
                    geom.cx + a.cos() * (geom.outer_r + 2.0),
                    geom.cy + a.sin() * (geom.outer_r + 2.0),
                ];
                shape = shape.segment(p0, p1, 1.6, LineCap::Round, spec.bg);
            }
        }
        GaugeStyle::Meter => {
            let slot = SWEEP_RAD / METER_SEGMENTS as f32;
            let gap = slot * 0.26;
            for i in 0..METER_SEGMENTS {
                let f0 = i as f32 / METER_SEGMENTS as f32;
                let f1 = (i + 1) as f32 / METER_SEGMENTS as f32;
                let fm = (f0 + f1) * 0.5;
                if fm > spec.frac + 1e-4 {
                    continue;
                }
                let a0 = START_RAD + i as f32 * slot + gap * 0.5;
                let a1 = START_RAD + (i + 1) as f32 * slot - gap * 0.5;
                let c = band_color_at_frac(&spec.bands, spec.lo, span, fm);
                let seg = annular_sector_poly(
                    geom.cx,
                    geom.cy,
                    geom.inner_band_r,
                    geom.outer_r,
                    a0,
                    a1,
                );
                shape = shape.fill(seg, c);
            }
        }
        GaugeStyle::Gradient => {
            if spec.frac > 0.004 {
                let stops = [
                    hex(0x1677FF),
                    hex(0x36CFC9),
                    hex(0x52C41A),
                    hex(0xFAAD14),
                    hex(0xFF4D4F),
                ];
                let segs = ((spec.frac * 48.0).ceil() as usize).clamp(4, 48);
                let step_a = (val_angle - START_RAD) / segs as f32;
                for s in 0..segs {
                    let f_global = ((s as f32 + 0.5) / segs as f32 * spec.frac).clamp(0.0, 1.0);
                    let pos = (f_global * 4.0).min(3.9999);
                    let i0 = pos.floor() as usize;
                    let lt = pos - i0 as f32;
                    let c = mix(stops[i0 + 1], stops[i0], lt);
                    let sa0 = START_RAD + s as f32 * step_a;
                    let sa1 = (sa0 + step_a + 0.018).min(val_angle);
                    shape = stroke_arc_rounded(
                        shape,
                        [geom.cx, geom.cy],
                        r_mid,
                        band_w,
                        sa0,
                        sa1,
                        c,
                    );
                }
            }
        }
    }
    shape
}

fn paint_gauge_ticks(mut shape: Shape, geom: GaugeGeometry, spec: &GaugeDrawSpec) -> Shape {
    if spec.show_ticks {
        let major_count = 4usize;
        let minor_per = 4usize;
        let total = major_count * minor_per;
        let tick_outer = geom.tick_outer_r;
        let major_len = (tick_outer - geom.tick_inner_major_r).max(4.0);
        for i in 0..=total {
            let f = i as f32 / total as f32;
            let a = START_RAD + SWEEP_RAD * f;
            let is_major = i % minor_per == 0;
            let len = if is_major { major_len } else { major_len * 0.52 };
            let tick_inner = (tick_outer - len).max(8.0);
            let p0 = [geom.cx + a.cos() * tick_inner, geom.cy + a.sin() * tick_inner];
            let p1 = [geom.cx + a.cos() * tick_outer, geom.cy + a.sin() * tick_outer];
            shape = shape.segment(
                p0,
                p1,
                if is_major { 1.6 } else { 1.0 },
                LineCap::Round,
                if is_major {
                    spec.tick_major
                } else {
                    spec.tick_minor
                },
            );
        }
    }
    shape
}

fn paint_gauge_needle(mut shape: Shape, geom: GaugeGeometry, val_angle: f32, spec: &GaugeDrawSpec) -> Shape {
    let band_w = (geom.outer_r - geom.inner_band_r).max(6.0);
    let r_mid = (geom.outer_r + geom.inner_band_r) * 0.5;
    let dir = [val_angle.cos(), val_angle.sin()];
    let perp = [-dir[1], dir[0]];
    match spec.pointer_style {
        GaugePointerStyle::ClassicNeedle => {
            let hub_r = gauge_hub_radius(geom.outer_r);
            let tip_len = (geom.inner_band_r * 0.78).max(20.0);
            let tail_len = (hub_r * 1.22).clamp(7.5, 11.5);
            let base_hw = (geom.outer_r * 0.036).clamp(2.4, 3.8);
            let tip_hw = 0.65_f32;
            let tip = [geom.cx + dir[0] * tip_len, geom.cy + dir[1] * tip_len];
            let tail = [geom.cx - dir[0] * tail_len, geom.cy - dir[1] * tail_len];
            let needle_poly = vec![
                [tip[0] + perp[0] * tip_hw, tip[1] + perp[1] * tip_hw],
                [geom.cx + perp[0] * base_hw, geom.cy + perp[1] * base_hw],
                [tail[0] + perp[0] * (base_hw * 0.62), tail[1] + perp[1] * (base_hw * 0.62)],
                [tail[0] - perp[0] * (base_hw * 0.62), tail[1] - perp[1] * (base_hw * 0.62)],
                [geom.cx - perp[0] * base_hw, geom.cy - perp[1] * base_hw],
                [tip[0] - perp[0] * tip_hw, tip[1] - perp[1] * tip_hw],
            ];
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r + 2.0, spec.bg);
            shape = shape.fill(needle_poly, spec.needle_ink);
        }
        GaugePointerStyle::ModernTriangle => {
            let hub_r = gauge_hub_radius(geom.outer_r);
            let tri = triangle_needle_geometry(geom, val_angle);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r + 1.8, spec.bg);
            shape = shape.fill(tri.poly.to_vec(), spec.active_color);
        }
        GaugePointerStyle::MinimalDot => {
            let mx = geom.cx + dir[0] * r_mid;
            let my = geom.cy + dir[1] * r_mid;
            let dot_r = (band_w * 0.62).clamp(5.5, 9.5);
            shape = paint_disc(shape, mx, my, dot_r + 2.5, spec.bg);
            shape = paint_disc(shape, mx, my, dot_r, spec.active_color);
            shape = paint_disc(shape, mx, my, dot_r * 0.46, spec.bg);
        }
        GaugePointerStyle::Diamond => {
            let hub_r = gauge_hub_radius(geom.outer_r);
            let tip_r = (geom.inner_band_r * 0.80).max(20.0);
            let tail_r = (hub_r * 1.48).clamp(8.5, 14.0);
            let waist_hw = (hub_r * 0.72).clamp(4.2, 7.2);
            let tip = [geom.cx + dir[0] * tip_r, geom.cy + dir[1] * tip_r];
            let tail = [geom.cx - dir[0] * tail_r, geom.cy - dir[1] * tail_r];
            let right_w = [geom.cx + perp[0] * waist_hw, geom.cy + perp[1] * waist_hw];
            let left_w = [geom.cx - perp[0] * waist_hw, geom.cy - perp[1] * waist_hw];
            let shade_c = mix(Color::BLACK, spec.active_color, 0.22);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r + 1.8, spec.bg);
            shape = shape.fill(vec![tip, right_w, tail], spec.active_color);
            shape = shape.fill(vec![tip, tail, left_w], shade_c);
        }
    }
    shape
}

fn paint_gauge_hub(mut shape: Shape, geom: GaugeGeometry, spec: &GaugeDrawSpec) -> Shape {
    let hub_r = gauge_hub_radius(geom.outer_r);
    match spec.pointer_style {
        GaugePointerStyle::ClassicNeedle => {
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r, spec.active_color);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r * 0.56, spec.bg);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r * 0.28, spec.hub_dot);
        }
        GaugePointerStyle::ModernTriangle | GaugePointerStyle::Diamond => {
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r, spec.active_color);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r * 0.52, spec.bg);
            shape = paint_disc(shape, geom.cx, geom.cy, hub_r * 0.24, spec.needle_ink);
        }
        GaugePointerStyle::MinimalDot => {}
    }
    shape
}

/// Business KPI Gauge chart (`@ant-design/plots` `Gauge`). Strict `0-FPS` idle.
pub struct GaugeChart {
    key: String,
    title: Option<String>,
    subtitle: Option<String>,
    value: f64,
    min: f64,
    max: f64,
    unit: String,
    decimals: usize,
    size: f32,
    ranges: Vec<GaugeRange>,
    style: Option<GaugeStyle>,
    default_style: GaugeStyle,
    pointer_style: Option<GaugePointerStyle>,
    default_pointer_style: GaugePointerStyle,
    show_style_toggle: bool,
    show_pointer_toggle: bool,
    show_ticks: bool,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<GaugePart>,
}

impl GaugeChart {
    pub fn new(key: impl Into<String>, value: f64) -> Self {
        Self {
            key: key.into(),
            title: None,
            subtitle: None,
            value,
            min: 0.0,
            max: 100.0,
            unit: String::new(),
            decimals: 1,
            size: 220.0,
            ranges: Vec::new(),
            style: None,
            default_style: GaugeStyle::Standard,
            pointer_style: None,
            default_pointer_style: GaugePointerStyle::ClassicNeedle,
            show_style_toggle: false,
            show_pointer_toggle: false,
            show_ticks: true,
            animate: ChartAnimate::gauge_sweep(),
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

    pub fn min(mut self, min: f64) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = max;
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(140.0, 380.0);
        self
    }

    pub fn ranges(mut self, ranges: Vec<GaugeRange>) -> Self {
        self.ranges = ranges;
        self
    }

    pub fn style(mut self, style: GaugeStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn default_style(mut self, style: GaugeStyle) -> Self {
        self.default_style = style;
        self
    }

    pub fn show_style_toggle(mut self, show: bool) -> Self {
        self.show_style_toggle = show;
        self
    }

    pub fn pointer_style(mut self, style: GaugePointerStyle) -> Self {
        self.pointer_style = Some(style);
        self
    }

    pub fn default_pointer_style(mut self, style: GaugePointerStyle) -> Self {
        self.default_pointer_style = style;
        self
    }

    pub fn show_pointer_toggle(mut self, show: bool) -> Self {
        self.show_pointer_toggle = show;
        self
    }

    pub fn show_ticks(mut self, show: bool) -> Self {
        self.show_ticks = show;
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

    pub fn parts(mut self, parts: PartModifiers<GaugePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<GaugeUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let text_fg = ensure_chart_aa_contrast(theme.color_text, bg, theme.dark);

        let (lo, hi) = sanitize_bounds(self.min, self.max);
        let span = (hi - lo).max(1e-9);
        let finite_val = if self.value.is_finite() {
            Some(self.value)
        } else {
            None
        };
        let frac = finite_val.map_or(0.0_f32, |v| ((v - lo) / span).clamp(0.0, 1.0) as f32);

        let ctrl_style = self.style.is_some();
        let active_style = self
            .style
            .unwrap_or_else(|| ui.style_override.unwrap_or(self.default_style));
        let ctrl_ptr = self.pointer_style.is_some();
        let active_ptr = self
            .pointer_style
            .unwrap_or_else(|| ui.pointer_override.unwrap_or(self.default_pointer_style));
        let bands = resolve_bands(&self.ranges, lo, hi, theme, is_zh);
        let active_band = find_active_band(&bands, finite_val);
        let active_color = active_band.map_or(theme.primary.base, |b| b.color);

        let plot_h = (self.size * 0.90).clamp(172.0, 320.0);
        let plot_w = if ui.measured_w > 120.0 {
            ui.measured_w
        } else {
            self.size + 40.0
        };
        let geom = gauge_geometry(plot_w, plot_h);

        let track_bg = if theme.dark {
            Color {
                a: 1.0,
                ..mix(Color::WHITE, bg, 0.10)
            }
        } else {
            Color {
                a: 1.0,
                ..mix(Color::BLACK, bg, 0.06)
            }
        };
        let draw_spec = GaugeDrawSpec {
            bands: bands.clone(),
            lo,
            hi,
            frac,
            style: active_style,
            pointer_style: active_ptr,
            show_ticks: self.show_ticks,
            bg,
            track_bg,
            tick_major: scale_alpha(sec_fg, 0.78),
            tick_minor: scale_alpha(sec_fg, 0.40),
            needle_ink: text_fg,
            active_color,
            hub_dot: text_fg,
        };
        // Square pivot-centered stage so both the WGSL angular sweep mask center and the
        // needle's `.origin(0.5, 0.5)` rotation pivot align exactly on `(geom.cx, geom.cy)`.
        let ring_box_sz = (geom.outer_r * 2.24).max(80.0);
        let ring_left = geom.cx - ring_box_sz * 0.5;
        let ring_top = geom.cy - ring_box_sz * 0.5;

        let track_spec = draw_spec.clone();
        let track_geom = geom;
        let track_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let local_geom = GaugeGeometry {
                cx: sz[0] * 0.5,
                cy: sz[1] * 0.5,
                ..track_geom
            };
            paint_gauge_track(Shape::with_capacity(20), local_geom, &track_spec)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let arc_spec = draw_spec.clone();
        let arc_geom = geom;
        let arc_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let local_geom = GaugeGeometry {
                cx: sz[0] * 0.5,
                cy: sz[1] * 0.5,
                ..arc_geom
            };
            paint_gauge_active_arcs(Shape::with_capacity(40), local_geom, &arc_spec)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let wrapped_arcs = enter.wrap_sector_plot(
            cx,
            &self.key,
            arc_canvas,
            bg,
            START_RAD,
            (frac * SWEEP_RAD).max(0.01),
        );

        let ticks_spec = draw_spec.clone();
        let ticks_geom = geom;
        let ticks_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let local_geom = GaugeGeometry {
                cx: sz[0] * 0.5,
                cy: sz[1] * 0.5,
                ..ticks_geom
            };
            paint_gauge_ticks(Shape::with_capacity(20), local_geom, &ticks_spec)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let needle_rot_tw = enter.sync_rotation_tween(
            cx,
            &format!("{}/needle-rot", self.key),
            0.0,
            frac * SWEEP_RAD,
        );
        let needle_angle = if needle_rot_tw.is_some() {
            START_RAD
        } else {
            START_RAD + SWEEP_RAD * frac
        };
        let needle_spec = draw_spec.clone();
        let needle_geom = geom;
        let needle_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let local_geom = GaugeGeometry {
                cx: sz[0] * 0.5,
                cy: sz[1] * 0.5,
                ..needle_geom
            };
            paint_gauge_needle(Shape::with_capacity(8), local_geom, needle_angle, &needle_spec)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let needle_layer = if let Some(ref rot_tw) = needle_rot_tw {
            el().key(format!("{}/needle", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .origin(0.5, 0.5)
                .live_rotation(rot_tw)
                .inert()
                .child(needle_canvas)
        } else {
            el().key(format!("{}/needle", self.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(needle_canvas)
        };

        let hub_spec = draw_spec;
        let hub_geom = geom;
        let hub_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let local_geom = GaugeGeometry {
                cx: sz[0] * 0.5,
                cy: sz[1] * 0.5,
                ..hub_geom
            };
            paint_gauge_hub(Shape::with_capacity(4), local_geom, &hub_spec)
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let dial_stage = el()
            .key(format!("{}/dial", self.key))
            .pin(Some(ring_left), Some(ring_top), None, None)
            .size(ring_box_sz, ring_box_sz)
            .inert()
            .child(track_canvas)
            .child(wrapped_arcs)
            .child(ticks_canvas)
            .child(needle_layer)
            .child(hub_canvas);

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());

        let val_text = match finite_val {
            Some(v) => format!("{}{}", format_chart_number(v, self.decimals), self.unit),
            None => "—".into(),
        };
        let status_label = active_band.map_or_else(
            || if is_zh { "无数据" } else { "No data" }.into(),
            |b| b.label.clone(),
        );
        let badge_bg = Color {
            a: 1.0,
            ..mix(active_color, bg, if theme.dark { 0.26 } else { 0.13 })
        };
        let badge_fg = ensure_chart_aa_contrast(active_color, badge_bg, theme.dark);

        let mut center_col = col()
            .key(format!("{}/center", self.key))
            .gap(3.0)
            .items_center()
            .inert()
            .child(
                text(val_text.clone())
                    .font(theme.font_tabular((geom.outer_r * 0.25).clamp(16.0, 26.0)).lh(28.0))
                    .color(text_fg)
                    .truncate(),
            )
            .child(
                row()
                    .px(8.0)
                    .h(18.0)
                    .radius(9.0)
                    .fill(badge_bg)
                    .center()
                    .child(
                        text(status_label.clone())
                            .font(TextStyle::new(10.5, 600.0).lh(13.0))
                            .color(badge_fg)
                            .truncate(),
                    ),
            );
        let has_subtitle = self.subtitle.is_some();
        if let Some(sub) = self.subtitle {
            center_col = center_col.child(
                text(sub)
                    .font(TextStyle::new(10.5, 400.0).lh(13.0))
                    .color(sec_fg)
                    .truncate(),
            );
        }
        let center_col = self.parts.apply_part(GaugePart::Center, center_col, theme);
        let kpi_rect = gauge_center_kpi_rect(geom, plot_w, plot_h, has_subtitle);
        let center_w = kpi_rect[2];
        let center_top = kpi_rect[1];

        let mut plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .clip_rounded(0.0)
            .role("img")
            .label(format!(
                "{} {val_text} ({status_label})",
                self.title.as_deref().unwrap_or(&self.key)
            ))
            .on_layout_any(move |rect, _| {
                let prev = st_lay
                    .get::<GaugeUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, GaugeUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _| {
                    let cur = st_mv
                        .get::<GaugeUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let moved = (ev.x - cur.hover_pos[0]).abs() > 2.0
                        || (ev.y - cur.hover_pos[1]).abs() > 2.0;
                    if !cur.hovered || moved {
                        st_mv.update(&sc_mv, &k_mv, GaugeUiState::default, |u| {
                            u.hovered = true;
                            u.hover_pos = [ev.x, ev.y];
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _| {
                if !inside {
                    let cur = st_ex
                        .get::<GaugeUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hovered {
                        st_ex.update(&sc_ex, &k_ex, GaugeUiState::default, |u| {
                            u.hovered = false;
                        });
                    }
                }
            })
            .child(dial_stage)
            .child(
                row()
                    .pin(Some(0.0), Some(center_top), Some(0.0), None)
                    .center()
                    .inert()
                    .child(center_col.w(center_w)),
            );

        // Major tick numeric labels positioned neatly INSIDE the tick ring.
        if self.show_ticks {
            let lbl_r = geom.num_r;
            let tick_dec = if span <= 2.0 {
                2
            } else if span <= 10.0 {
                1
            } else {
                0
            };
            for i in 0..=4usize {
                let f = i as f32 / 4.0;
                let a = START_RAD + SWEEP_RAD * f;
                let v = lo + span * f64::from(f);
                let lw = 34.0_f32;
                let lx = (geom.cx + a.cos() * lbl_r - lw * 0.5).clamp(2.0, (plot_w - lw - 2.0).max(2.0));
                let ly = (geom.cy + a.sin() * lbl_r - 7.0).clamp(2.0, (plot_h - 16.0).max(2.0));
                plot_clipped = plot_clipped.child(
                    el().key(format!("{}/tick-{i}", self.key))
                        .w(lw)
                        .h(14.0)
                        .center()
                        .pin(Some(lx), Some(ly), None, None)
                        .inert()
                        .child(
                            text(format_chart_number(v, tick_dec))
                                .font(theme.font_tabular(9.5).lh(12.0))
                                .color(sec_fg)
                                .truncate(),
                        ),
                );
            }
        }

        let tip_content = ui.hovered.then(|| {
            let rows = vec![
                ChartTooltipRow::new(
                    if is_zh { "当前值" } else { "Value" },
                    val_text,
                    Some(active_color),
                ),
                ChartTooltipRow::new(
                    if is_zh { "区间" } else { "Range" },
                    format!(
                        "{} – {}{}",
                        format_chart_number(lo, self.decimals),
                        format_chart_number(hi, self.decimals),
                        self.unit
                    ),
                    None,
                ),
                ChartTooltipRow::new(
                    if is_zh { "状态" } else { "Band" },
                    format!("{status_label} ({:.0}%)", frac * 100.0),
                    Some(active_color),
                ),
            ];
            (
                self.title.clone().unwrap_or_else(|| {
                    if is_zh { "仪表盘指标" } else { "Gauge Metric" }.into()
                }),
                rows,
                ui.hover_pos,
            )
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
        let tip = self.parts.apply_part(GaugePart::Tooltip, tip, theme);
        let plot_host = el()
            .w_full()
            .min_w(0.0)
            .h(plot_h)
            .child(plot_clipped)
            .child(tip);

        let plot = self.parts.apply_part(GaugePart::Plot, plot_host, theme);

        let mut header = row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .center_y()
            .flex_wrap()
            .gap(8.0);
        if let Some(t) = self.title {
            header = header.child(
                text(t)
                    .font(theme.font_strong())
                    .color(text_fg)
                    .truncate(),
            );
        }
        let mut chips = row().w_full().min_w(0.0).gap(4.0).flex_wrap().center_y();
        if self.show_style_toggle {
            for (st, lbl) in [
                (GaugeStyle::Standard, if is_zh { "标准" } else { "Standard" }),
                (GaugeStyle::Meter, if is_zh { "刻度" } else { "Meter" }),
                (GaugeStyle::Gradient, if is_zh { "渐变" } else { "Gradient" }),
            ] {
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                chips = chips.child(build_chip_button(
                    format!("{}/style-{st:?}", self.key),
                    lbl,
                    active_style == st,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_style {
                            st_m.update(&sc_m, &k_m, GaugeUiState::default, |u| {
                                u.style_override = Some(st);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_pointer_toggle {
            for (ps, lbl) in [
                (GaugePointerStyle::ClassicNeedle, if is_zh { "经典针" } else { "Needle" }),
                (GaugePointerStyle::ModernTriangle, if is_zh { "三角" } else { "Triangle" }),
                (GaugePointerStyle::Diamond, if is_zh { "菱形" } else { "Diamond" }),
                (GaugePointerStyle::MinimalDot, if is_zh { "圆点" } else { "Dot" }),
            ] {
                let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                chips = chips.child(build_chip_button(
                    format!("{}/ptr-{ps:?}", self.key),
                    lbl,
                    active_ptr == ps,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_ptr {
                            st_p.update(&sc_p, &k_p, GaugeUiState::default, |u| {
                                u.pointer_override = Some(ps);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_style_toggle || self.show_pointer_toggle {
            header = header.child(chips);
        }
        let header = self.parts.apply_part(GaugePart::Header, header, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(plot);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_and_bands_handle_edge_cases() {
        let (lo, hi) = sanitize_bounds(50.0, 10.0);
        assert_eq!((lo, hi), (10.0, 50.0));
        let (lo0, hi0) = sanitize_bounds(0.0, 0.0);
        assert!(hi0 > lo0);
        let (lon, hin) = sanitize_bounds(f64::NAN, f64::INFINITY);
        assert_eq!((lon, hin), (0.0, 100.0));

        let theme = AntTheme::light();
        let def = resolve_bands(&[], 0.0, 100.0, &theme, false);
        assert_eq!(def.len(), 3);
        assert!((def[0].from - 0.0).abs() < 1e-6);
        assert!((def[2].to - 100.0).abs() < 1e-6);

        let custom = vec![
            GaugeRange::new("Warn", 60.0),
            GaugeRange::new("Crit", 30.0),
        ];
        let resolved = resolve_bands(&custom, 0.0, 100.0, &theme, false);
        assert_eq!(resolved.len(), 3);
        assert_eq!(resolved[0].label, "Crit");
        assert!((resolved[2].to - 100.0).abs() < 1e-6);
    }

    #[test]
    fn geometry_is_circular_and_finite() {
        for (cw, ch) in [(160.0, 140.0), (280.0, 200.0), (640.0, 260.0)] {
            let g = gauge_geometry(cw, ch);
            assert!(g.cx.is_finite() && g.cy.is_finite() && g.outer_r.is_finite());
            assert!(g.outer_r >= 36.0 && g.inner_band_r < g.outer_r);
        }
        let poly = annular_sector_poly(140.0, 120.0, 70.0, 88.0, START_RAD, START_RAD + SWEEP_RAD);
        assert!(poly.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
    }

    #[test]
    fn triangle_needle_anchors_to_hub_and_reaches_inner_arc_radius() {
        for (cw, ch) in [(220.0, 172.0), (280.0, 205.2), (400.0, 240.0)] {
            let geom = gauge_geometry(cw, ch);
            let expected_tip_r = (geom.inner_band_r * 0.78).max(20.0);
            for frac in [0.0_f32, 0.5, 0.64, 1.0] {
                let angle = START_RAD + SWEEP_RAD * frac;
                let tri = triangle_needle_geometry(geom, angle);
                let base_mid = [
                    (tri.poly[1][0] + tri.poly[2][0]) * 0.5,
                    (tri.poly[1][1] + tri.poly[2][1]) * 0.5,
                ];
                let base_hw =
                    (tri.poly[1][0] - tri.poly[2][0]).hypot(tri.poly[1][1] - tri.poly[2][1]) * 0.5;
                let tip_hw =
                    (tri.poly[0][0] - tri.poly[3][0]).hypot(tri.poly[0][1] - tri.poly[3][1]) * 0.5;
                assert!((base_mid[0] - geom.cx).hypot(base_mid[1] - geom.cy) < 1e-4);
                assert!(base_hw < tri.hub_r);
                assert!(tip_hw < base_hw);

                for base_v in [tri.poly[1], tri.poly[2]] {
                    let dist = (base_v[0] - geom.cx).hypot(base_v[1] - geom.cy);
                    assert!(
                        dist <= tri.hub_r + 1e-4,
                        "base vertex {base_v:?} must sit inside hub_r={} (dist={dist})",
                        tri.hub_r
                    );
                }

                let tip_mid = [
                    (tri.poly[0][0] + tri.poly[3][0]) * 0.5,
                    (tri.poly[0][1] + tri.poly[3][1]) * 0.5,
                ];
                let expected = [
                    geom.cx + angle.cos() * expected_tip_r,
                    geom.cy + angle.sin() * expected_tip_r,
                ];
                assert!((tip_mid[0] - expected[0]).hypot(tip_mid[1] - expected[1]) < 1e-3);
            }
        }
    }

    #[test]
    fn gauge_tooltip_clears_center_kpi_rect_across_cursor_positions() {
        let tip_size = [GAUGE_TOOLTIP_EST_W, GAUGE_TOOLTIP_EST_H];
        for (plot_w, plot_h) in [(240.0, 172.0), (280.0, 198.0), (400.0, 205.2)] {
            let geom = gauge_geometry(plot_w, plot_h);
            for has_subtitle in [false, true] {
                let kpi = gauge_center_kpi_rect(geom, plot_w, plot_h, has_subtitle);
                for cursor_x in [12.0, plot_w * 0.5, plot_w - 12.0] {
                    let p = place_gauge_tooltip(
                        [cursor_x, plot_h * 0.55],
                        plot_w,
                        plot_h,
                        kpi,
                        tip_size,
                    );
                    let tip_rect = [p.x, p.y, tip_size[0], tip_size[1]];
                    assert!(
                        !rects_overlap(tip_rect, kpi),
                        "tooltip {tip_rect:?} overlaps KPI {kpi:?} at ({plot_w}x{plot_h}, sub={has_subtitle}, cx={cursor_x})"
                    );
                    assert!(p.x >= 6.0 && p.x + tip_size[0] <= plot_w - 5.9);
                    assert!(p.y >= 4.0 && p.y + tip_size[1] <= plot_h - 3.9);
                    assert_eq!(p.anchor_right, cursor_x <= plot_w * 0.5);
                }
            }
        }
    }

    #[test]
    fn builds_all_pointer_styles_light_dark() {
        for ptr in [
            GaugePointerStyle::ClassicNeedle,
            GaugePointerStyle::ModernTriangle,
            GaugePointerStyle::Diamond,
            GaugePointerStyle::MinimalDot,
        ] {
            for theme in [AntTheme::light(), AntTheme::dark()] {
                let cx = UiCtx::standalone(&theme);
                let _ = GaugeChart::new("g-ptr", 68.0)
                    .default_pointer_style(ptr)
                    .show_pointer_toggle(true)
                    .show_style_toggle(true)
                    .build(&cx);
            }
        }
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = GaugeChart::new("g-grad", 82.0)
                .style(GaugeStyle::Gradient)
                .pointer_style(GaugePointerStyle::Diamond)
                .build(&cx);
        }
    }

    #[test]
    fn builds_light_dark_and_extreme_values() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = GaugeChart::new("g-normal", 76.5)
                .title("SLA")
                .unit("%")
                .show_style_toggle(true)
                .build(&cx);
            let _ = GaugeChart::new("g-meter", 42.0)
                .default_style(GaugeStyle::Meter)
                .min(-20.0)
                .max(80.0)
                .build(&cx);
            let _ = GaugeChart::new("g-nan", f64::NAN).build(&cx);
            let _ = GaugeChart::new("g-zero", 0.0).min(0.0).max(0.0).build(&cx);
            let _ = GaugeChart::new("g-huge", 1e9).min(0.0).max(100.0).build(&cx);
        }
    }
}
