//! Vertical & horizontal grouped/stacked/100%-stacked [`BarChart`] (with [`ColumnChart`] alias),
//! background track bars, ascending/descending category sort toggle, rounded caps, interactive
//! legend toggle + hover focus, and opaque tooltip card.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{
    Color, El, LineCap, PointerEvent, PointerHandler, Shape, StateAccess, TextStyle, Tx, TxHandler,
    col, el, row, text,
};

use super::common::{
    ChartLegendEntry, ChartTooltipRow, LegendMarkerKind, build_chip_button,
    build_interactive_legend, build_tooltip_card, update_hover_series,
};
use super::theme::{
    chart_palette_10, chart_recessed, chart_surface, compute_nice_bounds, ensure_chart_aa_contrast,
    format_chart_number,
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

/// Series stacking mode for [`BarChart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarLayoutMode {
    #[default]
    Grouped,
    Stacked,
    StackedPercent,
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
    pub color: Option<Color>,
    pub visible: bool,
}

impl BarSeries {
    pub fn new(id: impl Into<String>, label: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values,
            color: None,
            visible: true,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

#[derive(Clone, Debug, Default)]
struct BarChartUiState {
    hidden_ids: HashSet<String>,
    hovered_series_id: Option<String>,
    mode_override: Option<BarLayoutMode>,
    orient_override: Option<BarOrientation>,
    sort_override: Option<BarSortOrder>,
    hover_cat: Option<usize>,
    measured_w: f32,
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

/// Categorical grouped/stacked/100%-stacked bar chart (vertical or horizontal) with strict
/// `0-FPS` idle.
pub struct BarChart {
    key: String,
    title: Option<String>,
    categories: Vec<String>,
    series: Vec<BarSeries>,
    orientation: Option<BarOrientation>,
    default_orientation: BarOrientation,
    mode: Option<BarLayoutMode>,
    default_mode: BarLayoutMode,
    sort_order: Option<BarSortOrder>,
    default_sort_order: BarSortOrder,
    height: f32,
    unit: String,
    decimals: usize,
    bar_radius: f32,
    show_values: bool,
    show_background_track: bool,
    show_legend: bool,
    show_mode_toggle: bool,
    show_orientation_toggle: bool,
    show_sort_toggle: bool,
    on_toggle_series: Option<BarSeriesToggleFn>,
    on_mode_change: Option<BarModeChangeFn>,
    parts: PartModifiers<BarChartPart>,
}

impl BarChart {
    pub fn new(key: impl Into<String>, categories: Vec<String>, series: Vec<BarSeries>) -> Self {
        Self {
            key: key.into(),
            title: None,
            categories,
            series,
            orientation: None,
            default_orientation: BarOrientation::Vertical,
            mode: None,
            default_mode: BarLayoutMode::Grouped,
            sort_order: None,
            default_sort_order: BarSortOrder::None,
            height: 240.0,
            unit: String::new(),
            decimals: 0,
            bar_radius: 4.0,
            show_values: false,
            show_background_track: false,
            show_legend: true,
            show_mode_toggle: false,
            show_orientation_toggle: false,
            show_sort_toggle: false,
            on_toggle_series: None,
            on_mode_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let palette = chart_palette_10(theme);
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<BarChartUiState>(&scope, &self.key)
            .unwrap_or_default();

        let bg = chart_surface(theme);
        let track_bg = chart_recessed(theme);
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

        let visible_series: Vec<(usize, &BarSeries, Color)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if ctrl_toggle {
                    s.visible
                } else {
                    s.visible && !ui.hidden_ids.contains(&s.id)
                }
            })
            .map(|(i, s)| (i, s, s.color.unwrap_or(palette[i % palette.len()])))
            .collect();

        let cat_count = self.categories.len().max(
            self.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(0),
        );

        let cat_total = |ci: usize| -> f64 {
            visible_series
                .iter()
                .filter_map(|&(_, s, _)| s.values.get(ci).copied())
                .filter(|v| v.is_finite() && *v > 0.0)
                .sum()
        };

        // Category index order honoring sort toggle
        let mut order: Vec<usize> = (0..cat_count).collect();
        match active_sort {
            BarSortOrder::None => {}
            BarSortOrder::Asc => order.sort_by(|&a, &b| cat_total(a).total_cmp(&cat_total(b))),
            BarSortOrder::Desc => order.sort_by(|&a, &b| cat_total(b).total_cmp(&cat_total(a))),
        }

        let is_pct = active_mode == BarLayoutMode::StackedPercent;
        let (v_max, v_step) = if is_pct {
            (100.0, 25.0)
        } else {
            let mut d_max = 0.0_f64;
            for &ci in &order {
                match active_mode {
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
                        d_max = d_max.max(cat_total(ci));
                    }
                }
            }
            let (_, vm, vs) = compute_nice_bounds(0.0, d_max.max(1.0), true, 4);
            (vm, vs)
        };

        let plot_w = if ui.measured_w > 80.0 {
            ui.measured_w
        } else {
            540.0
        };
        let plot_h = self.height;
        let hover_slot = ui.hover_cat.filter(|&i| i < cat_count);
        let focused_sid = ui.hovered_series_id.as_deref();

        let mut shape = Shape::with_capacity(16).view_box(plot_w, plot_h);
        let pad_top = 18.0_f32;
        let pad_bot = 6.0_f32;
        let pad_right = 26.0_f32;
        let bars_layer: El;

        if cat_count > 0 {
            match active_orient {
                BarOrientation::Vertical => {
                    let inner_h = (plot_h - pad_top - pad_bot).max(20.0);
                    let mut gv = 0.0_f64;
                    let mut guard = 0usize;
                    while gv <= v_max + v_step * 0.01 && guard < 12 {
                        let py = pad_top + inner_h * (1.0 - (gv / v_max).clamp(0.0, 1.0) as f32);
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
                        gv += v_step;
                        guard += 1;
                    }

                    let mut slots = Vec::with_capacity(cat_count);
                    for (slot_i, &ci) in order.iter().enumerate() {
                        let slot_alpha = if hover_slot.is_some() && hover_slot != Some(slot_i) {
                            0.55
                        } else {
                            1.0
                        };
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
                        if hover_slot == Some(slot_i) {
                            slot = slot.fill(theme.color_fill_tertiary);
                        }
                        match active_mode {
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
                                    let bh = (val / v_max).clamp(0.0, 1.0) as f32 * inner_h;
                                    let r = self.bar_radius.min(10.0).min(bh * 0.5);
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        0.22
                                    } else {
                                        slot_alpha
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
                                    if self.show_values && bh > 0.5 {
                                        bar_col = bar_col.child(
                                            text(format_chart_number(val, self.decimals))
                                                .font(theme.font_tabular(9.5).lh(12.0))
                                                .color(sec_fg)
                                                .shrink_by(0.0),
                                        );
                                    }
                                    if bh > 0.5 {
                                        bar_col = bar_col.child(
                                            el().w_full()
                                                .h(bh)
                                                .corners([r, r, 0.0, 0.0])
                                                .fill(c.alpha(s_alpha)),
                                        );
                                    }
                                    grp = grp.child(bar_col);
                                }
                                slot = slot.child(grp);
                            }
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => {
                                let sum = cat_total(ci).max(1e-9);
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
                                        (val / v_max).clamp(0.0, 1.0) as f32
                                    };
                                    let bh = frac * inner_h;
                                    if bh <= 0.5 {
                                        continue;
                                    }
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        0.22
                                    } else {
                                        slot_alpha
                                    };
                                    let r = if si == 0 {
                                        self.bar_radius.min(10.0).min(bh * 0.5)
                                    } else {
                                        0.0
                                    };
                                    segs.push(
                                        el().w_full()
                                            .h(bh)
                                            .corners([r, r, 0.0, 0.0])
                                            .fill(c.alpha(s_alpha)),
                                    );
                                }
                                if self.show_values && total_val > 0.0 && !is_pct {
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
                    bars_layer = row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(slots);
                }
                BarOrientation::Horizontal => {
                    let inner_w = (plot_w - pad_right).max(24.0);
                    let mut gv = 0.0_f64;
                    let mut guard = 0usize;
                    while gv <= v_max + v_step * 0.01 && guard < 12 {
                        let px = (gv / v_max).clamp(0.0, 1.0) as f32 * inner_w;
                        shape = shape.segment(
                            [px, 0.0],
                            [px, plot_h],
                            1.0,
                            LineCap::Butt,
                            if gv == 0.0 {
                                theme.color_border
                            } else {
                                theme.color_split
                            },
                        );
                        gv += v_step;
                        guard += 1;
                    }

                    let mut slots = Vec::with_capacity(cat_count);
                    for (slot_i, &ci) in order.iter().enumerate() {
                        let slot_alpha = if hover_slot.is_some() && hover_slot != Some(slot_i) {
                            0.55
                        } else {
                            1.0
                        };
                        let mut slot = col()
                            .key(format!("{}/hslot-{slot_i}", self.key))
                            .grow(1.0)
                            .w_full()
                            .pr(pad_right)
                            .py(3.0)
                            .gap(2.0)
                            .justify_center()
                            .inert();
                        if hover_slot == Some(slot_i) {
                            slot = slot.fill(theme.color_fill_tertiary);
                        }
                        match active_mode {
                            BarLayoutMode::Grouped => {
                                let ns = visible_series.len().max(1);
                                let bh = ((plot_h / cat_count as f32 * 0.68) / ns as f32).clamp(6.0, 22.0);
                                for &(_, s, c) in &visible_series {
                                    let val = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                                    let frac = (val / v_max).clamp(0.0, 1.0) as f32;
                                    let r = self.bar_radius.min(bh * 0.5);
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        0.22
                                    } else {
                                        slot_alpha
                                    };
                                    let mut bar_row = row().w_full().h(bh).center_y().gap(4.0);
                                    if self.show_background_track {
                                        bar_row = bar_row.radius(r).fill(track_bg);
                                    }
                                    if frac > 0.002 {
                                        bar_row = bar_row.child(
                                            el().grow(frac)
                                                .h_full()
                                                .corners([0.0, r, r, 0.0])
                                                .fill(c.alpha(s_alpha)),
                                        );
                                    }
                                    if self.show_values && frac > 0.002 {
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
                            BarLayoutMode::Stacked | BarLayoutMode::StackedPercent => {
                                let sum = cat_total(ci).max(1e-9);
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
                                        (val / v_max).clamp(0.0, 1.0) as f32
                                    };
                                    sum_frac += frac;
                                    if frac <= 0.002 {
                                        continue;
                                    }
                                    let s_alpha = if focused_sid.is_some() && focused_sid != Some(s.id.as_str()) {
                                        0.22
                                    } else {
                                        slot_alpha
                                    };
                                    let is_end = si + 1 == visible_series.len();
                                    let r = if is_end { self.bar_radius.min(bh * 0.5) } else { 0.0 };
                                    bar_row = bar_row.child(
                                        el().grow(frac)
                                            .h_full()
                                            .corners([0.0, r, r, 0.0])
                                            .fill(c.alpha(s_alpha)),
                                    );
                                }
                                if self.show_values && total_val > 0.0 && !is_pct {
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
                    bars_layer = col()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .inert()
                        .children(slots);
                }
            }
        } else {
            bars_layer = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert();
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
                move |_, ev: PointerEvent, _tx| {
                    if cat_count == 0 {
                        return;
                    }
                    let idx = match active_orient {
                        BarOrientation::Vertical => {
                            ((ev.x / ev.w.max(1.0)) * cat_count as f32).floor() as isize
                        }
                        BarOrientation::Horizontal => {
                            ((ev.y / ev.h.max(1.0)) * cat_count as f32).floor() as isize
                        }
                    }
                    .clamp(0, cat_count as isize - 1) as usize;
                    let cur = st_mv
                        .get::<BarChartUiState>(&sc_mv, &k_mv)
                        .unwrap_or_default()
                        .hover_cat;
                    if cur != Some(idx) {
                        st_mv.update(&sc_mv, &k_mv, BarChartUiState::default, |u| {
                            u.hover_cat = Some(idx);
                        });
                    }
                },
            ))
            .on_hover_change_any(move |inside, _tx| {
                if !inside {
                    let cur = st_ex
                        .get::<BarChartUiState>(&sc_ex, &k_ex)
                        .unwrap_or_default()
                        .hover_cat;
                    if cur.is_some() {
                        st_ex.update(&sc_ex, &k_ex, BarChartUiState::default, |u| {
                            u.hover_cat = None;
                        });
                    }
                }
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(shape),
            )
            .child(bars_layer);

        // Opaque tooltip card
        if let Some(slot_i) = hover_slot {
            let ci = order[slot_i];
            let cat_lbl = self
                .categories
                .get(ci)
                .cloned()
                .unwrap_or_else(|| format!("#{}", ci + 1));
            let sum = cat_total(ci).max(1e-9);
            let mut tip_rows = Vec::with_capacity(visible_series.len());
            for &(_, s, c) in &visible_series {
                if let Some(&val) = s.values.get(ci) {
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
            let tip = build_tooltip_card(format!("{}/tooltip", self.key), cat_lbl, tip_rows, theme);
            let tip_x = if active_orient == BarOrientation::Vertical && slot_i >= cat_count / 2 {
                8.0
            } else {
                (plot_w - 154.0).max(8.0)
            };
            let tip = self.parts.apply_part(BarChartPart::Tooltip, tip, theme);
            plot_box = plot_box.child(tip.pin(Some(tip_x), Some(8.0), None, None));
        }

        let plot_box = self.parts.apply_part(BarChartPart::Plot, plot_box, theme);
        let ordered_cats: Vec<String> = order
            .iter()
            .map(|&ci| self.categories.get(ci).cloned().unwrap_or_default())
            .collect();

        let fmt_tick = |tv: f64| -> String {
            if is_pct {
                format!("{tv:.0}%")
            } else {
                format_chart_number(tv, if v_step < 1.0 { 1 } else { 0 })
            }
        };

        let body = match active_orient {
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
                let mut gv = 0.0_f64;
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
                let mut gv = 0.0_f64;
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

        // Header controls
        let mut hdr_ctrls = row().gap(4.0).flex_wrap().center_y();
        if self.show_mode_toggle {
            for (m, lbl) in [
                (BarLayoutMode::Grouped, loc.mode_grouped.as_str()),
                (BarLayoutMode::Stacked, loc.mode_stacked.as_str()),
                (BarLayoutMode::StackedPercent, loc.mode_stacked_percent.as_str()),
            ] {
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

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(body);

        if self.show_legend && !self.series.is_empty() {
            let entries: Vec<ChartLegendEntry> = self
                .series
                .iter()
                .enumerate()
                .map(|(si, s)| {
                    let vis = if ctrl_toggle {
                        s.visible
                    } else {
                        s.visible && !ui.hidden_ids.contains(&s.id)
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
            let st_t = store.clone();
            let sc_t = scope.clone();
            let k_t = self.key.clone();
            let cb_t = self.on_toggle_series.clone();
            let st_h = store.clone();
            let sc_h = scope.clone();
            let k_h = self.key.clone();
            let legend = build_interactive_legend(
                &self.key,
                entries,
                theme,
                Rc::new(move |sa, sid, next_vis, tx| {
                    if !ctrl_toggle {
                        st_t.update(&sc_t, &k_t, BarChartUiState::default, |u| {
                            if next_vis {
                                u.hidden_ids.remove(&sid);
                            } else {
                                u.hidden_ids.insert(sid.clone());
                            }
                        });
                    }
                    if let Some(f) = &cb_t {
                        f(sa, &sid, next_vis, tx);
                    }
                }),
                Rc::new(move |next_hov| {
                    update_hover_series::<BarChartUiState>(
                        &st_h,
                        &sc_h,
                        &k_h,
                        next_hov,
                        |u| &u.hovered_series_id,
                        |u, v| u.hovered_series_id = v,
                    );
                }),
            );
            root = root.child(self.parts.apply_part(BarChartPart::Legend, legend, theme));
        }

        self.parts.apply_root(root, theme)
    }
}
