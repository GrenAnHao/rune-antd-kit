//! Dual-axis combination chart ([`DualAxesChart`]): grouped bars mapped to the left Y axis
//! overlaid with smooth/linear trend lines mapped to the right Y axis, featuring dual interactive
//! legend toggle + hover-focus and unified crosshair tooltip.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, El, LineCap, PointerEvent, PointerHandler, Shape, col, el, row, text};

use super::bar::BarSeries;
use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_interactive_legend,
    build_tooltip_card, paint_crosshair, paint_dashed_segment, paint_disc, place_tooltip_x,
    smooth_monotone_points, update_hover_series,
};
use super::line_area::LineSeries;
use super::theme::{
    chart_palette_10, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
};

#[derive(Clone, Debug, Default)]
struct DualAxesUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    hover_idx: Option<usize>,
    measured_w: f32,
}

/// Semantic sub-parts exposed by [`DualAxesChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DualAxesPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

/// Dual-scale bar (left Y axis) + line (right Y axis) combination chart (`@ant-design/plots`
/// `DualAxes`). Strict `0-FPS` idle.
pub struct DualAxesChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    bar_series: Vec<BarSeries>,
    line_series: Vec<LineSeries>,
    left_title: Option<String>,
    right_title: Option<String>,
    left_unit: String,
    right_unit: String,
    decimals: usize,
    height: f32,
    show_legend: bool,
    parts: PartModifiers<DualAxesPart>,
}

impl DualAxesChart {
    pub fn new(
        key: impl Into<String>,
        categories: Vec<String>,
        bar_series: Vec<BarSeries>,
        line_series: Vec<LineSeries>,
    ) -> Self {
        Self {
            key: key.into(),
            title: None,
            categories,
            bar_series,
            line_series,
            left_title: None,
            right_title: None,
            left_unit: String::new(),
            right_unit: String::new(),
            decimals: 1,
            height: 240.0,
            show_legend: true,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn left_title(mut self, title: impl Into<String>) -> Self {
        self.left_title = Some(title.into());
        self
    }

    pub fn right_title(mut self, title: impl Into<String>) -> Self {
        self.right_title = Some(title.into());
        self
    }

    pub fn left_unit(mut self, unit: impl Into<String>) -> Self {
        self.left_unit = unit.into();
        self
    }

    pub fn right_unit(mut self, unit: impl Into<String>) -> Self {
        self.right_unit = unit.into();
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(140.0);
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DualAxesPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<DualAxesUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let cat_count = self
            .categories
            .len()
            .max(self.bar_series.iter().map(|s| s.values.len()).max().unwrap_or(0))
            .max(self.line_series.iter().map(|s| s.values.len()).max().unwrap_or(0));

        let bar_vis: Vec<(usize, &BarSeries, Color)> = self
            .bar_series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&format!("b:{}", s.id)))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let line_color_offset = self.bar_series.len();
        let line_vis: Vec<(usize, &LineSeries, Color)> = self
            .line_series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.visible && !ui.hidden_ids.contains(&format!("l:{}", s.id)))
            .map(|(i, s)| {
                (
                    i,
                    s,
                    s.color
                        .unwrap_or(palette[(line_color_offset + i) % palette.len()]),
                )
            })
            .collect();

        // Left Y bounds (bars)
        let mut l_max = 0.0_f64;
        for &(_, s, _) in &bar_vis {
            for &v in &s.values {
                if v.is_finite() {
                    l_max = l_max.max(v.max(0.0));
                }
            }
        }
        let (_, l_hi, l_step) = compute_nice_bounds(0.0, l_max.max(1.0), true, 4);

        // Right Y bounds (lines)
        let mut r_min = f64::INFINITY;
        let mut r_max = f64::NEG_INFINITY;
        for &(_, s, _) in &line_vis {
            for &v in &s.values {
                if v.is_finite() {
                    r_min = r_min.min(v);
                    r_max = r_max.max(v);
                }
            }
        }
        if !r_min.is_finite() {
            r_min = 0.0;
            r_max = 100.0;
        }
        let (r_lo, r_hi, r_step) = compute_nice_bounds(r_min, r_max, false, 4);
        let r_span = (r_hi - r_lo).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            500.0
        };
        let plot_h = self.height;
        let pad_top = 14.0_f32;
        let pad_bot = 8.0_f32;
        let inner_h = (plot_h - pad_top - pad_bot).max(24.0);
        let slot_w = if cat_count > 0 {
            plot_w / cat_count as f32
        } else {
            plot_w
        };
        let hover_idx = ui.hover_idx.filter(|&i| i < cat_count);
        let focused = ui.hovered_series_id.as_deref();

        let mut shape = Shape::with_capacity(28).view_box(plot_w, plot_h);
        // Gridlines keyed to left axis
        let mut gv = 0.0_f64;
        let mut guard = 0usize;
        while gv <= l_hi + l_step * 0.01 && guard < 12 {
            let py = pad_top + inner_h * (1.0 - (gv / l_hi).clamp(0.0, 1.0) as f32);
            shape = shape.segment(
                [0.0, py],
                [plot_w, py],
                1.0,
                LineCap::Butt,
                if gv == 0.0 {
                    theme.color_border
                } else {
                    theme.color_split
                },
            );
            gv += l_step;
            guard += 1;
        }

        // Hover slot highlight band
        if let Some(hi) = hover_idx {
            let hx = hi as f32 * slot_w;
            shape = shape.fill(
                vec![
                    [hx, pad_top],
                    [hx + slot_w, pad_top],
                    [hx + slot_w, pad_top + inner_h],
                    [hx, pad_top + inner_h],
                ],
                theme.color_fill_tertiary,
            );
            shape = paint_crosshair(
                shape,
                Some(hx + slot_w * 0.5),
                None,
                [0.0, pad_top, plot_w, inner_h],
                theme.color_text_tertiary.alpha(0.65),
            );
        }

        // Grouped bars (left axis)
        let nb = bar_vis.len().max(1);
        for ci in 0..cat_count {
            let cx_slot = (ci as f32 + 0.5) * slot_w;
            let group_w = (slot_w * 0.58).clamp(8.0, (nb as f32) * 32.0);
            let gap = if nb > 1 { 3.0_f32 } else { 0.0 };
            let bw = ((group_w - gap * (nb as f32 - 1.0)) / nb as f32).max(4.0);
            let start_x = cx_slot - (bw * nb as f32 + gap * (nb as f32 - 1.0)) * 0.5;
            for (bi, &(_, s, c)) in bar_vis.iter().enumerate() {
                let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                let bh = (val / l_hi).clamp(0.0, 1.0) as f32 * inner_h;
                if bh < 0.5 {
                    continue;
                }
                let lid = format!("b:{}", s.id);
                let alpha = if focused.is_some() && focused != Some(lid.as_str()) {
                    0.22
                } else {
                    0.88
                };
                let bx = start_x + bi as f32 * (bw + gap);
                let by = pad_top + inner_h - bh;
                let rad = 3.0_f32.min(bw * 0.5).min(bh * 0.5);
                shape = shape.rounded_rect([bx, by, bw, bh], rad, c.alpha(alpha));
            }
        }

        // Overlay lines (right axis)
        for &(_, s, c) in &line_vis {
            let lid = format!("l:{}", s.id);
            let is_foc = focused == Some(lid.as_str());
            let dimmed = focused.is_some() && !is_foc;
            let lc = c.alpha(if dimmed { 0.24 } else { 1.0 });
            let sw = if is_foc { s.stroke_width + 0.9 } else { s.stroke_width };
            let pts: Vec<[f32; 2]> = s
                .values
                .iter()
                .enumerate()
                .take(cat_count)
                .filter(|(_, v)| v.is_finite())
                .map(|(i, &v)| {
                    let px = (i as f32 + 0.5) * slot_w;
                    let py = pad_top + inner_h * (1.0 - ((v - r_lo) / r_span).clamp(0.0, 1.0) as f32);
                    [px, py]
                })
                .collect();
            let draw_pts = if pts.len() >= 3 {
                smooth_monotone_points(&pts, 6)
            } else {
                pts.clone()
            };
            if draw_pts.len() >= 2 {
                if s.dashed {
                    for win in draw_pts.windows(2) {
                        shape = paint_dashed_segment(shape, win[0], win[1], sw, [5.0, 4.0], lc);
                    }
                } else {
                    shape = shape.stroke(draw_pts, sw, lc);
                }
            }
            for (i, &[px, py]) in pts.iter().enumerate() {
                let rad = if hover_idx == Some(i) { 5.0 } else { 3.0 };
                shape = paint_disc(shape, px, py, rad, lc);
                shape = paint_disc(shape, px, py, (rad - 1.8).max(1.2), bg);
            }
        }

        // Left & right Y-axis columns
        let build_y_col = |lo: f64, hi: f64, step: f64, unit: &str, align_right: bool| -> El {
            let mut vals = Vec::new();
            let mut cur = lo;
            let mut g = 0usize;
            while cur <= hi + step * 0.01 && g < 12 {
                vals.push(cur);
                cur += step;
                g += 1;
            }
            let mut c = col()
                .w(48.0)
                .h(plot_h)
                .pt(pad_top - 4.0)
                .pb(pad_bot - 2.0)
                .shrink_by(0.0)
                .justify_between();
            c = if align_right {
                c.pr(6.0).items_end()
            } else {
                c.pl(6.0).items_start()
            };
            for tv in vals.into_iter().rev() {
                let s = format!(
                    "{}{}",
                    format_chart_number(tv, if step < 1.0 { 1 } else { 0 }),
                    unit
                );
                c = c.child(text(s).font(theme.font_tabular(10.0).lh(13.0)).color(sec_fg));
            }
            c
        };

        let left_axis = build_y_col(0.0, l_hi, l_step, &self.left_unit, true);
        let right_axis = build_y_col(r_lo, r_hi, r_step, &self.right_unit, false);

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
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<DualAxesUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, DualAxesUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, _tx| {
                    if cat_count == 0 {
                        return;
                    }
                    let idx = ((ev.x / ev.w.max(1.0)) * cat_count as f32)
                        .floor()
                        .clamp(0.0, (cat_count - 1) as f32) as usize;
                    let cur = st_mv
                        .get::<DualAxesUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, DualAxesUiState::default, |u| {
                            u.hover_idx = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<DualAxesUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_idx;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, DualAxesUiState::default, |u| {
                            u.hover_idx = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            );

        if let Some(hi) = hover_idx {
            let cat_lbl = self
                .categories
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let mut rows = Vec::with_capacity(bar_vis.len() + line_vis.len());
            for &(_, s, c) in &bar_vis {
                if let Some(&v) = s.values.get(hi) {
                    rows.push(ChartTooltipRow::new(
                        s.label.clone(),
                        format!("{}{}", format_chart_number(v, self.decimals), self.left_unit),
                        Some(c),
                    ));
                }
            }
            for &(_, s, c) in &line_vis {
                if let Some(&v) = s.values.get(hi) {
                    rows.push(ChartTooltipRow::new(
                        s.label.clone(),
                        format!("{}{}", format_chart_number(v, self.decimals), self.right_unit),
                        Some(c),
                    ));
                }
            }
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), cat_lbl, rows, theme);
            let tx_px = place_tooltip_x((hi as f32 + 0.5) * slot_w, plot_w, 154.0);
            let tip = self.parts.apply_part(DualAxesPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(tx_px), Some(8.0), None, None));
        }

        let plot_box = self.parts.apply_part(DualAxesPart::Plot, plot_box, theme);

        let x_cats = row().w_full().pl(48.0).pr(48.0).children(
            (0..cat_count).map(|ci| {
                el().grow(1.0).min_w(0.0).center().child(
                    text(self.categories.get(ci).cloned().unwrap_or_default())
                        .font(theme.font_tabular(10.5).lh(14.0))
                        .color(sec_fg)
                        .truncate(),
                )
            }),
        );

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
        let mut axis_tags = row().gap(10.0).center_y();
        if let Some(lt) = self.left_title {
            axis_tags = axis_tags.child(
                text(format!("▮ {lt}"))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
        }
        if let Some(rt) = self.right_title {
            axis_tags = axis_tags.child(
                text(format!("● {rt}"))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            );
        }
        header = header.child(axis_tags);
        let header = self.parts.apply_part(DualAxesPart::Header, header, theme);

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
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .child(left_axis)
                    .child(plot_box)
                    .child(right_axis),
            )
            .child(x_cats);

        if self.show_legend && (!self.bar_series.is_empty() || !self.line_series.is_empty()) {
            let mut entries = Vec::with_capacity(self.bar_series.len() + self.line_series.len());
            for (i, s) in self.bar_series.iter().enumerate() {
                let id = format!("b:{}", s.id);
                let vis = s.visible && !ui.hidden_ids.contains(&id);
                entries.push(ChartLegendEntry {
                    focused: focused == Some(id.as_str()),
                    dimmed: focused.is_some() && focused != Some(id.as_str()),
                    id,
                    label: s.label.clone(),
                    color: s.color.unwrap_or(palette[i % palette.len()]),
                    visible: vis,
                    suffix: None,
                    marker: LegendMarkerKind::Square,
                });
            }
            for (i, s) in self.line_series.iter().enumerate() {
                let id = format!("l:{}", s.id);
                let vis = s.visible && !ui.hidden_ids.contains(&id);
                entries.push(ChartLegendEntry {
                    focused: focused == Some(id.as_str()),
                    dimmed: focused.is_some() && focused != Some(id.as_str()),
                    id,
                    label: s.label.clone(),
                    color: s
                        .color
                        .unwrap_or(palette[(line_color_offset + i) % palette.len()]),
                    visible: vis,
                    suffix: None,
                    marker: if s.dashed {
                        LegendMarkerKind::Dash
                    } else {
                        LegendMarkerKind::Line
                    },
                });
            }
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
                    st_t.update(&sc_t, &k_t, DualAxesUiState::default, |u| {
                        if next_vis {
                            u.hidden_ids.remove(&id);
                        } else {
                            u.hidden_ids.insert(id);
                        }
                    });
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<DualAxesUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(DualAxesPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
