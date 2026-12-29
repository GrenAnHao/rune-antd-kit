//! Vertical & horizontal grouped/stacked/100%-stacked/range [`BarChart`] (with [`ColumnChart`]
//! alias), background track bars, ascending/descending category sort toggle, rounded caps,
//! declarative [`ChartAnnotation`]s, collision-free data labels, `BrushX` X-range zoom, element
//! selection callbacks, positioned legend with Shift/double-click solo isolation, and opaque
//! tooltip card. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::mix;
use rune::{
    Color, El, LineCap, PointerEvent, PointerHandler, Shadow, Shape, StateAccess, TextStyle, Tx,
    TxHandler, col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button, rounded_corners_poly,
};
use super::plot_kit::{
    AnnotationLayout, ChartAnimate, ChartAnnotation, ChartHoverEvent, ChartHoverFn,
    ChartInteraction, ChartLegendPosition, ChartLinkFocus, ChartLinkGroup, ChartSelectEvent,
    ChartSelectFn, DataLabelPlacement, HighlightMode, LabelCandidate,
    LegendFilterState, attach_brush_x, build_brush_x_overlay, build_positioned_legend,
    chart_enter_progress, chart_hover_cb, chart_select_cb, estimate_label_size, nearest_band_index,
    paint_annotations, paint_brush_band, place_non_overlapping_labels, read_brush_x,
    render_annotation_badges, render_gliding_tooltip_placed, render_placed_labels,
    resolve_state_token, toggle_selection_key, wrap_chart_with_legend, write_brush_x,
};
use super::slider::{ChartSlider, ChartSliderRange};
use super::theme::{
    chart_hover_band, chart_palette_10, chart_recessed, chart_surface, compute_nice_bounds,
    ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Ant Design Charts alias for vertical/horizontal [`BarChart`].
pub type ColumnChart = BarChart;

/// Axis direction for [`BarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// Series stacking / layout mode for [`BarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarLayoutMode {
    #[default]
    Grouped,
    Stacked,
    StackedPercent,
    /// Floating `[low, high]` interval bars (`RangeColumn` / `RangeBar`).
    Range,
}

/// Category sorting mode for [`BarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarSortOrder {
    #[default]
    None,
    Asc,
    Desc,
}

/// One data series plotted by [`BarChart`].
#[derive(Clone, Debug)]
pub struct BarSeries {
    pub id: String,
    pub label: String,
    pub values: Vec<f64>,
    /// Optional lower bounds paired with `values` when plotting [`BarLayoutMode::Range`].
    pub low_values: Option<Vec<f64>>,
    /// Optional stack group key enabling Grouped+Stacked columns (series sharing the same
    /// group name stack together within each category while distinct groups sit side-by-side).
    pub stack_group: Option<String>,
    pub color: Option<Color>,
    pub visible: bool,
}

impl BarSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values,
            low_values: None,
            stack_group: None,
            color: None,
            visible: true,
        }
    }

    /// Creates a floating interval series for [`BarLayoutMode::Range`] (`RangeColumn`/`RangeBar`).
    pub fn range(
        id: impl Into<String>,
        label: impl Into<String>,
        low_values: Vec<f64>,
        high_values: Vec<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values: high_values,
            low_values: Some(low_values),
            stack_group: None,
            color: None,
            visible: true,
        }
    }

    /// Creates a Gantt / timeline interval series (`[starts, ends]`) for [`BarLayoutMode::Range`].
    pub fn gantt(
        id: impl Into<String>,
        label: impl Into<String>,
        starts: Vec<f64>,
        ends: Vec<f64>,
    ) -> Self {
        Self::range(id, label, starts, ends)
    }

    /// Assigns this series to a named stack group for Grouped+Stacked column charts.
    pub fn stack_group(mut self, group: impl Into<String>) -> Self {
        self.stack_group = Some(group.into());
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    fn bounds_at(&self, ci: usize) -> (f64, f64) {
        let hi = self.values.get(ci).copied().unwrap_or(0.0);
        let lo = self
            .low_values
            .as_ref()
            .and_then(|v| v.get(ci).copied())
            .unwrap_or(0.0);
        let a = if lo.is_finite() { lo } else { 0.0 };
        let b = if hi.is_finite() { hi } else { 0.0 };
        (a.min(b), a.max(b))
    }
}

fn partition_stack_groups(
    visible: &[(usize, &BarSeries, Color)],
    mode: BarLayoutMode,
) -> Vec<Vec<usize>> {
    let mut groups: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
    let is_stacked_mode = matches!(mode, BarLayoutMode::Stacked | BarLayoutMode::StackedPercent);
    for (vi, &(_, s, _)) in visible.iter().enumerate() {
        let key = s.stack_group.as_deref();
        if let Some(g) = key {
            if let Some(entry) = groups.iter_mut().find(|(k, _)| *k == Some(g)) {
                entry.1.push(vi);
            } else {
                groups.push((Some(g), vec![vi]));
            }
        } else if is_stacked_mode {
            if let Some(entry) = groups.iter_mut().find(|(k, _)| k.is_none()) {
                entry.1.push(vi);
            } else {
                groups.push((None, vec![vi]));
            }
        } else {
            groups.push((None, vec![vi]));
        }
    }
    groups.into_iter().map(|(_, idxs)| idxs).collect()
}

#[allow(clippy::too_many_arguments)]
fn paint_isometric_prism(
    mut shape: Shape,
    bx: f32,
    by: f32,
    bw: f32,
    bh: f32,
    dx: f32,
    dy: f32,
    front_c: Color,
    alpha: f32,
) -> Shape {
    let top_c = mix(Color::WHITE, front_c, 0.28).alpha(alpha);
    let side_c = mix(Color::BLACK, front_c, 0.24).alpha(alpha);
    shape = shape.fill(
        vec![[bx, by], [bx + bw, by], [bx + bw, by + bh], [bx, by + bh]],
        front_c.alpha(alpha),
    );
    shape = shape.fill(
        vec![[bx, by], [bx + dx, by - dy], [bx + bw + dx, by - dy], [bx + bw, by]],
        top_c,
    );
    shape = shape.fill(
        vec![
            [bx + bw, by],
            [bx + bw + dx, by - dy],
            [bx + bw + dx, by + bh - dy],
            [bx + bw, by + bh],
        ],
        side_c,
    );
    shape
}

#[derive(Clone, Debug, Default)]
struct BarChartUiState {
    legend: LegendFilterState,
    selected_keys: HashSet<String>,
    selected_initialized: bool,
    tooltip_dismissed: bool,
    mode_override: Option<BarLayoutMode>,
    orient_override: Option<BarOrientation>,
    sort_override: Option<BarSortOrder>,
    hover_cat: Option<usize>,
    hover_x: Option<f32>,
    hover_y: Option<f32>,
    measured_w: f32,
}

#[derive(Clone, Copy, Debug)]
struct BarAnimTrack {
    view_hash: u64,
    user_token: u64,
    replay_seq: u64,
    is_update: bool,
}

fn bar_view_hash(
    mode: BarLayoutMode,
    orient: BarOrientation,
    sort: BarSortOrder,
    vis_ids: &[&str],
    slice: (usize, usize),
) -> u64 {
    let mut h = DefaultHasher::new();
    mode.hash(&mut h);
    orient.hash(&mut h);
    sort.hash(&mut h);
    vis_ids.hash(&mut h);
    slice.hash(&mut h);
    h.finish()
}

fn bar_matches_selection(selected: &HashSet<String>, sid: &str, ci: usize, cat: &str) -> bool {
    selected.contains(&format!("{sid}:{ci}")) || (!cat.is_empty() && selected.contains(cat))
}

/// Semantic sub-parts exposed by [`BarChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarChartPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

pub type BarSeriesToggleFn = Rc<dyn Fn(StateAccess<'_>, &str, bool, &mut Tx)>;
pub type BarModeChangeFn = Rc<dyn Fn(StateAccess<'_>, BarLayoutMode, &mut Tx)>;

/// Categorical grouped/stacked/100%-stacked/range bar chart (vertical or horizontal) with strict
/// `0-FPS` idle.
pub struct BarChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    series: Vec<BarSeries>,
    annotations: Vec<ChartAnnotation>,
    orientation: Option<BarOrientation>,
    default_orientation: BarOrientation,
    mode: Option<BarLayoutMode>,
    default_mode: BarLayoutMode,
    sort_order: Option<BarSortOrder>,
    default_sort_order: BarSortOrder,
    data_labels: DataLabelPlacement,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    height: f32,
    unit: String,
    decimals: usize,
    bar_radius: f32,
    show_values: bool,
    show_background_track: bool,
    show_conversion_tags: bool,
    isometric_3d: bool,
    show_slider: bool,
    show_legend: bool,
    show_mode_toggle: bool,
    show_orientation_toggle: bool,
    show_sort_toggle: bool,
    animate: Option<ChartAnimate>,
    replay_token: u64,
    default_selected: Option<String>,
    default_tooltip: Option<usize>,
    link_group: Option<ChartLinkGroup>,
    on_toggle_series: Option<BarSeriesToggleFn>,
    on_mode_change: Option<BarModeChangeFn>,
    on_select: Option<ChartSelectFn>,
    on_hover: Option<ChartHoverFn>,
    parts: PartModifiers<BarChartPart>,
}

impl BarChart {
    pub fn new(key: impl Into<String>, categories: Vec<String>, series: Vec<BarSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            categories,
            series,
            annotations: Vec::new(),
            orientation: None,
            default_orientation: BarOrientation::Vertical,
            mode: None,
            default_mode: BarLayoutMode::Grouped,
            sort_order: None,
            default_sort_order: BarSortOrder::None,
            data_labels: DataLabelPlacement::None,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            height: 240.0,
            unit: String::new(),
            decimals: 0,
            bar_radius: 3.0,
            show_values: false,
            show_background_track: false,
            show_conversion_tags: false,
            isometric_3d: false,
            show_slider: false,
            show_legend: true,
            show_mode_toggle: false,
            show_orientation_toggle: false,
            show_sort_toggle: false,
            animate: None,
            replay_token: 0,
            default_selected: None,
            default_tooltip: None,
            link_group: None,
            on_toggle_series: None,
            on_mode_change: None,
            on_select: None,
            on_hover: None,
            parts: PartModifiers::new(),
        }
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

    pub fn data_labels(mut self, placement: DataLabelPlacement) -> Self {
        self.data_labels = placement;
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

    pub fn brush_x_filter(mut self, enabled: bool) -> Self {
        self.interaction.brush_x_filter = enabled;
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
        self.animate = Some(animate);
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

    pub fn orientation(mut self, orient: BarOrientation) -> Self {
        self.orientation = Some(orient);
        self
    }

    pub fn default_orientation(mut self, orient: BarOrientation) -> Self {
        self.default_orientation = orient;
        self
    }

    pub fn mode(mut self, mode: BarLayoutMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: BarLayoutMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn sort_order(mut self, order: BarSortOrder) -> Self {
        self.sort_order = Some(order);
        self
    }

    pub fn default_sort_order(mut self, order: BarSortOrder) -> Self {
        self.default_sort_order = order;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.0);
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

    pub fn bar_radius(mut self, radius: f32) -> Self {
        self.bar_radius = radius.clamp(0.0, 12.0);
        self
    }

    pub fn show_values(mut self, show: bool) -> Self {
        self.show_values = show;
        self
    }

    pub fn show_background_track(mut self, show: bool) -> Self {
        self.show_background_track = show;
        self
    }

    pub fn show_conversion_tags(mut self, show: bool) -> Self {
        self.show_conversion_tags = show;
        self
    }

    pub fn isometric_3d(mut self, enabled: bool) -> Self {
        self.isometric_3d = enabled;
        self
    }

    pub fn show_slider(mut self, show: bool) -> Self {
        self.show_slider = show;
        self
    }

    pub fn show_legend(mut self, show: bool) -> Self {
        self.show_legend = show;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_orientation_toggle(mut self, show: bool) -> Self {
        self.show_orientation_toggle = show;
        self
    }

    pub fn show_sort_toggle(mut self, show: bool) -> Self {
        self.show_sort_toggle = show;
        self
    }

    pub fn on_toggle_series<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_toggle_series = Some(Rc::new(move |sa, id, vis, tx| {
            f(sa.downcast::<S>(), id, vis, tx);
        }));
        self
    }

    pub fn on_mode_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, BarLayoutMode, &mut Tx) + 'static,
    ) -> Self {
        self.on_mode_change = Some(Rc::new(move |sa, mode, tx| {
            f(sa.downcast::<S>(), mode, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BarChartPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let mut ui = store
            .get::<BarChartUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.selected_initialized {
            if let Some(ref def_sel) = self.default_selected {
                let resolved = if def_sel.contains(':') {
                    def_sel.clone()
                } else if let Some(ci) = self.categories.iter().position(|c| c == def_sel)
                    && let Some(first_s) = self.series.first()
                {
                    format!("{}:{ci}", first_s.id)
                } else {
                    def_sel.clone()
                };
                ui.selected_keys.insert(resolved);
            }
            ui.selected_initialized = true;
            store.set_silent(&scope, &self.key, ui.clone());
        }
        let brush_state = read_brush_x(&store, &scope, &self.key);

        let bg = chart_surface(theme);
        let track_bg = chart_recessed(theme);
        let hover_band = chart_hover_band(theme);
        let sel_ring_c = if theme.dark {
            Color::WHITE.alpha(0.85)
        } else {
            Color::BLACK.alpha(0.65)
        };
        let state_style = self.interaction.state_style;
        let hl_mode = self.interaction.effective_highlight();
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);
        let ctrl_mode = self.mode.is_some();
        let ctrl_orient = self.orientation.is_some();
        let ctrl_sort = self.sort_order.is_some();
        let ctrl_toggle = self.on_toggle_series.is_some();

        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let active_orient = self
            .orientation
            .unwrap_or_else(|| ui.orient_override.unwrap_or(self.default_orientation));
        let active_sort = self
            .sort_order
            .unwrap_or_else(|| ui.sort_override.unwrap_or(self.default_sort_order));
        let show_vals = self.show_values || self.data_labels != DataLabelPlacement::None;

        let visible_series: Vec<(usize, &BarSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if ctrl_toggle {
                    s.visible
                } else {
                    ui.legend.is_visible(&s.id, s.visible)
                }
            })
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let full_cat_count = self.categories.len().max(
            self.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        );

        let stack_groups = partition_stack_groups(&visible_series, active_mode);
        let has_grouped_stack = active_mode == BarLayoutMode::Grouped
            && stack_groups.iter().any(|g| g.len() > 1);
        let use_iso = self.isometric_3d && active_mode != BarLayoutMode::Range;

        let cat_metric = |ci: usize| -> f64 {
            match active_mode {
                BarLayoutMode::Range => visible_series
                    .iter()
                    .map(|&(_, s, _)| {
                        let (lo, hi) = s.bounds_at(ci);
                        hi - lo
                    })
                    .sum(),
                BarLayoutMode::Grouped if has_grouped_stack => stack_groups
                    .iter()
                    .map(|g| {
                        g.iter()
                            .filter_map(|&vi| visible_series[vi].1.values.get(ci).copied())
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .sum::<f64>()
                    })
                    .fold(0.0_f64, f64::max),
                BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => stack_groups
                    .iter()
                    .map(|g| {
                        g.iter()
                            .filter_map(|&vi| visible_series[vi].1.values.get(ci).copied())
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .sum::<f64>()
                    })
                    .fold(0.0_f64, f64::max),
                BarLayoutMode::Grouped => visible_series
                    .iter()
                    .filter_map(|&(_, s, _)| s.values.get(ci).copied())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .sum(),
            }
        };

        // Category index order honoring sort toggle + BrushX / ChartSlider slice
        let mut full_order: Vec<usize> = (0..full_cat_count).collect();
        match active_sort {
            BarSortOrder::None => {}
            BarSortOrder::Asc => full_order.sort_by(|&a, &b| cat_metric(a).total_cmp(&cat_metric(b))),
            BarSortOrder::Desc => full_order.sort_by(|&a, &b| cat_metric(b).total_cmp(&cat_metric(a))),
        }
        let slice_active = self.show_slider
            || (self.interaction.brush_x_filter && active_orient == BarOrientation::Vertical);
        let (sl_lo, sl_hi) = if slice_active {
            brush_state.slice_indices(full_order.len())
        } else {
            (0, full_order.len())
        };
        let order: Vec<usize> = full_order[sl_lo.min(full_order.len())..sl_hi.min(full_order.len())].to_vec();
        let cat_count = order.len();

        let is_pct = active_mode == BarLayoutMode::StackedPercent;
        let is_range = active_mode == BarLayoutMode::Range;
        let (v_min, v_max, v_step) = if is_pct {
            (0.0, 100.0, 25.0)
        } else {
            let mut d_min = if is_range { f64::INFINITY } else { 0.0 };
            let mut d_max = if is_range { f64::NEG_INFINITY } else { 0.0 };
            for &ci in &order {
                match active_mode {
                    BarLayoutMode::Grouped if has_grouped_stack => {
                        d_max = d_max.max(cat_metric(ci));
                    }
                    BarLayoutMode::Grouped => {
                        for &(_, s, _) in &visible_series {
                            if let Some(&v) = s.values.get(ci)
                                && v.is_finite()
                            {
                                d_max = d_max.max(v.max(0.0));
                            }
                        }
                    }
                    BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => {
                        d_max = d_max.max(cat_metric(ci));
                    }
                    BarLayoutMode::Range => {
                        for &(_, s, _) in &visible_series {
                            let (lo, hi) = s.bounds_at(ci);
                            d_min = d_min.min(lo);
                            d_max = d_max.max(hi);
                        }
                    }
                }
            }
            for ann in &self.annotations {
                match ann {
                    ChartAnnotation::LineY { value, .. } if value.is_finite() => {
                        d_max = d_max.max(*value);
                        if is_range {
                            d_min = d_min.min(*value);
                        }
                    }
                    ChartAnnotation::Region { y_min, y_max, .. }
                        if y_min.is_finite() && y_max.is_finite() =>
                    {
                        d_max = d_max.max(*y_max);
                        if is_range {
                            d_min = d_min.min(*y_min);
                        }
                    }
                    _ => {}
                }
            }
            if !d_min.is_finite() {
                d_min = 0.0;
                d_max = 100.0;
            }
            compute_nice_bounds(d_min, d_max.max(d_min + 1.0), !is_range || d_min >= 0.0, 4)
        };
        let v_span = (v_max - v_min).max(1e-6);

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            540.0
        };
        let plot_h = self.height;
        let ordered_cats: Vec<String> = order
            .iter()
            .map(|&ci| self.categories.get(ci).cloned().unwrap_or_default())
            .collect();
        let _link_rev = self.link_group.as_ref().map(|lg| lg.get());
        let local_hover = ui.hover_cat.filter(|&i| i < cat_count);
        let hover_slot = local_hover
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
        let focused_sid = ui.legend.hovered_id.as_deref();
        let has_sel = !ui.selected_keys.is_empty();

        // Finite one-shot enter & smooth update replay on mode/orientation/sort/filter changes.
        let base_anim = self.animate.unwrap_or_else(|| match active_orient {
            BarOrientation::Vertical => ChartAnimate::scale_in_y(),
            BarOrientation::Horizontal => ChartAnimate::scale_in_x(),
        });
        let vis_ids: Vec<&str> = visible_series.iter().map(|&(_, s, _)| s.id.as_str()).collect();
        let vhash = bar_view_hash(active_mode, active_orient, active_sort, &vis_ids, (sl_lo, sl_hi));
        let track_key = format!("{}/anim-track", self.key);
        let track = match store.get::<BarAnimTrack>(&scope, &track_key) {
            Some(mut t) => {
                if self.replay_token != t.user_token {
                    t.user_token = self.replay_token;
                    t.view_hash = vhash;
                    t.replay_seq = t.replay_seq.wrapping_add(1);
                    t.is_update = false;
                    store.set_silent(&scope, &track_key, t);
                } else if vhash != t.view_hash {
                    t.view_hash = vhash;
                    t.replay_seq = t.replay_seq.wrapping_add(1);
                    t.is_update = true;
                    store.set_silent(&scope, &track_key, t);
                }
                t
            }
            None => {
                let t = BarAnimTrack {
                    view_hash: vhash,
                    user_token: self.replay_token,
                    replay_seq: 0,
                    is_update: false,
                };
                store.set_silent(&scope, &track_key, t);
                t
            }
        };
        let eff_anim = if track.is_update && base_anim.update_duration_ms > 0 {
            base_anim.duration_ms(base_anim.update_duration_ms)
        } else {
            base_anim
        };
        let enter_anim = chart_enter_progress(cx, &self.key, eff_anim, track.replay_seq);

        let mut grid_shape = Shape::with_capacity(12).view_box(plot_w, plot_h);
        let mut range_shape = Shape::with_capacity(16).view_box(plot_w, plot_h);
        let mut ann_shape = Shape::with_capacity(8).view_box(plot_w, plot_h);
        let mut brush_shape = Shape::with_capacity(4).view_box(plot_w, plot_h);
        let pad_top = 18.0_f32;
        let pad_bot = 6.0_f32;
        let pad_right = 26.0_f32;
        let mut label_cands: Vec<LabelCandidate> = Vec::new();
        let mut conv_badge_els: Vec<El> = Vec::new();
        let mut ann_badges = Vec::new();
        let mut hover_band_layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
        let bars_layer: El;

        if cat_count > 0 {
            match active_orient {
                BarOrientation::Vertical => {
                    let inner_h = (plot_h - pad_top - pad_bot).max(20.0);
                    let mut gv = v_min;
                    let mut guard = 0usize;
                    while gv <= v_max + v_step * 0.01 && guard < 12 {
                        let py = pad_top + inner_h * (1.0 - ((gv - v_min) / v_span).clamp(0.0, 1.0) as f32);
                        grid_shape = grid_shape.segment(
                            [0.0, py],
                            [plot_w, py],
                            1.0,
                            LineCap::Butt,
                            if (gv - v_min).abs() < 1e-6 {
                                theme.color_border
                            } else {
                                theme.color_split
                            },
                        );
                        gv += v_step;
                        guard += 1;
                    }

                    if !is_pct {
                        let layout = AnnotationLayout::categorical(
                            0.0,
                            pad_top,
                            plot_w,
                            inner_h,
                            cat_count,
                            v_min,
                            v_max,
                            true,
                        );
                        let (s2, badges) = paint_annotations(ann_shape, &self.annotations, layout, theme);
                        ann_shape = s2;
                        ann_badges = badges;
                    }

                    let slot_w = plot_w / cat_count as f32;
                    let mut band_slots = Vec::with_capacity(cat_count);
                    let mut slots = Vec::with_capacity(cat_count);
                    for (slot_i, &ci) in order.iter().enumerate() {
                        let slot_is_hov = hover_slot == Some(slot_i);
                        let cat_str = self.categories.get(ci).map(String::as_str).unwrap_or("");
                        let mut b_slot = el()
                            .key(format!("{}/vband-{slot_i}", self.key))
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .inert();
                        if slot_is_hov {
                            b_slot = b_slot.fill(hover_band);
                        }
                        band_slots.push(b_slot);
                        let mut slot = el()
                            .key(format!("{}/vslot-{slot_i}", self.key))
                            .grow(1.0)
                            .min_w(0.0)
                            .h_full()
                            .pt(pad_top)
                            .pb(pad_bot)
                            .px(4.0)
                            .items_end()
                            .justify_center()
                            .inert();
                        match active_mode {
                            BarLayoutMode::Grouped if use_iso || has_grouped_stack => {
                                let ng = stack_groups.len().max(1);
                                let grp_w = (slot_w * 0.62).clamp(10.0, (ng as f32) * 44.0);
                                let gap = if ng > 1 { 5.0_f32 } else { 0.0 };
                                let bw = ((grp_w - gap * (ng as f32 - 1.0)) / ng as f32).max(5.0);
                                let sx = (slot_i as f32 + 0.5) * slot_w
                                    - (bw * ng as f32 + gap * (ng as f32 - 1.0)) * 0.5;
                                let iso_dx = (bw * 0.24).clamp(3.0, 7.0);
                                let iso_dy = (iso_dx * 0.78).clamp(2.5, 6.0);
                                for (gi, grp_idxs) in stack_groups.iter().enumerate() {
                                    let bx = sx + gi as f32 * (bw + gap);
                                    let mut running = 0.0_f64;
                                    for &vi in grp_idxs {
                                        let &(_, s, c) = &visible_series[vi];
                                        let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                        if val <= 0.0 {
                                            continue;
                                        }
                                        let y_bot = pad_top + inner_h * (1.0 - ((running - v_min) / v_span).clamp(0.0, 1.0) as f32);
                                        running += val;
                                        let y_top = pad_top + inner_h * (1.0 - ((running - v_min) / v_span).clamp(0.0, 1.0) as f32);
                                        let bh = (y_bot - y_top).max(1.0);
                                        let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                        let tok = resolve_state_token(
                                            is_sel,
                                            has_sel,
                                            slot_is_hov || focused_sid == Some(s.id.as_str()),
                                            hover_slot.is_some() || focused_sid.is_some(),
                                            if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                        );
                                        let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                            state_style.inactive_opacity
                                        } else {
                                            tok.opacity(&state_style)
                                        };
                                        let fill_c = if slot_is_hov || is_sel {
                                            mix(Color::WHITE, c, 0.10)
                                        } else {
                                            c
                                        };
                                        if use_iso {
                                            range_shape = paint_isometric_prism(
                                                range_shape,
                                                bx,
                                                y_top,
                                                bw,
                                                bh,
                                                iso_dx,
                                                iso_dy,
                                                fill_c,
                                                s_alpha,
                                            );
                                        } else {
                                            let is_top = vi == *grp_idxs.last().unwrap_or(&vi);
                                            let r = if is_top { self.bar_radius.min(bw * 0.5).min(bh * 0.5) } else { 0.0 };
                                            let poly = rounded_corners_poly([bx, y_top, bw, bh], [r, r, 0.0, 0.0]);
                                            range_shape = range_shape.fill(poly.clone(), fill_c.alpha(s_alpha));
                                            if is_sel {
                                                range_shape = range_shape.stroke_with(
                                                    poly,
                                                    true,
                                                    state_style.selected_border_width,
                                                    LineCap::Round,
                                                    sel_ring_c,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                            BarLayoutMode::Grouped => {
                                let ns = visible_series.len().max(1);
                                let mut grp = row()
                                    .w_full()
                                    .max_w((ns as f32 * 44.0).max(40.0))
                                    .h_full()
                                    .gap(if ns > 1 { 4.0 } else { 0.0 })
                                    .items_end()
                                    .justify_center();
                                for &(_, s, c) in &visible_series {
                                    let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                    let frac = ((val - v_min) / v_span).clamp(0.0, 1.0) as f32;
                                    let bh = frac * inner_h;
                                    let r = self.bar_radius.min(10.0).min(bh * 0.5);
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let is_hov_bar = slot_is_hov || focused_sid == Some(s.id.as_str());
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        is_hov_bar,
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let fill_c = if slot_is_hov || is_sel {
                                        mix(Color::WHITE, c, 0.10)
                                    } else {
                                        c
                                    };
                                    let mut bar_col = col()
                                        .grow(1.0)
                                        .min_w(4.0)
                                        .max_w(42.0)
                                        .h_full()
                                        .justify_end()
                                        .items_center()
                                        .gap(2.0);
                                    if self.show_background_track {
                                        bar_col = bar_col.radius(r).fill(track_bg);
                                    }
                                    if show_vals && bh > 0.5 && self.data_labels == DataLabelPlacement::None {
                                        bar_col = bar_col.child(
                                            text(format_chart_number(val, self.decimals))
                                                .font(theme.font_tabular(9.5).lh(12.0))
                                                .color(sec_fg)
                                                .shrink_by(0.0),
                                        );
                                    }
                                    if bh > 0.5 {
                                        let mut bar = el()
                                            .w_full()
                                            .h(bh)
                                            .corners([r, r, 0.0, 0.0])
                                            .fill(fill_c.alpha(s_alpha));
                                        if is_sel {
                                            bar = bar.border(state_style.selected_border_width, sel_ring_c).box_shadow(Shadow {
                                                x: 0.0,
                                                y: 0.0,
                                                blur: 4.0,
                                                spread: 1.0,
                                                color: c.alpha(0.40),
                                                ..Shadow::default()
                                            });
                                        }
                                        bar_col = bar_col.child(bar);
                                        if self.data_labels != DataLabelPlacement::None {
                                            let txt = format_chart_number(val, self.decimals);
                                            let (lw, lh) = estimate_label_size(&txt, 9.5);
                                            let cx_b = (slot_i as f32 + 0.5) * slot_w - lw * 0.5;
                                            let py_b = if self.data_labels == DataLabelPlacement::Inside && bh > lh + 4.0 {
                                                pad_top + inner_h - bh + 4.0
                                            } else {
                                                pad_top + inner_h - bh - lh - 2.0
                                            };
                                            label_cands.push(LabelCandidate {
                                                x: cx_b,
                                                y: py_b,
                                                w: lw + 4.0,
                                                h: lh,
                                                text: txt,
                                                color: if self.data_labels == DataLabelPlacement::Inside && bh > lh + 4.0 {
                                                    c
                                                } else {
                                                    sec_fg
                                                },
                                                priority: (val.round() as i32).max(1),
                                                filled: self.data_labels == DataLabelPlacement::Inside && bh > lh + 4.0,
                                            });
                                        }
                                    }
                                    grp = grp.child(bar_col);
                                }
                                slot = slot.child(grp);
                            }
                            BarLayoutMode::Range => {
                                let ns = visible_series.len().max(1);
                                let grp_w = (slot_w * 0.58).clamp(10.0, ns as f32 * 40.0);
                                let gap = if ns > 1 { 4.0 } else { 0.0 };
                                let bw = ((grp_w - gap * (ns as f32 - 1.0)) / ns as f32).max(5.0);
                                let sx = (slot_i as f32 + 0.5) * slot_w
                                    - (bw * ns as f32 + gap * (ns as f32 - 1.0)) * 0.5;
                                for (si, &(_, s, c)) in visible_series.iter().enumerate() {
                                    let (lo, hi) = s.bounds_at(ci);
                                    let y_hi = pad_top + inner_h * (1.0 - ((hi - v_min) / v_span).clamp(0.0, 1.0) as f32);
                                    let y_lo = pad_top + inner_h * (1.0 - ((lo - v_min) / v_span).clamp(0.0, 1.0) as f32);
                                    let bh = (y_lo - y_hi).abs().max(2.0);
                                    let bx = sx + si as f32 * (bw + gap);
                                    let by = y_hi.min(y_lo);
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        slot_is_hov || focused_sid == Some(s.id.as_str()),
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let rad = self.bar_radius.min(bw * 0.5).min(bh * 0.5);
                                    let r_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let poly = rounded_corners_poly([bx, by, bw, bh], [rad, rad, rad, rad]);
                                    range_shape = range_shape.fill(poly.clone(), c.alpha(r_alpha));
                                    if is_sel {
                                        range_shape = range_shape.stroke_with(
                                            poly.clone(),
                                            true,
                                            3.0,
                                            LineCap::Round,
                                            c.alpha(0.30),
                                        );
                                        range_shape = range_shape.stroke_with(
                                            poly,
                                            true,
                                            state_style.selected_border_width,
                                            LineCap::Round,
                                            sel_ring_c,
                                        );
                                    }
                                    if show_vals {
                                        let txt = format!(
                                            "{}–{}",
                                            format_chart_number(lo, self.decimals),
                                            format_chart_number(hi, self.decimals)
                                        );
                                        let (lw, lh) = estimate_label_size(&txt, 9.0);
                                        label_cands.push(LabelCandidate {
                                            x: bx + bw * 0.5 - lw * 0.5,
                                            y: (by - lh - 2.0).max(2.0),
                                            w: lw + 4.0,
                                            h: lh,
                                            text: txt,
                                            color: sec_fg,
                                            priority: 5,
                                            filled: false,
                                        });
                                    }
                                }
                            }
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent if use_iso || stack_groups.len() > 1 => {
                                let ng = stack_groups.len().max(1);
                                let grp_w = (slot_w * 0.62).clamp(12.0, (ng as f32) * 52.0);
                                let gap = if ng > 1 { 5.0_f32 } else { 0.0 };
                                let bw = ((grp_w - gap * (ng as f32 - 1.0)) / ng as f32).max(6.0);
                                let sx = (slot_i as f32 + 0.5) * slot_w
                                    - (bw * ng as f32 + gap * (ng as f32 - 1.0)) * 0.5;
                                let iso_dx = (bw * 0.24).clamp(3.0, 7.0);
                                let iso_dy = (iso_dx * 0.78).clamp(2.5, 6.0);
                                for (gi, grp_idxs) in stack_groups.iter().enumerate() {
                                    let sum: f64 = grp_idxs
                                        .iter()
                                        .filter_map(|&vi| visible_series[vi].1.values.get(ci).copied())
                                        .filter(|v| v.is_finite() && *v > 0.0)
                                        .sum::<f64>()
                                        .max(1e-9);
                                    let bx = sx + gi as f32 * (bw + gap);
                                    let mut running = 0.0_f64;
                                    for &vi in grp_idxs {
                                        let &(_, s, c) = &visible_series[vi];
                                        let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                        if val <= 0.0 {
                                            continue;
                                        }
                                        let frac0 = if is_pct { running / sum } else { running / v_max.max(1e-6) };
                                        running += val;
                                        let frac1 = if is_pct { running / sum } else { running / v_max.max(1e-6) };
                                        let y_bot = pad_top + inner_h * (1.0 - frac0.clamp(0.0, 1.0) as f32);
                                        let y_top = pad_top + inner_h * (1.0 - frac1.clamp(0.0, 1.0) as f32);
                                        let bh = (y_bot - y_top).max(1.0);
                                        let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                        let tok = resolve_state_token(
                                            is_sel,
                                            has_sel,
                                            slot_is_hov || focused_sid == Some(s.id.as_str()),
                                            hover_slot.is_some() || focused_sid.is_some(),
                                            if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                        );
                                        let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                            state_style.inactive_opacity
                                        } else {
                                            tok.opacity(&state_style)
                                        };
                                        let fill_c = if slot_is_hov || is_sel {
                                            mix(Color::WHITE, c, 0.10)
                                        } else {
                                            c
                                        };
                                        if use_iso {
                                            range_shape = paint_isometric_prism(
                                                range_shape,
                                                bx,
                                                y_top,
                                                bw,
                                                bh,
                                                iso_dx,
                                                iso_dy,
                                                fill_c,
                                                s_alpha,
                                            );
                                        } else {
                                            let is_top = vi == *grp_idxs.last().unwrap_or(&vi);
                                            let r = if is_top { self.bar_radius.min(bw * 0.5).min(bh * 0.5) } else { 0.0 };
                                            let poly = rounded_corners_poly([bx, y_top, bw, bh], [r, r, 0.0, 0.0]);
                                            range_shape = range_shape.fill(poly, fill_c.alpha(s_alpha));
                                        }
                                    }
                                }
                            }
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => {
                                let sum = cat_metric(ci).max(1e-9);
                                let mut stack = col()
                                    .w_full()
                                    .max_w(54.0)
                                    .h_full()
                                    .justify_end()
                                    .items_center();
                                if self.show_background_track {
                                    stack = stack.radius(self.bar_radius).fill(track_bg);
                                }
                                let mut total_val = 0.0_f64;
                                let mut segs: Vec<El> = Vec::with_capacity(visible_series.len());
                                for (si, &(_, s, c)) in visible_series.iter().enumerate().rev() {
                                    let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                    total_val += val;
                                    let frac = if is_pct {
                                        (val / sum).clamp(0.0, 1.0) as f32
                                    } else {
                                        (val / v_max.max(1e-6)).clamp(0.0, 1.0) as f32
                                    };
                                    let bh = frac * inner_h;
                                    if bh <= 0.5 {
                                        continue;
                                    }
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        slot_is_hov || focused_sid == Some(s.id.as_str()),
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let fill_c = if slot_is_hov || is_sel {
                                        mix(Color::WHITE, c, 0.10)
                                    } else {
                                        c
                                    };
                                    let r = if si == 0 {
                                        self.bar_radius.min(10.0).min(bh * 0.5)
                                    } else {
                                        0.0
                                    };
                                    let mut seg = el()
                                        .w_full()
                                        .h(bh)
                                        .corners([r, r, 0.0, 0.0])
                                        .fill(fill_c.alpha(s_alpha));
                                    if is_sel {
                                        seg = seg.border(state_style.selected_border_width, sel_ring_c).box_shadow(Shadow {
                                            x: 0.0,
                                            y: 0.0,
                                            blur: 4.0,
                                            spread: 1.0,
                                            color: c.alpha(0.40),
                                            ..Shadow::default()
                                        });
                                    }
                                    segs.push(seg);
                                }
                                if show_vals && total_val > 0.0 && !is_pct {
                                    stack = stack.child(
                                        text(format_chart_number(total_val, self.decimals))
                                            .pb(2.0)
                                            .font(theme.font_tabular(9.5).lh(12.0))
                                            .color(sec_fg)
                                            .shrink_by(0.0),
                                    );
                                }
                                for seg in segs {
                                    stack = stack.child(seg);
                                }
                                slot = slot.child(stack);
                            }
                        }
                        slots.push(slot);
                    }
                    hover_band_layer = row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(band_slots);
                    bars_layer = row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(slots);

                    if self.show_conversion_tags && cat_count >= 2 && !is_range && !is_pct {
                        for pair_i in 0..(cat_count - 1) {
                            let v0 = cat_metric(order[pair_i]);
                            let v1 = cat_metric(order[pair_i + 1]);
                            if v0 <= 1e-9 || !v0.is_finite() || !v1.is_finite() {
                                continue;
                            }
                            let rate = (v1 / v0) * 100.0;
                            let lbl = if (rate - rate.round()).abs() < 0.05 {
                                format!("{rate:.0}%")
                            } else {
                                format!("{rate:.1}%")
                            };
                            let x0 = (pair_i as f32 + 0.5) * slot_w;
                            let x1 = (pair_i as f32 + 1.5) * slot_w;
                            let mid_x = (x0 + x1) * 0.5;
                            let y0 = pad_top + inner_h * (1.0 - ((v0 - v_min) / v_span).clamp(0.0, 1.0) as f32);
                            let y1 = pad_top + inner_h * (1.0 - ((v1 - v_min) / v_span).clamp(0.0, 1.0) as f32);
                            let tag_y = (y0.min(y1) - 18.0).clamp(2.0, (plot_h - 24.0).max(2.0));
                            ann_shape = ann_shape
                                .segment([x0 + 8.0, tag_y + 8.0], [x1 - 8.0, tag_y + 8.0], 1.0, LineCap::Butt, theme.color_border)
                                .segment([x1 - 12.0, tag_y + 5.0], [x1 - 8.0, tag_y + 8.0], 1.0, LineCap::Butt, theme.color_border)
                                .segment([x1 - 12.0, tag_y + 11.0], [x1 - 8.0, tag_y + 8.0], 1.0, LineCap::Butt, theme.color_border);
                            let tag_fg = ensure_chart_aa_contrast(theme.primary.text, bg, theme.dark);
                            conv_badge_els.push(
                                el().key(format!("{}/conv-{pair_i}", self.key))
                                    .pin(Some((mid_x - 22.0).max(2.0)), Some(tag_y), None, None)
                                    .px(5.0)
                                    .h(16.0)
                                    .radius(3.0)
                                    .fill(bg)
                                    .border(1.0, theme.color_border_secondary)
                                    .center()
                                    .inert()
                                    .child(
                                        text(lbl)
                                            .font(theme.font_tabular(9.0).lh(11.0))
                                            .color(tag_fg),
                                    ),
                            );
                        }
                    }
                }
                BarOrientation::Horizontal => {
                    let inner_w = (plot_w - pad_right).max(24.0);
                    let mut gv = v_min;
                    let mut guard = 0usize;
                    while gv <= v_max + v_step * 0.01 && guard < 12 {
                        let px = ((gv - v_min) / v_span).clamp(0.0, 1.0) as f32 * inner_w;
                        grid_shape = grid_shape.segment(
                            [px, 0.0],
                            [px, plot_h],
                            1.0,
                            LineCap::Butt,
                            if (gv - v_min).abs() < 1e-6 {
                                theme.color_border
                            } else {
                                theme.color_split
                            },
                        );
                        gv += v_step;
                        guard += 1;
                    }

                    let slot_h = plot_h / cat_count as f32;
                    let mut band_slots = Vec::with_capacity(cat_count);
                    let mut slots = Vec::with_capacity(cat_count);
                    for (slot_i, &ci) in order.iter().enumerate() {
                        let slot_is_hov = hover_slot == Some(slot_i);
                        let cat_str = self.categories.get(ci).map(String::as_str).unwrap_or("");
                        let mut b_slot = el()
                            .key(format!("{}/hband-{slot_i}", self.key))
                            .grow(1.0)
                            .w_full()
                            .inert();
                        if slot_is_hov {
                            b_slot = b_slot.fill(hover_band);
                        }
                        band_slots.push(b_slot);
                        let mut slot = col()
                            .key(format!("{}/hslot-{slot_i}", self.key))
                            .grow(1.0)
                            .w_full()
                            .pr(pad_right)
                            .py(3.0)
                            .gap(2.0)
                            .justify_center()
                            .inert();
                        match active_mode {
                            BarLayoutMode::Grouped if use_iso || has_grouped_stack => {
                                let ng = stack_groups.len().max(1);
                                let bh = ((slot_h * 0.68) / ng as f32).clamp(6.0, 22.0);
                                let gap = if ng > 1 { 3.0_f32 } else { 0.0 };
                                let grp_h = bh * ng as f32 + gap * (ng as f32 - 1.0);
                                let sy = (slot_i as f32 + 0.5) * slot_h - grp_h * 0.5;
                                let iso_dy = (bh * 0.25).clamp(2.5, 5.0);
                                let iso_dx = (iso_dy * 1.15).clamp(3.0, 6.0);
                                for (gi, grp_idxs) in stack_groups.iter().enumerate() {
                                    let by = sy + gi as f32 * (bh + gap);
                                    let mut running = 0.0_f64;
                                    for &vi in grp_idxs {
                                        let &(_, s, c) = &visible_series[vi];
                                        let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                        if val <= 0.0 {
                                            continue;
                                        }
                                        let x0 = ((running - v_min) / v_span).clamp(0.0, 1.0) as f32 * inner_w;
                                        running += val;
                                        let x1 = ((running - v_min) / v_span).clamp(0.0, 1.0) as f32 * inner_w;
                                        let bw = (x1 - x0).max(1.0);
                                        let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                        let tok = resolve_state_token(
                                            is_sel,
                                            has_sel,
                                            slot_is_hov || focused_sid == Some(s.id.as_str()),
                                            hover_slot.is_some() || focused_sid.is_some(),
                                            if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                        );
                                        let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                            state_style.inactive_opacity
                                        } else {
                                            tok.opacity(&state_style)
                                        };
                                        let fill_c = if slot_is_hov || is_sel {
                                            mix(Color::WHITE, c, 0.10)
                                        } else {
                                            c
                                        };
                                        if use_iso {
                                            range_shape = paint_isometric_prism(range_shape, x0, by, bw, bh, iso_dx, iso_dy, fill_c, s_alpha);
                                        } else {
                                            let is_end = vi == *grp_idxs.last().unwrap_or(&vi);
                                            let r = if is_end { self.bar_radius.min(bh * 0.5).min(bw * 0.5) } else { 0.0 };
                                            let poly = rounded_corners_poly([x0, by, bw, bh], [0.0, r, r, 0.0]);
                                            range_shape = range_shape.fill(poly, fill_c.alpha(s_alpha));
                                        }
                                    }
                                }
                            }
                            BarLayoutMode::Grouped => {
                                let ns = visible_series.len().max(1);
                                let bh = ((plot_h / cat_count as f32 * 0.68) / ns as f32).clamp(6.0, 22.0);
                                for &(_, s, c) in &visible_series {
                                    let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                    let frac = ((val - v_min) / v_span).clamp(0.0, 1.0) as f32;
                                    let r = self.bar_radius.min(bh * 0.5);
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        slot_is_hov || focused_sid == Some(s.id.as_str()),
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let fill_c = if slot_is_hov || is_sel {
                                        mix(Color::WHITE, c, 0.10)
                                    } else {
                                        c
                                    };
                                    let mut bar_row = row().w_full().h(bh).center_y().gap(4.0);
                                    if self.show_background_track {
                                        bar_row = bar_row.radius(r).fill(track_bg);
                                    }
                                    if frac > 0.002 {
                                        let mut bar = el()
                                            .grow(frac)
                                            .h_full()
                                            .corners([0.0, r, r, 0.0])
                                            .fill(fill_c.alpha(s_alpha));
                                        if is_sel {
                                            bar = bar.border(state_style.selected_border_width, sel_ring_c).box_shadow(Shadow {
                                                x: 0.0,
                                                y: 0.0,
                                                blur: 4.0,
                                                spread: 1.0,
                                                color: c.alpha(0.40),
                                                ..Shadow::default()
                                            });
                                        }
                                        bar_row = bar_row.child(bar);
                                    }
                                    if show_vals && frac > 0.002 {
                                        bar_row = bar_row.child(
                                            text(format_chart_number(val, self.decimals))
                                                .font(theme.font_tabular(9.5).lh(12.0))
                                                .color(sec_fg)
                                                .shrink_by(0.0),
                                        );
                                    }
                                    let rem = (1.0 - frac).max(0.0);
                                    if rem > 0.001 {
                                        bar_row = bar_row.child(el().grow(rem).h(1.0));
                                    }
                                    slot = slot.child(bar_row);
                                }
                            }
                            BarLayoutMode::Range => {
                                let ns = visible_series.len().max(1);
                                let bh = ((slot_h * 0.60) / ns as f32).clamp(6.0, 22.0);
                                let gap = if ns > 1 { 3.0 } else { 0.0 };
                                let grp_h = bh * ns as f32 + gap * (ns as f32 - 1.0);
                                let sy = (slot_i as f32 + 0.5) * slot_h - grp_h * 0.5;
                                for (si, &(_, s, c)) in visible_series.iter().enumerate() {
                                    let (lo, hi) = s.bounds_at(ci);
                                    let x_lo = ((lo - v_min) / v_span).clamp(0.0, 1.0) as f32 * inner_w;
                                    let x_hi = ((hi - v_min) / v_span).clamp(0.0, 1.0) as f32 * inner_w;
                                    let bw = (x_hi - x_lo).abs().max(2.0);
                                    let bx = x_lo.min(x_hi);
                                    let by = sy + si as f32 * (bh + gap);
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        slot_is_hov || focused_sid == Some(s.id.as_str()),
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let r = self.bar_radius.min(bh * 0.5).min(bw * 0.5);
                                    let r_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let poly = rounded_corners_poly([bx, by, bw, bh], [r, r, r, r]);
                                    range_shape = range_shape.fill(poly.clone(), c.alpha(r_alpha));
                                    if is_sel {
                                        range_shape = range_shape.stroke_with(
                                            poly.clone(),
                                            true,
                                            3.0,
                                            LineCap::Round,
                                            c.alpha(0.30),
                                        );
                                        range_shape = range_shape.stroke_with(
                                            poly,
                                            true,
                                            state_style.selected_border_width,
                                            LineCap::Round,
                                            sel_ring_c,
                                        );
                                    }
                                    if show_vals {
                                        let txt = format!(
                                            "{}–{}",
                                            format_chart_number(lo, self.decimals),
                                            format_chart_number(hi, self.decimals)
                                        );
                                        let (lw, lh) = estimate_label_size(&txt, 9.0);
                                        label_cands.push(LabelCandidate {
                                            x: (bx + bw + 4.0).min((plot_w - lw - 2.0).max(2.0)),
                                            y: by + bh * 0.5 - lh * 0.5,
                                            w: lw + 4.0,
                                            h: lh,
                                            text: txt,
                                            color: sec_fg,
                                            priority: 5,
                                            filled: false,
                                        });
                                    }
                                }
                            }
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent if use_iso || stack_groups.len() > 1 => {
                                let ng = stack_groups.len().max(1);
                                let bh = ((slot_h * 0.62) / ng as f32).clamp(8.0, 26.0);
                                let gap = if ng > 1 { 3.0_f32 } else { 0.0 };
                                let grp_h = bh * ng as f32 + gap * (ng as f32 - 1.0);
                                let sy = (slot_i as f32 + 0.5) * slot_h - grp_h * 0.5;
                                let iso_dy = (bh * 0.25).clamp(2.5, 5.0);
                                let iso_dx = (iso_dy * 1.15).clamp(3.0, 6.0);
                                for (gi, grp_idxs) in stack_groups.iter().enumerate() {
                                    let sum: f64 = grp_idxs
                                        .iter()
                                        .filter_map(|&vi| visible_series[vi].1.values.get(ci).copied())
                                        .filter(|v| v.is_finite() && *v > 0.0)
                                        .sum::<f64>()
                                        .max(1e-9);
                                    let by = sy + gi as f32 * (bh + gap);
                                    let mut running = 0.0_f64;
                                    for &vi in grp_idxs {
                                        let &(_, s, c) = &visible_series[vi];
                                        let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                        if val <= 0.0 {
                                            continue;
                                        }
                                        let frac0 = if is_pct { running / sum } else { running / v_max.max(1e-6) };
                                        running += val;
                                        let frac1 = if is_pct { running / sum } else { running / v_max.max(1e-6) };
                                        let x0 = frac0.clamp(0.0, 1.0) as f32 * inner_w;
                                        let x1 = frac1.clamp(0.0, 1.0) as f32 * inner_w;
                                        let bw = (x1 - x0).max(1.0);
                                        let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                        let tok = resolve_state_token(
                                            is_sel,
                                            has_sel,
                                            slot_is_hov || focused_sid == Some(s.id.as_str()),
                                            hover_slot.is_some() || focused_sid.is_some(),
                                            if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                        );
                                        let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                            state_style.inactive_opacity
                                        } else {
                                            tok.opacity(&state_style)
                                        };
                                        let fill_c = if slot_is_hov || is_sel {
                                            mix(Color::WHITE, c, 0.10)
                                        } else {
                                            c
                                        };
                                        if use_iso {
                                            range_shape = paint_isometric_prism(range_shape, x0, by, bw, bh, iso_dx, iso_dy, fill_c, s_alpha);
                                        } else {
                                            let is_end = vi == *grp_idxs.last().unwrap_or(&vi);
                                            let r = if is_end { self.bar_radius.min(bh * 0.5).min(bw * 0.5) } else { 0.0 };
                                            let poly = rounded_corners_poly([x0, by, bw, bh], [0.0, r, r, 0.0]);
                                            range_shape = range_shape.fill(poly, fill_c.alpha(s_alpha));
                                        }
                                    }
                                }
                            }
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => {
                                let sum = cat_metric(ci).max(1e-9);
                                let bh = (plot_h / cat_count as f32 * 0.54).clamp(10.0, 28.0);
                                let mut bar_row = row().w_full().h(bh).center_y();
                                if self.show_background_track {
                                    bar_row = bar_row.radius(self.bar_radius.min(bh * 0.5)).fill(track_bg);
                                }
                                let mut total_val = 0.0_f64;
                                let mut sum_frac = 0.0_f32;
                                for (si, &(_, s, c)) in visible_series.iter().enumerate() {
                                    let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                    total_val += val;
                                    let frac = if is_pct {
                                        (val / sum).clamp(0.0, 1.0) as f32
                                    } else {
                                        (val / v_max.max(1e-6)).clamp(0.0, 1.0) as f32
                                    };
                                    sum_frac += frac;
                                    if frac <= 0.002 {
                                        continue;
                                    }
                                    let is_sel = bar_matches_selection(&ui.selected_keys, &s.id, ci, cat_str);
                                    let tok = resolve_state_token(
                                        is_sel,
                                        has_sel,
                                        slot_is_hov || focused_sid == Some(s.id.as_str()),
                                        hover_slot.is_some() || focused_sid.is_some(),
                                        if focused_sid.is_some() { HighlightMode::ByColor } else { hl_mode },
                                    );
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        state_style.inactive_opacity
                                    } else {
                                        tok.opacity(&state_style)
                                    };
                                    let fill_c = if slot_is_hov || is_sel {
                                        mix(Color::WHITE, c, 0.10)
                                    } else {
                                        c
                                    };
                                    let is_end = si + 1 == visible_series.len();
                                    let r = if is_end { self.bar_radius.min(bh * 0.5) } else { 0.0 };
                                    let mut seg = el()
                                        .grow(frac)
                                        .h_full()
                                        .corners([0.0, r, r, 0.0])
                                        .fill(fill_c.alpha(s_alpha));
                                    if is_sel {
                                        seg = seg.border(state_style.selected_border_width, sel_ring_c).box_shadow(Shadow {
                                            x: 0.0,
                                            y: 0.0,
                                            blur: 4.0,
                                            spread: 1.0,
                                            color: c.alpha(0.40),
                                            ..Shadow::default()
                                        });
                                    }
                                    bar_row = bar_row.child(seg);
                                }
                                if show_vals && total_val > 0.0 && !is_pct {
                                    bar_row = bar_row.child(
                                        text(format_chart_number(total_val, self.decimals))
                                            .pl(4.0)
                                            .font(theme.font_tabular(9.5).lh(12.0))
                                            .color(sec_fg)
                                            .shrink_by(0.0),
                                    );
                                }
                                let rem = (1.0 - sum_frac).max(0.0);
                                if rem > 0.001 {
                                    bar_row = bar_row.child(el().grow(rem).h(1.0));
                                }
                                slot = slot.child(bar_row);
                            }
                        }
                        slots.push(slot);
                    }
                    hover_band_layer = col()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(band_slots);
                    bars_layer = col()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(slots);
                }
            }
        } else {
            bars_layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
        }

        if self.interaction.brush_x_filter && active_orient == BarOrientation::Vertical {
            brush_shape = paint_brush_band(brush_shape, brush_state, plot_w, plot_h, 0.0, theme);
        }

        let data_layer = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(range_shape),
            )
            .child(bars_layer);
        let revealed_bars = enter_anim.wrap_plot(&self.key, data_layer);

        let (st_lay, sc_lay, k_lay) = (store.clone(), scope.clone(), self.key.clone());
        let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
        let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
        let lg_mv = self.link_group.clone();
        let lg_ex = self.link_group.clone();
        let on_hov_mv = self.on_hover.clone();
        let on_hov_ex = self.on_hover.clone();
        let hov_cats = ordered_cats.clone();
        let hov_order = order.clone();
        let hov_first_sid = visible_series.first().map(|&(_, s, _)| s.id.clone());
        let hov_first_vals = visible_series.first().map(|&(_, s, _)| s.values.clone());

        let mut plot_box = el()
            .key(format!("{}/plot", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .clip_rounded(0.0)
            .on_layout_any(move |rect, _tx| {
                let prev = st_lay
                    .get::<BarChartUiState>(&sc_lay, &k_lay)
                    .unwrap_or_default()
                    .measured_w;
                if rect[2] > 80.0 && (rect[2] - prev).abs() > 1.5 {
                    st_lay.update(&sc_lay, &k_lay, BarChartUiState::default, |u| {
                        u.measured_w = rect[2];
                    });
                }
            })
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    if cat_count == 0 {
                        return;
                    }
                    let idx = match active_orient {
                        BarOrientation::Vertical => {
                            nearest_band_index(ev.x.clamp(0.0, ev.w.max(1.0)), cat_count, 0.0, ev.w.max(1.0))
                        }
                        BarOrientation::Horizontal => {
                            nearest_band_index(ev.y.clamp(0.0, ev.h.max(1.0)), cat_count, 0.0, ev.h.max(1.0))
                        }
                    }
                    .unwrap_or(0);
                    let cur = st_mv
                        .get::<BarChartUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default();
                    let changed_idx = cur.hover_cat != Some(idx);
                    if changed_idx
                        || cur.hover_x.is_none_or(|px| (px - ev.x).abs() > 8.0)
                        || cur.hover_y.is_none_or(|py| (py - ev.y).abs() > 8.0)
                    {
                        st_mv.update(&sc_mv, &k_mv, BarChartUiState::default, |u| {
                            u.hover_cat = Some(idx);
                            u.hover_x = Some(ev.x);
                            u.hover_y = Some(ev.y);
                            u.tooltip_dismissed = true;
                        });
                    }
                    if changed_idx {
                        let cat = hov_cats.get(idx).cloned().unwrap_or_default();
                        let ci = hov_order.get(idx).copied().unwrap_or(idx);
                        let val = hov_first_vals.as_ref().and_then(|v| v.get(ci).copied());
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
                                    index: ci,
                                    value: val,
                                }),
                                tx,
                            );
                        }
                    }
                },
            ))
            .on_hover_change_handler(rune::BoolHandler::from_erased(move |sa, inside, tx| {
                if !inside {
                    let cur = st_ex
                        .get::<BarChartUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default();
                    if cur.hover_cat.is_some() || !cur.tooltip_dismissed {
                        st_ex.update(&sc_ex, &k_ex, BarChartUiState::default, |u| {
                            u.hover_cat = None;
                            u.hover_x = None;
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
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(grid_shape),
            )
            .child(hover_band_layer)
            .child(revealed_bars)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(ann_shape),
            )
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(brush_shape),
            );

        let click_cb = if self.interaction.element_select && cat_count > 0 && !visible_series.is_empty() {
            let pick_order = order.clone();
            let pick_cats = self.categories.clone();
            let pick_series: Vec<(String, Vec<f64>)> = visible_series
                .iter()
                .map(|&(_, s, _)| (s.id.clone(), s.values.clone()))
                .collect();
            let multi = self.interaction.multi_select;
            let on_sel = self.on_select.clone();
            let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
            Some(Rc::new(move |sa: StateAccess<'_>, x: f32, y: f32, w: f32, h: f32, additive: bool, tx: &mut Tx| {
                let slot_i = match active_orient {
                    BarOrientation::Vertical => nearest_band_index(x.clamp(0.0, w.max(1.0)), cat_count, 0.0, w.max(1.0)),
                    BarOrientation::Horizontal => nearest_band_index(y.clamp(0.0, h.max(1.0)), cat_count, 0.0, h.max(1.0)),
                }
                .unwrap_or(0);
                let ci = pick_order[slot_i];
                let (sid, vals) = &pick_series[0];
                let val = vals.get(ci).copied().unwrap_or(0.0);
                let skey = format!("{sid}:{ci}");
                st_s.update(&sc_s, &k_s, BarChartUiState::default, |u| {
                    toggle_selection_key(&mut u.selected_keys, skey, multi, additive);
                });
                if let Some(ref cb) = on_sel {
                    let cat = pick_cats.get(ci).cloned().unwrap_or_default();
                    cb(sa, ChartSelectEvent::new(sid.clone(), cat, ci, val), tx);
                }
            }) as super::plot_kit::PlotClickFn)
        } else {
            None
        };

        let enable_brush = self.interaction.brush_x_filter && active_orient == BarOrientation::Vertical;
        if enable_brush || click_cb.is_some() {
            plot_box = attach_brush_x(
                plot_box,
                store.clone(),
                scope.clone(),
                self.key.clone(),
                brush_state.range,
                0.2,
                0.0,
                enable_brush,
                click_cb,
            );
        }

        for badge_el in render_annotation_badges(&self.key, ann_badges, plot_w, plot_h, theme) {
            plot_box = plot_box.child(badge_el);
        }
        for conv_el in conv_badge_els {
            plot_box = plot_box.child(conv_el);
        }
        if !label_cands.is_empty() {
            let placed = place_non_overlapping_labels(label_cands, [2.0, 2.0, plot_w - 4.0, plot_h - 4.0], 2.0);
            for lbl_el in render_placed_labels(&self.key, placed, bg, theme) {
                plot_box = plot_box.child(lbl_el);
            }
        }
        if enable_brush {
            let (st_r, sc_r, k_r) = (store.clone(), scope.clone(), self.key.clone());
            for ov in build_brush_x_overlay(
                &self.key,
                brush_state,
                is_zh,
                theme,
                TxHandler::from_erased(move |_, _| {
                    write_brush_x(&st_r, &sc_r, &k_r, ChartSliderRange::default());
                }),
            ) {
                plot_box = plot_box.child(ov);
            }
        }

        // Gliding `.g2-tooltip` card
        let tip_content = hover_slot.map(|slot_i| {
            let ci = order[slot_i];
            let cat_lbl = self
                .categories
                .get(ci)
                .cloned()
                .unwrap_or_else(|| format!("#{}", ci + 1));
            let sum = cat_metric(ci).max(1e-9);
            let mut tip_rows = Vec::with_capacity(visible_series.len());
            for &(_, s, c) in &visible_series {
                if is_range {
                    let (lo, hi) = s.bounds_at(ci);
                    let vs = format!(
                        "{}–{} ({}{})",
                        format_chart_number(lo, self.decimals),
                        format_chart_number(hi, self.decimals),
                        format_chart_number(hi - lo, self.decimals),
                        self.unit
                    );
                    tip_rows.push(ChartTooltipRow::new(s.label.clone(), vs, Some(c)));
                } else if let Some(&val) = s.values.get(ci) {
                    let vs = if is_pct {
                        format!(
                            "{:.1}% ({})",
                            (val.max(0.0) / sum) * 100.0,
                            format_chart_number(val, self.decimals)
                        )
                    } else if self.unit.is_empty() {
                        format_chart_number(val, self.decimals)
                    } else {
                        format!("{} {}", format_chart_number(val, self.decimals), self.unit)
                    };
                    tip_rows.push(ChartTooltipRow::new(s.label.clone(), vs, Some(c)));
                }
            }
            let (anchor_x, anchor_y) = match active_orient {
                BarOrientation::Vertical => {
                    let slot_w = plot_w / cat_count.max(1) as f32;
                    ((slot_i as f32 + 0.5) * slot_w, ui.hover_y.unwrap_or(plot_h * 0.35))
                }
                BarOrientation::Horizontal => {
                    let slot_h = plot_h / cat_count.max(1) as f32;
                    (ui.hover_x.unwrap_or(plot_w * 0.5), (slot_i as f32 + 0.5) * slot_h)
                }
            };
            (cat_lbl, tip_rows, [anchor_x, anchor_y])
        });
        let tip = render_gliding_tooltip_placed(cx, &self.key, tip_content, [plot_w, plot_h]);
        let tip = self.parts.apply_part(BarChartPart::Tooltip, tip, theme);
        let plot_host = el()
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .child(plot_box)
            .child(tip);

        let plot_box = self.parts.apply_part(BarChartPart::Plot, plot_host, theme);

        let fmt_tick = |tv: f64| -> String {
            if is_pct {
                format!("{tv:.0}%")
            } else {
                format_chart_number(tv, if v_step < 1.0 { 1 } else { 0 })
            }
        };

        let mut body = match active_orient {
            BarOrientation::Vertical => {
                let mut y_col = col()
                    .w(44.0)
                    .h(plot_h)
                    .pt(pad_top - 4.0)
                    .pb(pad_bot - 2.0)
                    .pr(6.0)
                    .shrink_by(0.0)
                    .justify_between()
                    .items_end();
                let mut ticks = Vec::new();
                let mut gv = v_min;
                let mut g = 0usize;
                while gv <= v_max + v_step * 0.01 && g < 12 {
                    ticks.push(gv);
                    gv += v_step;
                    g += 1;
                }
                for tv in ticks.into_iter().rev() {
                    y_col = y_col.child(
                        text(fmt_tick(tv))
                            .font(theme.font_tabular(10.5).lh(13.0))
                            .color(sec_fg),
                    );
                }
                let x_cats = row().w_full().pl(44.0).children(ordered_cats.into_iter().map(|c| {
                    el().grow(1.0).min_w(0.0).center().child(
                        text(c)
                            .font(TextStyle::new(10.5, 400.0).lh(14.0))
                            .color(sec_fg)
                            .truncate(),
                    )
                }));
                col()
                    .w_full()
                    .min_w(0.0)
                    .gap(4.0)
                    .child(row().w_full().min_w(0.0).child(y_col).child(plot_box))
                    .child(x_cats)
            }
            BarOrientation::Horizontal => {
                let mut y_cats = col().w(72.0).h(plot_h).pr(8.0).shrink_by(0.0);
                for c in ordered_cats {
                    y_cats = y_cats.child(
                        el().grow(1.0).w_full().justify_end().center_y().child(
                            text(c)
                                .font(TextStyle::new(11.0, 500.0).lh(14.0))
                                .color(sec_fg)
                                .truncate(),
                        ),
                    );
                }
                let mut x_ticks = row().w_full().pl(72.0).pr(pad_right).justify_between();
                let mut gv = v_min;
                let mut g = 0usize;
                while gv <= v_max + v_step * 0.01 && g < 12 {
                    x_ticks = x_ticks.child(
                        text(fmt_tick(gv))
                            .font(theme.font_tabular(10.5).lh(13.0))
                            .color(sec_fg),
                    );
                    gv += v_step;
                    g += 1;
                }
                col()
                    .w_full()
                    .min_w(0.0)
                    .gap(4.0)
                    .child(row().w_full().min_w(0.0).child(y_cats).child(plot_box))
                    .child(x_ticks)
            }
        };

        if self.show_slider && full_cat_count >= 2 {
            let preview_vals: Vec<f64> = full_order
                .iter()
                .map(|&ci| cat_metric(ci))
                .collect();
            let slider_labels: Vec<String> = full_order
                .iter()
                .map(|&ci| self.categories.get(ci).cloned().unwrap_or_default())
                .collect();
            let (st_sl, sc_sl, k_sl) = (store.clone(), scope.clone(), self.key.clone());
            let slider = ChartSlider::new(format!("{}/slider", self.key))
                .range(brush_state.range.start, brush_state.range.end)
                .labels(slider_labels)
                .preview_values(preview_vals)
                .on_change_rc(Rc::new(move |_, r, _| {
                    write_brush_x(&st_sl, &sc_sl, &k_sl, r);
                }));
            let pad_left = if active_orient == BarOrientation::Vertical { 44.0 } else { 72.0 };
            body = body.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .child(el().w(pad_left).shrink_by(0.0))
                    .child(el().grow(1.0).min_w(0.0).child(slider.build(cx))),
            );
        }

        // Header controls
        let mut hdr_ctrls = row().gap(4.0).flex_wrap().center_y();
        let has_range_data = self.series.iter().any(|s| s.low_values.is_some())
            || active_mode == BarLayoutMode::Range;
        if self.show_mode_toggle {
            let mut mode_items = vec![
                (BarLayoutMode::Grouped, loc.mode_grouped.as_str()),
                (BarLayoutMode::Stacked, loc.mode_stacked.as_str()),
                (BarLayoutMode::StackedPercent, loc.mode_stacked_percent.as_str()),
            ];
            let range_lbl = if is_zh { "区间" } else { "Range" };
            if has_range_data {
                mode_items.push((BarLayoutMode::Range, range_lbl));
            }
            for (m, lbl) in mode_items {
                let st_m = store.clone();
                let sc_m = scope.clone();
                let k_m = self.key.clone();
                let cb_m = self.on_mode_change.clone();
                hdr_ctrls = hdr_ctrls.child(build_chip_button(
                    format!("{}/mode-{m:?}", self.key),
                    lbl,
                    active_mode == m,
                    theme,
                    TxHandler::from_erased(move |sa, tx| {
                        if !ctrl_mode {
                            st_m.update(&sc_m, &k_m, BarChartUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }
                        if let Some(f) = &cb_m {
                            f(sa, m, tx);
                        }
                    }),
                ));
            }
        }
        if self.show_orientation_toggle {
            for (o, lbl) in [
                (BarOrientation::Vertical, loc.orient_vertical.as_str()),
                (BarOrientation::Horizontal, loc.orient_horizontal.as_str()),
            ] {
                let st_o = store.clone();
                let sc_o = scope.clone();
                let k_o = self.key.clone();
                hdr_ctrls = hdr_ctrls.child(build_chip_button(
                    format!("{}/orient-{o:?}", self.key),
                    lbl,
                    active_orient == o,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_orient {
                            st_o.update(&sc_o, &k_o, BarChartUiState::default, |u| {
                                u.orient_override = Some(o);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_sort_toggle {
            for (so, lbl) in [
                (BarSortOrder::None, loc.sort_none.as_str()),
                (BarSortOrder::Asc, loc.sort_asc.as_str()),
                (BarSortOrder::Desc, loc.sort_desc.as_str()),
            ] {
                let st_s = store.clone();
                let sc_s = scope.clone();
                let k_s = self.key.clone();
                hdr_ctrls = hdr_ctrls.child(build_chip_button(
                    format!("{}/sort-{so:?}", self.key),
                    lbl,
                    active_sort == so,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_sort {
                            st_s.update(&sc_s, &k_s, BarChartUiState::default, |u| {
                                u.sort_override = Some(so);
                            });
                        }
                    }),
                ));
            }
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
        header = header.child(hdr_ctrls);
        let header = self.parts.apply_part(BarChartPart::Header, header, theme);

        let legend_el = if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(si, s)| {
                    let vis = if ctrl_toggle {
                        s.visible
                    } else {
                        ui.legend.is_visible(&s.id, s.visible)
                    };
                    ChartLegendEntry {
                        id: s.id.clone(),
                        label: s.label.clone(),
                        color: s.color.unwrap_or(palette[si % palette.len()]),
                        visible: vis,
                        focused: focused_sid == Some(s.id.as_str()),
                        dimmed: focused_sid.is_some() && focused_sid != Some(s.id.as_str()),
                        suffix: None,
                        marker: LegendMarkerKind::Square,
                    }
                })
                .collect();
            let (st_t, sc_t, k_t) = (store.clone(), scope.clone(), self.key.clone());
            let (st_d, sc_d, k_d) = (store.clone(), scope.clone(), self.key.clone());
            let (st_h, sc_h, k_h) = (store, scope, self.key.clone());
            let cb_t = self.on_toggle_series.clone();
            let legend = build_positioned_legend(
                &self.key,
                entries,
                self.legend_position,
                ui.legend.solo_id.as_deref(),
                theme,
                Rc::new(move |sa, sid, shift, tx| {
                    let mut next_vis = true;
                    if !ctrl_toggle {
                        st_t.update(&sc_t, &k_t, BarChartUiState::default, |u| {
                            next_vis = u.legend.toggle_click(&sid, shift, tx.t);
                        });
                    }
                    if let Some(f) = &cb_t {
                        f(sa, &sid, next_vis, tx);
                    }
                }),
                Rc::new(move |_, sid, tx| {
                    if !ctrl_toggle {
                        st_d.update(&sc_d, &k_d, BarChartUiState::default, |u| {
                            u.legend.toggle_double_click(&sid, tx.t);
                        });
                    }
                }),
                Rc::new(move |next_hov| {
                    let cur = st_h
                        .get::<BarChartUiState>(&sc_h, &k_h)
                        .unwrap_or_default();
                    if cur.legend.hovered_id != next_hov {
                        st_h.update(&sc_h, &k_h, BarChartUiState::default, |u| {
                            u.legend.set_hover(next_hov);
                        });
                    }
                }),
            );
            Some(self.parts.apply_part(BarChartPart::Legend, legend, theme))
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
    fn range_series_normalizes_inverted_bounds() {
        let s = BarSeries::range("r", "Temp", vec![22.0, -5.0, f64::NAN], vec![14.0, 12.0, 10.0]);
        assert_eq!(s.bounds_at(0), (14.0, 22.0));
        assert_eq!(s.bounds_at(1), (-5.0, 12.0));
        assert_eq!(s.bounds_at(2), (0.0, 10.0));
    }

    #[test]
    fn builds_range_column_and_range_bar_light_dark() {
        let cats = vec!["Mon", "Tue", "Wed", "Thu"].into_iter().map(String::from).collect::<Vec<_>>();
        let range_series = vec![BarSeries::range("span", "Range", vec![8.0, 12.0, 6.0, 10.0], vec![24.0, 28.0, 19.0, 31.0])];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = BarChart::new("br-rv", cats.clone(), range_series.clone())
                .mode(BarLayoutMode::Range)
                .orientation(BarOrientation::Vertical)
                .data_labels(DataLabelPlacement::Top)
                .annotation(ChartAnnotation::line_y_labeled(20.0, "Avg"))
                .brush_x_filter(true)
                .element_select(true)
                .legend_position(ChartLegendPosition::Top)
                .build(&cx);
            let _ = BarChart::new("br-rh", cats.clone(), range_series.clone())
                .mode(BarLayoutMode::Range)
                .orientation(BarOrientation::Horizontal)
                .data_labels(DataLabelPlacement::Auto)
                .build(&cx);
        }
    }

    #[test]
    fn bar_defaults_and_left_bar_tooltip_clearance() {
        let chart = BarChart::new("b-def", vec!["Q1".into()], vec![]);
        assert!((chart.bar_radius - 3.0).abs() < 1e-4);

        // Verify left-most Q1 bar in 4-category 540px plot keeps tooltip clear of bar slot center
        let plot_w = 540.0_f32;
        let slot_w = plot_w / 4.0;
        let slot_c = 0.5 * slot_w;
        let rect = super::super::plot_kit::compute_tooltip_rect(
            slot_c,
            80.0,
            plot_w,
            240.0,
            "Q1",
            &[ChartTooltipRow::new("Rev", "120", None)],
        );
        assert!(rect.x >= slot_c + 12.0, "tooltip covered Q1 bar: rect={rect:?}, slot_c={slot_c}");
    }

    #[test]
    fn bar_subvariants_gantt_grouped_stack_conversion_iso_slider() {
        let cats: Vec<String> = ["Step 1", "Step 2", "Step 3", "Step 4"]
            .into_iter()
            .map(String::from)
            .collect();
        let grouped_stacked = vec![
            BarSeries::new("a1", "A1", vec![10.0, 20.0, 15.0, 25.0]).stack_group("G1"),
            BarSeries::new("a2", "A2", vec![8.0, 12.0, 9.0, 14.0]).stack_group("G1"),
            BarSeries::new("b1", "B1", vec![14.0, 16.0, 11.0, 18.0]).stack_group("G2"),
        ];
        let gantt = vec![BarSeries::gantt(
            "task",
            "Timeline",
            vec![0.0, 2.0, 5.0, 7.0],
            vec![3.0, 6.0, 8.0, 10.0],
        )];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = BarChart::new("b-gs", cats.clone(), grouped_stacked.clone())
                .mode(BarLayoutMode::Grouped)
                .show_conversion_tags(true)
                .show_slider(true)
                .build(&cx);
            let _ = BarChart::new("b-iso", cats.clone(), grouped_stacked.clone())
                .isometric_3d(true)
                .build(&cx);
            let _ = BarChart::new("b-iso-h", cats.clone(), grouped_stacked.clone())
                .orientation(BarOrientation::Horizontal)
                .isometric_3d(true)
                .build(&cx);
            let _ = BarChart::new("b-gantt", cats.clone(), gantt.clone())
                .mode(BarLayoutMode::Range)
                .orientation(BarOrientation::Horizontal)
                .build(&cx);
        }
        let vis_tuples: Vec<(usize, &BarSeries, Color)> = grouped_stacked
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s, Color::WHITE))
            .collect();
        let parts = partition_stack_groups(&vis_tuples, BarLayoutMode::Grouped);
        assert_eq!(parts, vec![vec![0, 1], vec![2]]);
    }

    #[test]
    fn bar_sprint29_animate_default_selected_tooltip_and_link_group() {
        let theme = AntTheme::light();
        let cx = UiCtx::standalone(&theme);
        let cats = vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()];
        let series = vec![
            BarSeries::new("rev", "Rev", vec![12.0, 24.0, 18.0, 30.0]),
            BarSeries::new("cost", "Cost", vec![8.0, 14.0, 11.0, 17.0]),
        ];
        let lg = ChartLinkGroup::new("bar-link");
        lg.set(Some(ChartLinkFocus {
            source_chart: "line-a".into(),
            index: 2,
            category: "Q3".into(),
            series_id: None,
            value: Some(18.0),
        }));

        let _ = BarChart::new("b-s29", cats.clone(), series.clone())
            .default_selected("Q2")
            .default_tooltip(1)
            .link_group(lg)
            .element_highlight(false)
            .highlight_mode(HighlightMode::ByX)
            .replay_token(3)
            .build(&cx);

        let st = cx
            .store()
            .get::<BarChartUiState>(cx.scope(), "b-s29")
            .expect("bar state initialized");
        assert!(st.selected_initialized);
        assert!(st.selected_keys.contains("rev:1"));

        let track = cx
            .store()
            .get::<BarAnimTrack>(cx.scope(), "b-s29/anim-track")
            .expect("bar anim track");
        assert_eq!(track.user_token, 3);
        assert_eq!(track.replay_seq, 0);

        // Mode change triggers finite one-shot update replay without looping.
        let _ = BarChart::new("b-s29", cats, series)
            .mode(BarLayoutMode::Stacked)
            .replay_token(3)
            .build(&cx);
        let track2 = cx
            .store()
            .get::<BarAnimTrack>(cx.scope(), "b-s29/anim-track")
            .expect("bar anim track after mode switch");
        assert_eq!(track2.replay_seq, 1);
        assert!(track2.is_update);
        assert_eq!(
            resolve_state_token(false, false, false, true, HighlightMode::None)
                .opacity(&crate::charts::plot_kit::ChartStateStyle::default()),
            1.0
        );
    }
}
