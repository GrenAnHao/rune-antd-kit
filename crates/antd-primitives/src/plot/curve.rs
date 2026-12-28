//! Smooth curve geometry (chronological M4 bin extraction, collinear collapse, Fritsch-Carlson
//! monotone cubic Hermite interpolation) and non-overlapping anti-aliased GPU ribbon rendering
//! for [`super::TraceLayer`] and [`super::WaveformEnvelopeLayer`].
//!
//! Routing core strokes through Rune's `Shape::stroke_styled` with `alpha <= 0.996` forces
//! overlap-free `KIND_TRIANGLE` ribbon triangulation instead of overlapping round-capped
//! `KIND_SEGMENT` capsules (which alpha-stack 1 px AA ramps at every vertex and cause beading).

use rune::{Color, LineCap, LineJoin, Shape, StrokeStyle};

use super::data::SampleBin;
use super::layer::PlotPaintCtx;
use super::viewport::{AxisRange, ChannelLane};

const MAX_CURVE_VERTS: usize = 2_400;
const MAX_HAIRPIN_REVERSALS: usize = 350;
const EXTREMA_THRESHOLD_PT: f32 = 0.35;
const DEDUP_DIST_PT: f32 = 0.12;
const COLLINEAR_EPS_PT: f32 = 0.03;

/// Interpolation strategy applied to continuous curves in [`super::TraceLayer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CurveInterpolation {
    /// Fritsch-Carlson monotone cubic Hermite spline (C¹ continuous, zero overshoot).
    #[default]
    Smooth,
    /// Direct piecewise-linear segments between consecutive points.
    Linear,
}

#[inline]
fn push_screen_pt(out: &mut Vec<[f32; 2]>, pt: [f32; 2]) {
    if !pt[0].is_finite() || !pt[1].is_finite() {
        return;
    }
    if let Some(&prev) = out.last()
        && (pt[0] - prev[0]).abs() < 0.05
        && (pt[1] - prev[1]).abs() < 0.05
    {
        return;
    }
    out.push(pt);
}

/// Converts aggregated [`SampleBin`] buckets into a chronologically ordered, monotonically
/// non-decreasing X polyline (M4 order: `first`, earlier extremum, later extremum, final `last`).
///
/// Returns the number of bins carrying both an interior minimum and an interior maximum so
/// callers can detect densely oscillating noise envelopes.
pub(crate) fn bins_to_screen_polyline(
    bins: &[SampleBin],
    is_ring: bool,
    w: f32,
    y_range: AxisRange,
    lane: ChannelLane,
    ctx: &PlotPaintCtx<'_>,
    out: &mut Vec<[f32; 2]>,
) -> usize {
    out.clear();
    if bins.is_empty() {
        return 0;
    }
    let ring_x0 = bins[0].x_start;
    let ring_span = (bins[bins.len() - 1].x_end - ring_x0).max(1e-12);
    let x_at = |x: f64| -> f32 {
        if is_ring {
            (((x - ring_x0) / ring_span) * f64::from(w)) as f32
        } else {
            ctx.transform.x_to_px(x)
        }
    };
    let y_at = |v: f32| -> f32 { ctx.transform.y_to_px_in_lane(f64::from(v), y_range, lane) };

    out.reserve(bins.len() * 3 + 1);
    let mut dual_extrema_bins = 0usize;
    let mut prev_x = f32::NEG_INFINITY;

    for b in bins {
        let x0 = x_at(b.x_start).max(prev_x);
        let x1 = x_at(b.x_end).max(x0);
        let y_first = y_at(b.first);
        let y_last = y_at(b.last);
        let y_mn = y_at(b.min);
        let y_mx = y_at(b.max);
        let band_lo = y_first.min(y_last);
        let band_hi = y_first.max(y_last);
        let has_min = y_mn > band_hi + EXTREMA_THRESHOLD_PT || y_mn < band_lo - EXTREMA_THRESHOLD_PT;
        let has_max = y_mx > band_hi + EXTREMA_THRESHOLD_PT || y_mx < band_lo - EXTREMA_THRESHOLD_PT;

        push_screen_pt(out, [x0, y_first]);
        prev_x = x0;

        if has_min && has_max {
            dual_extrema_bins += 1;
            let x_min = x_at(b.min_x).clamp(x0, x1);
            let x_max = x_at(b.max_x).clamp(x0, x1);
            if x_min <= x_max {
                push_screen_pt(out, [x_min.max(prev_x), y_mn]);
                prev_x = prev_x.max(x_min);
                push_screen_pt(out, [x_max.max(prev_x), y_mx]);
                prev_x = prev_x.max(x_max);
            } else {
                push_screen_pt(out, [x_max.max(prev_x), y_mx]);
                prev_x = prev_x.max(x_max);
                push_screen_pt(out, [x_min.max(prev_x), y_mn]);
                prev_x = prev_x.max(x_min);
            }
        } else if has_min {
            let x_min = x_at(b.min_x).clamp(x0, x1).max(prev_x);
            push_screen_pt(out, [x_min, y_mn]);
            prev_x = x_min;
        } else if has_max {
            let x_max = x_at(b.max_x).clamp(x0, x1).max(prev_x);
            push_screen_pt(out, [x_max, y_mx]);
            prev_x = x_max;
        }
    }

    let last = &bins[bins.len() - 1];
    let x_end = x_at(last.x_end).max(prev_x);
    push_screen_pt(out, [x_end, y_at(last.last)]);
    dual_extrema_bins
}

/// Converts a ring-buffer sample window into a chronologically ordered screen polyline using exact
/// sub-sample positions when `samples.len() <= max_raw`, or M4 extremum-preserving buckets when
/// larger.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ring_to_screen_polyline(
    samples: &[f32],
    frac_offset: f64,
    w: f32,
    y_range: AxisRange,
    lane: ChannelLane,
    ctx: &PlotPaintCtx<'_>,
    max_raw: usize,
    out: &mut Vec<[f32; 2]>,
) {
    out.clear();
    if samples.len() < 2 {
        return;
    }
    let denom = (samples.len() - 1) as f64;
    let x_at = |idx: f64| -> f32 { (((idx - frac_offset) / denom) * f64::from(w)) as f32 };
    let y_at = |v: f32| -> f32 { ctx.transform.y_to_px_in_lane(f64::from(v), y_range, lane) };

    if samples.len() <= max_raw.max(2) {
        out.reserve(samples.len());
        for (i, &v) in samples.iter().enumerate() {
            let pt = [x_at(i as f64), y_at(v)];
            if pt[0].is_finite() && pt[1].is_finite() {
                out.push(pt);
            }
        }
        return;
    }

    let n = samples.len();
    let buckets = max_raw.max(2);
    out.reserve(buckets * 3 + 1);
    let mut prev_x = f32::NEG_INFINITY;

    for b in 0..buckets {
        let lo = ((b as u128 * n as u128) / buckets as u128) as usize;
        let hi = (((b + 1) as u128 * n as u128) / buckets as u128) as usize;
        let hi = hi.max(lo + 1).min(n);
        let first = samples[lo];
        let last = samples[hi - 1];
        let mut mn = first;
        let mut min_i = lo;
        let mut mx = first;
        let mut max_i = lo;
        for (off, &v) in samples[lo..hi].iter().enumerate() {
            let idx = lo + off;
            if v < mn {
                mn = v;
                min_i = idx;
            }
            if v > mx {
                mx = v;
                max_i = idx;
            }
        }
        let x0 = x_at(lo as f64).max(prev_x);
        let x1 = x_at((hi - 1) as f64).max(x0);
        let y_first = y_at(first);
        let y_last = y_at(last);
        let y_mn = y_at(mn);
        let y_mx = y_at(mx);
        let band_lo = y_first.min(y_last);
        let band_hi = y_first.max(y_last);
        let has_min = y_mn > band_hi + EXTREMA_THRESHOLD_PT || y_mn < band_lo - EXTREMA_THRESHOLD_PT;
        let has_max = y_mx > band_hi + EXTREMA_THRESHOLD_PT || y_mx < band_lo - EXTREMA_THRESHOLD_PT;

        push_screen_pt(out, [x0, y_first]);
        prev_x = x0;

        if has_min && has_max {
            let x_min = x_at(min_i as f64).clamp(x0, x1);
            let x_max = x_at(max_i as f64).clamp(x0, x1);
            if x_min <= x_max {
                push_screen_pt(out, [x_min.max(prev_x), y_mn]);
                prev_x = prev_x.max(x_min);
                push_screen_pt(out, [x_max.max(prev_x), y_mx]);
                prev_x = prev_x.max(x_max);
            } else {
                push_screen_pt(out, [x_max.max(prev_x), y_mx]);
                prev_x = prev_x.max(x_max);
                push_screen_pt(out, [x_min.max(prev_x), y_mn]);
                prev_x = prev_x.max(x_min);
            }
        } else if has_min {
            let x_min = x_at(min_i as f64).clamp(x0, x1).max(prev_x);
            push_screen_pt(out, [x_min, y_mn]);
            prev_x = x_min;
        } else if has_max {
            let x_max = x_at(max_i as f64).clamp(x0, x1).max(prev_x);
            push_screen_pt(out, [x_max, y_mx]);
            prev_x = x_max;
        }
    }

    let x_end = x_at((n - 1) as f64).max(prev_x);
    push_screen_pt(out, [x_end, y_at(samples[n - 1])]);
}

/// Cleans, collapses collinear runs, and optionally applies adaptive Fritsch-Carlson monotone
/// cubic Hermite subdivision to produce a smooth, overshoot-free screen polyline.
pub(crate) fn prepare_curve_points(
    src: &[[f32; 2]],
    interpolation: CurveInterpolation,
    scale: f32,
    out: &mut Vec<[f32; 2]>,
) {
    out.clear();
    if src.is_empty() {
        return;
    }

    // 1. Sanitize non-finite values, deduplicate sub-0.12 pt points, and collapse collinear runs.
    let mut cleaned: Vec<[f32; 2]> = Vec::with_capacity(src.len());
    let last_finite_idx = src.iter().rposition(|p| p[0].is_finite() && p[1].is_finite());
    for (idx, &p) in src.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() {
            continue;
        }
        let is_last = last_finite_idx == Some(idx);
        if let Some(&prev) = cleaned.last() {
            let dx = (p[0] - prev[0]).abs();
            let dy = (p[1] - prev[1]).abs();
            if is_last {
                if dx < 0.01 && dy < 0.01 {
                    continue;
                }
            } else if dx < DEDUP_DIST_PT && dy < DEDUP_DIST_PT {
                continue;
            }
        }
        while cleaned.len() >= 2 {
            let a = cleaned[cleaned.len() - 2];
            let b = cleaned[cleaned.len() - 1];
            let abx = b[0] - a[0];
            let aby = b[1] - a[1];
            let bcx = p[0] - b[0];
            let bcy = p[1] - b[1];
            // Only collapse forward-progressing collinear runs so reversals/cusps stay sharp.
            if abx * bcx + aby * bcy < 0.0 {
                break;
            }
            let acx = p[0] - a[0];
            let acy = p[1] - a[1];
            let ac_len = acx.hypot(acy);
            if ac_len <= 1e-5 {
                break;
            }
            let perp = (acx * (b[1] - a[1]) - acy * (b[0] - a[0])).abs() / ac_len;
            if perp <= COLLINEAR_EPS_PT {
                cleaned.pop();
            } else {
                break;
            }
        }
        cleaned.push(p);
    }

    if interpolation == CurveInterpolation::Linear || cleaned.len() < 3 {
        out.extend_from_slice(&cleaned);
        return;
    }

    // 2. Partition into strictly increasing-X runs and evaluate Fritsch-Carlson monotone Hermite.
    let eff_scale = scale.clamp(1.0, 2.0);
    let tol = 0.035 / eff_scale;
    let min_dx_subdiv = 1.0 / eff_scale;
    out.reserve((cleaned.len() * 2).min(MAX_CURVE_VERTS));

    let mut run_start = 0usize;
    while run_start < cleaned.len() {
        let mut run_end = run_start + 1;
        while run_end < cleaned.len() && cleaned[run_end][0] > cleaned[run_end - 1][0] + 1e-4 {
            run_end += 1;
        }
        let run = &cleaned[run_start..run_end];
        if run.len() == 1 {
            push_if_distinct(out, run[0]);
        } else if run.len() == 2 {
            push_if_distinct(out, run[0]);
            push_if_distinct(out, run[1]);
        } else {
            subdivide_monotone_run(run, tol, min_dx_subdiv, out);
        }
        run_start = run_end;
    }
}

#[inline]
fn push_if_distinct(out: &mut Vec<[f32; 2]>, pt: [f32; 2]) {
    if let Some(&prev) = out.last()
        && (pt[0] - prev[0]).abs() < 1e-4
        && (pt[1] - prev[1]).abs() < 1e-4
    {
        return;
    }
    out.push(pt);
}

fn subdivide_monotone_run(pts: &[[f32; 2]], tol: f32, min_dx_subdiv: f32, out: &mut Vec<[f32; 2]>) {
    let n = pts.len();
    let segs = n - 1;
    let mut dx = Vec::with_capacity(segs);
    let mut s = Vec::with_capacity(segs);
    for i in 0..segs {
        let h = pts[i + 1][0] - pts[i][0];
        dx.push(h);
        s.push(if h > 1e-4 {
            (pts[i + 1][1] - pts[i][1]) / h
        } else {
            0.0
        });
    }

    let mut m = vec![0.0_f32; n];
    m[0] = s[0];
    m[n - 1] = s[segs - 1];
    for i in 1..segs {
        if s[i - 1] * s[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            let w1 = 2.0 * dx[i] + dx[i - 1];
            let w2 = dx[i] + 2.0 * dx[i - 1];
            let denom = w1 / s[i - 1] + w2 / s[i];
            m[i] = if denom.is_finite() && denom.abs() > 1e-12 {
                (w1 + w2) / denom
            } else {
                0.0
            };
        }
    }

    // Fritsch-Carlson circle clamp guarantees monotonicity on every interval.
    for i in 0..segs {
        if s[i].abs() <= 1e-8 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let a = m[i] / s[i];
            let b = m[i + 1] / s[i];
            let r2 = a * a + b * b;
            if r2 > 9.0 {
                let tau = 3.0 / r2.sqrt();
                m[i] = tau * a * s[i];
                m[i + 1] = tau * b * s[i];
            }
        }
    }

    push_if_distinct(out, pts[0]);
    for i in 0..segs {
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let h = dx[i];
        let dev = (h * 0.125) * ((m[i] - s[i]).abs() + (m[i + 1] - s[i]).abs());
        let remaining = MAX_CURVE_VERTS.saturating_sub(out.len());
        if h <= min_dx_subdiv || dev <= tol || remaining <= 1 {
            push_if_distinct(out, p1);
            continue;
        }
        let steps = ((dev / tol).sqrt().ceil() as usize)
            .clamp(2, 8)
            .min(remaining);
        let y_lo = p0[1].min(p1[1]);
        let y_hi = p0[1].max(p1[1]);
        for k in 1..steps {
            let t = k as f32 / steps as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            let x = p0[0] + h * t;
            let y = (h00 * p0[1] + h10 * h * m[i] + h01 * p1[1] + h11 * h * m[i + 1])
                .clamp(y_lo, y_hi);
            if x.is_finite() && y.is_finite() {
                push_if_distinct(out, [x, y]);
            }
        }
        push_if_distinct(out, p1);
    }
}

fn count_sharp_reversals(pts: &[[f32; 2]], width: f32) -> usize {
    if pts.len() < 3 {
        return 0;
    }
    let max_len = (width * 1.5).max(1.0);
    let max_len_sq = max_len * max_len;
    let mut reversals = 0usize;
    for win in pts.windows(3) {
        let ax = win[1][0] - win[0][0];
        let ay = win[1][1] - win[0][1];
        let bx = win[2][0] - win[1][0];
        let by = win[2][1] - win[1][1];
        let al2 = ax * ax + ay * ay;
        let bl2 = bx * bx + by * by;
        if al2 <= 1e-6 || bl2 <= 1e-6 {
            continue;
        }
        if (al2 < max_len_sq || bl2 < max_len_sq) && (ax * bx + ay * by) < -0.5 * (al2 * bl2).sqrt()
        {
            reversals += 1;
        }
    }
    reversals
}

/// Renders a curve through Rune's overlap-free `KIND_TRIANGLE` ribbon expander (`alpha <= 0.996`)
/// with either a 3-tier Gaussian phosphor bloom or a subtle 1-device-px AA prefilter feather.
pub(crate) fn stroke_smooth_curve(
    mut shape: Shape,
    pts: &[[f32; 2]],
    width: f32,
    color: Color,
    glow_alpha: f32,
    scale: f32,
) -> Shape {
    if pts.len() < 2 || !width.is_finite() || width <= 0.0 || color.a <= 0.0005 {
        return shape;
    }
    let eff_scale = scale.clamp(1.0, 2.0);
    let style = StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round);
    // Keep alpha <= 0.996 so Rune routes through `push_expanded_shape_stroke` (`KIND_TRIANGLE`)
    // instead of overlapping round-capped `KIND_SEGMENT` capsules (`alpha >= 0.9995`).
    let core_color = color.alpha(color.a.min(0.996));
    let allow_multi_pass = count_sharp_reversals(pts, width) <= MAX_HAIRPIN_REVERSALS;

    if glow_alpha > 0.005 {
        if allow_multi_pass {
            shape = shape.stroke_styled(
                pts,
                false,
                width * 4.2,
                style.clone(),
                color.alpha((glow_alpha * 0.24 * color.a).clamp(0.0, 0.8)),
            );
            shape = shape.stroke_styled(
                pts,
                false,
                width * 2.5,
                style.clone(),
                color.alpha((glow_alpha * 0.46 * color.a).clamp(0.0, 0.8)),
            );
            shape = shape.stroke_styled(
                pts,
                false,
                width + (1.25 / eff_scale),
                style.clone(),
                color.alpha(((glow_alpha * 0.85).max(0.24) * color.a).clamp(0.0, 0.7)),
            );
        }
        shape.stroke_styled(pts, false, width, style, core_color)
    } else {
        if allow_multi_pass {
            shape = shape.stroke_styled(
                pts,
                false,
                width + (1.1 / eff_scale),
                style.clone(),
                color.alpha(color.a * 0.24),
            );
        }
        shape.stroke_styled(pts, false, width, style, core_color)
    }
}

/// Fills a densely oscillating waveform envelope as a single anti-aliased upper-`max` / lower-`min`
/// polygon, avoiding hairpin triangulation bottlenecks while preserving smooth outer edges.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_dense_waveform_band(
    shape: Shape,
    bins: &[SampleBin],
    is_ring: bool,
    w: f32,
    y_range: AxisRange,
    lane: ChannelLane,
    ctx: &PlotPaintCtx<'_>,
    min_thickness: f32,
    color: Color,
) -> Shape {
    if bins.is_empty() || color.a <= 0.0005 {
        return shape;
    }
    let ring_x0 = bins[0].x_start;
    let ring_span = (bins[bins.len() - 1].x_end - ring_x0).max(1e-12);
    let x_at = |x: f64| -> f32 {
        if is_ring {
            (((x - ring_x0) / ring_span) * f64::from(w)) as f32
        } else {
            ctx.transform.x_to_px(x)
        }
    };
    let y_at = |v: f32| -> f32 { ctx.transform.y_to_px_in_lane(f64::from(v), y_range, lane) };
    let half_min = (min_thickness.max(1.0)) * 0.5;

    let mut poly: Vec<[f32; 2]> = Vec::with_capacity(bins.len() * 2);
    for b in bins {
        let x = x_at(b.x_center);
        let y0 = y_at(b.max);
        let y1 = y_at(b.min);
        let mid = 0.5 * (y0 + y1);
        let y_top = y0.min(y1).min(mid - half_min);
        if x.is_finite() && y_top.is_finite() {
            poly.push([x, y_top]);
        }
    }
    for b in bins.iter().rev() {
        let x = x_at(b.x_center);
        let y0 = y_at(b.max);
        let y1 = y_at(b.min);
        let mid = 0.5 * (y0 + y1);
        let y_bot = y0.max(y1).max(mid + half_min);
        if x.is_finite() && y_bot.is_finite() {
            poly.push([x, y_bot]);
        }
    }
    if poly.len() < 3 {
        return shape;
    }
    shape.fill(poly, color.alpha(color.a.min(0.996)))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;
    use crate::plot::data::MipmapSeries;
    use crate::plot::layer::{PlotCursorPair, PlotTheme, PlotVisualPreset};
    use crate::plot::viewport::{PlotTransform, PlotViewport};
    use antd_tokens::theme::AntTheme;

    fn test_ctx<'a>(theme: &'a PlotTheme, vp: PlotViewport, size: [f32; 2]) -> PlotPaintCtx<'a> {
        PlotPaintCtx {
            size,
            scale: 2.0,
            viewport: vp,
            transform: PlotTransform::new(size, vp),
            y_right: None,
            y_right_scale: crate::plot::viewport::AxisScale::Linear,
            zoom_box_px: None,
            hover_px: None,
            hover_data: None,
            playhead_x: None,
            selection_x: None,
            cursors: PlotCursorPair::default(),
            trigger_level: None,
            theme,
        }
    }

    #[test]
    fn monotone_hermite_step_has_zero_overshoot() {
        let src = [
            [0.0, 0.0],
            [20.0, 0.0],
            [40.0, 0.0],
            [60.0, 100.0],
            [80.0, 100.0],
            [100.0, 100.0],
        ];
        let mut out = Vec::new();
        prepare_curve_points(&src, CurveInterpolation::Smooth, 2.0, &mut out);
        assert!(out.len() > src.len());
        for p in &out {
            assert!(
                p[1] >= 0.0 && p[1] <= 100.0,
                "overshoot detected at {p:?}"
            );
        }
    }

    #[test]
    fn monotone_hermite_dramatically_beats_linear_on_sparse_sine() {
        let n = 13usize;
        let w = 240.0_f32;
        let cy = 100.0_f32;
        let amp = 60.0_f32;
        let true_y = |x: f32| cy - amp * (TAU * (x as f64 / w as f64)).sin() as f32;
        let src: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let x = (i as f32 / (n - 1) as f32) * w;
                [x, true_y(x)]
            })
            .collect();

        let eval_poly = |pts: &[[f32; 2]], x: f32| -> f32 {
            let idx = pts.partition_point(|p| p[0] < x);
            if idx == 0 {
                return pts[0][1];
            }
            if idx >= pts.len() {
                return pts[pts.len() - 1][1];
            }
            let a = pts[idx - 1];
            let b = pts[idx];
            let t = ((x - a[0]) / (b[0] - a[0]).max(1e-5)).clamp(0.0, 1.0);
            a[1] + (b[1] - a[1]) * t
        };

        let mut smooth = Vec::new();
        prepare_curve_points(&src, CurveInterpolation::Smooth, 2.0, &mut smooth);

        let mut lin_err = 0.0_f32;
        let mut sm_err = 0.0_f32;
        for k in 0..=400 {
            let x = (k as f32 / 400.0) * w;
            let yt = true_y(x);
            lin_err = lin_err.max((eval_poly(&src, x) - yt).abs());
            sm_err = sm_err.max((eval_poly(&smooth, x) - yt).abs());
        }
        // Fritsch-Carlson monotone cubic Hermite (harmonic slope) at 30° uniform spacing cuts
        // peak chord error by > 3× (~0.60 pt = 1.0% of amplitude vs ~1.97 pt linear).
        assert!(
            sm_err < lin_err * 0.35 && sm_err < amp * 0.012,
            "expected smooth max err < 35% of linear and < 1.2% of amplitude: smooth={sm_err}, linear={lin_err}"
        );
    }

    #[test]
    fn collinear_collapse_preserves_flat_endpoints_and_corners() {
        let src = [
            [0.0, 10.0],
            [10.0, 10.0],
            [20.0, 10.0],
            [30.0, 10.0],
            [40.0, 10.0],
            [50.0, 50.0],
            [60.0, 50.0],
            [70.0, 50.0],
        ];
        let mut out = Vec::new();
        prepare_curve_points(&src, CurveInterpolation::Linear, 2.0, &mut out);
        assert_eq!(out, vec![[0.0, 10.0], [40.0, 10.0], [50.0, 50.0], [70.0, 50.0]]);
    }

    #[test]
    fn bins_to_screen_polyline_monotonic_and_chronological() {
        let ant = AntTheme::light();
        let plot_theme = PlotTheme::from_ant(&ant, PlotVisualPreset::AntStandard);
        let vp = PlotViewport::new(AxisRange::new(0.0, 1.0), AxisRange::new(-2.0, 2.0));
        let ctx = test_ctx(&plot_theme, vp, [400.0, 200.0]);

        // 1. Pure monotonic falling ramp must produce zero staircase reversals or dual extrema.
        let ramp: Vec<f32> = (0..1000).map(|i| 1.0 - 2.0 * (i as f32 / 999.0)).collect();
        let ramp_series = MipmapSeries::from_samples(ramp, 0.0, 1.0 / 1000.0);
        let mut bins = Vec::new();
        ramp_series.query_buckets(0.0, 1.0, 40, &mut bins);
        let mut poly = Vec::new();
        let dual = bins_to_screen_polyline(
            &bins,
            false,
            400.0,
            vp.y,
            ChannelLane::full(),
            &ctx,
            &mut poly,
        );
        assert_eq!(dual, 0);
        for w in poly.windows(2) {
            assert!(w[1][0] >= w[0][0], "non-monotonic X: {:?}", w);
            assert!(w[1][1] >= w[0][1], "ramp Y reversed: {:?}", w);
        }

        // 2. Single bin with max before min must emit max before min chronologically.
        let mut wave = vec![0.0_f32; 64];
        wave[10] = 1.5;
        wave[50] = -1.5;
        let wave_series = MipmapSeries::from_samples(wave, 0.0, 1.0 / 64.0);
        wave_series.query_buckets(0.0, 1.0, 1, &mut bins);
        let dual_w = bins_to_screen_polyline(
            &bins,
            false,
            400.0,
            vp.y,
            ChannelLane::full(),
            &ctx,
            &mut poly,
        );
        assert_eq!(dual_w, 1);
        assert_eq!(poly.len(), 4);
        assert!(poly[1][1] < poly[2][1], "expected max (smaller screen Y) before min: {poly:?}");
        for w in poly.windows(2) {
            assert!(w[1][0] >= w[0][0]);
        }
    }
}
