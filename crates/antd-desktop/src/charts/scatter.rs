//! Scatter & Bubble chart ([`ScatterChart`] / [`BubbleChart`] alias) with optional 4-quadrant
//! reference lines, 3rd-dimension bubble radius scaling, category legend toggle/focus, and
//! nearest-point hover ring + opaque tooltip. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, TextStyle, col, el, row, text};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_interactive_legend,
    build_tooltip_card, paint_dashed_segment, paint_disc, paint_ring_stroke, place_tooltip_x,
    update_hover_series,
};
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};

/// Ant Design Charts alias for bubble-encoded [`ScatterChart`].
pub type BubbleChart = ScatterChart;

/// One point in [`ScatterSeries`].
#[derive(Clone, Debug)]
pub struct ScatterPoint {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub label: Option<String>,
}

impl ScatterPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            size: 1.0,
            label: None,
        }
    }

    pub fn size(mut self, size: f64) -> Self {
        self.size = size.max(0.0);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// One colored category series in [`ScatterChart`].
#[derive(Clone, Debug)]
pub struct ScatterSeries {
    pub id: String,
    pub label: String,
    pub points: Vec<ScatterPoint>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl ScatterSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, points: Vec<ScatterPoint>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            points,
            color: None,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Optional 4-quadrant split lines and labels for [`ScatterChart`].
#[derive(Clone, Debug)]
pub struct ScatterQuadrant {
    pub x_baseline: f64,
    pub y_baseline: f64,
    pub labels: [String; 4], // top-left, top-right, bottom-left, bottom-right
}

impl ScatterQuadrant {
    pub fn new(x_baseline: f64, y_baseline: f64, labels: [impl Into<String>; 4]) -> Self {
        let [tl, tr, bl, br] = labels;
        Self {
            x_baseline,
            y_baseline,
            labels: [tl.into(), tr.into(), bl.into(), br.into()],
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ScatterUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    hover_pt: Option<(usize, usize)>,
    measured_w: f32,
}

/// Semantic sub-parts exposed by [`ScatterChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScatterPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

/// Categorical scatter & 3D bubble chart with optional quadrant baselines and hover tooltips.
pub struct ScatterChart {
    key: String,
    title: Option<String>,
    series: Vec<ScatterSeries>,
    x_label: Option<String>,
    y_label: Option<String>,
    size_range: (f32, f32),
    quadrant: Option<ScatterQuadrant>,
    height: f32,
    decimals: usize,
    show_legend: bool,
    parts: PartModifiers<ScatterPart>,
}

impl ScatterChart {
    pub fn new(key: impl Into<String>, series: Vec<ScatterSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            series,
            x_label: None,
            y_label: None,
            size_range: (5.0, 18.0),
            quadrant: None,
            height: 240.0,
            decimals: 1,
            show_legend: true,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.x_label = Some(label.into());
        self
    }

    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.y_label = Some(label.into());
        self
    }

    pub fn size_range(mut self, min_r: f32, max_r: f32) -> Self {
        let lo = min_r.clamp(2.5, 24.0);
        let hi = max_r.clamp(lo, 36.0);
        self.size_range = (lo, hi);
        self
    }

    pub fn quadrant(mut self, q: ScatterQuadrant) -> Self {
        self.quadrant = Some(q);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(150.0);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ScatterPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<ScatterUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let focused = ui.hovered_series_id.as_deref();

        let vis_series: Vec<(usize, &ScatterSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&s.id))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let (mut x_min, mut x_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut y_min, mut y_max) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut s_min, mut s_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(_, s, _) in &vis_series {
            for p in &s.points {
                if p.x.is_finite() && p.y.is_finite() {
                    x_min = x_min.min(p.x);
                    x_max = x_max.max(p.x);
                    y_min = y_min.min(p.y);
                    y_max = y_max.max(p.y);
                    s_min = s_min.min(p.size.max(0.0));
                    s_max = s_max.max(p.size.max(0.0));
                }
            }
        }
        if let Some(ref q) = self.quadrant {
            x_min = x_min.min(q.x_baseline);
            x_max = x_max.max(q.x_baseline);
            y_min = y_min.min(q.y_baseline);
            y_max = y_max.max(q.y_baseline);
        }
        if !x_min.is_finite() {
            x_min = 0.0;
            x_max = 100.0;
            y_min = 0.0;
            y_max = 100.0;
            s_min = 1.0;
            s_max = 1.0;
        }
        let (x_lo, x_hi, x_step) = compute_nice_bounds(x_min, x_max, false, 4);
        let (y_lo, y_hi, y_step) = compute_nice_bounds(y_min, y_max, false, 4);
        let x_span = (x_hi - x_lo).max(1e-6);
        let y_span = (y_hi - y_lo).max(1e-6);
        let s_span = (s_max - s_min).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            520.0
        };
        let plot_h = self.height;
        let pad = 16.0_f32;
        let inner_w = (plot_w - pad * 2.0).max(24.0);
        let inner_h = (plot_h - pad * 2.0).max(24.0);
        let to_x = |v: f64| pad + inner_w * ((v - x_lo) / x_span).clamp(0.0, 1.0) as f32;
        let to_y = |v: f64| pad + inner_h * (1.0 - ((v - y_lo) / y_span).clamp(0.0, 1.0) as f32);
        let to_r = |sz: f64| {
            if (s_max - s_min).abs() < 1e-6 {
                (self.size_range.0 + self.size_range.1) * 0.45
            } else {
                let t = ((sz - s_min) / s_span).clamp(0.0, 1.0) as f32;
                self.size_range.0 + t.sqrt() * (self.size_range.1 - self.size_range.0)
            }
        };

        let mut shape = Shape::with_capacity(28).view_box(plot_w, plot_h);
        // Subtle grid
        let mut gx = x_lo;
        let mut g = 0usize;
        while gx <= x_hi + x_step * 0.01 && g < 12 {
            let px = to_x(gx);
            shape = shape.segment([px, pad], [px, plot_h - pad], 1.0, LineCap::Butt, theme.color_split);
            gx += x_step;
            g += 1;
        }
        let mut gy = y_lo;
        g = 0;
        while gy <= y_hi + y_step * 0.01 && g < 12 {
            let py = to_y(gy);
            shape = shape.segment([pad, py], [plot_w - pad, py], 1.0, LineCap::Butt, theme.color_split);
            gy += y_step;
            g += 1;
        }

        // Quadrant dashed reference lines
        let mut q_labels: Vec<(f32, f32, String)> = Vec::new();
        if let Some(ref q) = self.quadrant {
            let qx = to_x(q.x_baseline);
            let qy = to_y(q.y_baseline);
            shape = paint_dashed_segment(
                shape,
                [qx, pad],
                [qx, plot_h - pad],
                1.25,
                [5.0, 4.0],
                theme.color_text_tertiary,
            );
            shape = paint_dashed_segment(
                shape,
                [pad, qy],
                [plot_w - pad, qy],
                1.25,
                [5.0, 4.0],
                theme.color_text_tertiary,
            );
            q_labels.push((pad + 4.0, pad + 4.0, q.labels[0].clone()));
            q_labels.push((plot_w - pad - 88.0, pad + 4.0, q.labels[1].clone()));
            q_labels.push((pad + 4.0, plot_h - pad - 18.0, q.labels[2].clone()));
            q_labels.push((plot_w - pad - 88.0, plot_h - pad - 18.0, q.labels[3].clone()));
        }

        // Collect screen coordinates for hit testing & rendering
        let mut hit_pts: Vec<(usize, usize, f32, f32, f32)> = Vec::new();
        for &(si, s, c) in &vis_series {
            let is_foc = focused == Some(s.id.as_str());
            let dimmed = focused.is_some() && !is_foc;
            for (pi, p) in s.points.iter().enumerate() {
                if !p.x.is_finite() || !p.y.is_finite() {
                    continue;
                }
                let px = to_x(p.x);
                let py = to_y(p.y);
                let r = to_r(p.size);
                let is_hov = ui.hover_pt == Some((si, pi));
                let fill_a = if is_hov {
                    0.82
                } else if dimmed {
                    0.16
                } else {
                    0.56
                };
                shape = paint_disc(shape, px, py, r, c.alpha(fill_a));
                shape = paint_ring_stroke(
                    shape,
                    px,
                    py,
                    r,
                    if is_hov { 2.2 } else { 1.1 },
                    if is_hov { theme.color_text } else { c.alpha(if dimmed { 0.25 } else { 0.95 }) },
                );
                hit_pts.push((si, pi, px, py, r));
            }
        }

        let st_lay = store.clone();
        let sc_lay = scope.clone();
        let k_lay = self.key.clone();
        let st_mv = store.clone();
        let sc_mv = scope.clone();
        let k_mv = self.key.clone();
        let st_ex = store.clone();
        let sc_ex = scope.clone();
        let k_ex = self.key.clone();

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .clip_x()
            .clip_y()
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<ScatterUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, ScatterUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _tx| {
                    let mut best: Option<((usize, usize), f32)> = None;
                    for &(si, pi, px, py, r) in &hit_pts {
                        let d = ((ev.x - px).powi(2) + (ev.y - py).powi(2)).sqrt();
                        if d <= r + 14.0 && best.is_none_or(|b| d < b.1) {
                            best = Some(((si, pi), d));
                        }
                    }
                    let next = best.map(|b| b.0);
                    let cur = st_mv
                        .get::<ScatterUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_pt;
                    if cur != next {
                        st_mv.update(&sc_mv, &k_mv, ScatterUiState::default, |u| {
                            u.hover_pt = next;
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<ScatterUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_pt;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, ScatterUiState::default, |u| {
                            u.hover_pt = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        for (qi, (qx, qy, ql)) in q_labels.into_iter().enumerate() {
            if ql.is_empty() {
                continue;
            }
            plot_box = plot_box.child(
                el().key(format!("{}/q-{qi}", self.key))
                    .pin(Some(qx.max(2.0)), Some(qy.max(2.0)), None, None)
                    .px(4.0)
                    .h(16.0)
                    .radius(3.0)
                    .fill(bg.alpha(0.88))
                    .inert()
                    .center_y()
                    .child(text(ql).font(TextStyle::new(9.5, 500.0).lh(12.0)).color(sec_fg)),
            );
        }

        if let Some((si, pi)) = ui.hover_pt
            && let Some(s) = self.series.get(si)
            && let Some(p) = s.points.get(pi)
        {
            let c = s.color.unwrap_or(palette[si % palette.len()]);
            let title = p.label.clone().unwrap_or_else(|| s.label.clone());
            let mut rows = vec![
                ChartTooltipRow::new(
                    self.x_label.clone().unwrap_or_else(|| "X".into()),
                    format_chart_number(p.x, self.decimals),
                    Some(c),
                ),
                ChartTooltipRow::new(
                    self.y_label.clone().unwrap_or_else(|| "Y".into()),
                    format_chart_number(p.y, self.decimals),
                    None,
                ),
            ];
            if (s_max - s_min).abs() > 1e-6 {
                rows.push(ChartTooltipRow::new(
                    "Size",
                    format_chart_number(p.size, self.decimals),
                    None,
                ));
            }
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), title, rows, theme);
            let tx_px = place_tooltip_x(to_x(p.x), plot_w, 148.0);
            let tip = self.parts.apply_part(ScatterPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let plot_box = self.parts.apply_part(ScatterPart::Plot, plot_box, theme);

        let mut y_col = col()
            .w(44.0)
            .h(plot_h)
            .py(pad - 6.0)
            .pr(6.0)
            .shrink_by(0.0)
            .justify_between()
            .items_end();
        let mut gy_vals = Vec::new();
        let mut cy = y_lo;
        g = 0;
        while cy <= y_hi + y_step * 0.01 && g < 12 {
            gy_vals.push(cy);
            cy += y_step;
            g += 1;
        }
        for tv in gy_vals.into_iter().rev() {
            y_col = y_col.child(
                text(format_chart_number(tv, if y_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
        }

        let mut x_row = row().w_full().pl(44.0 + pad).pr(pad).justify_between();
        let mut cx_v = x_lo;
        g = 0;
        while cx_v <= x_hi + x_step * 0.01 && g < 12 {
            x_row = x_row.child(
                text(format_chart_number(cx_v, if x_step < 1.0 { 1 } else { 0 }))
                    .font(theme.font_tabular(10.0).lh(13.0))
                    .color(sec_fg),
            );
            cx_v += x_step;
            g += 1;
        }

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
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        if self.x_label.is_some() || self.y_label.is_some() {
            let meta_lbl = match (&self.x_label, &self.y_label) {
                (Some(x), Some(y)) => format!("{x} / {y}"),
                (Some(x), None) => x.clone(),
                (None, Some(y)) => y.clone(),
                _ => String::new(),
            };
            header = header.child(
                text(meta_lbl)
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
        }
        let header = self.parts.apply_part(ScatterPart::Header, header, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(8.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(row().w_full().min_w(0.0).child(y_col).child(plot_box))
            .child(x_row);

        if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| ChartLegendEntry {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: s.visible && !ui.hidden_ids.contains(&s.id),
                    focused: focused == Some(s.id.as_str()),
                    dimmed: focused.is_some() && focused != Some(s.id.as_str()),
                    suffix: None,
                    marker: LegendMarkerKind::Circle,
                })
                .collect();
            let st_t = store.clone();
            let sc_t = scope.clone();
            let k_t = self.key.clone();
            let st_h = store.clone();
            let sc_h = scope.clone();
            let k_h = self.key.clone();
            let legend = build_interactive_legend(
                &self.key,
                entries,
                theme,
                Rc::new(move |_, id, next_vis, _| {
                    st_t.update(&sc_t, &k_t, ScatterUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<ScatterUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(ScatterPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
