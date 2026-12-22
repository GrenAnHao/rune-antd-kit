//! Built-in zero-clock conditional visual cell renderers (`DataBar`, `HeatColor`, `Progress`,
//! `Sparkline`, `SparklineLine`), all built from spatial-safe static Rune vector shapes for
//! 0-FPS idle and pure-scroll fast paths.

use rune::{Align, Color, El, Shape, TextStyle, el, row, text};

use antd_primitives::context::UiCtx;

use super::GridColumn;
use super::GridVisualCell;

/// Renders up to 24 vertical sparkline bars in a single spatial-safe vector shape node.
pub fn build_sparkline_bars_shader(
    values: &[f32],
    color: Color,
    height: f32,
    gap_pt: f32,
    min_bar_h_pt: f32,
    radius_pt: f32,
) -> El {
    let take = values.len().min(24);
    let slice = &values[values.len().saturating_sub(take)..];
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in slice {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let span = if min_v.is_finite() && max_v.is_finite() {
        (max_v - min_v).max(0.0)
    } else {
        0.0
    };
    let mut packed = [0.0_f32; 24];
    for (i, &v) in slice.iter().enumerate() {
        packed[i] = if v.is_finite() {
            if span > 1e-5 {
                ((v - min_v) / span).clamp(0.0, 1.0)
            } else {
                0.5
            }
        } else {
            0.0
        };
    }
    let gap = gap_pt.max(0.0);
    let min_h = min_bar_h_pt.max(1.0);
    let rad = radius_pt.max(0.0);
    let h_pt = height.max(4.0);
    el().w_full()
        .h(h_pt)
        .inert()
        .shape_with(move |box_sz, _scale| {
            let w = box_sz[0].max(1.0);
            let h = box_sz[1].max(1.0);
            let mut shape = Shape::with_capacity(take).view_box(w, h);
            if take == 0 {
                return shape;
            }
            let slot_w = (w + gap) / take as f32;
            let bar_w = (slot_w - gap).max(1.0);
            let usable = (h - min_h - 1.0).max(0.0);
            for (i, &norm) in packed[..take].iter().enumerate() {
                let bar_h = (min_h + norm * usable).clamp(1.0, h);
                let x = i as f32 * slot_w;
                let y = h - bar_h;
                let r = rad.min(bar_w.min(bar_h) * 0.5);
                shape = shape.rounded_rect([x, y, bar_w, bar_h], r, color);
            }
            shape
        })
}

fn build_sparkline_line_shape(values: &[f64], color: Color, width: f32, height: f32) -> El {
    let take = values.len().min(20);
    let slice = &values[values.len().saturating_sub(take)..];
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &v in slice {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    let span = if min_v.is_finite() && max_v.is_finite() {
        (max_v - min_v).max(1e-6)
    } else {
        1.0
    };
    let cw = width.max(12.0);
    let ch = height.max(6.0);
    let pad = 2.0_f32;
    let dot_r = 2.0_f32;
    let inner_w = (cw - 2.0 * pad).max(1.0);
    let inner_h = (ch - 2.0 * pad).max(1.0);
    // Keep stroke opaque so Rune emits `KIND_SEGMENT` without setting `unshiftable = true`.
    let stroke_color = color.alpha(1.0);
    let norm_at = |v: f64| -> f32 {
        if v.is_finite() {
            if max_v - min_v <= 1e-6 {
                0.5
            } else {
                ((v - min_v) / span).clamp(0.0, 1.0) as f32
            }
        } else {
            0.0
        }
    };
    let mut shape = Shape::with_capacity(2).view_box(cw, ch);
    if take == 1 {
        let y = pad + (1.0 - norm_at(slice[0])) * inner_h;
        let x = cw * 0.5;
        shape = shape.rounded_rect([x - dot_r, y - dot_r, dot_r * 2.0, dot_r * 2.0], dot_r, stroke_color);
    } else if take >= 2 {
        let span_x = inner_w / (take - 1) as f32;
        let mut pts = Vec::with_capacity(take);
        for (i, &v) in slice.iter().enumerate() {
            pts.push([pad + i as f32 * span_x, pad + (1.0 - norm_at(v)) * inner_h]);
        }
        let last = pts[pts.len() - 1];
        shape = shape
            .stroke(pts, 1.5, stroke_color)
            .rounded_rect([last[0] - dot_r, last[1] - dot_r, dot_r * 2.0, dot_r * 2.0], dot_r, stroke_color);
    }
    el().w(cw)
        .h(ch)
        .shrink_by(0.0)
        .inert()
        .shape(shape)
}

/// Returns an optional background override and optional custom content `El` for a visual cell.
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
    match visual {
        GridVisualCell::HeatColor { min, max, low, high } => {
            let n = numeric?;
            let t = if (max - min).abs() < 1e-6 { 0.0 } else { ((n - min) / (max - min)).clamp(0.0, 1.0) as f32 };
            let bg = blend(*low, *high, t);
            let fg_c = if luma(bg) > 0.55 { Color::srgb(0x1F1F1F) } else { Color::WHITE };
            let val = text(value_text.to_owned())
                .font(font_tabular_sm.clone())
                .color(fg_c)
                .align(align)
                .truncate()
                .grow(1.0)
                .min_w(0.0);
            Some((Some(bg), val))
        }
        GridVisualCell::DataBar { max, color } => {
            let n = numeric.unwrap_or(0.0);
            let frac = if *max > 0.0 { (n / max).clamp(0.0, 1.0) as f32 } else { 0.0 };
            let inset_y = (row_h * 0.18).clamp(3.0, 6.0);
            let bar_w = if frac > 0.0 { (inner_w * frac).max(3.0) } else { 0.0 };
            let bar_alpha = if theme.dark { 0.30 } else { 0.22 };
            let bar = el()
                .key(format!("{key_prefix}-dbar"))
                .pin(Some(0.0), Some(inset_y), None, Some(inset_y))
                .w(bar_w)
                .radius(theme.border_radius_xs.max(3.0))
                .fill(color.alpha(bar_alpha))
                .inert();
            let val = text(value_text.to_owned())
                .font(font_tabular_sm.clone())
                .color(fg)
                .align(align)
                .truncate()
                .grow(1.0)
                .min_w(0.0);
            let stack = row()
                .w_full()
                .h_full()
                .items_center()
                .child(bar)
                .child(val);
            Some((None, stack))
        }
        GridVisualCell::Progress { max, color } => {
            let n = numeric.unwrap_or(0.0);
            let frac = if *max > 0.0 { (n / max).clamp(0.0, 1.0) as f32 } else { 0.0 };
            let track = row()
                .key(format!("{key_prefix}-prog-track"))
                .w(inner_w * 0.55)
                .h(6.0)
                .radius(3.0)
                .fill(theme.color_fill_secondary)
                .shrink_by(0.0)
                .child(
                    el()
                        .key(format!("{key_prefix}-prog-fill"))
                        .w((inner_w * 0.55) * frac)
                        .h(6.0)
                        .radius(3.0)
                        .fill(*color),
                );
            let val = text(value_text.to_owned())
                .font(font_tabular_sm.clone())
                .color(fg)
                .truncate()
                .shrink_by(0.0);
            Some((None, row().w_full().gap(6.0).center_y().child(track).child(val)))
        }
        GridVisualCell::Sparkline { color } => {
            let (nums, take) = parse_spark_nums::<16>(value_text);
            let max = nums[..take].iter().copied().fold(0.0_f64, f64::max);
            let bar_w = (inner_w * 0.5 / take.max(1) as f32).clamp(2.0, 6.0);
            let gap = 1.5_f32;
            let ch = 14.0_f32;
            let total_w = if take == 0 {
                12.0
            } else {
                (take as f32 * (bar_w + gap) - gap).max(12.0)
            };
            let mut shape = Shape::with_capacity(take).view_box(total_w, ch);
            let usable = (ch - 3.0).max(0.0);
            for (i, &v) in nums[..take].iter().enumerate() {
                if max <= 0.0 {
                    continue;
                }
                let norm = (v / max).clamp(0.1, 1.0) as f32;
                let bar_h = (2.0 + norm * usable).clamp(2.0, ch);
                let x = i as f32 * (bar_w + gap);
                let y = ch - bar_h;
                let r = 1.0_f32.min(bar_w.min(bar_h) * 0.5);
                shape = shape.rounded_rect([x, y, bar_w, bar_h], r, *color);
            }
            let bars = el()
                .key(format!("{key_prefix}-sparkline"))
                .w(total_w)
                .h(ch)
                .shrink_by(0.0)
                .inert()
                .shape(shape);
            let latest = if take > 0 {
                super::row_model::format_number(nums[take - 1], 1e-6, 1)
            } else {
                value_text.to_owned()
            };
            let val = text(latest)
                .font(font_tabular_sm.clone())
                .color(fg)
                .truncate()
                .grow(1.0)
                .min_w(0.0);
            Some((None, row().w_full().gap(6.0).center_y().child(bars).child(val)))
        }
        GridVisualCell::SparklineLine { color } => {
            let (nums, take) = parse_spark_nums::<20>(value_text);
            let cw = (inner_w * 0.55).clamp(28.0, 88.0);
            let ch = 14.0_f32;
            let canvas = build_sparkline_line_shape(&nums[..take], *color, cw, ch)
                .key(format!("{key_prefix}-sparkline-line"));
            let latest = if take > 0 {
                super::row_model::format_number(nums[take - 1], 1e-6, 1)
            } else {
                value_text.to_owned()
            };
            let val = text(latest)
                .font(font_tabular_sm.clone())
                .color(fg)
                .truncate()
                .grow(1.0)
                .min_w(0.0);
            Some((None, row().w_full().gap(6.0).center_y().child(canvas).child(val)))
        }
    }
}

#[inline]
fn parse_spark_nums<const N: usize>(value_text: &str) -> ([f64; N], usize) {
    let mut out = [0.0_f64; N];
    let mut len = 0usize;
    for part in value_text.split([',', ' ', ';']) {
        if len >= N {
            break;
        }
        let s = part.trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(v) = s.parse::<f64>()
            && v.is_finite()
        {
            out[len] = v;
            len += 1;
        }
    }
    (out, len)
}

fn blend(a: Color, b: Color, t: f32) -> Color {
    a.mix(b, t)
}

fn luma(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}
