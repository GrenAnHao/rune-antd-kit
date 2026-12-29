//! Dual-axis combination chart ([`DualAxesChart`]): grouped bars mapped to the left Y axis
//! overlaid with smooth/linear trend lines mapped to the right Y axis, featuring declarative
//! [`ChartAnnotation`]s, synced `XY` crosshair with BOTH left and right Y-axis value capsule
//! badges, element selection callbacks, positioned legend with Shift/double-click solo isolation,
//! and unified tooltip. Rendered via `canvas_with` with strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    BoolHandler, Color, Drag, DragHandler, El, LineCap, Phase, PointerEvent, PointerHandler, Shape,
    Tx, canvas_with, col, el, row, text,
};

use super::bar::BarSeries;
use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, paint_dashed_segment, paint_disc,
    rounded_corners_poly,
};
use super::line_area::{LineCurveMode, LineSeries, interpolate_line_pts};
use super::plot_kit::{
    AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, CrosshairMode, CrosshairSpec, ElementStateToken, HighlightMode,
    LegendFilterState, build_positioned_legend, chart_enter_progress, chart_hover_cb,
    chart_select_cb, nearest_band_index, paint_annotations, paint_axis_crosshair,
    render_annotation_badges, render_gliding_tooltip_placed, resolve_state_token,
    toggle_selection_key, wrap_chart_with_legend,
};
use super::theme::{
    chart_hover_band, chart_palette_10, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};

#[derive(Clone, Debug, Default)]
struct DualAxesUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    hover_idx: Option<usize>,
    hover_y: Option<f32>,
    measured_w: f32,
}

/// Bar layout strategy for [`DualAxesChart`] left-axis series.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DualAxesBarMode {
    #[default]
    Grouped,
    Stacked,
}

/// Combination chart layout preset for [`DualAxesChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DualAxesMode {
    #[default]
    ColumnLine,
    DualLine,
    Pareto,
}

/// Computes descending category index order and cumulative percentage (`0.0..=100.0`) for Pareto.
fn compute_pareto_order_and_cum(values: &[f64], cat_count: usize) -> (Vec<usize>, Vec<f64>) {
    let mut order: Vec<usize> = (0..cat_count).collect();
    let val_at = |i: usize| -> f64 {
        values
            .get(i)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
            .max(0.0)
    };
    order.sort_by(|&a, &b| val_at(b).total_cmp(&val_at(a)));
    let total: f64 = order.iter().map(|&i| val_at(i)).sum();
    let mut running = 0.0_f64;
    let mut cum_pct = Vec::with_capacity(order.len());
    for &i in &order {
        running += val_at(i);
        let pct = if total > 1e-9 {
            (running / total * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        cum_pct.push(pct);
    }
    (order, cum_pct)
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
/// `DualAxes`). Supports `Grouped`/`Stacked` bars, `DualLine`, `Pareto` (auto-sorted descending
/// bars + cumulative `%` line + 80% reference line), and per-series `curve_mode` (`Step`/`Smooth`
/// mix). Strict `0-FPS` idle.
pub struct DualAxesChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    bar_series: Vec<BarSeries>,
    line_series: Vec<LineSeries>,
    annotations: Vec<ChartAnnotation>,
    bar_mode: DualAxesBarMode,
    mode: DualAxesMode,
    pareto: bool,
    left_title: Option<String>,
    right_title: Option<String>,
    left_unit: String,
    right_unit: String,
    crosshair: CrosshairMode,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    decimals: usize,
    height: f32,
    show_legend: bool,
    animate: ChartAnimate,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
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
            annotations: Vec::new(),
            bar_mode: DualAxesBarMode::Grouped,
            mode: DualAxesMode::ColumnLine,
            pareto: false,
            left_title: None,
            right_title: None,
            left_unit: String::new(),
            right_unit: String::new(),
            crosshair: CrosshairMode::XY,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            decimals: 1,
            height: 240.0,
            show_legend: true,
            animate: ChartAnimate::grow_in_x(),
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn bar_mode(mut self, mode: DualAxesBarMode) -> Self {
        self.bar_mode = mode;
        self
    }

    pub fn mode(mut self, mode: DualAxesMode) -> Self {
        self.mode = mode;
        self.pareto = mode == DualAxesMode::Pareto;
        self
    }

    pub fn pareto(mut self, enabled: bool) -> Self {
        self.pareto = enabled;
        self.mode = if enabled {
            DualAxesMode::Pareto
        } else if self.mode == DualAxesMode::Pareto {
            DualAxesMode::ColumnLine
        } else {
            self.mode
        };
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn annotation(mut self, annotation: ChartAnnotation) -> Self {
        self.annotations.push(annotation);
        self
    }

    pub fn annotations(mut self, annotations: Vec<ChartAnnotation>) -> Self {
        self.annotations.extend(annotations);
        self
    }

    pub fn crosshair(mut self, mode: CrosshairMode) -> Self {
        self.crosshair = mode;
        self
    }

    pub fn legend_position(mut self, position: ChartLegendPosition) -> Self {
        self.legend_position = position;
        self
    }

    pub fn interaction(mut self, interaction: ChartInteraction) -> Self {
        self.interaction = interaction;
        self
    }

    pub fn element_select(mut self, enabled: bool) -> Self {
        self.interaction.element_select = enabled;
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChartSelectEvent, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(chart_select_cb(f));
        self
    }

    pub fn on_select_rc(mut self, cb: ChartSelectFn) -> Self {
        self.on_select = Some(cb);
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
        self
    }

    pub fn default_selected(mut self, key: impl Into<String>) -> Self {
        self.default_selected = Some(key.into());
        self
    }

    pub fn default_tooltip(mut self, index: usize) -> Self {
        self.default_tooltip = Some(index);
        self
    }

    pub fn link_group(mut self, group: ChartLinkGroup) -> Self {
        self.link_group = Some(group);
        self
    }

    pub fn on_hover<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<ChartHoverEvent>, &mut Tx) + 'static,
    ) -> Self {
        self.on_hover = Some(chart_hover_cb(f));
        self
    }

    pub fn on_hover_rc(mut self, cb: ChartHoverFn) -> Self {
        self.on_hover = Some(cb);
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
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let eff_mode = if self.pareto {
            DualAxesMode::Pareto
        } else {
            self.mode
        };
        let is_pareto = eff_mode == DualAxesMode::Pareto;
        let is_dual_line = eff_mode == DualAxesMode::DualLine;
        let is_stacked_bars = self.bar_mode == DualAxesBarMode::Stacked && !is_dual_line;

        let mut ui = store
            .get::<DualAxesUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                let resolved = if def_sel.contains(':') {
                    def_sel.clone()
                } else if let Some(ci) = self.categories.iter().position(|c| c == def_sel)
                    && let Some(first_b) = self.bar_series.first()
                {
                    format!("b:{}:{ci}", first_b.id)
                } else {
                    def_sel.clone()
                };
                ui.selected_keys.insert(resolved);
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let enter_anim = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let raw_cat_count = self
            .categories
            .len()
            .max(self.bar_series.iter().map(|s| s.values.len()).max().unwrap_or(0))
            .max(self.line_series.iter().map(|s| s.values.len()).max().unwrap_or(0));

        // Optional Pareto descending sort + synthetic cumulative % line + 80% reference line
        let (order, pareto_cum_series): (Vec<usize>, Option<LineSeries>) = if is_pareto {
            let primary_vals = self
                .bar_series
                .first()
                .map(|s| s.values.as_slice())
                .unwrap_or(&[]);
            let (ord, cum) = compute_pareto_order_and_cum(primary_vals, raw_cat_count);
            let cum_line = LineSeries::new(
                "__pareto_cum",
                if is_zh { "累计占比" } else { "Cumulative %" },
                cum,
            )
            .color(theme.warning.base)
            .curve_mode(LineCurveMode::Smooth);
            (ord, Some(cum_line))
        } else {
            ((0..raw_cat_count).collect(), None)
        };
        let cat_count = order.len();
        let ordered_cats: Vec<String> = order
            .iter()
            .map(|&ci| self.categories.get(ci).cloned().unwrap_or_default())
            .collect();
        let reorder = |vals: &[f64]| -> Vec<f64> {
            order
                .iter()
                .map(|&ci| vals.get(ci).copied().unwrap_or(f64::NAN))
                .collect()
        };

        let bar_vis: Vec<(usize, &BarSeries, Color)> = self
            .bar_series
            .iter()
            .enumerate()
            .filter(|(_, s)| ui.legend.is_visible(&format!("b:{}", s.id), s.visible))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let line_color_offset = self.bar_series.len();
        let mut eff_right_lines: Vec<LineSeries> = Vec::with_capacity(self.line_series.len() + 1);
        let mut eff_left_lines: Vec<LineSeries> = Vec::new();
        if is_dual_line {
            if !self.bar_series.is_empty() {
                for (i, s) in self.bar_series.iter().enumerate() {
                    let ls = LineSeries::new(s.id.clone(), s.label.clone(), reorder(&s.values))
                        .color(s.color.unwrap_or(palette[i % palette.len()]))
                        .visible(s.visible);
                    eff_left_lines.push(ls);
                }
                for (i, s) in self.line_series.iter().enumerate() {
                    let mut ls = s.clone();
                    ls.values = reorder(&s.values);
                    if ls.color.is_none() {
                        ls.color = Some(palette[(line_color_offset + i) % palette.len()]);
                    }
                    eff_right_lines.push(ls);
                }
            } else {
                for (i, s) in self.line_series.iter().enumerate() {
                    let mut ls = s.clone();
                    ls.values = reorder(&s.values);
                    if ls.color.is_none() {
                        ls.color = Some(palette[i % palette.len()]);
                    }
                    if i == 0 {
                        eff_left_lines.push(ls);
                    } else {
                        eff_right_lines.push(ls);
                    }
                }
            }
        } else {
            for (i, s) in self.line_series.iter().enumerate() {
                let mut ls = s.clone();
                ls.values = reorder(&s.values);
                if ls.color.is_none() {
                    ls.color = Some(palette[(line_color_offset + i) % palette.len()]);
                }
                eff_right_lines.push(ls);
            }
            if let Some(cum) = pareto_cum_series {
                eff_right_lines.push(cum);
            }
        }

        let left_line_vis: Vec<(usize, &LineSeries, Color)> = eff_left_lines
            .iter()
            .enumerate()
            .filter(|(_, s)| ui.legend.is_visible(&format!("b:{}", s.id), s.visible))
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();
        let line_vis: Vec<(usize, &LineSeries, Color)> = eff_right_lines
            .iter()
            .enumerate()
            .filter(|(_, s)| ui.legend.is_visible(&format!("l:{}", s.id), s.visible))
            .map(|(i, s)| {
                (
                    i,
                    s,
                    s.color
                        .unwrap_or(palette[(line_color_offset + i) % palette.len()]),
                )
            })
            .collect();
        let eff_right_unit = if is_pareto && self.right_unit.is_empty() {
            "%".to_owned()
        } else {
            self.right_unit.clone()
        };

        // Left Y bounds (bars or left-axis lines in DualLine)
        let (l_lo, l_hi, l_step) = if is_dual_line {
            let mut l_min = f64::INFINITY;
            let mut l_max = f64::NEG_INFINITY;
            for &(_, s, _) in &left_line_vis {
                for &v in &s.values {
                    if v.is_finite() {
                        l_min = l_min.min(v);
                        l_max = l_max.max(v);
                    }
                }
            }
            if !l_min.is_finite() {
                l_min = 0.0;
                l_max = 100.0;
            }
            compute_nice_bounds(l_min, l_max, false, 4)
        } else {
            let mut l_max = 0.0_f64;
            if is_stacked_bars {
                for &ci in &order {
                    let sum: f64 = bar_vis
                        .iter()
                        .filter_map(|&(_, s, _)| s.values.get(ci).copied())
                        .filter(|v| v.is_finite() && *v > 0.0)
                        .sum();
                    l_max = l_max.max(sum);
                }
            } else {
                for &(_, s, _) in &bar_vis {
                    for &v in &s.values {
                        if v.is_finite() {
                            l_max = l_max.max(v.max(0.0));
                        }
                    }
                }
            }
            for ann in &self.annotations {
                if let ChartAnnotation::LineY { value, .. } = ann
                    && value.is_finite()
                {
                    l_max = l_max.max(*value);
                }
            }
            compute_nice_bounds(0.0, l_max.max(1.0), true, 4)
        };
        let l_span = (l_hi - l_lo).max(1e-6);

        // Right Y bounds (lines; forced 0..=100 for Pareto)
        let (r_lo, r_hi, r_step) = if is_pareto {
            (0.0, 100.0, 25.0)
        } else {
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
            compute_nice_bounds(r_min, r_max, false, 4)
        };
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
        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let local_hover = ui.hover_idx.filter(|&i| i < cat_count);
        let hover_idx = local_hover
            .or_else(|| {
                self.link_group
                    .as_ref()
                    .and_then(|lg| lg.resolve_index(&ordered_cats))
            })
            .or_else(|| {
                if !ui.tooltip_dismissed {
                    self.default_tooltip.filter(|&i| i < cat_count)
                } else {
                    None
                }
            });
        let focused = ui.legend.hovered_id.as_deref();
        let has_sel = !ui.selected_keys.is_empty();

        // Precompute overlay annotation badges
        let ann_layout_ov = AnnotationLayout::categorical(0.0, pad_top, plot_w, inner_h, cat_count, l_lo, l_hi, true);
        let (_, mut ann_badges) = paint_annotations(Shape::new(), &self.annotations, ann_layout_ov, theme);
        if is_pareto {
            let py_80 = pad_top + inner_h * (1.0 - 0.80_f32);
            ann_badges.push(super::plot_kit::AnnotationBadge {
                x: plot_w - 4.0,
                y: (py_80 - 18.0).max(pad_top + 2.0),
                text: "80%".into(),
                color: theme.error.base,
                filled: false,
                align_right: true,
            });
        }

        // Precompute dual-axis synced crosshair capsule badges (X + left Y + right Y!)
        let x_badge_lbl = hover_idx.and_then(|hi| ordered_cats.get(hi).cloned());
        let y_frac_opt = ui
            .hover_y
            .map(|hy| (1.0 - (hy - pad_top) / inner_h).clamp(0.0, 1.0) as f64);
        let left_badge_lbl = y_frac_opt.map(|f| {
            format!("{}{}", format_chart_number(l_lo + f * l_span, self.decimals), self.left_unit)
        });
        let right_badge_lbl = y_frac_opt.map(|f| {
            format!("{}{}", format_chart_number(r_lo + f * r_span, self.decimals), eff_right_unit)
        });
        let (_, ch_badges) = if let Some(hi) = hover_idx {
            paint_axis_crosshair(
                Shape::new(),
                &CrosshairSpec {
                    mode: self.crosshair,
                    x_px: Some((hi as f32 + 0.5) * slot_w),
                    y_px: ui.hover_y,
                    bounds: [0.0, pad_top, plot_w, inner_h],
                    x_label: x_badge_lbl.as_deref(),
                    y_left_label: left_badge_lbl.as_deref(),
                    y_right_label: right_badge_lbl.as_deref(),
                },
                theme,
            )
        } else {
            (Shape::new(), Vec::new())
        };

        let draw_bars: Vec<(String, Color, Vec<f64>)> = bar_vis
            .iter()
            .map(|&(_, s, c)| (s.id.clone(), c, reorder(&s.values)))
            .collect();
        type DualLineDrawSpec = (String, Color, f32, bool, bool, LineCurveMode, Vec<f64>);
        let draw_left_lines: Vec<DualLineDrawSpec> = left_line_vis
            .iter()
            .map(|&(_, s, c)| {
                (
                    s.id.clone(),
                    c,
                    s.stroke_width,
                    s.dashed,
                    s.connect_nulls,
                    s.curve_mode.unwrap_or(LineCurveMode::Smooth),
                    s.values.clone(),
                )
            })
            .collect();
        let draw_lines: Vec<DualLineDrawSpec> = line_vis
            .iter()
            .map(|&(_, s, c)| {
                (
                    s.id.clone(),
                    c,
                    s.stroke_width,
                    s.dashed,
                    s.connect_nulls,
                    s.curve_mode.unwrap_or(LineCurveMode::Smooth),
                    s.values.clone(),
                )
            })
            .collect();
        let draw_anns = self.annotations.clone();
        let draw_theme = theme.clone();
        let draw_selected = ui.selected_keys.clone();
        let draw_focused = ui.legend.hovered_id.clone();
        let draw_hover_y = ui.hover_y;
        let draw_crosshair = self.crosshair;
        let draw_crosshair_c = if theme.dark {
            Color::WHITE.alpha(0.28)
        } else {
            Color::BLACK.alpha(0.22)
        };
        let draw_cats_snap = ordered_cats.clone();

        let grid_theme = draw_theme.clone();
        let grid_anns = draw_anns.clone();
        let pareto_ref_c = theme.error.base.alpha(0.85);
        let grid_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let sw_slot = if cat_count > 0 { cw / cat_count as f32 } else { cw };
            let mut shape = Shape::with_capacity(16);
            let mut gv = l_lo;
            let mut guard = 0usize;
            while gv <= l_hi + l_step * 0.01 && guard < 12 {
                let py = pad_top + ih * (1.0 - ((gv - l_lo) / l_span).clamp(0.0, 1.0) as f32);
                shape = shape.segment(
                    [0.0, py],
                    [cw, py],
                    1.0,
                    LineCap::Butt,
                    if (gv - l_lo).abs() < 1e-6 { grid_theme.color_border } else { grid_theme.color_split },
                );
                gv += l_step;
                guard += 1;
            }
            if is_pareto {
                let py_80 = pad_top + ih * (1.0 - 0.80_f32);
                shape = paint_dashed_segment(shape, [0.0, py_80], [cw, py_80], 1.25, [6.0, 4.0], pareto_ref_c);
            }
            let layout = AnnotationLayout::categorical(0.0, pad_top, cw, ih, cat_count, l_lo, l_hi, true);
            let (s_ann, _) = paint_annotations(shape, &grid_anns, layout, &grid_theme);
            shape = s_ann;
            if let Some(hi) = hover_idx {
                let hx = hi as f32 * sw_slot;
                shape = shape.fill(
                    vec![[hx, pad_top], [hx + sw_slot, pad_top], [hx + sw_slot, pad_top + ih], [hx, pad_top + ih]],
                    chart_hover_band(&grid_theme),
                );
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

        let data_bars = draw_bars;
        let data_left_lines = draw_left_lines.clone();
        let data_lines = draw_lines.clone();
        let data_selected = draw_selected.clone();
        let data_focused = draw_focused.clone();
        let data_theme = draw_theme.clone();
        let data_cats = draw_cats_snap.clone();
        let data_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let sw_slot = if cat_count > 0 { cw / cat_count as f32 } else { cw };
            let mut shape = Shape::with_capacity(32);
            let eff_hl = if data_focused.is_some() {
                HighlightMode::ByColor
            } else {
                hl_mode
            };
            let ring_center = if data_theme.dark { bg } else { Color::WHITE };

            if is_dual_line {
                for (sid, c, sw_base, dashed, connect_nulls, curve_mode, vals) in &data_left_lines {
                    let lid = format!("b:{sid}");
                    let is_foc = data_focused.as_deref() == Some(lid.as_str());
                    let line_sel = data_selected
                        .iter()
                        .any(|k| k.starts_with(&format!("{lid}:")) || k == &lid || k == sid);
                    let tok = resolve_state_token(
                        line_sel,
                        has_sel,
                        is_foc,
                        data_focused.is_some(),
                        eff_hl,
                    );
                    let l_alpha = if data_focused.is_some() && !is_foc {
                        state_style.inactive_opacity
                    } else {
                        tok.opacity(&state_style)
                    };
                    let lc = c.alpha(l_alpha);
                    let sw = if is_foc { sw_base + state_style.active_stroke_boost } else { *sw_base };
                    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
                    let mut cur: Vec<[f32; 2]> = Vec::new();
                    for (i, &v) in vals.iter().enumerate().take(cat_count) {
                        if v.is_finite() {
                            let px = (i as f32 + 0.5) * sw_slot;
                            let py = pad_top + ih * (1.0 - ((v - l_lo) / l_span).clamp(0.0, 1.0) as f32);
                            cur.push([px, py]);
                        } else if !*connect_nulls && !cur.is_empty() {
                            runs.push(std::mem::take(&mut cur));
                        }
                    }
                    if !cur.is_empty() {
                        runs.push(cur);
                    }
                    for pts in runs {
                        let draw_pts = interpolate_line_pts(&pts, *curve_mode);
                        if draw_pts.len() >= 2 {
                            if *dashed {
                                for win in draw_pts.windows(2) {
                                    shape = paint_dashed_segment(shape, win[0], win[1], sw, [5.0, 4.0], lc);
                                }
                            } else {
                                shape = shape.stroke(draw_pts, sw, lc);
                            }
                        }
                        for &[px, py] in &pts {
                            shape = paint_disc(shape, px, py, 3.2, lc);
                            shape = paint_disc(shape, px, py, 1.6, ring_center);
                        }
                    }
                }
            } else if is_stacked_bars {
                for ci in 0..cat_count {
                    let cat_s = data_cats.get(ci).map(String::as_str).unwrap_or("");
                    let cx_slot = (ci as f32 + 0.5) * sw_slot;
                    let bw = (sw_slot * 0.52).clamp(10.0, 46.0);
                    let bx = cx_slot - bw * 0.5;
                    let mut running = 0.0_f64;
                    let last_pos_bi = data_bars
                        .iter()
                        .enumerate()
                        .filter(|(_, (_, _, vals))| vals.get(ci).copied().unwrap_or(0.0) > 0.0)
                        .map(|(bi, _)| bi)
                        .next_back();
                    for (bi, (sid, c, vals)) in data_bars.iter().enumerate() {
                        let val = vals.get(ci).copied().unwrap_or(0.0);
                        if !val.is_finite() || val <= 0.0 {
                            continue;
                        }
                        let y_bot = pad_top + ih * (1.0 - (running / l_span).clamp(0.0, 1.0) as f32);
                        running += val;
                        let y_top = pad_top + ih * (1.0 - (running / l_span).clamp(0.0, 1.0) as f32);
                        let bh = (y_bot - y_top).max(0.5);
                        let lid = format!("b:{sid}");
                        let skey = format!("{lid}:{ci}");
                        let is_sel = data_selected.contains(&skey)
                            || data_selected.contains(&format!("{sid}:{ci}"))
                            || (!cat_s.is_empty() && data_selected.contains(cat_s));
                        let is_foc = data_focused.as_deref() == Some(lid.as_str());
                        let is_hov = hover_idx == Some(ci);
                        let tok = resolve_state_token(
                            is_sel,
                            has_sel,
                            is_foc || is_hov,
                            hover_idx.is_some() || data_focused.is_some(),
                            eff_hl,
                        );
                        let alpha = if data_focused.is_some() && !is_foc {
                            state_style.inactive_opacity
                        } else if matches!(tok, ElementStateToken::Default | ElementStateToken::Active) {
                            0.90
                        } else {
                            tok.opacity(&state_style)
                        };
                        let fill_c = if is_hov || is_sel {
                            mix(Color::WHITE, *c, 0.10)
                        } else {
                            *c
                        };
                        let rad = if last_pos_bi == Some(bi) {
                            3.0_f32.min(bw * 0.5).min(bh * 0.5)
                        } else {
                            0.0
                        };
                        let poly = rounded_corners_poly([bx, y_top, bw, bh], [rad, rad, 0.0, 0.0]);
                        shape = shape.fill(poly.clone(), fill_c.alpha(alpha));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly,
                                true,
                                state_style.selected_border_width,
                                LineCap::Round,
                                if data_theme.dark { Color::WHITE.alpha(0.85) } else { Color::BLACK.alpha(0.65) },
                            );
                        }
                    }
                }
            } else {
                let nb = data_bars.len().max(1);
                for ci in 0..cat_count {
                    let cat_s = data_cats.get(ci).map(String::as_str).unwrap_or("");
                    let cx_slot = (ci as f32 + 0.5) * sw_slot;
                    let group_w = (sw_slot * 0.58).clamp(8.0, (nb as f32) * 32.0);
                    let gap = if nb > 1 { 3.0_f32 } else { 0.0 };
                    let bw = ((group_w - gap * (nb as f32 - 1.0)) / nb as f32).max(4.0);
                    let start_x = cx_slot - (bw * nb as f32 + gap * (nb as f32 - 1.0)) * 0.5;
                    for (bi, (sid, c, vals)) in data_bars.iter().enumerate() {
                        let val = vals.get(ci).copied().unwrap_or(0.0).max(0.0);
                        let bh = (val / l_span).clamp(0.0, 1.0) as f32 * ih;
                        if bh < 0.5 {
                            continue;
                        }
                        let lid = format!("b:{sid}");
                        let skey = format!("{lid}:{ci}");
                        let is_sel = data_selected.contains(&skey)
                            || data_selected.contains(&format!("{sid}:{ci}"))
                            || (!cat_s.is_empty() && data_selected.contains(cat_s));
                        let is_foc = data_focused.as_deref() == Some(lid.as_str());
                        let is_hov = hover_idx == Some(ci);
                        let tok = resolve_state_token(
                            is_sel,
                            has_sel,
                            is_foc || is_hov,
                            hover_idx.is_some() || data_focused.is_some(),
                            eff_hl,
                        );
                        let alpha = if data_focused.is_some() && !is_foc {
                            state_style.inactive_opacity
                        } else if matches!(tok, ElementStateToken::Default | ElementStateToken::Active) {
                            0.90
                        } else {
                            tok.opacity(&state_style)
                        };
                        let fill_c = if is_hov || is_sel {
                            mix(Color::WHITE, *c, 0.10)
                        } else {
                            *c
                        };
                        let bx = start_x + bi as f32 * (bw + gap);
                        let by = pad_top + ih - bh;
                        let rad = 3.0_f32.min(bw * 0.5).min(bh * 0.5);
                        let poly = rounded_corners_poly([bx, by, bw, bh], [rad, rad, 0.0, 0.0]);
                        shape = shape.fill(poly.clone(), fill_c.alpha(alpha));
                        if is_sel {
                            shape = shape.stroke_with(
                                poly.clone(),
                                true,
                                3.0,
                                LineCap::Round,
                                c.alpha(0.30),
                            );
                            shape = shape.stroke_with(
                                poly,
                                true,
                                state_style.selected_border_width,
                                LineCap::Round,
                                if data_theme.dark { Color::WHITE.alpha(0.85) } else { Color::BLACK.alpha(0.65) },
                            );
                        }
                    }
                }
            }

            for (sid, c, sw_base, dashed, connect_nulls, curve_mode, vals) in &data_lines {
                let lid = format!("l:{sid}");
                let is_foc = data_focused.as_deref() == Some(lid.as_str());
                let line_sel = data_selected
                    .iter()
                    .any(|k| k.starts_with(&format!("{lid}:")) || k == &lid || k == sid);
                let tok = resolve_state_token(
                    line_sel,
                    has_sel,
                    is_foc,
                    data_focused.is_some(),
                    eff_hl,
                );
                let l_alpha = if data_focused.is_some() && !is_foc {
                    state_style.inactive_opacity
                } else {
                    tok.opacity(&state_style)
                };
                let lc = c.alpha(l_alpha);
                let sw = if is_foc { sw_base + state_style.active_stroke_boost } else { *sw_base };
                let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
                let mut cur: Vec<[f32; 2]> = Vec::new();
                for (i, &v) in vals.iter().enumerate().take(cat_count) {
                    if v.is_finite() {
                        let px = (i as f32 + 0.5) * sw_slot;
                        let py = pad_top + ih * (1.0 - ((v - r_lo) / r_span).clamp(0.0, 1.0) as f32);
                        cur.push([px, py]);
                    } else if !*connect_nulls && !cur.is_empty() {
                        runs.push(std::mem::take(&mut cur));
                    }
                }
                if !cur.is_empty() {
                    runs.push(cur);
                }
                for pts in runs {
                    let draw_pts = interpolate_line_pts(&pts, *curve_mode);
                    if draw_pts.len() >= 2 {
                        if *dashed {
                            for win in draw_pts.windows(2) {
                                shape = paint_dashed_segment(shape, win[0], win[1], sw, [5.0, 4.0], lc);
                            }
                        } else {
                            shape = shape.stroke(draw_pts, sw, lc);
                        }
                    }
                    for &[px, py] in &pts {
                        shape = paint_disc(shape, px, py, 3.2, lc);
                        shape = paint_disc(shape, px, py, 1.6, ring_center);
                    }
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();
        let revealed_data = enter_anim.wrap_plot(&self.key, data_canvas);

        let overlay_lines_left = draw_left_lines.clone();
        let overlay_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
            let cw = sz[0].max(16.0);
            let ch = sz[1].max(16.0);
            let ih = (ch - pad_top - pad_bot).max(16.0);
            let sw_slot = if cat_count > 0 { cw / cat_count as f32 } else { cw };
            let mut shape = Shape::with_capacity(12);
            if let Some(hi) = hover_idx {
                let hx = (hi as f32 + 0.5) * sw_slot;
                if matches!(draw_crosshair, CrosshairMode::X | CrosshairMode::XY) {
                    shape = shape.segment(
                        [hx, pad_top],
                        [hx, pad_top + ih],
                        1.0,
                        LineCap::Butt,
                        draw_crosshair_c,
                    );
                }
                if matches!(draw_crosshair, CrosshairMode::Y | CrosshairMode::XY)
                    && let Some(hy) = draw_hover_y
                {
                    let clamped_y = hy.clamp(pad_top, pad_top + ih);
                    shape = shape.segment(
                        [0.0, clamped_y],
                        [cw, clamped_y],
                        1.0,
                        LineCap::Butt,
                        draw_crosshair_c,
                    );
                }
                let ring_center = if draw_theme.dark { bg } else { Color::WHITE };
                if is_dual_line {
                    for (sid, c, _, _, _, _, vals) in &overlay_lines_left {
                        let lid = format!("b:{sid}");
                        let is_foc = draw_focused.as_deref() == Some(lid.as_str());
                        let l_alpha = if draw_focused.is_some() && !is_foc {
                            state_style.inactive_opacity
                        } else {
                            1.0
                        };
                        if let Some(&v) = vals.get(hi)
                            && v.is_finite()
                        {
                            let py = pad_top + ih * (1.0 - ((v - l_lo) / l_span).clamp(0.0, 1.0) as f32);
                            let lc = c.alpha(l_alpha);
                            shape = paint_disc(shape, hx, py, 8.0, lc.alpha(0.22));
                            shape = paint_disc(shape, hx, py, 6.5, ring_center);
                            shape = paint_disc(shape, hx, py, 4.5, lc);
                        }
                    }
                }
                for (sid, c, _, _, _, _, vals) in &draw_lines {
                    let lid = format!("l:{sid}");
                    let is_foc = draw_focused.as_deref() == Some(lid.as_str());
                    let l_alpha = if draw_focused.is_some() && !is_foc {
                        state_style.inactive_opacity
                    } else {
                        1.0
                    };
                    if let Some(&v) = vals.get(hi)
                        && v.is_finite()
                    {
                        let py = pad_top + ih * (1.0 - ((v - r_lo) / r_span).clamp(0.0, 1.0) as f32);
                        let lc = c.alpha(l_alpha);
                        shape = paint_disc(shape, hx, py, 8.0, lc.alpha(0.22));
                        shape = paint_disc(shape, hx, py, 6.5, ring_center);
                        shape = paint_disc(shape, hx, py, 4.5, lc);
                    }
                }
            }
            shape
        })
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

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

        let left_axis = build_y_col(l_lo, l_hi, l_step, &self.left_unit, true);
        let right_axis = build_y_col(r_lo, r_hi, r_step, &eff_right_unit, false);

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let (st_dn, sc_dn, k_dn) = (store.clone(), scope.clone(), self.key.clone());
        let enable_select = self.interaction.element_select;
        let multi = self.interaction.multi_select;
        let on_sel = self.on_select.clone();
        let pick_cats = ordered_cats.clone();
        let pick_bars: Vec<(String, Vec<f64>)> = if is_dual_line {
            left_line_vis
                .iter()
                .map(|&(_, s, _)| (s.id.clone(), s.values.clone()))
                .collect()
        } else {
            bar_vis
                .iter()
                .map(|&(_, s, _)| (s.id.clone(), reorder(&s.values)))
                .collect()
        };
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_cats = ordered_cats.clone();
        let hov_first_sid = pick_bars.first().map(|(id, _)| id.clone());
        let hov_first_vals = pick_bars.first().map(|(_, v)| v.clone());

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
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
                move |sa, ev: PointerEvent, tx| {
                    if cat_count == 0 {
                        return;
                    }
                    let idx = nearest_band_index(ev.x.clamp(0.0, ev.w.max(1.0)), cat_count, 0.0, ev.w.max(1.0))
                        .unwrap_or(0);
                    let want_y = matches!(self.crosshair, CrosshairMode::Y | CrosshairMode::XY);
                    let cur = st_mv
                        .get::<DualAxesUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let next_y = if want_y { Some(ev.y) } else { None };
                    let changed_idx = cur.hover_idx != Some(idx);
                    if changed_idx || (want_y && cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 2.5)) {
                        st_mv.update(&sc_mv, &k_mv, DualAxesUiState::default, |u| {
                            u.hover_idx = Some(idx);
                            u.hover_y = next_y;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_idx {
                        let cat = hov_cats.get(idx).cloned().unwrap_or_default();
                        let val = hov_first_vals.as_ref().and_then(|v| v.get(idx).copied());
                        if let Some(ref lg) = lg_mv {
                            lg.set(Some(ChartLinkFocus {
                                source_chart: k_mv.clone(),
                                index: idx,
                                category: cat.clone(),
                                series_id: hov_first_sid.clone(),
                                value: val,
                            }));
                        }
                        if let Some(ref cb) = on_hov_mv {
                            cb(
                                sa,
                                Some(ChartHoverEvent {
                                    chart_key: k_mv.clone(),
                                    series_id: hov_first_sid.clone(),
                                    category: cat,
                                    index: idx,
                                    value: val,
                                }),
                                tx,
                            );
                        }
                    }
                },
            ))
            .on_drag_handler(DragHandler::from_erased(
                move |sa, d: &mut Drag, tx: &mut Tx| {
                    if !enable_select || d.phase != Phase::Down || cat_count == 0 || pick_bars.is_empty() {
                        return;
                    }
                    let ci = nearest_band_index(d.x.clamp(0.0, d.w.max(1.0)), cat_count, 0.0, d.w.max(1.0))
                        .unwrap_or(0);
                    let (ref sid, ref vals) = pick_bars[0];
                    let v = vals.get(ci).copied().unwrap_or(0.0);
                    let additive = d.press_mods.shift || d.press_mods.ctrl || d.press_mods.cmd;
                    let skey = format!("b:{sid}:{ci}");
                    st_dn.update(&sc_dn, &k_dn, DualAxesUiState::default, |u| {
                        toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                    });
                    if let Some(ref cb) = on_sel {
                        let cat = pick_cats.get(ci).cloned().unwrap_or_default();
                        cb(sa, ChartSelectEvent::new(sid.clone(), cat, ci, v), tx);
                    }
                },
            ))
            .on_hover_change_handler(BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<DualAxesUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_idx.is_some() || cur.hover_y.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, DualAxesUiState::default, |u| {
                            u.hover_idx = None;
                            u.hover_y = None;
                            u.tooltip_dismissed = true;
                        });
                    }
                    if let Some(ref lg) = lg_ex {
                        lg.clear_from(&k_ex);
                    }
                    if let Some(ref cb) = on_hov_ex {
                        cb(sa, None, tx);
                    }
                }
            }))
            .child(grid_canvas)
            .child(revealed_data)
            .child(overlay_canvas);

        for badge_el in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
            plot_box = plot_box.child(badge_el);
        }
        for ch_el in ch_badges {
            plot_box = plot_box.child(ch_el);
        }

        let tip_content = hover_idx.map(|hi| {
            let cat_lbl = ordered_cats
                .get(hi)
                .cloned()
                .unwrap_or_else(|| format!("#{}", hi + 1));
            let mut rows = Vec::with_capacity(bar_vis.len() + left_line_vis.len() + line_vis.len());
            if is_dual_line {
                for &(_, s, c) in &left_line_vis {
                    if let Some(&v) = s.values.get(hi)
                        && v.is_finite()
                    {
                        rows.push(ChartTooltipRow::new(
                            s.label.clone(),
                            format!("{}{}", format_chart_number(v, self.decimals), self.left_unit),
                            Some(c),
                        ));
                    }
                }
            } else {
                for &(_, s, c) in &bar_vis {
                    let orig_i = order[hi];
                    if let Some(&v) = s.values.get(orig_i)
                        && v.is_finite()
                    {
                        rows.push(ChartTooltipRow::new(
                            s.label.clone(),
                            format!("{}{}", format_chart_number(v, self.decimals), self.left_unit),
                            Some(c),
                        ));
                    }
                }
            }
            for &(_, s, c) in &line_vis {
                if let Some(&v) = s.values.get(hi)
                    && v.is_finite()
                {
                    rows.push(ChartTooltipRow::new(
                        s.label.clone(),
                        format!("{}{}", format_chart_number(v, self.decimals), eff_right_unit),
                        Some(c),
                    ));
                }
            }
            let slot_center_x = (hi as f32 + 0.5) * slot_w;
            let anchor_y = ui.hover_y.unwrap_or(plot_h * 0.35);
            (cat_lbl, rows, [slot_center_x, anchor_y])
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
        let tip = self.parts.apply_part(DualAxesPart::Tooltip, tip, theme);
        let plot_host = el()
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .child(plot_box)
            .child(tip);

        let plot_box = self.parts.apply_part(DualAxesPart::Plot, plot_host, theme);

        let x_cats = row().w_full().pl(48.0).pr(48.0).children(
            (0..cat_count).map(|ci| {
                el().grow(1.0).min_w(0.0).center().child(
                    text(ordered_cats.get(ci).cloned().unwrap_or_default())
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

        let body = col()
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .child(left_axis)
                    .child(plot_box)
                    .child(right_axis),
            )
            .child(x_cats);

        let legend_el = if self.show_legend && (!self.bar_series.is_empty() || !eff_left_lines.is_empty() || !eff_right_lines.is_empty()) {
            let mut entries = Vec::with_capacity(self.bar_series.len() + eff_left_lines.len() + eff_right_lines.len());
            if is_dual_line {
                for (i, s) in eff_left_lines.iter().enumerate() {
                    let id = format!("b:{}", s.id);
                    entries.push(ChartLegendEntry {
                        focused: focused == Some(id.as_str()),
                        dimmed: focused.is_some() && focused != Some(id.as_str()),
                        visible: ui.legend.is_visible(&id, s.visible),
                        id,
                        label: s.label.clone(),
                        color: s.color.unwrap_or(palette[i % palette.len()]),
                        suffix: None,
                        marker: if s.dashed { LegendMarkerKind::Dash } else { LegendMarkerKind::Line },
                    });
                }
            } else {
                for (i, s) in self.bar_series.iter().enumerate() {
                    let id = format!("b:{}", s.id);
                    entries.push(ChartLegendEntry {
                        focused: focused == Some(id.as_str()),
                        dimmed: focused.is_some() && focused != Some(id.as_str()),
                        visible: ui.legend.is_visible(&id, s.visible),
                        id,
                        label: s.label.clone(),
                        color: s.color.unwrap_or(palette[i % palette.len()]),
                        suffix: None,
                        marker: LegendMarkerKind::Square,
                    });
                }
            }
            for (i, s) in eff_right_lines.iter().enumerate() {
                let id = format!("l:{}", s.id);
                entries.push(ChartLegendEntry {
                    focused: focused == Some(id.as_str()),
                    dimmed: focused.is_some() && focused != Some(id.as_str()),
                    visible: ui.legend.is_visible(&id, s.visible),
                    id,
                    label: s.label.clone(),
                    color: s
                        .color
                        .unwrap_or(palette[(line_color_offset + i) % palette.len()]),
                    suffix: None,
                    marker: if s.dashed {
                        LegendMarkerKind::Dash
                    } else {
                        LegendMarkerKind::Line
                    },
                });
            }
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let legend = build_positioned_legend(
                &self.key,
                entries,
                self.legend_position,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |_, id, shift, tx| {
                    st_t.update(&sc_t, &k_t, DualAxesUiState::default, |u| {
                        u.legend.toggle_click(&id, shift, tx.t);
                    });
                }),
                Rc::new(move |_, id, tx| {
                    st_d.update(&sc_d, &k_d, DualAxesUiState::default, |u| {
                        u.legend.toggle_double_click(&id, tx.t);
                    });
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<DualAxesUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, DualAxesUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(DualAxesPart::Legend, legend, theme))
        } else {
            None
        };

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(wrap_chart_with_legend(
                Some(header),
                body,
                legend_el,
                self.legend_position,
            ));

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn builds_dual_axes_with_synced_crosshair_and_annotations() {
        let cats = vec!["Q1", "Q2", "Q3", "Q4"].into_iter().map(String::from).collect::<Vec<_>>();
        let bars = vec![BarSeries::new("rev", "Rev", vec![120.0, 150.0, 138.0, 190.0])];
        let lines = vec![LineSeries::new("m", "Margin", vec![28.0, 32.0, 30.0, 36.0])];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = DualAxesChart::new("da-t", cats.clone(), bars.clone(), lines.clone())
                .annotation(ChartAnnotation::line_y_labeled(160.0, "Target"))
                .crosshair(CrosshairMode::XY)
                .element_select(true)
                .legend_position(ChartLegendPosition::Top)
                .build(&cx);
        }
    }

    #[test]
    fn pareto_sorting_and_dual_axes_modes_build_cleanly() {
        let (order, cum) = compute_pareto_order_and_cum(&[20.0, 50.0, 10.0, 20.0], 4);
        assert_eq!(order, vec![1, 0, 3, 2]);
        assert!((cum[0] - 50.0).abs() < 1e-6);
        assert!((cum[1] - 70.0).abs() < 1e-6);
        assert!((cum[2] - 90.0).abs() < 1e-6);
        assert!((cum[3] - 100.0).abs() < 1e-6);

        let cats: Vec<String> = ["A", "B", "C", "D"].into_iter().map(String::from).collect();
        let bars = vec![
            BarSeries::new("b1", "B1", vec![40.0, 90.0, 25.0, 55.0]),
            BarSeries::new("b2", "B2", vec![15.0, 20.0, 12.0, 18.0]),
        ];
        let lines = vec![
            LineSeries::new("l1", "Smooth", vec![22.0, 35.0, 28.0, 42.0]).curve_mode(LineCurveMode::Smooth),
            LineSeries::new("l2", "Step", vec![10.0, 18.0, 14.0, 24.0]).curve_mode(LineCurveMode::Step),
        ];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = DualAxesChart::new("da-stk", cats.clone(), bars.clone(), lines.clone())
                .bar_mode(DualAxesBarMode::Stacked)
                .default_tooltip(2)
                .build(&cx);
            let _ = DualAxesChart::new("da-dl", cats.clone(), vec![], lines.clone())
                .mode(DualAxesMode::DualLine)
                .build(&cx);
            let _ = DualAxesChart::new("da-par", cats.clone(), bars.clone(), vec![])
                .pareto(true)
                .build(&cx);
        }
    }
}
