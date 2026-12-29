//! Ultra-lightweight inline KPI micro-charts: [`Sparkline`] plus Ant Design Charts aliases
//! [`TinyLine`], [`TinyArea`], [`TinyColumn`], and GPU-antialiased [`RingProgress`].

use std::f32::consts::{FRAC_PI_2, TAU};

use antd_primitives::circular_arc::{ArcCap, CircularArcSpec, build_circular_arc_ctx_animated};
use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, canvas_with, col, el, text,
};

use super::common::{ChartTooltipRow, paint_dashed_segment, smooth_monotone_points};
use super::plot_kit::{
    ChartAnimate, TooltipPlacement, chart_enter_progress, nearest_band_index,
    render_gliding_tooltip_with_placement,
};
use super::theme::{chart_surface, ensure_chart_aa_contrast, format_chart_number};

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

#[derive(Clone, Copy, Debug, Default)]
struct SparklineUiState {
    hover_idx: Option<usize>,
    hover_x: f32,
    layout_rect: Option<[f32; 4]>,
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
    show_tooltip: bool,
    ref_line: Option<(f64, Option<String>, Option<Color>)>,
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
            show_tooltip: true,
            ref_line: None,
            bar_radius: 2.0,
            animate: None,
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn reference_line(
        mut self,
        value: f64,
        label: Option<String>,
        color: Option<Color>,
    ) -> Self {
        if value.is_finite() {
            self.ref_line = Some((value, label, color));
        }
        self
    }

    pub fn show_tooltip(mut self, show: bool) -> Self {
        self.show_tooltip = show;
        self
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
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let bg = chart_surface(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<SparklineUiState>(&scope, &self.key)
            .unwrap_or_default();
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
        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let mut root = el()
            .key(self.key.clone())
            .role("img")
            .label(format!("Sparkline {}", self.key))
            .size(w, h)
            .shrink_by(0.0)
            .on_layout_any(move |rect, _| {
                if rect[2] > 4.0 && rect[3] > 4.0 {
                    let mut cur = st_lay
                        .get::<SparklineUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default();
                    let changed = cur.layout_rect.is_none_or(|p| {
                        (p[0] - rect[0]).abs() > 1.5
                            || (p[1] - rect[1]).abs() > 1.5
                            || (p[2] - rect[2]).abs() > 1.5
                            || (p[3] - rect[3]).abs() > 1.5
                    });
                    if changed {
                        cur.layout_rect = Some(rect);
                        st_lay.set_silent(&sc_lay, &k_lay, cur);
                    }
                }
            });

        if finite.is_empty() {
            return self.parts.apply_root(root, theme);
        }

        let mut min_v = finite.iter().copied().fold(f64::INFINITY, f64::min);
        let mut max_v = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if let Some((rv, _, _)) = self.ref_line {
            min_v = min_v.min(rv);
            max_v = max_v.max(rv);
        }
        let (lo, hi) = if self.kind == SparklineKind::Bar {
            (min_v.min(0.0), max_v.max(min_v.min(0.0) + 1e-6))
        } else if (max_v - min_v).abs() < 1e-6 {
            (min_v - 1.0, max_v + 1.0)
        } else {
            (min_v, max_v)
        };
        let span = (hi - lo).max(1e-6);
        let hover_idx = ui.hover_idx.filter(|&i| i < finite.len());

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
        let mut ref_badge: Option<(f32, String, Color)> = None;
        if let Some((rv, ref r_lbl, r_col)) = self.ref_line {
            let ry = pad_y + plot_h * (1.0 - ((rv - lo) / span).clamp(0.0, 1.0) as f32);
            let rc = r_col.unwrap_or(theme.warning.base);
            shape = paint_dashed_segment(
                shape,
                [pad_x, ry],
                [w - pad_x, ry],
                1.0,
                [3.0, 3.0],
                rc.alpha(0.90),
            );
            if let Some(lbl) = r_lbl
                && !lbl.is_empty()
            {
                ref_badge = Some((ry, lbl.clone(), rc));
            }
        }

        let mut dot_markers: Vec<(f32, f32, f32, Color)> = Vec::new();
        let n = finite.len();
        let mut hover_anchor_x = w * 0.5;
        let mut hover_anchor_y = h * 0.5;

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
                    let is_hov = hover_idx == Some(i);
                    if is_hov {
                        hover_anchor_x = x + bw * 0.5;
                        hover_anchor_y = top;
                    }
                    let fill = if is_hov {
                        color
                    } else if self.show_extrema && i == max_i {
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
                if let Some(hi) = hover_idx
                    && let Some(&hp) = pts.get(hi)
                {
                    hover_anchor_x = hp[0];
                    hover_anchor_y = hp[1];
                    dot_markers.push((hp[0], hp[1], 7.0, color));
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
        if let Some((ry, lbl, rc)) = ref_badge {
            let fg = ensure_chart_aa_contrast(rc, bg, theme.dark);
            data_layer = data_layer.child(
                el().key(format!("{}/ref-lbl", self.key))
                    .pin(None, Some((ry - 11.0).max(0.0)), Some(2.0), None)
                    .inert()
                    .child(text(lbl).font(TextStyle::new(8.5, 600.0).lh(10.0)).color(fg)),
            );
        }

        let kind = self.kind;
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store, scope, self.key.clone());
        let mut plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .child(enter_anim.wrap_plot(&self.key, data_layer));

        if self.show_tooltip {
            plot_clipped = plot_clipped
                .on_pointer_move_local_handler(PointerHandler::from_erased(
                    move |_, ev: PointerEvent, _| {
                        let eff_w = (ev.w - pad_x * 2.0).max(1.0);
                        let idx = match kind {
                            SparklineKind::Bar => nearest_band_index(
                                ev.x.clamp(pad_x, pad_x + eff_w),
                                n,
                                pad_x,
                                eff_w,
                            )
                            .unwrap_or(0),
                            SparklineKind::Line | SparklineKind::Area => {
                                if n <= 1 {
                                    0
                                } else {
                                    (((ev.x - pad_x) / eff_w).clamp(0.0, 1.0) * (n - 1) as f32)
                                        .round() as usize
                                }
                                .min(n - 1)
                            }
                        };
                        let cur = st_mv
                            .get::<SparklineUiState>(&sc_mv, &k_mv)
                            .unwrap_or_default();
                        if cur.hover_idx != Some(idx) || (ev.x - cur.hover_x).abs() > 4.0 {
                            st_mv.update(&sc_mv, &k_mv, SparklineUiState::default, |u| {
                                u.hover_idx = Some(idx);
                                u.hover_x = ev.x;
                            });
                        }
                    },
                ))
                .on_hover_change_any(move |inside, _| {
                    if !inside {
                        let cur = st_ex
                            .get::<SparklineUiState>(&sc_ex, &k_ex)
                            .unwrap_or_default();
                        if cur.hover_idx.is_some() {
                            st_ex.update(&sc_ex, &k_ex, SparklineUiState::default, |u| {
                                u.hover_idx = None;
                            });
                        }
                    }
                });
        }

        let tip_content = if self.show_tooltip {
            hover_idx.and_then(|hi| {
                let v = *finite.get(hi)?;
                let mut rows = vec![ChartTooltipRow::new(
                    if is_zh { "数值" } else { "Value" },
                    format_chart_number(v, 1),
                    Some(color),
                )];
                if let Some((rv, _, _)) = self.ref_line {
                    rows.push(ChartTooltipRow::new(
                        if is_zh { "参考线" } else { "Ref" },
                        format_chart_number(rv, 1),
                        None,
                    ));
                }
                Some((format!("#{}", hi + 1), rows, [hover_anchor_x, hover_anchor_y]))
            })
        } else {
            None
        };
        let tip = render_gliding_tooltip_with_placement(
            cx,
            &self.key,
            tip_content,
            [w, h],
            TooltipPlacement::Top,
            ui.layout_rect,
        );
        root = root.child(plot_clipped).child(tip);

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

/// Ant Design Charts `TinyRingProgress` alias for [`RingProgress`].
pub type TinyRingProgress = RingProgress;

#[derive(Clone, Copy, Debug, Default)]
struct RingProgressUiState {
    hovered: bool,
    layout_rect: Option<[f32; 4]>,
}

/// Compact GPU-antialiased circular progress ring (`@ant-design/plots` `RingProgress`),
/// reusing `circular_arc::build_circular_arc_ctx_animated` with automatic CPU fallback,
/// non-occluding top hover tooltip, and strict `0-FPS` idle.
pub struct RingProgress {
    key: String,
    percent: f64,
    target: Option<f64>,
    size: f32,
    stroke_width: f32,
    color: Option<Color>,
    trail_color: Option<Color>,
    label: Option<String>,
    show_tooltip: bool,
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
            target: None,
            size: 72.0,
            stroke_width: 7.0,
            color: None,
            trail_color: None,
            label: None,
            show_tooltip: true,
            animate: ChartAnimate::sector_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn show_tooltip(mut self, show: bool) -> Self {
        self.show_tooltip = show;
        self
    }

    /// Places a crisp radial target marker tick along the ring (`0.0..=1.0` or `0.0..=100.0`).
    pub fn target(mut self, target: f64) -> Self {
        self.target = if !target.is_finite() {
            None
        } else if target > 1.0 {
            Some((target / 100.0).clamp(0.0, 1.0))
        } else {
            Some(target.clamp(0.0, 1.0))
        };
        self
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
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let bg = chart_surface(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<RingProgressUiState>(&scope, &self.key)
            .unwrap_or_default();
        let active = self.color.unwrap_or(theme.primary.base);
        let trail = self.trail_color.unwrap_or(theme.color_fill_secondary);
        let sz = self.size;
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let arc = build_circular_arc_ctx_animated(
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
            enter_anim.shader_progress_binding(),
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
        if let Some(ref sub) = self.label {
            center = center.child(
                text(sub.clone())
                    .font(TextStyle::new(9.5, 500.0).lh(12.0))
                    .color(ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark))
                    .truncate(),
            );
        }
        let revealed_arc = el()
            .key(format!("{}/enter-reveal", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(arc);
        let sw = self.stroke_width.min(sz * 0.25);
        let target_marker = self.target.map(|t| {
            let ink = theme.color_text;
            let ang = -FRAC_PI_2 + t as f32 * TAU;
            canvas_with(move |s: [f32; 2], _| {
                let cx0 = s[0] * 0.5;
                let cy0 = s[1] * 0.5;
                let r_mid = (s[0].min(s[1]) - sw) * 0.5;
                let r_in = (r_mid - sw * 0.65).max(0.0);
                let r_out = r_mid + sw * 0.65;
                let (sin_a, cos_a) = ang.sin_cos();
                let p0 = [cx0 + r_in * cos_a, cy0 + r_in * sin_a];
                let p1 = [cx0 + r_out * cos_a, cy0 + r_out * sin_a];
                Shape::with_capacity(2)
                    .segment(p0, p1, 3.6, LineCap::Butt, bg.alpha(0.9))
                    .segment(p0, p1, 1.8, LineCap::Butt, ink)
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
        });
        let mut ring = el()
            .key(format!("{}/ring", self.key))
            .size(sz, sz)
            .child(revealed_arc);
        if self.show_tooltip {
            let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
            ring = ring.on_hover_change_any(move |inside, _| {
                let prev = st_h
                    .get::<RingProgressUiState>(&sc_h, &k_h)
                    .unwrap_or_default()
                    .hovered;
                if prev != inside {
                    st_h.update(&sc_h, &k_h, RingProgressUiState::default, |u| {
                        u.hovered = inside;
                    });
                }
            });
        }
        if let Some(tm) = target_marker {
            ring = ring.child(tm);
        }
        ring = ring.child(self.parts.apply_part(RingProgressPart::Center, center, theme));

        let tip_content = if self.show_tooltip && ui.hovered {
            let mut rows = vec![ChartTooltipRow::new(
                if is_zh { "当前进度" } else { "Progress" },
                pct_str.clone(),
                Some(active),
            )];
            if let Some(t) = self.target {
                rows.push(ChartTooltipRow::new(
                    if is_zh { "目标" } else { "Target" },
                    format!("{:.0}%", t * 100.0),
                    None,
                ));
            }
            let title = self
                .label
                .clone()
                .unwrap_or_else(|| if is_zh { "进度" } else { "Progress" }.into());
            Some((title, rows, [sz * 0.5, 0.0]))
        } else {
            None
        };
        let tip = render_gliding_tooltip_with_placement(
            cx,
            &self.key,
            tip_content,
            [sz, sz],
            TooltipPlacement::Top,
            ui.layout_rect,
        );

        let (st_lay, sc_lay, k_lay) = (store, scope, self.key.clone());
        let root = el()
            .key(self.key.clone())
            .role("img")
            .label(format!("RingProgress {pct_str}"))
            .size(sz, sz)
            .shrink_by(0.0)
            .on_layout_any(move |rect, _| {
                if rect[2] > 4.0 && rect[3] > 4.0 {
                    let mut cur = st_lay
                        .get::<RingProgressUiState>(&sc_lay, &k_lay)
                        .unwrap_or_default();
                    let changed = cur.layout_rect.is_none_or(|p| {
                        (p[0] - rect[0]).abs() > 1.5
                            || (p[1] - rect[1]).abs() > 1.5
                            || (p[2] - rect[2]).abs() > 1.5
                            || (p[3] - rect[3]).abs() > 1.5
                    });
                    if changed {
                        cur.layout_rect = Some(rect);
                        st_lay.set_silent(&sc_lay, &k_lay, cur);
                    }
                }
            })
            .child(self.parts.apply_part(RingProgressPart::Ring, ring, theme))
            .child(tip);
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
                .reference_line(3.5, Some("SLA".into()), None)
                .show_tooltip(true)
                .replay_token(1)
                .build(&cx);
            let _ = TinyArea::new("ta", vec![2.0, 3.0, 6.0, 4.0])
                .reference_line(4.5, None, None)
                .animate(ChartAnimate::disabled())
                .build(&cx);
            let _ = TinyColumn::new("tc", vec![5.0, 3.0, 8.0, 2.0])
                .reference_line(6.0, Some("Goal".into()), None)
                .build(&cx);
            let _ = TinyRingProgress::new("rp", 0.72)
                .target(0.85)
                .label("CPU")
                .build(&cx);
            let _ = RingProgress::new("rp-off", 72.0)
                .target(90.0)
                .animate(ChartAnimate::disabled())
                .build(&cx);
        }
    }
}
