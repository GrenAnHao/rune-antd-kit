//! Built-in static conditional visual cell renderers (`DataBar`, `HeatColor`, `Progress`,
//! `Sparkline`, `SparklineLine`, `SparklineArea`) using spatial-safe Rune vector shapes.

use rune::{Align, Color, El, Shape, TextStyle, el, row, text};

use antd_primitives::context::UiCtx;

use crate::data_grid::{GridColumn, GridVisualCell};

fn spark_bounds(slice: &[f64], baseline: Option<f64>) -> (f64, f64, usize, usize, f64) {
    let (mut min_v, mut max_v, mut min_i, mut max_i) = (f64::INFINITY, f64::NEG_INFINITY, 0, 0);
    for (i, &v) in slice.iter().enumerate() {
        if v.is_finite() {
            if v < min_v { min_v = v; min_i = i; }
            if v > max_v { max_v = v; max_i = i; }
        }
    }
    if let Some(b) = baseline && b.is_finite() {
        min_v = min_v.min(b);
        max_v = max_v.max(b);
    }
    let span = if min_v.is_finite() && max_v.is_finite() { (max_v - min_v).max(0.0) } else { 0.0 };
    (min_v, max_v, min_i, max_i, span)
}

#[inline]
fn spark_norm(v: f64, min_v: f64, span: f64) -> f32 {
    if !v.is_finite() { 0.0 } else if span > 1e-6 { ((v - min_v) / span).clamp(0.0, 1.0) as f32 } else { 0.5 }
}

fn spark_row(canvas: El, nums: &[f64], raw: &str, font: &TextStyle, fg: Color) -> El {
    let latest = nums.last().map_or_else(|| raw.to_owned(), |&v| crate::data_grid::model::row_model::format_number(v, 1e-6, 1));
    row().w_full().gap(6.0).center_y().child(canvas).child(
        text(latest).font(*font).color(fg).truncate().grow(1.0).min_w(0.0),
    )
}

fn fill_sparkline_bars(mut shape: Shape, values: &[f32], color: Color, box_sz: [f32; 2], gap: f32, min_h: f32, rad: f32) -> Shape {
    let take = values.len().min(24);
    let slice = &values[values.len().saturating_sub(take)..];
    let (mut min_v, mut max_v) = (f32::INFINITY, f32::NEG_INFINITY);
    for &v in slice { if v.is_finite() { min_v = min_v.min(v); max_v = max_v.max(v); } }
    let span = if min_v.is_finite() && max_v.is_finite() { (max_v - min_v).max(0.0) } else { 0.0 };
    let (w, h) = (box_sz[0].max(1.0), box_sz[1].max(1.0));
    shape = shape.view_box(w, h);
    if take == 0 { return shape; }
    let slot_w = (w + gap) / take as f32;
    let bar_w = (slot_w - gap).max(1.0);
    let usable = (h - min_h - 1.0).max(0.0);
    for (i, &v) in slice.iter().enumerate() {
        let norm = if !v.is_finite() { 0.0 } else if span > 1e-6 { ((v - min_v) / span).clamp(0.0, 1.0) } else { 0.5 };
        let bar_h = (min_h + norm * usable).clamp(1.0, h);
        shape = shape.rounded_rect([i as f32 * slot_w, h - bar_h, bar_w, bar_h], rad.min(bar_w.min(bar_h) * 0.5), color);
    }
    shape
}

/// Renders up to 24 vertical sparkline bars in a single spatial-safe vector shape node.
pub fn build_sparkline_bars_shader(values: &[f32], color: Color, height: f32, gap_pt: f32, min_bar_h_pt: f32, radius_pt: f32) -> El {
    let take = values.len().min(24);
    let mut packed = [0.0_f32; 24];
    packed[..take].copy_from_slice(&values[values.len().saturating_sub(take)..]);
    let (gap, min_h, rad, h_pt) = (gap_pt.max(0.0), min_bar_h_pt.max(1.0), radius_pt.max(0.0), height.max(4.0));
    el().w_full().h(h_pt).inert().shape_with(move |box_sz, _| {
        fill_sparkline_bars(Shape::with_capacity(take), &packed[..take], color, box_sz, gap, min_h, rad)
    })
}

/// Renders up to 24 live-updating vertical sparkline bars without view rebuilds.
pub fn build_sparkline_bars_live(
    values: std::rc::Rc<std::cell::RefCell<[f32; 24]>>, rev: &rune::LiveRev, color: Color,
    height: f32, gap_pt: f32, min_bar_h_pt: f32, radius_pt: f32,
) -> El {
    let (gap, min_h, rad, h_pt) = (gap_pt.max(0.0), min_bar_h_pt.max(1.0), radius_pt.max(0.0), height.max(4.0));
    el().w_full().h(h_pt).inert().shape_with_live(rev, move |box_sz, _, shape| {
        fill_sparkline_bars(shape, &values.borrow()[..], color, box_sz, gap, min_h, rad)
    })
}

// Private sparkline polyline builder parameterized by cell geometry and optional visual overlays.
#[allow(clippy::too_many_arguments)]
fn build_spark_polyline(slice: &[f64], color: Color, cw: f32, ch: f32, baseline: Option<f64>, area: bool, extrema: bool, fg: Color) -> El {
    let (cw, ch, pad) = (cw.max(12.0), ch.max(6.0), 2.0_f32);
    let (iw, ih) = ((cw - 2.0 * pad).max(1.0), (ch - 2.0 * pad).max(1.0));
    let (min_v, _, min_i, max_i, span) = spark_bounds(slice, baseline);
    let stroke_color = color.alpha(1.0);
    let mut shape = Shape::with_capacity(6).view_box(cw, ch);
    let take = slice.len();
    if take == 1 {
        let y = pad + (1.0 - spark_norm(slice[0], min_v, span)) * ih;
        shape = shape.rounded_rect([cw * 0.5 - 2.0, y - 2.0, 4.0, 4.0], 2.0, stroke_color);
    } else if take >= 2 {
        let step = iw / (take - 1) as f32;
        let pts: Vec<[f32; 2]> = slice.iter().enumerate()
            .map(|(i, &v)| [pad + i as f32 * step, pad + (1.0 - spark_norm(v, min_v, span)) * ih]).collect();
        if area {
            let mut poly = pts.clone();
            let base_y = pad + (1.0 - spark_norm(baseline.unwrap_or(min_v), min_v, span)) * ih;
            poly.push([pad + (take - 1) as f32 * step, base_y]);
            poly.push([pad, base_y]);
            shape = shape.fill(poly, color.alpha(0.22)).stroke(pts.clone(), 1.25, stroke_color);
            if let Some(b) = baseline && b.is_finite() {
                let by = pad + (1.0 - spark_norm(b, min_v, span)) * ih;
                shape = shape.stroke(vec![[pad, by], [pad + iw, by]], 1.0, fg.alpha(0.35));
            }
            if extrema {
                for idx in [min_i, max_i] {
                    let [ex, ey] = pts[idx];
                    let dc = if idx == max_i { stroke_color } else { Color::srgb(0xFF4D4F) };
                    shape = shape.rounded_rect([ex - 1.8, ey - 1.8, 3.6, 3.6], 1.8, dc);
                }
            }
        } else {
            let last = pts[pts.len() - 1];
            shape = shape.stroke(pts, 1.5, stroke_color).rounded_rect([last[0] - 2.0, last[1] - 2.0, 4.0, 4.0], 2.0, stroke_color);
        }
    }
    el().w(cw).h(ch).shrink_by(0.0).inert().shape(shape)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_visual_cell<T: 'static>(
    cx: &UiCtx,
    col: &GridColumn<T>,
    value_text: &str,
    numeric: Option<f64>,
    font_tabular_sm: &TextStyle,
    align: Align,
    cell_w: f32,
    cell_pad_x: f32,
    row_h: f32,
    fg: Color,
    key_prefix: &str,
) -> Option<(Option<Color>, El)> {
    let theme = cx.theme();
    let visual = col.visual.as_ref()?;
    let inner_w = (cell_w - 2.0 * cell_pad_x).max(12.0);
    let make_val = |c: Color| text(value_text.to_owned()).font(*font_tabular_sm).color(c).align(align).truncate().grow(1.0).min_w(0.0);
    match visual {
        GridVisualCell::HeatColor { min, max, low, high } => {
            let n = numeric?;
            let t = if (max - min).abs() < 1e-6 { 0.0 } else { ((n - min) / (max - min)).clamp(0.0, 1.0) as f32 };
            let bg = low.mix(*high, t);
            let fg_c = if 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b > 0.55 { Color::srgb(0x1F1F1F) } else { Color::WHITE };
            Some((Some(bg), make_val(fg_c)))
        }
        GridVisualCell::DataBar { max, color } => {
            let frac = if *max > 0.0 { (numeric.unwrap_or(0.0) / max).clamp(0.0, 1.0) as f32 } else { 0.0 };
            let inset_y = (row_h * 0.18).clamp(3.0, 6.0);
            let bar = el().key(format!("{key_prefix}-dbar")).pin(Some(0.0), Some(inset_y), None, Some(inset_y))
                .w(if frac > 0.0 { (inner_w * frac).max(3.0) } else { 0.0 })
                .radius(theme.border_radius_xs.max(3.0))
                .fill(color.alpha(if theme.dark { 0.30 } else { 0.22 })).inert();
            Some((None, row().w_full().h_full().items_center().child(bar).child(make_val(fg))))
        }
        GridVisualCell::Progress { max, color } => {
            let frac = if *max > 0.0 { (numeric.unwrap_or(0.0) / max).clamp(0.0, 1.0) as f32 } else { 0.0 };
            let tw = inner_w * 0.55;
            let track = row().key(format!("{key_prefix}-prog-track")).w(tw).h(6.0).radius(3.0).fill(theme.color_fill_secondary).shrink_by(0.0)
                .child(el().key(format!("{key_prefix}-prog-fill")).w(tw * frac).h(6.0).radius(3.0).fill(*color));
            let val = text(value_text.to_owned()).font(*font_tabular_sm).color(fg).truncate().shrink_by(0.0);
            Some((None, row().w_full().gap(6.0).center_y().child(track).child(val)))
        }
        GridVisualCell::Sparkline { color } => {
            let (nums, take) = parse_spark_nums::<16>(value_text);
            let slice = &nums[..take];
            let (min_v, max_v, _, _, span) = spark_bounds(slice, None);
            let has_neg = min_v.is_finite() && min_v < 0.0;
            let bar_w = (inner_w * 0.5 / take.max(1) as f32).clamp(2.0, 6.0);
            let (gap, ch) = (1.5_f32, 14.0_f32);
            let total_w = if take == 0 { 12.0 } else { (take as f32 * (bar_w + gap) - gap).max(12.0) };
            let mut shape = Shape::with_capacity(take).view_box(total_w, ch);
            let usable = (ch - 3.0).max(0.0);
            let baseline = if has_neg { (max_v - 0.0) / span.max(1e-6) } else { 1.0 }.clamp(0.0, 1.0) as f32;
            let zero_y = if has_neg { 1.0 + baseline * (ch - 2.0) } else { ch };
            for (i, &v) in slice.iter().enumerate() {
                if !v.is_finite() { continue; }
                let x = i as f32 * (bar_w + gap);
                if has_neg {
                    let y = 1.0 + (1.0 - spark_norm(v, min_v, span)) * (ch - 2.0);
                    let (top, bh) = if v >= 0.0 { (y, (zero_y - y).max(1.5)) } else { (zero_y, (y - zero_y).max(1.5)) };
                    let bc = if v >= 0.0 { *color } else { Color::srgb(0xFF4D4F) };
                    shape = shape.rounded_rect([x, top, bar_w, bh], 1.0_f32.min(bar_w.min(bh) * 0.5), bc);
                } else {
                    let norm = if max_v > 0.0 { (v / max_v).clamp(0.1, 1.0) as f32 } else { 0.0 };
                    if norm <= 0.0 { continue; }
                    let bh = (2.0 + norm * usable).clamp(2.0, ch);
                    shape = shape.rounded_rect([x, ch - bh, bar_w, bh], 1.0_f32.min(bar_w.min(bh) * 0.5), *color);
                }
            }
            let bars = el().key(format!("{key_prefix}-sparkline")).w(total_w).h(ch).shrink_by(0.0).inert().shape(shape);
            Some((None, spark_row(bars, slice, value_text, font_tabular_sm, fg)))
        }
        GridVisualCell::SparklineLine { color } => {
            let (nums, take) = parse_spark_nums::<20>(value_text);
            let cw = (inner_w * 0.55).clamp(28.0, 88.0);
            let canvas = build_spark_polyline(&nums[..take], *color, cw, 14.0, None, false, false, fg)
                .key(format!("{key_prefix}-sparkline-line"));
            Some((None, spark_row(canvas, &nums[..take], value_text, font_tabular_sm, fg)))
        }
        GridVisualCell::SparklineArea { color, baseline, highlight_extrema } => {
            let (nums, take) = parse_spark_nums::<20>(value_text);
            let cw = (inner_w * 0.55).clamp(28.0, 88.0);
            let canvas = build_spark_polyline(&nums[..take], *color, cw, 16.0, *baseline, true, *highlight_extrema, fg)
                .key(format!("{key_prefix}-sparkline-area"));
            Some((None, spark_row(canvas, &nums[..take], value_text, font_tabular_sm, fg)))
        }
    }
}

#[inline]
fn parse_spark_nums<const N: usize>(value_text: &str) -> ([f64; N], usize) {
    let (mut out, mut len) = ([0.0_f64; N], 0usize);
    for part in value_text.split([',', ' ', ';']) {
        if len >= N { break; }
        let s = part.trim();
        if !s.is_empty() && let Ok(v) = s.parse::<f64>() && v.is_finite() {
            out[len] = v;
            len += 1;
        }
    }
    (out, len)
}
