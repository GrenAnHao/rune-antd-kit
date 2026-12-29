//! Shared chart visual & interaction primitives: opaque multi-series tooltip card,
//! interactive legend with click-toggle AND hover series focus/dimming, chip toggle buttons,
//! and vector `Shape` geometry helpers (crosshairs, dashed lines, discs, cubic splines).

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
#[cfg(test)]
use antd_tokens::types::hex;
#[cfg(test)]
use rune::{Shadow, col};
use rune::{
    Color, Cursor, El, FillRule, LineCap, LineJoin, Path, Shape, StrokeStyle, TextStyle, Tx,
    TxHandler, el, row, text,
};

use super::theme::{chart_recessed, ensure_chart_aa_contrast};
#[cfg(test)]
use super::theme::chart_tooltip_surface;

/// One key-value metric row rendered inside an opaque chart tooltip card.
#[derive(Clone, Debug)]
pub struct ChartTooltipRow {
    pub label: String,
    pub value: String,
    pub color: Option<Color>,
}

impl ChartTooltipRow {
    pub fn new(label: impl Into<String>, value: impl Into<String>, color: Option<Color>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            color,
        }
    }
}

/// Builds an opaque elevated AntV G2 floating tooltip card with WCAG AA contrast.
#[cfg(test)]
pub(crate) fn build_tooltip_card(
    key: String,
    title: impl Into<String>,
    rows: Vec<ChartTooltipRow>,
    theme: &AntTheme,
) -> El {
    let tip_bg = chart_tooltip_surface(theme);
    let border_c = if theme.dark {
        hex(0x303030)
    } else {
        hex(0xF0F0F0)
    };
    let lbl_fg = ensure_chart_aa_contrast(theme.color_text_secondary, tip_bg, theme.dark);
    let mut tip = col()
        .key(key)
        .px(12.0)
        .py(9.0)
        .gap(5.0)
        .radius(6.0)
        .fill(tip_bg)
        .border(1.0, border_c)
        .box_shadow(Shadow {
            x: 0.0,
            y: 4.0,
            blur: 12.0,
            spread: 0.0,
            color: Color::BLACK.alpha(if theme.dark { 0.42 } else { 0.12 }),
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 4.0,
            spread: 0.0,
            color: Color::BLACK.alpha(if theme.dark { 0.24 } else { 0.06 }),
            ..Shadow::default()
        })
        .inert()
        .child(
            text(title.into())
                .font(TextStyle::new(12.0, 600.0).lh(16.0))
                .color(theme.color_text),
        );
    for item in rows {
        let mut left = row().gap(6.0).center_y().shrink_by(0.0);
        if let Some(c) = item.color {
            left = left.child(el().size(6.0, 6.0).radius(3.0).shrink_by(0.0).fill(c));
        }
        left = left.child(
            text(item.label)
                .font(TextStyle::new(11.5, 400.0).lh(15.0))
                .color(lbl_fg),
        );
        let mut val_font = theme.font_tabular(11.5).lh(15.0);
        val_font.weight = 600.0;
        let r = row()
            .w_full()
            .justify_between()
            .gap(16.0)
            .center_y()
            .child(left)
            .child(
                text(item.value)
                    .font(val_font)
                    .color(theme.color_text)
                    .shrink_by(0.0),
            );
        tip = tip.child(r);
    }
    tip
}

/// Swatch shape rendered beside a legend label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LegendMarkerKind {
    #[default]
    Square,
    Circle,
    Line,
    Dash,
}

/// Descriptor for one interactive legend pill.
#[derive(Clone, Debug)]
pub(crate) struct ChartLegendEntry {
    pub id: String,
    pub label: String,
    pub color: Color,
    pub visible: bool,
    pub focused: bool,
    pub dimmed: bool,
    pub suffix: Option<String>,
    pub marker: LegendMarkerKind,
}

pub(crate) type LegendToggleFn = Rc<dyn Fn(rune::StateAccess<'_>, String, bool, &mut Tx)>;

/// Builds a wrapping row of interactive legend pills supporting click-to-toggle AND
/// hover-to-focus/dim callbacks.
pub(crate) fn build_interactive_legend(
    chart_key: &str,
    entries: Vec<ChartLegendEntry>,
    theme: &AntTheme,
    on_toggle: LegendToggleFn,
    on_hover: Rc<dyn Fn(Option<String>)>,
) -> El {
    let rec = chart_recessed(theme);
    let mut legend = row().w_full().flex_wrap().gap(6.0).center_y();
    for entry in entries {
        let id_t = entry.id.clone();
        let id_h = entry.id.clone();
        let next_vis = !entry.visible;
        let on_t = on_toggle.clone();
        let on_h = on_hover.clone();
        let fg = ensure_chart_aa_contrast(theme.color_text, rec, theme.dark);
        let swatch = match entry.marker {
            LegendMarkerKind::Square => el()
                .size(9.0, 9.0)
                .radius(2.0)
                .shrink_by(0.0)
                .fill(if entry.visible {
                    entry.color
                } else {
                    theme.color_text_quaternary
                }),
            LegendMarkerKind::Circle => el()
                .size(8.0, 8.0)
                .radius(4.0)
                .shrink_by(0.0)
                .fill(if entry.visible {
                    entry.color
                } else {
                    theme.color_text_quaternary
                }),
            LegendMarkerKind::Line => el()
                .w(12.0)
                .h(3.0)
                .radius(1.5)
                .shrink_by(0.0)
                .fill(if entry.visible {
                    entry.color
                } else {
                    theme.color_text_quaternary
                }),
            LegendMarkerKind::Dash => row()
                .gap(2.0)
                .center_y()
                .shrink_by(0.0)
                .child(el().w(5.0).h(2.5).radius(1.0).fill(if entry.visible {
                    entry.color
                } else {
                    theme.color_text_quaternary
                }))
                .child(el().w(5.0).h(2.5).radius(1.0).fill(if entry.visible {
                    entry.color
                } else {
                    theme.color_text_quaternary
                })),
        };
        let pill_op = if !entry.visible {
            0.48
        } else if entry.dimmed {
            0.58
        } else {
            1.0
        };
        let border_c = if entry.focused {
            entry.color
        } else if entry.visible {
            entry.color.alpha(0.55)
        } else {
            theme.color_border_secondary
        };
        let a11y = match &entry.suffix {
            Some(suf) => format!("{} {suf}", entry.label),
            None => entry.label.clone(),
        };
        let mut pill = row()
            .key(format!("{chart_key}/legend-{}", entry.id))
            .role("button")
            .label(a11y)
            .checked(entry.visible)
            .px(8.0)
            .h(24.0)
            .gap(6.0)
            .radius(theme.border_radius_sm)
            .fill(rec)
            .border(1.0, border_c)
            .opacity(pill_op)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center_y()
            .on_hover_change_any(move |inside, _tx| {
                if inside {
                    on_h(Some(id_h.clone()));
                } else {
                    on_h(None);
                }
            })
            .on_press(TxHandler::from_erased(move |sa, tx| {
                on_t(sa, id_t.clone(), next_vis, tx);
            }))
            .child(swatch)
            .child(
                text(entry.label)
                    .font(TextStyle::new(11.5, 500.0).lh(15.0))
                    .color(fg),
            );
        if let Some(suf) = entry.suffix {
            let suf_fg = ensure_chart_aa_contrast(theme.color_text_secondary, rec, theme.dark);
            pill = pill.child(
                text(suf)
                    .font(theme.font_tabular(10.5).lh(14.0))
                    .color(suf_fg),
            );
        }
        legend = legend.child(pill);
    }
    legend
}

/// Builds a compact accessible chip button for mode/sort/shape/scope toggles.
pub(crate) fn build_chip_button(
    key: String,
    label: &str,
    active: bool,
    theme: &AntTheme,
    handler: TxHandler,
) -> El {
    let rec = chart_recessed(theme);
    let fill = if active { theme.primary.bg } else { rec };
    let hover_bg = if active {
        theme.primary.bg_hover
    } else {
        theme.color_fill_secondary
    };
    let fg = if active {
        ensure_chart_aa_contrast(theme.primary.text, fill, theme.dark)
    } else {
        ensure_chart_aa_contrast(theme.color_text_secondary, fill, theme.dark)
    };
    row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .w_fit()
        .shrink_by(0.0)
        .px(8.0)
        .h(22.0)
        .radius(theme.border_radius_sm)
        .fill(fill)
        .hover_fill(hover_bg)
        .border(
            1.0,
            if active {
                theme.primary.border
            } else {
                theme.color_border_secondary
            },
        )
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .focus_ring(2.0, 0.5, theme.primary.border)
        .press_on_return()
        .center()
        .on_press(handler)
        .child(
            text(label.to_owned())
                .shrink_by(0.0)
                .font(TextStyle::new(11.0, 500.0).lh(14.0))
                .color(fg),
        )
}

/// Convenience helper returning `store.update` closure for hovered series tracking.
pub(crate) fn update_hover_series<S: Clone + Default + 'static>(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    next: Option<String>,
    read_cur: impl FnOnce(&S) -> &Option<String>,
    write: impl FnOnce(&mut S, Option<String>),
) {
    let cur = store.get::<S>(scope, key).unwrap_or_default();
    if read_cur(&cur) != &next {
        store.update(scope, key, S::default, |u| write(u, next));
    }
}

/// Draws a dashed line segment using `StrokeStyle`.
pub(crate) fn paint_dashed_segment(
    shape: Shape,
    p0: [f32; 2],
    p1: [f32; 2],
    width: f32,
    dash: [f32; 2],
    color: Color,
) -> Shape {
    let style = StrokeStyle::new()
        .with_cap(LineCap::Butt)
        .with_join(LineJoin::Miter)
        .with_dash_array(dash);
    shape.stroke_styled(vec![p0, p1], false, width, style, color)
}

/// Draws vertical and optional horizontal crosshair guide lines.
pub(crate) fn paint_crosshair(
    mut shape: Shape,
    x: Option<f32>,
    y: Option<f32>,
    bounds: [f32; 4],
    color: Color,
) -> Shape {
    let [bx, by, bw, bh] = bounds;
    if let Some(cx) = x {
        shape = paint_dashed_segment(shape, [cx, by], [cx, by + bh], 1.0, [4.0, 3.0], color);
    }
    if let Some(cy) = y {
        shape = paint_dashed_segment(shape, [bx, cy], [bx + bw, cy], 1.0, [4.0, 3.0], color);
    }
    shape
}

/// Draws a smooth anti-aliased filled polygon disc.
pub(crate) fn paint_disc(shape: Shape, cx: f32, cy: f32, r: f32, color: Color) -> Shape {
    let segs = if r >= 12.0 { 28usize } else { 16usize };
    let mut poly = Vec::with_capacity(segs);
    for k in 0..segs {
        let a = TAU * (k as f32 / segs as f32);
        poly.push([cx + a.cos() * r, cy + a.sin() * r]);
    }
    shape.fill(poly, color)
}

/// Draws a circular ring stroke as a closed polyline.
pub(crate) fn paint_ring_stroke(
    shape: Shape,
    cx: f32,
    cy: f32,
    r: f32,
    width: f32,
    color: Color,
) -> Shape {
    let segs = if r >= 60.0 {
        96usize
    } else if r >= 24.0 {
        48usize
    } else {
        28usize
    };
    let mut poly = Vec::with_capacity(segs);
    for k in 0..segs {
        let a = TAU * (k as f32 / segs as f32);
        poly.push([cx + a.cos() * r, cy + a.sin() * r]);
    }
    shape.stroke_with(poly, true, width, LineCap::Round, color)
}

/// Draws a seamless filled annular sector (or full 360° compound ring with transparent hole)
/// as a single `Op::Fill` / `Op::FillCompound` primitive with zero interior radial seams.
pub(crate) fn paint_annular_sector(
    shape: Shape,
    center: [f32; 2],
    r0: f32,
    r1: f32,
    a0: f32,
    a1: f32,
    color: Color,
) -> Shape {
    if !center[0].is_finite()
        || !center[1].is_finite()
        || !r0.is_finite()
        || !r1.is_finite()
        || !a0.is_finite()
        || !a1.is_finite()
        || r1 <= r0
        || r1 <= 0.0
    {
        return shape;
    }
    let sweep = (a1 - a0).abs();
    if sweep <= 1e-5 {
        return shape;
    }
    let [cx, cy] = center;
    if sweep >= TAU - 1e-3 {
        let segs = 120usize;
        let mut outer = Vec::with_capacity(segs);
        for i in 0..segs {
            let a = -FRAC_PI_2 + TAU * (i as f32 / segs as f32);
            outer.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
        if r0 <= 0.5 {
            return shape.fill(outer, color);
        }
        let mut inner = Vec::with_capacity(segs);
        for i in (0..segs).rev() {
            let a = -FRAC_PI_2 + TAU * (i as f32 / segs as f32);
            inner.push([cx + a.cos() * r0, cy + a.sin() * r0]);
        }
        let path = Path::new().polygon(outer).polygon(inner);
        return shape.fill_path_with(&path, FillRule::EvenOdd, color);
    }
    let steps = ((sweep / 0.04).ceil() as usize).clamp(6, 120);
    if r0 <= 0.5 {
        let mut pts = Vec::with_capacity(steps + 2);
        pts.push([cx, cy]);
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
        shape.fill(pts, color)
    } else {
        let mut pts = Vec::with_capacity((steps + 1) * 2);
        for i in 0..=steps {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r1, cy + a.sin() * r1]);
        }
        for i in (0..=steps).rev() {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            pts.push([cx + a.cos() * r0, cy + a.sin() * r0]);
        }
        shape.fill(pts, color)
    }
}

/// Samples a cubic Bezier curve `p0..p3` into `steps + 1` points.
pub(crate) fn sample_cubic_points(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    steps: usize,
) -> Vec<[f32; 2]> {
    let n = steps.max(4);
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let c0 = mt * mt * mt;
        let c1 = 3.0 * mt * mt * t;
        let c2 = 3.0 * mt * t * t;
        let c3 = t * t * t;
        out.push([
            c0 * p0[0] + c1 * p1[0] + c2 * p2[0] + c3 * p3[0],
            c0 * p0[1] + c1 * p1[1] + c2 * p2[1] + c3 * p3[1],
        ]);
    }
    out
}

/// Evaluates Fritsch-Carlson monotone cubic Hermite spline points between control points.
pub(crate) fn smooth_monotone_points(pts: &[[f32; 2]], segs_per_span: usize) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n <= 2 {
        return pts.to_vec();
    }
    let mut dx = Vec::with_capacity(n - 1);
    let mut m = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        let dxi = (pts[i + 1][0] - pts[i][0]).max(1e-4);
        let dyi = pts[i + 1][1] - pts[i][1];
        dx.push(dxi);
        m.push(dyi / dxi);
    }
    let mut tangents = vec![0.0_f32; n];
    tangents[0] = m[0];
    tangents[n - 1] = m[n - 2];
    for i in 1..(n - 1) {
        if m[i - 1] * m[i] <= 0.0 {
            tangents[i] = 0.0;
        } else {
            tangents[i] = 0.5 * (m[i - 1] + m[i]);
        }
    }
    for i in 0..(n - 1) {
        if m[i].abs() < 1e-6 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let a = tangents[i] / m[i];
            let b = tangents[i + 1] / m[i];
            let h = a * a + b * b;
            if h > 9.0 {
                let s = 3.0 / h.sqrt();
                tangents[i] = s * a * m[i];
                tangents[i + 1] = s * b * m[i];
            }
        }
    }
    let segs = segs_per_span.max(2);
    let mut out = Vec::with_capacity((n - 1) * segs + 1);
    for i in 0..(n - 1) {
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let h = dx[i];
        let m0 = tangents[i] * h;
        let m1 = tangents[i + 1] * h;
        for s in 0..segs {
            let t = s as f32 / segs as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            out.push([p0[0] + h * t, h00 * p0[1] + h10 * m0 + h01 * p1[1] + h11 * m1]);
        }
    }
    out.push(pts[n - 1]);
    out
}

/// Builds a closed polygon rectangle with per-corner radii `[top_left, top_right, bottom_right, bottom_left]`.
/// Keeps baselines crisp and flat while smoothly rounding outer bar tips.
pub(crate) fn rounded_corners_poly(rect: [f32; 4], radii: [f32; 4]) -> Vec<[f32; 2]> {
    let [x, y, w, h] = rect;
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let max_r = (w * 0.5).min(h * 0.5).max(0.0);
    let tl = radii[0].clamp(0.0, max_r);
    let tr = radii[1].clamp(0.0, max_r);
    let br = radii[2].clamp(0.0, max_r);
    let bl = radii[3].clamp(0.0, max_r);
    let mut pts = Vec::with_capacity(24);
    let segs = 4usize;

    let push_arc = |pts: &mut Vec<[f32; 2]>, cx: f32, cy: f32, r: f32, start_ang: f32| {
        if r <= 0.1 {
            pts.push([cx, cy]);
        } else {
            for k in 0..=segs {
                let a = start_ang + FRAC_PI_2 * (k as f32 / segs as f32);
                pts.push([cx + a.cos() * r, cy + a.sin() * r]);
            }
        }
    };

    // Clockwise from top-left arc
    push_arc(&mut pts, x + tl, y + tl, tl, std::f32::consts::PI);
    push_arc(&mut pts, x + w - tr, y + tr, tr, -FRAC_PI_2);
    push_arc(&mut pts, x + w - br, y + h - br, br, 0.0);
    push_arc(&mut pts, x + bl, y + h - bl, bl, FRAC_PI_2);
    pts
}

/// Computes tooltip X coordinate placed inside `[4, plot_w - tip_w - 4]` with `14px` cursor
/// clearance, flipping smoothly left/right so tooltips never obscure hovered edge bars.
#[cfg(test)]
pub(crate) fn place_tooltip_x(anchor_x: f32, plot_w: f32, tip_w: f32) -> f32 {
    let clearance = 14.0_f32;
    let max_x = (plot_w - tip_w - 4.0).max(4.0);
    if anchor_x + clearance + tip_w <= plot_w - 4.0 {
        (anchor_x + clearance).max(4.0)
    } else if anchor_x - clearance - tip_w >= 4.0 {
        (anchor_x - clearance - tip_w).clamp(4.0, max_x)
    } else if anchor_x <= plot_w * 0.5 {
        max_x
    } else {
        4.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_tooltip_x_keeps_clearance_and_flips_cleanly() {
        // Left-most Q1 bar at x=60 in 540px plot: placed to right with 14px clearance
        let left_tip = place_tooltip_x(60.0, 540.0, 160.0);
        assert!((left_tip - 74.0).abs() < 1e-4);
        assert!(left_tip >= 60.0 + 14.0);

        // Right-most bar at x=480 in 540px plot: flips cleanly to left with 14px clearance
        let right_tip = place_tooltip_x(480.0, 540.0, 160.0);
        assert!(right_tip + 160.0 <= 480.0 - 14.0 + 1e-4);
        assert!(right_tip >= 4.0);

        // Narrow plot stays safely clamped inside bounds
        let narrow = place_tooltip_x(40.0, 120.0, 160.0);
        assert!((narrow - 4.0).abs() < 1e-4);
    }

    #[test]
    fn tooltip_card_builds_light_and_dark() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let _ = build_tooltip_card(
                "tip".into(),
                "Q1",
                vec![
                    ChartTooltipRow::new("Revenue", "128k", Some(hex(0x5B8FF9))),
                    ChartTooltipRow::new("Margin", "32.4%", Some(hex(0x5AD8A6))),
                ],
                &theme,
            );
        }
        let poly = rounded_corners_poly([10.0, 20.0, 30.0, 40.0], [3.0, 3.0, 0.0, 0.0]);
        assert!(poly.len() >= 10);
        // Bottom corners remain crisp flat baseline coordinates
        assert!(poly.contains(&[40.0, 60.0]));
        assert!(poly.contains(&[10.0, 60.0]));
    }
}
