//! Ultra-lightweight inline KPI micro-charts: [`Sparkline`] plus Ant Design Charts aliases
//! [`TinyLine`], [`TinyArea`], [`TinyColumn`], and GPU-antialiased [`RingProgress`].

use std::f32::consts::{FRAC_PI_2, TAU};

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, Shape, TextStyle, col, el, text};

use super::common::smooth_monotone_points;
use super::plot_kit::{ChartAnimate, chart_enter_progress};
use super::theme::{chart_surface, ensure_chart_aa_contrast};

/// Rendering geometry for [`Sparkline`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SparklineKind {
    #[default]
    Line,
    Area,
    Bar,
}

/// Semantic sub-parts exposed by [`Sparkline`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SparklinePart {
    Root,
    Canvas,
}

/// Inline/KPI-card lightweight trend micro-chart with strictly `0-FPS` idle cost.
pub struct Sparkline {
    key: String,
    values: Vec<f64>,
    kind: SparklineKind,
    width: f32,
    height: f32,
    color: Option<Color>,
    stroke_width: f32,
    area_opacity: f32,
    smooth: bool,
    show_end_dot: bool,
    show_extrema: bool,
    show_baseline: bool,
    bar_radius: f32,
    animate: Option<ChartAnimate>,
    replay_token: u64,
    parts: PartModifiers<SparklinePart>,
}

impl Sparkline {
    pub fn new(key: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            key: key.into(),
            values,
            kind: SparklineKind::Line,
            width: 120.0,
            height: 32.0,
            color: None,
            stroke_width: 1.75,
            area_opacity: 0.22,
            smooth: true,
            show_end_dot: true,
            show_extrema: false,
            show_baseline: false,
            bar_radius: 2.0,
            animate: None,
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn kind(mut self, kind: SparklineKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(24.0);
        self.height = height.max(12.0);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.max(0.75);
        self
    }

    pub fn area_opacity(mut self, opacity: f32) -> Self {
        self.area_opacity = opacity.clamp(0.0, 0.7);
        self
    }

    pub fn smooth(mut self, smooth: bool) -> Self {
        self.smooth = smooth;
        self
    }

    pub fn show_end_dot(mut self, show: bool) -> Self {
        self.show_end_dot = show;
        self
    }

    pub fn show_extrema(mut self, show: bool) -> Self {
        self.show_extrema = show;
        self
    }

    pub fn show_baseline(mut self, show: bool) -> Self {
        self.show_baseline = show;
        self
    }

    pub fn animate(mut self, animate: ChartAnimate) -> Self {
        self.animate = Some(animate);
        self
    }

    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SparklinePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let w = self.width;
        let h = self.height;
        let color = self.color.unwrap_or(theme.primary.base);
        let pad_x = 4.0_f32;
        let pad_y = 4.0_f32;
        let plot_w = (w - pad_x * 2.0).max(8.0);
        let plot_h = (h - pad_y * 2.0).max(6.0);

        let finite: Vec<f64> = self
            .values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .collect();
        let mut root = el()
            .key(self.key.clone())
            .role("img")
            .label(format!("Sparkline {}", self.key))
            .size(w, h)
            .shrink_by(0.0);

        if finite.is_empty() {
            return self.parts.apply_root(root, theme);
        }

        let min_v = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (lo, hi) = if self.kind == SparklineKind::Bar {
            (min_v.min(0.0), max_v.max(min_v.min(0.0) + 1e-6))
        } else if (max_v - min_v).abs() < 1e-6 {
            (min_v - 1.0, max_v + 1.0)
        } else {
            (min_v, max_v)
        };
        let span = (hi - lo).max(1e-6);

        let mut shape = Shape::with_capacity(8).view_box(w, h);
        if self.show_baseline {
            let base_y = if lo <= 0.0 && hi >= 0.0 {
                pad_y + plot_h * (1.0 - ((0.0 - lo) / span) as f32)
            } else {
                pad_y + plot_h
            };
            let mut x = pad_x;
            while x < w - pad_x {
                let x2 = (x + 4.0).min(w - pad_x);
                shape = shape.segment(
                    [x, base_y],
                    [x2, base_y],
                    1.0,
                    LineCap::Butt,
                    theme.color_border,
                );
                x += 7.0;
            }
        }

        let mut dot_markers: Vec<(f32, f32, f32, Color)> = Vec::new();
        let n = finite.len();

        match self.kind {
            SparklineKind::Bar => {
                let slot = plot_w / n as f32;
                let gap = (slot * 0.25).clamp(1.0, 3.0);
                let bw = (slot - gap).max(1.5);
                let zero_y = pad_y + plot_h * (1.0 - ((0.0 - lo) / span) as f32);
                let mut min_i = 0usize;
                let mut max_i = 0usize;
                for (i, &v) in finite.iter().enumerate() {
                    if v < finite[min_i] {
                        min_i = i;
                    }
                    if v > finite[max_i] {
                        max_i = i;
                    }
                }
                for (i, &v) in finite.iter().enumerate() {
                    let y = pad_y + plot_h * (1.0 - ((v - lo) / span) as f32);
                    let top = y.min(zero_y);
                    let bh = (y - zero_y).abs().max(1.5);
                    let x = pad_x + i as f32 * slot + gap * 0.5;
                    let fill = if self.show_extrema && i == max_i {
                        theme.success.base
                    } else if self.show_extrema && i == min_i {
                        theme.error.base
                    } else if self.show_end_dot && i + 1 == n {
                        color
                    } else {
                        color.alpha(0.76)
                    };
                    let r = self.bar_radius.min(bw * 0.5).min(bh * 0.5);
                    shape = shape.rounded_rect([x, top, bw, bh], r, fill);
                }
            }
            SparklineKind::Line | SparklineKind::Area => {
                let pts: Vec<[f32; 2]> = finite
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        let tx = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                        let ty = ((v - lo) / span) as f32;
                        [pad_x + tx * plot_w, pad_y + plot_h * (1.0 - ty)]
                    })
                    .collect();
                let draw_pts = if self.smooth && pts.len() >= 3 {
                    smooth_monotone_points(&pts, 6)
                } else {
                    pts.clone()
                };

                if self.kind == SparklineKind::Area && draw_pts.len() >= 2 {
                    let base_y = pad_y + plot_h;
                    let bands = 4usize;
                    for b in 0..bands {
                        let f0 = b as f32 / bands as f32;
                        let f1 = (b + 1) as f32 / bands as f32;
                        let mut poly = Vec::with_capacity(draw_pts.len() * 2);
                        for &[x, y] in &draw_pts {
                            poly.push([x, y + (base_y - y) * f0]);
                        }
                        for &[x, y] in draw_pts.iter().rev() {
                            poly.push([x, y + (base_y - y) * f1]);
                        }
                        let a = self.area_opacity * (1.0 - f0 * 0.85);
                        shape = shape.fill(poly, color.alpha(a));
                    }
                }

                if draw_pts.len() >= 2 {
                    shape = shape.stroke(draw_pts, self.stroke_width, color);
                }

                if self.show_extrema && pts.len() >= 2 {
                    let mut min_i = 0usize;
                    let mut max_i = 0usize;
                    for (i, &v) in finite.iter().enumerate() {
                        if v < finite[min_i] {
                            min_i = i;
                        }
                        if v > finite[max_i] {
                            max_i = i;
                        }
                    }
                    dot_markers.push((pts[max_i][0], pts[max_i][1], 5.0, theme.success.base));
                    dot_markers.push((pts[min_i][0], pts[min_i][1], 5.0, theme.error.base));
                }
                if self.show_end_dot
                    && let Some(&last) = pts.last()
                {
                    dot_markers.push((last[0], last[1], 6.0, color));
                }
            }
        }

        let eff_anim = self.animate.unwrap_or_else(|| match self.kind {
            SparklineKind::Bar => ChartAnimate::scale_in_y(),
            SparklineKind::Line | SparklineKind::Area => ChartAnimate::grow_in_x(),
        });
        let enter_anim = chart_enter_progress(cx, &self.key, eff_anim, self.replay_token);

        let canvas = el()
            .key(format!("{}/canvas", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .shape(shape);
        let mut data_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(self.parts.apply_part(SparklinePart::Canvas, canvas, theme));

        for (i, (dx, dy, d_sz, dc)) in dot_markers.into_iter().enumerate() {
            data_layer = data_layer.child(
                el().key(format!("{}/dot-{i}", self.key))
                    .pin(Some(dx - d_sz * 0.5), Some(dy - d_sz * 0.5), None, None)
                    .size(d_sz, d_sz)
                    .radius(d_sz * 0.5)
                    .fill(dc)
                    .inert(),
            );
        }
        root = root.child(enter_anim.wrap_plot(&self.key, data_layer));

        self.parts.apply_root(root, theme)
    }
}

/// Ant Design Charts `TinyLine` builder wrapper over [`Sparkline`] (`SparklineKind::Line`).
pub struct TinyLine;

impl TinyLine {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, values: Vec<f64>) -> Sparkline {
        Sparkline::new(key, values).kind(SparklineKind::Line)
    }
}

/// Ant Design Charts `TinyArea` builder wrapper over [`Sparkline`] (`SparklineKind::Area`).
pub struct TinyArea;

impl TinyArea {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, values: Vec<f64>) -> Sparkline {
        Sparkline::new(key, values).kind(SparklineKind::Area)
    }
}

/// Ant Design Charts `TinyColumn` builder wrapper over [`Sparkline`] (`SparklineKind::Bar`).
pub struct TinyColumn;

impl TinyColumn {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(key: impl Into<String>, values: Vec<f64>) -> Sparkline {
        Sparkline::new(key, values).kind(SparklineKind::Bar)
    }
}

/// Semantic sub-parts exposed by [`RingProgress`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RingProgressPart {
    Root,
    Ring,
    Center,
}

/// Compact GPU-antialiased circular progress ring (`@ant-design/plots` `RingProgress`),
/// reusing `circular_arc::build_circular_arc_ctx` with automatic CPU fallback and strict `0-FPS` idle.
pub struct RingProgress {
    key: String,
    percent: f64,
    size: f32,
    stroke_width: f32,
    color: Option<Color>,
    trail_color: Option<Color>,
    label: Option<String>,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<RingProgressPart>,
}

impl RingProgress {
    /// Creates a ring progress micro-chart. Accepts `0.0..=1.0` (or `0.0..=100.0` automatically
    /// scaled when `percent > 1.0`).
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
            percent: p,
            size: 72.0,
            stroke_width: 7.0,
            color: None,
            trail_color: None,
            label: None,
            animate: ChartAnimate::sector_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size.clamp(36.0, 180.0);
        self
    }

    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width.clamp(3.0, 20.0);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn trail_color(mut self, color: Color) -> Self {
        self.trail_color = Some(color);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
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

    pub fn parts(mut self, parts: PartModifiers<RingProgressPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let bg = chart_surface(theme);
        let active = self.color.unwrap_or(theme.primary.base);
        let trail = self.trail_color.unwrap_or(theme.color_fill_secondary);
        let sz = self.size;
        let arc = build_circular_arc_ctx(
            cx,
            CircularArcSpec {
                size: sz,
                stroke_width: self.stroke_width.min(sz * 0.25),
                start_rad: -FRAC_PI_2,
                sweep_rad: TAU,
                frac: self.percent as f32,
                success_frac: None,
                cap: ArcCap::Round,
                steps: None,
                trail_color: trail,
                active_color: active,
                success_color: theme.success.base,
                gradient_stops: None,
            },
        );
        let pct_str = format!("{:.0}%", self.percent * 100.0);
        let mut center = col()
            .key(format!("{}/center", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .inert()
            .child(
                text(pct_str.clone())
                    .font(theme.font_tabular((sz * 0.22).clamp(10.0, 22.0)).lh((sz * 0.26).clamp(12.0, 26.0)))
                    .color(ensure_chart_aa_contrast(theme.color_text, bg, theme.dark)),
            );
        if let Some(sub) = self.label {
            center = center.child(
                text(sub)
                    .font(TextStyle::new(9.5, 500.0).lh(12.0))
                    .color(ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark))
                    .truncate(),
            );
        }
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let revealed_arc = enter_anim.wrap_sector_plot(cx, &self.key, arc, bg, -FRAC_PI_2, TAU);
        let ring = el()
            .key(format!("{}/ring", self.key))
            .size(sz, sz)
            .child(revealed_arc)
            .child(self.parts.apply_part(RingProgressPart::Center, center, theme));
        let root = el()
            .key(self.key.clone())
            .role("img")
            .label(format!("RingProgress {pct_str}"))
            .size(sz, sz)
            .shrink_by(0.0)
            .child(self.parts.apply_part(RingProgressPart::Ring, ring, theme));
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn sparkline_and_ring_progress_build_with_finite_enter_anims() {
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = TinyLine::new("tl", vec![1.0, 4.0, 2.0, 5.0])
                .replay_token(1)
                .build(&cx);
            let _ = TinyArea::new("ta", vec![2.0, 3.0, 6.0, 4.0])
                .animate(ChartAnimate::disabled())
                .build(&cx);
            let _ = TinyColumn::new("tc", vec![5.0, 3.0, 8.0, 2.0]).build(&cx);
            let _ = RingProgress::new("rp", 0.72).label("CPU").build(&cx);
            let _ = RingProgress::new("rp-off", 72.0)
                .animate(ChartAnimate::disabled())
                .build(&cx);
        }
    }
}
