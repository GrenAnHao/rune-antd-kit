//! Matrix, Shape-Scaled, Continuous 2D Gaussian KDE Density, and Calendar [`Heatmap`] suite
//! with Sequential, Diverging, and Spectral color scales, interactive Low/Mid/High color-scale
//! filter stops, value-label toggle chip, gap-free container-level hover bridging, declarative
//! [`ChartAnnotation`]s, element selection callbacks, WCAG AA per-cell ink contrast, and
//! always-mounted unclipped gliding tooltips. Strict `0-FPS` idle.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, El, LineCap, Live, LiveText, PointerEvent, PointerHandler, Shadow, Shape,
    StateAccess, TextStyle, Tx, TxHandler, canvas_with, col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button};
use super::plot_kit::{
    AnimateType, AnnotationLayout, ChartAnimate, ChartAnnotation, ChartInteraction,
    ChartLegendPosition, ChartSelectEvent, ChartSelectFn, DensityHeatmapConfig, HeatmapColorScale,
    HeatmapShape, HighlightMode, apply_persistent_tooltip_motion, chart_enter_progress,
    chart_select_cb, compute_tooltip_rect, nearest_calendar_cell, nearest_grid_cell,
    paint_annotations, render_annotation_badges, render_gliding_tooltip_placed,
    toggle_selection_key, wrap_chart_with_legend,
};
use super::theme::{
    ChartColorScale, best_contrast_ink, chart_recessed, chart_surface, chart_tooltip_surface,
    compute_nice_bounds, ensure_chart_aa_contrast, format_chart_number,
};
use crate::locale::DesktopLocale;

/// Color-ramp mapping mode for [`Heatmap`] (preserved for backward compatibility).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeatmapScale {
    #[default]
    SequentialBlue,
    SequentialGreen,
    SequentialHeat,
    DivergingBlueRed,
}

impl HeatmapScale {
    /// Maps normalized value `t` in `0.0..=1.0` to a tuned Light/Dark sRGB color.
    pub fn sample(self, t_raw: f32, dark: bool) -> Color {
        match self {
            Self::SequentialBlue => ChartColorScale::SequentialBlue.sample(t_raw, dark),
            Self::SequentialGreen => ChartColorScale::SequentialGreen.sample(t_raw, dark),
            Self::SequentialHeat => ChartColorScale::SequentialHeat.sample(t_raw, dark),
            Self::DivergingBlueRed => ChartColorScale::DivergingBlueRed.sample(t_raw, dark),
        }
    }

    fn to_color_scale(self) -> HeatmapColorScale {
        match self {
            Self::SequentialBlue => HeatmapColorScale::SequentialBlue,
            Self::SequentialGreen => HeatmapColorScale::SequentialGreen,
            Self::SequentialHeat => HeatmapColorScale::SequentialHeat,
            Self::DivergingBlueRed => HeatmapColorScale::DivergingBlueRed,
        }
    }
}

/// Display layout for [`Heatmap`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeatmapMode {
    #[default]
    Matrix,
    Calendar,
}

/// One day entry for [`HeatmapMode::Calendar`] (contribution or continuous temperature grid).
#[derive(Clone, Debug)]
pub struct CalendarCell {
    pub date: String,
    pub value: f64,
}

impl CalendarCell {
    pub fn new(date: impl Into<String>, value: f64) -> Self {
        Self {
            date: date.into(),
            value,
        }
    }
}

#[inline]
fn scale_alpha(c: Color, mul: f32) -> Color {
    Color {
        a: (c.a * mul).clamp(0.0, 1.0),
        ..c
    }
}

#[inline]
fn shape_magnitude(t: f32, is_diverging: bool) -> f32 {
    if is_diverging {
        ((t - 0.5).abs() * 2.0).clamp(0.0, 1.0)
    } else {
        t.clamp(0.0, 1.0)
    }
}

/// Resolves container-local pointer coordinates on the matrix rows box onto `(row, col)` using
/// [`nearest_grid_cell`] so sweeping across 3px inter-cell gaps never emits a `None` frame.
#[inline]
fn resolve_matrix_hover_cell(
    x: f32,
    y: f32,
    ev_w: f32,
    ev_h: f32,
    row_lbl_w: f32,
    col_count: usize,
    row_count: usize,
) -> Option<(usize, usize)> {
    let grid_x = row_lbl_w + 3.0;
    let grid_w = (ev_w - grid_x).max(0.0);
    nearest_grid_cell(x, y, col_count, row_count, grid_x, 0.0, grid_w, ev_h)
        .map(|(col_i, row_i)| (row_i, col_i))
}

#[derive(Clone, Debug, PartialEq)]
struct CalendarWeekHeader {
    week_index: usize,
    label: String,
    x: f32,
    width: f32,
}

fn is_iso_year_month(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() >= 7 && bytes[4] == b'-' && bytes[5].is_ascii_digit()
}

fn calendar_week_label(week: usize, cal: &[CalendarCell]) -> Option<String> {
    let first = cal.get(week * 7)?;
    if is_iso_year_month(&first.date) {
        Some(first.date[..7].to_owned())
    } else {
        Some(format!("W{:02}", week + 1))
    }
}

fn compute_calendar_week_headers(
    weeks: usize,
    cal: &[CalendarCell],
    cell_sz: f32,
    cell_gap: f32,
) -> Vec<CalendarWeekHeader> {
    if weeks == 0 {
        return Vec::new();
    }
    let pitch = (cell_sz + cell_gap).max(1.0);
    let total_w = weeks as f32 * cell_sz + weeks.saturating_sub(1) as f32 * cell_gap;
    let is_iso_month =
        (0..weeks).any(|w| cal.get(w * 7).is_some_and(|c| is_iso_year_month(&c.date)));
    let label_w = if is_iso_month { 48.0 } else { 38.0 };
    let stride = (((label_w + 8.0) / pitch).ceil() as usize).max(2);

    let mut out = Vec::new();
    let mut w = 0usize;
    while w < weeks {
        if let Some(label) = calendar_week_label(w, cal) {
            let x = w as f32 * pitch;
            if x + label_w <= total_w + 0.5 || out.is_empty() {
                out.push(CalendarWeekHeader {
                    week_index: w,
                    label,
                    x,
                    width: label_w,
                });
            }
        }
        w += stride;
    }
    out
}

#[derive(Clone, Debug)]
struct HeatmapUiState {
    hovered: Option<(usize, usize)>,
    hovered_cal: Option<usize>,
    measured_w: f32,
    mode_override: Option<HeatmapMode>,
    shape_override: Option<HeatmapShape>,
    show_values_override: Option<bool>,
    /// Bitmask of active scale filter bands: bit 0 = low (`[0, 1/3)`), bit 1 = mid (`[1/3, 2/3)`),
    /// bit 2 = high (`[2/3, 1]`). `0` means no filter (all bands active).
    scale_band_mask: u8,
    selected_keys: HashSet<String>,
}

impl Default for HeatmapUiState {
    fn default() -> Self {
        Self {
            hovered: None,
            hovered_cal: None,
            measured_w: 560.0,
            mode_override: None,
            shape_override: None,
            show_values_override: None,
            scale_band_mask: 0,
            selected_keys: HashSet::new(),
        }
    }
}

impl HeatmapUiState {
    fn band_matches(&self, t: f32) -> bool {
        if self.scale_band_mask == 0 || self.scale_band_mask == 0b111 {
            return true;
        }
        let bit = if t < 1.0 / 3.0 {
            0b001
        } else if t < 2.0 / 3.0 {
            0b010
        } else {
            0b100
        };
        (self.scale_band_mask & bit) != 0
    }
}

/// Semantic sub-parts exposed by [`Heatmap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeatmapPart {
    Root,
    Header,
    Grid,
    Tooltip,
    Legend,
}

pub type HeatmapCellFn = Rc<dyn Fn(StateAccess<'_>, usize, usize, f64, &mut Tx)>;

/// Interactive matrix (square, circle/dot, size-scaled rounded rect, diamond) & calendar
/// (discrete contribution or continuous temperature) heatmap with gap-free container hover,
/// color-scale filter stops, value-label toggle chip, annotations, selection callbacks, and
/// WCAG AA dynamic cell text contrast.
pub struct Heatmap {
    key: String,
    title: Option<String>,
    row_labels: Vec<String>,
    col_labels: Vec<String>,
    values: Vec<Vec<f64>>,
    calendar_data: Vec<CalendarCell>,
    annotations: Vec<ChartAnnotation>,
    mode: Option<HeatmapMode>,
    default_mode: HeatmapMode,
    shape: Option<HeatmapShape>,
    default_shape: HeatmapShape,
    show_mode_toggle: bool,
    show_shape_toggle: bool,
    show_values_toggle: bool,
    calendar_continuous: bool,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    scale: HeatmapScale,
    color_scale: Option<HeatmapColorScale>,
    min_value: Option<f64>,
    max_value: Option<f64>,
    decimals: usize,
    show_values: bool,
    cell_height: f32,
    calendar_weeks: Option<usize>,
    on_cell_click: Option<HeatmapCellFn>,
    on_select: Option<ChartSelectFn>,
    parts: PartModifiers<HeatmapPart>,
}

impl Heatmap {
    pub fn new(
        key: impl Into<String>,
        row_labels: Vec<String>,
        col_labels: Vec<String>,
        values: Vec<Vec<f64>>,
    ) -> Self {
        Self {
            key: key.into(),
            title: None,
            row_labels,
            col_labels,
            values,
            calendar_data: Vec::new(),
            annotations: Vec::new(),
            mode: None,
            default_mode: HeatmapMode::Matrix,
            shape: None,
            default_shape: HeatmapShape::Square,
            show_mode_toggle: false,
            show_shape_toggle: false,
            show_values_toggle: true,
            calendar_continuous: false,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            scale: HeatmapScale::SequentialBlue,
            color_scale: None,
            min_value: None,
            max_value: None,
            decimals: 0,
            show_values: true,
            cell_height: 30.0,
            calendar_weeks: None,
            on_cell_click: None,
            on_select: None,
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

    pub fn element_highlight(mut self, enabled: bool) -> Self {
        self.interaction = self.interaction.element_highlight(enabled);
        self
    }

    pub fn highlight_mode(mut self, mode: HighlightMode) -> Self {
        self.interaction = self.interaction.highlight_mode(mode);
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

    pub fn mode(mut self, mode: HeatmapMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: HeatmapMode) -> Self {
        self.default_mode = mode;
        self
    }

    /// Sets the controlled matrix cell glyph shape (`Square`, `Circle`, `SizeScaledRect`, `Diamond`).
    pub fn shape(mut self, shape: HeatmapShape) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Sets the initial uncontrolled matrix cell glyph shape.
    pub fn default_shape(mut self, shape: HeatmapShape) -> Self {
        self.default_shape = shape;
        self
    }

    /// Shows or hides interactive matrix cell shape chips.
    pub fn show_shape_toggle(mut self, show: bool) -> Self {
        self.show_shape_toggle = show;
        self
    }

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_values_toggle(mut self, show: bool) -> Self {
        self.show_values_toggle = show;
        self
    }

    /// Enables continuous color mapping for [`HeatmapMode::Calendar`] (e.g. temperature calendar),
    /// disabling discrete 5-level zero/quartile bucketing.
    pub fn calendar_continuous(mut self, continuous: bool) -> Self {
        self.calendar_continuous = continuous;
        self
    }

    pub fn calendar_data(mut self, data: Vec<CalendarCell>) -> Self {
        self.calendar_data = data;
        self
    }

    pub fn calendar_weeks(mut self, weeks: usize) -> Self {
        self.calendar_weeks = Some(weeks.clamp(4, 53));
        self
    }

    pub fn scale(mut self, scale: HeatmapScale) -> Self {
        self.scale = scale;
        self.color_scale = None;
        self
    }

    /// Configures the extended [`HeatmapColorScale`] (including [`HeatmapColorScale::Spectral`]).
    pub fn color_scale(mut self, scale: HeatmapColorScale) -> Self {
        self.color_scale = Some(scale);
        self
    }

    pub fn domain(mut self, min: f64, max: f64) -> Self {
        self.min_value = Some(min);
        self.max_value = Some(max);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(3);
        self
    }

    pub fn show_values(mut self, show: bool) -> Self {
        self.show_values = show;
        self
    }

    pub fn cell_height(mut self, height: f32) -> Self {
        self.cell_height = height.clamp(20.0, 56.0);
        self
    }

    pub fn on_cell_click<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, usize, f64, &mut Tx) + 'static,
    ) -> Self {
        self.on_cell_click = Some(Rc::new(move |sa, r, c, v, tx| {
            f(sa.downcast::<S>(), r, c, v, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<HeatmapPart>) -> Self {
        self.parts = parts;
        self
    }

    fn effective_color_scale(&self) -> HeatmapColorScale {
        self.color_scale
            .unwrap_or_else(|| self.scale.to_color_scale())
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<HeatmapUiState>(&scope, &self.key)
            .unwrap_or_default();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);
        let ctrl_mode = self.mode.is_some();
        let ctrl_shape = self.shape.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
        let active_shape = self
            .shape
            .unwrap_or_else(|| ui.shape_override.unwrap_or(self.default_shape));
        let active_scale = self.effective_color_scale();
        let is_diverging = active_scale == HeatmapColorScale::DivergingBlueRed;
        let show_vals = ui.show_values_override.unwrap_or(self.show_values);
        let has_sel = !ui.selected_keys.is_empty();

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let effective_cal: Vec<CalendarCell> = if !self.calendar_data.is_empty() {
            self.calendar_data.clone()
        } else {
            let mut syn = Vec::new();
            let mut idx = 0usize;
            for r in &self.values {
                for &v in r {
                    syn.push(CalendarCell::new(format!("D{}", idx + 1), v));
                    idx += 1;
                }
            }
            syn
        };

        let (lo, hi) = if active_mode == HeatmapMode::Calendar {
            let mut mn = f64::INFINITY;
            let mut mx = f64::NEG_INFINITY;
            for c in &effective_cal {
                if c.value.is_finite() {
                    mn = mn.min(c.value);
                    mx = mx.max(c.value);
                }
            }
            if !mn.is_finite() {
                (0.0, 10.0)
            } else if self.calendar_continuous {
                let lo_c = self.min_value.unwrap_or(mn);
                let hi_c = self.max_value.unwrap_or(mx).max(lo_c + 1e-6);
                (lo_c, hi_c)
            } else {
                (
                    self.min_value.unwrap_or(mn.min(0.0)),
                    self.max_value.unwrap_or(mx.max(1.0)),
                )
            }
        } else {
            let mut mn = f64::INFINITY;
            let mut mx = f64::NEG_INFINITY;
            for r in &self.values {
                for &v in r {
                    if v.is_finite() {
                        mn = mn.min(v);
                        mx = mx.max(v);
                    }
                }
            }
            if !mn.is_finite() {
                (0.0, 1.0)
            } else {
                let lo_c = self.min_value.unwrap_or(mn);
                let hi_c = self.max_value.unwrap_or(mx).max(lo_c + 1e-6);
                (lo_c, hi_c)
            }
        };
        let span = (hi - lo).max(1e-6);

        let readout_str = match active_mode {
            HeatmapMode::Matrix => match ui.hovered {
                Some((r, c)) => {
                    let rlbl = self.row_labels.get(r).map_or("", String::as_str);
                    let clbl = self.col_labels.get(c).map_or("", String::as_str);
                    let val = self
                        .values
                        .get(r)
                        .and_then(|row_v| row_v.get(c))
                        .copied()
                        .unwrap_or(f64::NAN);
                    loc.format_cell(rlbl, clbl, &format_chart_number(val, self.decimals))
                }
                None => loc.hover_hint.clone(),
            },
            HeatmapMode::Calendar => match ui.hovered_cal.and_then(|i| effective_cal.get(i)) {
                Some(cell) => format!(
                    "{}: {}",
                    cell.date,
                    format_chart_number(cell.value, self.decimals)
                ),
                None => loc.hover_hint.clone(),
            },
        };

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
                    .max_w_full()
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut h_right = row()
            .w_fit()
            .max_w_full()
            .min_w(0.0)
            .shrink_by(0.0)
            .gap(6.0)
            .flex_wrap()
            .center_y();
        if self.show_mode_toggle {
            for (m, lbl) in [
                (HeatmapMode::Matrix, loc.heatmap_matrix.as_str()),
                (HeatmapMode::Calendar, loc.heatmap_calendar.as_str()),
            ] {
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                h_right = h_right.child(build_chip_button(
                    format!("{}/mode-{m:?}", self.key),
                    lbl,
                    active_mode == m,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_mode {
                            st_m.update(&sc_m, &k_m, HeatmapUiState::default, |u| {
                                u.mode_override = Some(m);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_shape_toggle && active_mode == HeatmapMode::Matrix {
            for (sh, lbl) in [
                (HeatmapShape::Square, if is_zh { "方格" } else { "Square" }),
                (HeatmapShape::Circle, if is_zh { "圆点" } else { "Dot" }),
                (
                    HeatmapShape::SizeScaledRect,
                    if is_zh { "缩放" } else { "Scaled" },
                ),
                (HeatmapShape::Diamond, if is_zh { "菱形" } else { "Diamond" }),
            ] {
                let (st_s, sc_s, k_s) = (store.clone(), scope.clone(), self.key.clone());
                h_right = h_right.child(build_chip_button(
                    format!("{}/shape-{sh:?}", self.key),
                    lbl,
                    active_shape == sh,
                    theme,
                    TxHandler::from_erased(move |_, _| {
                        if !ctrl_shape {
                            st_s.update(&sc_s, &k_s, HeatmapUiState::default, |u| {
                                u.shape_override = Some(sh);
                            });
                        }
                    }),
                ));
            }
        }
        if self.show_values_toggle && active_mode == HeatmapMode::Matrix {
            let (st_v, sc_v, k_v) = (store.clone(), scope.clone(), self.key.clone());
            let next_v = !show_vals;
            h_right = h_right.child(build_chip_button(
                format!("{}/values-toggle", self.key),
                if is_zh { "数值" } else { "Labels" },
                show_vals,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_v.update(&sc_v, &k_v, HeatmapUiState::default, |u| {
                        u.show_values_override = Some(next_v);
                    });
                }),
            ));
        }
        h_right = h_right.child(
            row()
                .key(format!("{}/readout", self.key))
                .w_fit()
                .shrink_by(0.0)
                .px(8.0)
                .h(22.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(readout_str)
                        .shrink_by(0.0)
                        .font(theme.font_tabular(11.0).lh(14.0))
                        .color(ensure_chart_aa_contrast(
                            theme.color_text_secondary,
                            rec,
                            theme.dark,
                        )),
                ),
        );
        header = header.child(h_right);
        let header = self.parts.apply_part(HeatmapPart::Header, header, theme);

        let grid = match active_mode {
            HeatmapMode::Matrix => {
                let row_lbl_w = 56.0_f32;
                let col_count = self.col_labels.len().max(
                    self.values
                        .iter()
                        .map(Vec::len)
                        .max()
                        .unwrap_or(0),
                );
                let row_count = self.values.len().max(1);
                let mut g = col().w_full().min_w(0.0).gap(3.0);
                let col_hdr_h = if col_count > 0 && !self.col_labels.is_empty() {
                    let mut col_hdr = row().w_full().min_w(0.0).gap(3.0).center_y();
                    col_hdr = col_hdr.child(el().w(row_lbl_w).shrink_by(0.0));
                    for cl in &self.col_labels {
                        col_hdr = col_hdr.child(
                            el().grow(1.0).min_w(24.0).center().child(
                                text(cl.clone())
                                    .font(TextStyle::new(11.0, 500.0).lh(14.0))
                                    .color(sec_fg)
                                    .truncate(),
                            ),
                        );
                    }
                    g = g.child(col_hdr);
                    17.0_f32
                } else {
                    0.0_f32
                };

                let mut rows_wrap = col()
                    .key(format!("{}/matrix-rows", self.key))
                    .w_full()
                    .min_w(0.0)
                    .gap(3.0);
                let primary_c = theme.primary.base;
                let hov_stroke_c = if theme.dark {
                    Color::WHITE
                } else {
                    theme.color_text
                };
                for (r_idx, r_vals) in self.values.iter().enumerate() {
                    let r_label = self
                        .row_labels
                        .get(r_idx)
                        .cloned()
                        .unwrap_or_else(|| format!("R{}", r_idx + 1));
                    let mut line = row().w_full().min_w(0.0).gap(3.0).center_y().child(
                        el().w(row_lbl_w)
                            .pr(6.0)
                            .shrink_by(0.0)
                            .justify_end()
                            .child(
                                text(r_label.clone())
                                    .font(TextStyle::new(11.0, 500.0).lh(14.0))
                                    .color(sec_fg)
                                    .truncate(),
                            ),
                    );
                    for (c_idx, &v) in r_vals
                        .iter()
                        .enumerate()
                        .take(col_count.max(r_vals.len()))
                    {
                        let t = ((v - lo) / span).clamp(0.0, 1.0) as f32;
                        let mag = shape_magnitude(t, is_diverging);
                        let matched = ui.band_matches(t);
                        let skey = format!("{r_idx}:{c_idx}");
                        let is_sel = ui.selected_keys.contains(&skey);
                        let cell_bg = active_scale.sample(t, theme.dark);
                        let is_hov = ui.hovered == Some((r_idx, c_idx));
                        let cl = self
                            .col_labels
                            .get(c_idx)
                            .map_or("", String::as_str)
                            .to_owned();
                        let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                        let cb_click = self.on_cell_click.clone();
                        let cb_sel = self.on_select.clone();
                        let enable_select = self.interaction.element_select;
                        let multi = self.interaction.multi_select;
                        let r_lbl_cb = r_label.clone();
                        let cl_cb = cl.clone();
                        let cell_op = if !matched {
                            0.18
                        } else if has_sel && !is_sel {
                            self.interaction.state_style.unselected_opacity
                        } else {
                            1.0
                        };

                        // Per-cell hover handlers are intentionally omitted so sweeping across
                        // 3px inter-cell gaps never emits a None frame; container hover handles it.
                        let mut cell = el()
                            .key(format!("{}/cell-{r_idx}-{c_idx}", self.key))
                            .role("button")
                            .label(format!(
                                "{r_label} {cl}: {}",
                                format_chart_number(v, self.decimals)
                            ))
                            .grow(1.0)
                            .min_w(24.0)
                            .h(self.cell_height)
                            .opacity(cell_op)
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center()
                            .on_press(TxHandler::from_erased(move |mut sa, tx| {
                                let additive = tx.mods.shift || tx.mods.ctrl || tx.mods.cmd;
                                st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                    u.hovered = Some((r_idx, c_idx));
                                    if enable_select {
                                        toggle_selection_key(
                                            &mut u.selected_keys,
                                            skey.clone(),
                                            multi,
                                            additive,
                                        );
                                    }
                                });
                                if let Some(f) = &cb_click {
                                    f(sa.reborrow(), r_idx, c_idx, v, tx);
                                }
                                if let Some(f) = &cb_sel {
                                    let idx = r_idx * col_count.max(1) + c_idx;
                                    f(
                                        sa.reborrow(),
                                        ChartSelectEvent::new(
                                            r_lbl_cb.clone(),
                                            cl_cb.clone(),
                                            idx,
                                            v,
                                        ),
                                        tx,
                                    );
                                }
                            }));

                        let cell_fg = match active_shape {
                            HeatmapShape::Square => {
                                cell = cell.radius(3.0).fill(cell_bg).border(
                                    if is_hov || is_sel { 2.0 } else { 0.0 },
                                    if is_sel {
                                        primary_c
                                    } else if is_hov {
                                        Color::WHITE
                                    } else {
                                        Color::TRANSPARENT
                                    },
                                );
                                best_contrast_ink(cell_bg)
                            }
                            HeatmapShape::Circle
                            | HeatmapShape::SizeScaledRect
                            | HeatmapShape::Diamond => {
                                let sh_kind = active_shape;
                                let glyph_canvas = canvas_with(move |sz: [f32; 2], _sc: f32| {
                                    let cw = sz[0].max(1.0);
                                    let ch = sz[1].max(1.0);
                                    let cx_p = cw * 0.5;
                                    let cy_p = ch * 0.5;
                                    let max_r = (cw.min(ch) * 0.46).max(3.0);
                                    let mut shape = Shape::with_capacity(4);
                                    match sh_kind {
                                        HeatmapShape::Circle => {
                                            let r = (max_r * (0.30 + 0.70 * mag)).max(3.0);
                                            shape = super::common::paint_disc(
                                                shape, cx_p, cy_p, r, cell_bg,
                                            );
                                            if is_hov || is_sel {
                                                shape = super::common::paint_ring_stroke(
                                                    shape,
                                                    cx_p,
                                                    cy_p,
                                                    r + 1.0,
                                                    1.8,
                                                    if is_sel { primary_c } else { hov_stroke_c },
                                                );
                                            }
                                        }
                                        HeatmapShape::SizeScaledRect => {
                                            let s = 0.36 + 0.62 * mag;
                                            let rw = (cw * 0.90 * s).max(6.0);
                                            let rh = (ch * 0.90 * s).max(6.0);
                                            let rx = cx_p - rw * 0.5;
                                            let ry = cy_p - rh * 0.5;
                                            let cr = (3.5_f32).min(rw * 0.25).min(rh * 0.25);
                                            shape = shape.rounded_rect(
                                                [rx, ry, rw, rh],
                                                cr,
                                                cell_bg,
                                            );
                                            if is_hov || is_sel {
                                                shape = shape.stroke_with(
                                                    vec![
                                                        [rx, ry],
                                                        [rx + rw, ry],
                                                        [rx + rw, ry + rh],
                                                        [rx, ry + rh],
                                                    ],
                                                    true,
                                                    1.8,
                                                    LineCap::Round,
                                                    if is_sel { primary_c } else { hov_stroke_c },
                                                );
                                            }
                                        }
                                        HeatmapShape::Diamond => {
                                            let r = (max_r * (0.40 + 0.60 * mag)).max(4.0);
                                            let poly = vec![
                                                [cx_p, cy_p - r],
                                                [cx_p + r, cy_p],
                                                [cx_p, cy_p + r],
                                                [cx_p - r, cy_p],
                                            ];
                                            shape = shape.fill(poly.clone(), cell_bg);
                                            if is_hov || is_sel {
                                                shape = shape.stroke_with(
                                                    poly,
                                                    true,
                                                    1.8,
                                                    LineCap::Round,
                                                    if is_sel { primary_c } else { hov_stroke_c },
                                                );
                                            }
                                        }
                                        HeatmapShape::Square => {}
                                    }
                                    shape
                                })
                                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .inert();
                                cell = cell.child(glyph_canvas);
                                if mag >= 0.48 {
                                    best_contrast_ink(cell_bg)
                                } else {
                                    ensure_chart_aa_contrast(
                                        theme.color_text,
                                        bg,
                                        theme.dark,
                                    )
                                }
                            }
                        };

                        if show_vals && matched {
                            cell = cell.child(
                                text(format_chart_number(v, self.decimals))
                                    .font(
                                        theme
                                            .font_tabular(if is_hov { 11.0 } else { 10.5 })
                                            .lh(13.0),
                                    )
                                    .color(cell_fg),
                            );
                        }
                        line = line.child(cell);
                    }
                    rows_wrap = rows_wrap.child(line);
                }

                // Single container-level gap-bridging hover listener covering the exact matrix rows.
                // Early-returns with `tx.live_only()` whenever the hovered cell has not changed so
                // moving within a cell never triggers a view rebuild storm.
                let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
                let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
                rows_wrap = rows_wrap
                    .on_pointer_move_local_handler(PointerHandler::from_erased(
                        move |_, ev: PointerEvent, tx| {
                            let next = resolve_matrix_hover_cell(
                                ev.x,
                                ev.y,
                                ev.w,
                                ev.h,
                                row_lbl_w,
                                col_count,
                                row_count,
                            );
                            let cur_hov = st_mv
                                .read_with::<HeatmapUiState, _>(&sc_mv, &k_mv, |u| u.hovered)
                                .flatten();
                            if cur_hov == next {
                                tx.live_only();
                                return;
                            }
                            st_mv.update(&sc_mv, &k_mv, HeatmapUiState::default, |u| {
                                u.hovered = next;
                                if ev.w > 120.0 {
                                    u.measured_w = ev.w;
                                }
                            });
                            tx.instant();
                        },
                    ))
                    .on_hover_change_any(move |inside, tx| {
                        if !inside {
                            let cur = st_ex
                                .read_with::<HeatmapUiState, _>(&sc_ex, &k_ex, |u| u.hovered)
                                .flatten();
                            if cur.is_some() {
                                st_ex.update(&sc_ex, &k_ex, HeatmapUiState::default, |u| {
                                    u.hovered = None;
                                });
                                tx.instant();
                            } else {
                                tx.live_only();
                            }
                        } else {
                            tx.live_only();
                        }
                    });

                let est_h = (row_count as f32 * (self.cell_height + 3.0)).max(24.0);
                if !self.annotations.is_empty() {
                    let layout = AnnotationLayout::cartesian(
                        row_lbl_w + 3.0,
                        0.0,
                        420.0,
                        est_h,
                        0.0,
                        col_count.max(1) as f64,
                        0.0,
                        row_count as f64,
                    );
                    let (ann_shape, ann_badges) =
                        paint_annotations(Shape::new(), &self.annotations, layout, theme);
                    let mut overlay_box = el()
                        .w_full()
                        .min_w(0.0)
                        .child(rows_wrap)
                        .child(
                            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .inert()
                                .shape(ann_shape.view_box(480.0, est_h)),
                        );
                    for b in render_annotation_badges(&self.key, ann_badges, 480.0, est_h, theme) {
                        overlay_box = overlay_box.child(b);
                    }
                    g = g.child(overlay_box);
                } else {
                    g = g.child(rows_wrap);
                }

                // Apply finite enter animation WITHOUT `.inert()` so heatmap cells stay clickable.
                if enter.is_active()
                    && let Some(tw) = enter.progress_tween()
                {
                    g = match enter.enter_type() {
                        AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                            if let Some(stw) = enter.sync_rotation_tween(
                                cx,
                                &format!("{}/enter-scale", self.key),
                                0.84,
                                1.0,
                            ) {
                                g.origin(0.5, 0.5).live_scale(&stw).live_opacity(tw)
                            } else {
                                g.live_opacity(tw)
                            }
                        }
                        AnimateType::None => g,
                        _ => g.live_opacity(tw),
                    };
                }

                let grid_w = ui.measured_w.max(220.0);
                let grid_h = (est_h + col_hdr_h).max(60.0);
                let (st_l, sc_l, k_l) = (store.clone(), scope.clone(), self.key.clone());
                let plot_clipped = el()
                    .w_full()
                    .min_w(0.0)
                    .clip_rounded(0.0)
                    .on_layout_any(move |rect, tx| {
                        let prev = st_l
                            .read_with::<HeatmapUiState, _>(&sc_l, &k_l, |u| u.measured_w)
                            .unwrap_or(560.0);
                        if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                            st_l.update(&sc_l, &k_l, HeatmapUiState::default, |u| {
                                u.measured_w = rect[2];
                            });
                        } else {
                            tx.live_only();
                        }
                    })
                    .child(g);

                let tip_content = ui.hovered.map(|(hr, hc)| {
                    let rlbl = self.row_labels.get(hr).map_or("", String::as_str);
                    let clbl = self.col_labels.get(hc).map_or("", String::as_str);
                    let val = self
                        .values
                        .get(hr)
                        .and_then(|rv| rv.get(hc))
                        .copied()
                        .unwrap_or(f64::NAN);
                    let t = ((val - lo) / span).clamp(0.0, 1.0) as f32;
                    let n_cols = col_count.max(1) as f32;
                    let cell_w = ((grid_w - row_lbl_w - n_cols * 3.0) / n_cols).max(1.0);
                    let anchor_x = row_lbl_w + 3.0 + hc as f32 * (cell_w + 3.0) + cell_w * 0.5;
                    let anchor_y =
                        col_hdr_h + hr as f32 * (self.cell_height + 3.0) + self.cell_height * 0.5;
                    (
                        format!("{rlbl} · {clbl}"),
                        vec![ChartTooltipRow::new(
                            if is_zh { "数值" } else { "Value" },
                            format_chart_number(val, self.decimals),
                            Some(active_scale.sample(t, theme.dark)),
                        )],
                        [anchor_x, anchor_y],
                    )
                });
                let tip = render_gliding_tooltip_placed(
                    cx,
                    &self.key,
                    tip_content,
                    [grid_w, grid_h],
                );
                let tip = self.parts.apply_part(HeatmapPart::Tooltip, tip, theme);
                el()
                    .w_full()
                    .min_w(0.0)
                    .child(plot_clipped)
                    .child(tip)
            }
            HeatmapMode::Calendar => {
                let weeks = self
                    .calendar_weeks
                    .unwrap_or_else(|| effective_cal.len().div_ceil(7).max(4));
                let cell_sz = 15.0_f32;
                let cell_gap = 3.0_f32;
                let cell_pitch = cell_sz + cell_gap;
                let header_h = 15.0_f32;
                let cal_cont = self.calendar_continuous;
                let day_names = if is_zh {
                    ["", "一", "", "三", "", "五", ""]
                } else {
                    ["", "Mon", "", "Wed", "", "Fri", ""]
                };
                let day_col = col()
                    .w(28.0)
                    .pt(header_h + cell_gap)
                    .gap(cell_gap)
                    .shrink_by(0.0)
                    .children(day_names.into_iter().map(|d| {
                        el().h(cell_sz).justify_end().center_y().pr(4.0).child(
                            text(d)
                                .font(TextStyle::new(9.5, 500.0).lh(12.0))
                                .color(sec_fg),
                        )
                    }));
                let subtle_border = if theme.dark {
                    Color::WHITE.alpha(0.08)
                } else {
                    Color::BLACK.alpha(0.08)
                };
                let grid_cols_w =
                    weeks as f32 * cell_sz + weeks.saturating_sub(1) as f32 * cell_gap;
                let grid_rows_h = 7.0 * cell_sz + 6.0 * cell_gap;
                let week_headers =
                    compute_calendar_week_headers(weeks, &effective_cal, cell_sz, cell_gap);
                let mut header_strip = el()
                    .key(format!("{}/cal-week-headers", self.key))
                    .w(grid_cols_w)
                    .h(header_h)
                    .shrink_by(0.0);
                for hdr in week_headers {
                    header_strip = header_strip.child(
                        row()
                            .key(format!("{}/cal-wh-{}", self.key, hdr.week_index))
                            .pin(Some(hdr.x), Some(0.0), None, None)
                            .w(hdr.width)
                            .h(header_h)
                            .center_y()
                            .inert()
                            .child(
                                text(hdr.label)
                                    .font(theme.font_tabular(9.5).lh(12.0))
                                    .color(sec_fg),
                            ),
                    );
                }

                let total_cells = effective_cal.len();
                let mut wk_cols = Vec::with_capacity(weeks);
                for w in 0..weeks {
                    let mut day_els = Vec::with_capacity(7);
                    for d in 0..7 {
                        let idx = w * 7 + d;
                        let Some(entry) = effective_cal.get(idx) else {
                            day_els.push(el().size(cell_sz, cell_sz));
                            continue;
                        };
                        let t = ((entry.value - lo) / span).clamp(0.0, 1.0) as f32;
                        let matched = ui.band_matches(t);
                        let bucket_bg = if cal_cont {
                            active_scale.sample(t, theme.dark)
                        } else if entry.value <= 0.0 || t < 0.01 {
                            rec
                        } else {
                            let qt = (t * 4.0).ceil().clamp(1.0, 4.0) / 4.0;
                            active_scale.sample(qt, theme.dark)
                        };
                        let is_hov = ui.hovered_cal == Some(idx);
                        let skey = format!("cal:{idx}");
                        let is_sel = ui.selected_keys.contains(&skey);
                        let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                        let val_c = entry.value;
                        let date_cb = entry.date.clone();
                        let cb_click = self.on_cell_click.clone();
                        let cb_sel = self.on_select.clone();
                        let enable_select = self.interaction.element_select;
                        let multi = self.interaction.multi_select;

                        // Per-cell hover handlers are removed; container hover bridges all 3px gaps.
                        day_els.push(
                            el().key(format!("{}/cal-{idx}", self.key))
                                .role("button")
                                .label(format!(
                                    "{}: {}",
                                    entry.date,
                                    format_chart_number(entry.value, self.decimals)
                                ))
                                .size(cell_sz, cell_sz)
                                .radius(3.0)
                                .fill(bucket_bg)
                                .opacity(if matched { 1.0 } else { 0.22 })
                                .border(
                                    if is_hov || is_sel { 1.8 } else { 1.0 },
                                    if is_sel {
                                        theme.primary.base
                                    } else if is_hov {
                                        if theme.dark {
                                            Color::WHITE
                                        } else {
                                            theme.primary.base
                                        }
                                    } else {
                                        subtle_border
                                    },
                                )
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .on_press(TxHandler::from_erased(move |mut sa, tx| {
                                    let additive = tx.mods.shift || tx.mods.ctrl || tx.mods.cmd;
                                    st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                        u.hovered_cal = Some(idx);
                                        if enable_select {
                                            toggle_selection_key(
                                                &mut u.selected_keys,
                                                skey.clone(),
                                                multi,
                                                additive,
                                            );
                                        }
                                    });
                                    if let Some(f) = &cb_click {
                                        f(sa.reborrow(), d, w, val_c, tx);
                                    }
                                    if let Some(f) = &cb_sel {
                                        f(
                                            sa.reborrow(),
                                            ChartSelectEvent::new(
                                                "calendar",
                                                date_cb.clone(),
                                                idx,
                                                val_c,
                                            ),
                                            tx,
                                        );
                                    }
                                })),
                        );
                    }
                    wk_cols.push(col().gap(cell_gap).shrink_by(0.0).children(day_els));
                }

                let cal_h = header_h + cell_gap + grid_rows_h + 12.0;
                let grid_w = ui.measured_w.max(240.0);
                let inner_total_w = 28.0 + 6.0 + grid_cols_w;
                let grid_origin_x = ((grid_w - inner_total_w) * 0.5).max(0.0) + 34.0;
                let grid_origin_y = 6.0 + header_h + cell_gap;

                let (st_mv, sc_mv, k_mv) = (store.clone(), scope.clone(), self.key.clone());
                let (st_ex, sc_ex, k_ex) = (store.clone(), scope.clone(), self.key.clone());
                let cal_cells_row = row()
                    .key(format!("{}/cal-grid", self.key))
                    .size(grid_cols_w, grid_rows_h)
                    .gap(cell_gap)
                    .shrink_by(0.0)
                    .on_pointer_move_local_handler(PointerHandler::from_erased(
                        move |_, ev: PointerEvent, tx| {
                            let cx_local = ev.x.clamp(0.0, (grid_cols_w - 0.01).max(0.0));
                            let cy_local = ev.y.clamp(0.0, (grid_rows_h - 0.01).max(0.0));
                            let next = nearest_calendar_cell(
                                cx_local,
                                cy_local,
                                weeks,
                                7,
                                cell_pitch,
                                0.0,
                                0.0,
                                total_cells,
                            );
                            let cur_hov = st_mv
                                .read_with::<HeatmapUiState, _>(&sc_mv, &k_mv, |u| u.hovered_cal)
                                .flatten();
                            if cur_hov == next {
                                tx.live_only();
                                return;
                            }
                            st_mv.update(&sc_mv, &k_mv, HeatmapUiState::default, |u| {
                                u.hovered_cal = next;
                            });
                            tx.instant();
                        },
                    ))
                    .on_hover_change_any(move |inside, tx| {
                        if !inside {
                            let cur = st_ex
                                .read_with::<HeatmapUiState, _>(&sc_ex, &k_ex, |u| u.hovered_cal)
                                .flatten();
                            if cur.is_some() {
                                st_ex.update(&sc_ex, &k_ex, HeatmapUiState::default, |u| {
                                    u.hovered_cal = None;
                                });
                                tx.instant();
                            } else {
                                tx.live_only();
                            }
                        } else {
                            tx.live_only();
                        }
                    })
                    .children(wk_cols);

                let (st_l, sc_l, k_l) = (store.clone(), scope.clone(), self.key.clone());
                let mut cal_body = row()
                    .w_full()
                    .min_w(0.0)
                    .center()
                    .gap(6.0)
                    .items_start()
                    .clip_rounded(0.0)
                    .child(day_col)
                    .child(
                        col()
                            .gap(cell_gap)
                            .shrink_by(0.0)
                            .child(header_strip)
                            .child(cal_cells_row),
                    );
                if enter.is_active()
                    && let Some(tw) = enter.progress_tween()
                {
                    cal_body = match enter.enter_type() {
                        AnimateType::ZoomIn | AnimateType::SectorIn | AnimateType::WaveIn => {
                            if let Some(stw) = enter.sync_rotation_tween(
                                cx,
                                &format!("{}/enter-scale", self.key),
                                0.84,
                                1.0,
                            ) {
                                cal_body.origin(0.5, 0.5).live_scale(&stw).live_opacity(tw)
                            } else {
                                cal_body.live_opacity(tw)
                            }
                        }
                        AnimateType::None => cal_body,
                        _ => cal_body.live_opacity(tw),
                    };
                }

                let cal_clipped = el()
                    .w_full()
                    .min_w(0.0)
                    .py(6.0)
                    .clip_rounded(0.0)
                    .on_layout_any(move |rect, tx| {
                        let prev = st_l
                            .read_with::<HeatmapUiState, _>(&sc_l, &k_l, |u| u.measured_w)
                            .unwrap_or(560.0);
                        if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                            st_l.update(&sc_l, &k_l, HeatmapUiState::default, |u| {
                                u.measured_w = rect[2];
                            });
                        } else {
                            tx.live_only();
                        }
                    })
                    .child(cal_body);

                let tip_content = ui
                    .hovered_cal
                    .and_then(|ci| effective_cal.get(ci).map(|e| (ci, e)))
                    .map(|(ci, entry)| {
                        let t = ((entry.value - lo) / span).clamp(0.0, 1.0) as f32;
                        let swatch_c = if cal_cont {
                            active_scale.sample(t, theme.dark)
                        } else if entry.value <= 0.0 || t < 0.01 {
                            rec
                        } else {
                            let qt = (t * 4.0).ceil().clamp(1.0, 4.0) / 4.0;
                            active_scale.sample(qt, theme.dark)
                        };
                        let w_idx = ci / 7;
                        let d_idx = ci % 7;
                        let anchor_x = (grid_origin_x + w_idx as f32 * cell_pitch + cell_sz * 0.5)
                            .clamp(0.0, grid_w);
                        let anchor_y = (grid_origin_y + d_idx as f32 * cell_pitch + cell_sz * 0.5)
                            .clamp(0.0, cal_h);
                        (
                            entry.date.clone(),
                            vec![ChartTooltipRow::new(
                                if cal_cont {
                                    if is_zh { "数值" } else { "Value" }
                                } else if is_zh {
                                    "计数"
                                } else {
                                    "Count"
                                },
                                format_chart_number(entry.value, self.decimals),
                                Some(swatch_c),
                            )],
                            [anchor_x, anchor_y],
                        )
                    });
                let tip = render_gliding_tooltip_placed(
                    cx,
                    &self.key,
                    tip_content,
                    [grid_w, cal_h],
                );
                let tip = self.parts.apply_part(HeatmapPart::Tooltip, tip, theme);
                el()
                    .w_full()
                    .min_w(0.0)
                    .child(cal_clipped)
                    .child(tip)
            }
        };
        let grid = self.parts.apply_part(HeatmapPart::Grid, grid, theme);

        // Interactive color-scale filter stop chips (Low / Mid / High) + gradient ramp
        let swatch_steps = 12usize;
        let legend_bar = row()
            .w(128.0)
            .h(8.0)
            .radius(4.0)
            .clip_rounded(4.0)
            .children((0..swatch_steps).map(|i| {
                let t = i as f32 / (swatch_steps - 1) as f32;
                let op = if ui.band_matches(t) { 1.0 } else { 0.22 };
                el().grow(1.0)
                    .h_full()
                    .fill(scale_alpha(active_scale.sample(t, theme.dark), op))
            }));
        let mut legend = row()
            .w_full()
            .justify_end()
            .flex_wrap()
            .center_y()
            .gap(6.0);
        for (bit, id, lbl) in [
            (0b001_u8, "low", if is_zh { "低" } else { "Low" }),
            (0b010_u8, "mid", if is_zh { "中" } else { "Mid" }),
            (0b100_u8, "high", if is_zh { "高" } else { "High" }),
        ] {
            let active = (ui.scale_band_mask & bit) != 0;
            let (st_b, sc_b, k_b) = (store.clone(), scope.clone(), self.key.clone());
            legend = legend.child(build_chip_button(
                format!("{}/scale-{id}", self.key),
                lbl,
                active,
                theme,
                TxHandler::from_erased(move |_, _| {
                    st_b.update(&sc_b, &k_b, HeatmapUiState::default, |u| {
                        u.scale_band_mask ^= bit;
                        if u.scale_band_mask == 0b111 {
                            u.scale_band_mask = 0;
                        }
                    });
                }),
            ));
        }
        legend = legend
            .child(
                text(format!(
                    "{} ({})",
                    loc.low,
                    format_chart_number(lo, self.decimals)
                ))
                .font(theme.font_tabular(10.5).lh(13.0))
                .color(sec_fg),
            )
            .child(legend_bar)
            .child(
                text(format!(
                    "{} ({})",
                    loc.high,
                    format_chart_number(hi, self.decimals)
                ))
                .font(theme.font_tabular(10.5).lh(13.0))
                .color(sec_fg),
            );
        let legend = self.parts.apply_part(HeatmapPart::Legend, legend, theme);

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
                grid,
                Some(legend),
                self.legend_position,
            ));

        self.parts.apply_root(root, theme)
    }
}

// ---------------------------------------------------------------------------
// Variant 4: Continuous 2D Gaussian KDE Density Heatmap
// ---------------------------------------------------------------------------

/// One weighted 2D sample point fed into [`DensityHeatmapChart`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensityPoint {
    pub x: f64,
    pub y: f64,
    pub weight: f64,
}

impl DensityPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y, weight: 1.0 }
    }

    pub fn with_weight(mut self, weight: f64) -> Self {
        self.weight = if weight.is_finite() {
            weight.max(0.0)
        } else {
            0.0
        };
        self
    }
}

/// Semantic sub-parts exposed by [`DensityHeatmapChart`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DensityHeatmapPart {
    Root,
    Header,
    Plot,
    Tooltip,
    Legend,
}

#[derive(Clone, Debug)]
struct KdeGrid {
    hash: u64,
    cols: usize,
    rows: usize,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    bandwidth: f64,
    max_density: f64,
    /// Row-major (`row * cols + col`) evaluated KDE densities (`row = 0` at `y_min`).
    values: Vec<f64>,
}

impl KdeGrid {
    fn sample_cell(&self, col: usize, row: usize) -> f64 {
        let c = col.min(self.cols.saturating_sub(1));
        let r = row.min(self.rows.saturating_sub(1));
        self.values.get(r * self.cols + c).copied().unwrap_or(0.0)
    }
}

#[derive(Clone)]
struct KdeCacheEntry {
    grid: Rc<KdeGrid>,
}

#[derive(Clone)]
struct DensityLiveHandles {
    pos: Live<[f32; 2]>,
    opacity: Live<f32>,
    title: LiveText,
    density: LiveText,
    relative: LiveText,
    swatch: Live<Color>,
    hover_active: Rc<Cell<bool>>,
}

impl DensityLiveHandles {
    fn new(initial_swatch: Color) -> Self {
        Self {
            pos: Live::new([0.0, 0.0]),
            opacity: Live::new(0.0),
            title: LiveText::new("(0.00, 0.00)"),
            density: LiveText::new("0.00"),
            relative: LiveText::new("0%"),
            swatch: Live::new(initial_swatch),
            hover_active: Rc::new(Cell::new(false)),
        }
    }
}

fn fnv1a_hash_kde(
    points: &[DensityPoint],
    cols: usize,
    rows: usize,
    bandwidth: Option<f64>,
    x_dom: Option<(f64, f64)>,
    y_dom: Option<(f64, f64)>,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix_u64 = |state: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            *state ^= u64::from(b);
            *state = state.wrapping_mul(0x0100_0000_01b3);
        }
    };
    mix_u64(&mut h, cols as u64);
    mix_u64(&mut h, rows as u64);
    mix_u64(&mut h, bandwidth.map_or(0, f64::to_bits));
    mix_u64(&mut h, x_dom.map_or(0, |(a, _)| a.to_bits()));
    mix_u64(&mut h, x_dom.map_or(0, |(_, b)| b.to_bits()));
    mix_u64(&mut h, y_dom.map_or(0, |(a, _)| a.to_bits()));
    mix_u64(&mut h, y_dom.map_or(0, |(_, b)| b.to_bits()));
    mix_u64(&mut h, points.len() as u64);
    for p in points {
        mix_u64(&mut h, p.x.to_bits());
        mix_u64(&mut h, p.y.to_bits());
        mix_u64(&mut h, p.weight.to_bits());
    }
    h
}

/// Evaluates `sum_i w_i * exp(-((x - x_i)^2 + (y - y_i)^2) / (2 * h^2))` across a
/// `cols x rows` lattice using Silverman's rule default bandwidth when `bandwidth` is `None`.
fn compute_kde_grid(
    points: &[DensityPoint],
    cols: usize,
    rows: usize,
    bandwidth: Option<f64>,
    x_dom: Option<(f64, f64)>,
    y_dom: Option<(f64, f64)>,
    hash: u64,
) -> KdeGrid {
    let cols = cols.clamp(8, 128);
    let rows = rows.clamp(8, 96);
    let valid: Vec<DensityPoint> = points
        .iter()
        .copied()
        .filter(|p| p.x.is_finite() && p.y.is_finite() && p.weight.is_finite() && p.weight > 0.0)
        .collect();

    if valid.is_empty() {
        let (x_min, x_max) = x_dom.unwrap_or((0.0, 1.0));
        let (y_min, y_max) = y_dom.unwrap_or((0.0, 1.0));
        return KdeGrid {
            hash,
            cols,
            rows,
            x_min,
            x_max: x_max.max(x_min + 1e-6),
            y_min,
            y_max: y_max.max(y_min + 1e-6),
            bandwidth: 1.0,
            max_density: 0.0,
            values: vec![0.0; cols * rows],
        };
    }

    let (mut mn_x, mut mx_x) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut mn_y, mut mx_y) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut w_sum = 0.0_f64;
    let mut wx_sum = 0.0_f64;
    let mut wy_sum = 0.0_f64;
    for p in &valid {
        mn_x = mn_x.min(p.x);
        mx_x = mx_x.max(p.x);
        mn_y = mn_y.min(p.y);
        mx_y = mx_y.max(p.y);
        w_sum += p.weight;
        wx_sum += p.weight * p.x;
        wy_sum += p.weight * p.y;
    }

    let mean_x = wx_sum / w_sum.max(1e-12);
    let mean_y = wy_sum / w_sum.max(1e-12);
    let mut var_x = 0.0_f64;
    let mut var_y = 0.0_f64;
    for p in &valid {
        let dx = p.x - mean_x;
        let dy = p.y - mean_y;
        var_x += p.weight * dx * dx;
        var_y += p.weight * dy * dy;
    }
    let sx = (var_x / w_sum.max(1e-12)).sqrt();
    let sy = (var_y / w_sum.max(1e-12)).sqrt();
    let span_x_raw = (mx_x - mn_x).max(0.0);
    let span_y_raw = (my_span(mn_y, mx_y)).max(0.0);

    let h = bandwidth
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or_else(|| {
            let n = valid.len().max(1) as f64;
            let sigma = ((sx * sx + sy * sy) * 0.5).sqrt();
            let silverman = sigma * n.powf(-1.0 / 6.0);
            if silverman > 1e-9 {
                silverman
            } else {
                span_x_raw.max(span_y_raw).max(1.0) * 0.14
            }
        });

    let pad_x = if span_x_raw > 1e-9 {
        (span_x_raw * 0.12).max(h * 0.6)
    } else {
        (h * 2.5).max(1.0)
    };
    let pad_y = if span_y_raw > 1e-9 {
        (span_y_raw * 0.12).max(h * 0.6)
    } else {
        (h * 2.5).max(1.0)
    };
    let (x_min, x_max) = x_dom
        .map(|(a, b)| (a.min(b), a.max(b).max(a.min(b) + 1e-6)))
        .unwrap_or((mn_x - pad_x, mx_x + pad_x));
    let (y_min, y_max) = y_dom
        .map(|(a, b)| (a.min(b), a.max(b).max(a.min(b) + 1e-6)))
        .unwrap_or((mn_y - pad_y, mx_y + pad_y));

    let inv_two_h2 = 1.0 / (2.0 * h * h).max(1e-18);
    let dx_step = (x_max - x_min) / cols.max(1) as f64;
    let dy_step = (y_max - y_min) / rows.max(1) as f64;

    let mut values = Vec::with_capacity(cols * rows);
    let mut max_density = 0.0_f64;
    for r in 0..rows {
        let y = y_min + (r as f64 + 0.5) * dy_step;
        for c in 0..cols {
            let x = x_min + (c as f64 + 0.5) * dx_step;
            let mut acc = 0.0_f64;
            for p in &valid {
                let ddx = x - p.x;
                let ddy = y - p.y;
                acc += p.weight * (-(ddx * ddx + ddy * ddy) * inv_two_h2).exp();
            }
            if acc.is_finite() {
                max_density = max_density.max(acc);
                values.push(acc);
            } else {
                values.push(0.0);
            }
        }
    }

    KdeGrid {
        hash,
        cols,
        rows,
        x_min,
        x_max,
        y_min,
        y_max,
        bandwidth: h,
        max_density,
        values,
    }
}

#[inline]
fn my_span(mn_y: f64, mx_y: f64) -> f64 {
    mx_y - mn_y
}

/// Extracts marching-squares contour isoline segments across normalized densities for `level`.
fn paint_kde_contours(
    mut shape: Shape,
    grid: &KdeGrid,
    cw: f32,
    ch: f32,
    levels: &[f64],
    stroke_c: Color,
) -> Shape {
    if grid.cols < 2 || grid.rows < 2 || grid.max_density <= 1e-12 {
        return shape;
    }
    let inv_max = 1.0 / grid.max_density;
    let cell_w = cw / grid.cols as f32;
    let cell_h = ch / grid.rows as f32;
    let interp = |a: [f32; 2], b: [f32; 2], va: f64, vb: f64, lv: f64| -> [f32; 2] {
        let denom = vb - va;
        let t = if denom.abs() < 1e-12 {
            0.5
        } else {
            ((lv - va) / denom).clamp(0.0, 1.0) as f32
        };
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };

    for &lv in levels {
        for r in 0..(grid.rows - 1) {
            let y0 = ch - (r as f32 + 0.5) * cell_h;
            let y1 = ch - (r as f32 + 1.5) * cell_h;
            for c in 0..(grid.cols - 1) {
                let x0 = (c as f32 + 0.5) * cell_w;
                let x1 = (c as f32 + 1.5) * cell_w;
                let v0 = grid.sample_cell(c, r) * inv_max;
                let v1 = grid.sample_cell(c + 1, r) * inv_max;
                let v2 = grid.sample_cell(c + 1, r + 1) * inv_max;
                let v3 = grid.sample_cell(c, r + 1) * inv_max;

                let p0 = [x0, y0];
                let p1 = [x1, y0];
                let p2 = [x1, y1];
                let p3 = [x0, y1];

                let mut hits = Vec::with_capacity(4);
                if (v0 < lv) != (v1 < lv) {
                    hits.push(interp(p0, p1, v0, v1, lv));
                }
                if (v1 < lv) != (v2 < lv) {
                    hits.push(interp(p1, p2, v1, v2, lv));
                }
                if (v2 < lv) != (v3 < lv) {
                    hits.push(interp(p2, p3, v2, v3, lv));
                }
                if (v3 < lv) != (v0 < lv) {
                    hits.push(interp(p3, p0, v3, v0, lv));
                }
                if hits.len() == 2 {
                    shape = shape.segment(hits[0], hits[1], 1.0, LineCap::Round, stroke_c);
                } else if hits.len() == 4 {
                    shape = shape
                        .segment(hits[0], hits[1], 1.0, LineCap::Round, stroke_c)
                        .segment(hits[2], hits[3], 1.0, LineCap::Round, stroke_c);
                }
            }
        }
    }
    shape
}

/// Continuous 2D Gaussian KDE Density Heatmap (`DensityHeatmapChart`) with `WidgetStore`-cached
/// kernel evaluation, silky spectral ramp (`HeatmapColorScale::Spectral` default), optional
/// marching-squares contour isolines, crisp X/Y axes, gradient legend bar, and unclipped gliding
/// cursor density tooltip. Strict `0-FPS` idle.
pub struct DensityHeatmapChart {
    key: String,
    title: Option<String>,
    points: Vec<DensityPoint>,
    config: DensityHeatmapConfig,
    height: f32,
    x_label: Option<String>,
    y_label: Option<String>,
    x_domain: Option<(f64, f64)>,
    y_domain: Option<(f64, f64)>,
    decimals: usize,
    animate: ChartAnimate,
    replay_token: u64,
    parts: PartModifiers<DensityHeatmapPart>,
}

impl DensityHeatmapChart {
    pub fn new(key: impl Into<String>, points: Vec<DensityPoint>) -> Self {
        Self {
            key: key.into(),
            title: None,
            points,
            config: DensityHeatmapConfig::default(),
            height: 240.0,
            x_label: None,
            y_label: None,
            x_domain: None,
            y_domain: None,
            decimals: 2,
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn config(mut self, config: DensityHeatmapConfig) -> Self {
        self.config = config;
        self
    }

    pub fn grid_size(mut self, cols: usize, rows: usize) -> Self {
        self.config = self.config.grid_size(cols, rows);
        self
    }

    pub fn bandwidth(mut self, bandwidth: f64) -> Self {
        self.config = self.config.bandwidth(bandwidth);
        self
    }

    pub fn color_scale(mut self, scale: HeatmapColorScale) -> Self {
        self.config = self.config.color_scale(scale);
        self
    }

    pub fn show_contours(mut self, show: bool) -> Self {
        self.config = self.config.show_contours(show);
        self
    }

    pub fn show_axes(mut self, show: bool) -> Self {
        self.config = self.config.show_axes(show);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.clamp(140.0, 420.0);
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

    pub fn x_domain(mut self, min: f64, max: f64) -> Self {
        if min.is_finite() && max.is_finite() {
            self.x_domain = Some((min.min(max), max.max(min) + 1e-6 * if (max - min).abs() < 1e-9 { 1.0 } else { 0.0 }));
        }
        self
    }

    pub fn y_domain(mut self, min: f64, max: f64) -> Self {
        if min.is_finite() && max.is_finite() {
            self.y_domain = Some((min.min(max), max.max(min) + 1e-6 * if (max - min).abs() < 1e-9 { 1.0 } else { 0.0 }));
        }
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(4);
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

    pub fn parts(mut self, parts: PartModifiers<DensityHeatmapPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let enter = chart_enter_progress(cx, &self.key, self.animate, self.replay_token);

        let bg = chart_surface(theme);
        let rec = chart_recessed(theme);
        let sec_fg = ensure_chart_aa_contrast(theme.color_text_secondary, bg, theme.dark);

        let hash = fnv1a_hash_kde(
            &self.points,
            self.config.grid_cols,
            self.config.grid_rows,
            self.config.bandwidth,
            self.x_domain,
            self.y_domain,
        );
        let cache_key = format!("{}/kde-cache", self.key);
        let grid = match store.get::<KdeCacheEntry>(&scope, &cache_key) {
            Some(entry) if entry.grid.hash == hash => entry.grid,
            _ => {
                let g = Rc::new(compute_kde_grid(
                    &self.points,
                    self.config.grid_cols,
                    self.config.grid_rows,
                    self.config.bandwidth,
                    self.x_domain,
                    self.y_domain,
                    hash,
                ));
                store.set_silent(&scope, &cache_key, KdeCacheEntry { grid: g.clone() });
                g
            }
        };

        let plot_h = self.height;
        let scale = self.config.color_scale;
        let show_contours = self.config.show_contours;
        let dark = theme.dark;
        let motion = theme.motion;
        let decimals = self.decimals;
        let initial_swatch = scale.sample(0.0, dark);
        let handles = store.get_or_insert_with(
            &scope,
            format!("{}/live-tip", self.key),
            || DensityLiveHandles::new(initial_swatch),
        );

        let contour_c = if dark {
            Color::WHITE.alpha(0.55)
        } else {
            Color::BLACK.alpha(0.42)
        };
        let grid_draw = grid.clone();
        let field_canvas = cx.memo(
            format!("{}/kde-field-memo", self.key),
            (hash, scale, show_contours, dark),
            move |_mcx| {
                canvas_with(move |sz: [f32; 2], _sc: f32| {
                    let cw = sz[0].max(1.0);
                    let ch = sz[1].max(1.0);
                    let cols = grid_draw.cols.max(1);
                    let rows = grid_draw.rows.max(1);
                    let cell_w = cw / cols as f32;
                    let cell_h = ch / rows as f32;
                    let inv_max = if grid_draw.max_density > 1e-12 {
                        1.0 / grid_draw.max_density
                    } else {
                        0.0
                    };
                    let mut sh = Shape::with_capacity(cols * rows + 32);
                    // Slightly overlap each quad by 0.6px to eliminate subpixel seams/moiré banding.
                    for r in 0..rows {
                        let y0 = ch - (r as f32 + 1.0) * cell_h;
                        for c in 0..cols {
                            let x0 = c as f32 * cell_w;
                            let norm =
                                (grid_draw.sample_cell(c, r) * inv_max).clamp(0.0, 1.0) as f32;
                            let col_c = scale.sample(norm, dark);
                            sh = sh.fill(
                                vec![
                                    [x0, y0],
                                    [x0 + cell_w + 0.6, y0],
                                    [x0 + cell_w + 0.6, y0 + cell_h + 0.6],
                                    [x0, y0 + cell_h + 0.6],
                                ],
                                col_c,
                            );
                        }
                    }
                    if show_contours {
                        sh = paint_kde_contours(
                            sh,
                            &grid_draw,
                            cw,
                            ch,
                            &[0.20, 0.40, 0.60, 0.80],
                            contour_c,
                        );
                    }
                    sh
                })
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
            },
        );

        let lbl_density = if is_zh { "密度" } else { "Density" };
        let lbl_relative = if is_zh { "相对强度" } else { "Relative" };
        let grid_mv = grid.clone();
        let h_mv = handles.clone();
        let h_ex = handles.clone();

        let plot_clipped = el()
            .key(format!("{}/plot", self.key))
            .w_full()
            .min_w(120.0)
            .h(plot_h)
            .radius(theme.border_radius_sm)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius_sm)
            .cursor(Cursor::Crosshair)
            .on_pointer_move_local_handler(PointerHandler::from_erased(
                move |_, ev: PointerEvent, tx| {
                    let pw = ev.w.max(1.0);
                    let ph = ev.h.max(1.0);
                    let hx = ev.x.clamp(0.0, pw);
                    let hy = ev.y.clamp(0.0, ph);
                    let fx = (hx / pw).clamp(0.0, 1.0);
                    let fy = (1.0 - hy / ph).clamp(0.0, 1.0);
                    let xv = grid_mv.x_min + fx as f64 * (grid_mv.x_max - grid_mv.x_min);
                    let yv = grid_mv.y_min + fy as f64 * (grid_mv.y_max - grid_mv.y_min);
                    let gc = ((fx * grid_mv.cols as f32).floor() as usize)
                        .min(grid_mv.cols.saturating_sub(1));
                    let gr = ((fy * grid_mv.rows as f32).floor() as usize)
                        .min(grid_mv.rows.saturating_sub(1));
                    let d_val = grid_mv.sample_cell(gc, gr);
                    let d_norm = if grid_mv.max_density > 1e-12 {
                        (d_val / grid_mv.max_density).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let swatch_c = scale.sample(d_norm as f32, dark);
                    let title_str = format!(
                        "({}, {})",
                        format_chart_number(xv, decimals),
                        format_chart_number(yv, decimals)
                    );
                    let density_str = format_chart_number(d_val, decimals);
                    let rel_str = format!("{:.0}%", d_norm * 100.0);
                    let rect = compute_tooltip_rect(
                        hx,
                        hy,
                        pw,
                        ph,
                        &title_str,
                        &[
                            ChartTooltipRow::new(lbl_density, &density_str, Some(swatch_c)),
                            ChartTooltipRow::new(lbl_relative, &rel_str, None),
                        ],
                    );
                    h_mv.title.set_instant(title_str);
                    h_mv.density.set_instant(density_str);
                    h_mv.relative.set_instant(rel_str);
                    h_mv.swatch.snap(swatch_c);
                    if !h_mv.hover_active.get() {
                        h_mv.hover_active.set(true);
                        h_mv.pos.snap([rect.x, rect.y]);
                        if motion {
                            h_mv.opacity.set(1.0);
                        } else {
                            h_mv.opacity.snap(1.0);
                        }
                    } else {
                        if motion {
                            h_mv.pos.set([rect.x, rect.y]);
                        } else {
                            h_mv.pos.snap([rect.x, rect.y]);
                        }
                        if h_mv.opacity.get() < 0.999 {
                            if motion {
                                h_mv.opacity.set(1.0);
                            } else {
                                h_mv.opacity.snap(1.0);
                            }
                        }
                    }
                    tx.live_only();
                },
            ))
            .on_hover_change_any(move |inside, tx| {
                if !inside && h_ex.hover_active.replace(false) {
                    if motion {
                        h_ex.opacity.set(0.0);
                    } else {
                        h_ex.opacity.snap(0.0);
                    }
                }
                tx.live_only();
            })
            .child(enter.wrap_plot(&self.key, field_canvas));

        let tip_bg = if dark {
            hex(0x1F1F1F)
        } else {
            Color::WHITE.alpha(0.96)
        };
        let contrast_bg = chart_tooltip_surface(theme);
        let border_c = if dark { hex(0x303030) } else { hex(0xF0F0F0) };
        let lbl_fg = ensure_chart_aa_contrast(theme.color_text_secondary, contrast_bg, dark);
        let title_fg = ensure_chart_aa_contrast(theme.color_text, contrast_bg, dark);
        let mut val_font = theme.font_tabular(12.0).lh(16.0);
        val_font.weight = 600.0;
        let tip_card = col()
            .key(format!("{}/g2-tooltip", self.key))
            .pin(Some(0.0), Some(0.0), None, None)
            .min_w(120.0)
            .px(12.0)
            .py(10.0)
            .gap(5.0)
            .radius(4.0)
            .fill(tip_bg)
            .border(1.0, border_c)
            .box_shadow(Shadow {
                x: 0.0,
                y: 6.0,
                blur: 12.0,
                spread: 0.0,
                color: Color::BLACK.alpha(if dark { 0.44 } else { 0.12 }),
                ..Shadow::default()
            })
            .inert()
            .child(
                text("(0.00, 0.00)")
                    .font(TextStyle::new(12.0, 600.0).lh(16.0))
                    .color(title_fg)
                    .live_text_reflow(&handles.title),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .gap(16.0)
                    .center_y()
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .shrink_by(0.0)
                            .child(
                                el().size(6.0, 6.0)
                                    .radius(3.0)
                                    .shrink_by(0.0)
                                    .fill(initial_swatch)
                                    .live_fill(&handles.swatch),
                            )
                            .child(
                                text(lbl_density)
                                    .font(TextStyle::new(12.0, 400.0).lh(16.0))
                                    .color(lbl_fg),
                            ),
                    )
                    .child(
                        text("0.00")
                            .font(val_font)
                            .color(title_fg)
                            .shrink_by(0.0)
                            .live_text_reflow(&handles.density),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .gap(16.0)
                    .center_y()
                    .child(
                        text(lbl_relative)
                            .font(TextStyle::new(12.0, 400.0).lh(16.0))
                            .color(lbl_fg),
                    )
                    .child(
                        text("0%")
                            .font(val_font)
                            .color(title_fg)
                            .shrink_by(0.0)
                            .live_text_reflow(&handles.relative),
                    ),
            );
        let tip =
            apply_persistent_tooltip_motion(tip_card, &handles.pos, &handles.opacity, theme);
        let tip = self.parts.apply_part(DensityHeatmapPart::Tooltip, tip, theme);

        let plot_host = el()
            .grow(1.0)
            .min_w(120.0)
            .h(plot_h)
            .child(plot_clipped)
            .child(tip);
        let plot_host = self
            .parts
            .apply_part(DensityHeatmapPart::Plot, plot_host, theme);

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
        let bw_badge = format!(
            "h = {}",
            format_chart_number(grid.bandwidth, self.decimals.max(2))
        );
        header = header.child(
            el().px(8.0)
                .h(22.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(bw_badge)
                        .font(theme.font_tabular(10.5).lh(13.0))
                        .color(ensure_chart_aa_contrast(
                            theme.color_text_secondary,
                            rec,
                            dark,
                        )),
                ),
        );
        let header = self
            .parts
            .apply_part(DensityHeatmapPart::Header, header, theme);

        let body = if self.config.show_axes {
            let (y_lo, y_hi, y_step) = compute_nice_bounds(grid.y_min, grid.y_max, false, 4);
            let mut y_ticks = Vec::new();
            let mut cur_y = y_lo;
            let mut guard = 0usize;
            while cur_y <= y_hi + y_step * 0.01 && guard < 10 {
                y_ticks.push(cur_y);
                cur_y += y_step;
                guard += 1;
            }
            let y_col = col()
                .w(44.0)
                .h(plot_h)
                .pr(6.0)
                .shrink_by(0.0)
                .justify_between()
                .items_end()
                .children(y_ticks.into_iter().rev().map(|v| {
                    text(format_chart_number(v, if y_step < 1.0 { 1 } else { 0 }))
                        .font(theme.font_tabular(10.0).lh(12.0))
                        .color(sec_fg)
                }));

            let (x_lo, x_hi, x_step) = compute_nice_bounds(grid.x_min, grid.x_max, false, 4);
            let mut x_ticks = Vec::new();
            let mut cur_x = x_lo;
            guard = 0;
            while cur_x <= x_hi + x_step * 0.01 && guard < 10 {
                x_ticks.push(cur_x);
                cur_x += x_step;
                guard += 1;
            }
            let mut axis_col = col().w_full().min_w(0.0).gap(4.0);
            if let Some(y_lbl) = self.y_label.filter(|s| !s.is_empty()) {
                axis_col = axis_col.child(
                    row().w_full().min_w(0.0).pb(2.0).child(
                        row()
                            .key(format!("{}/y-axis-label", self.key))
                            .min_w(44.0)
                            .pr(6.0)
                            .justify_end()
                            .center_y()
                            .child(
                                text(y_lbl)
                                    .font(TextStyle::new(10.5, 600.0).lh(13.0))
                                    .color(sec_fg),
                            ),
                    ),
                );
            }
            axis_col = axis_col
                .child(row().w_full().min_w(0.0).child(y_col).child(plot_host))
                .child(
                    row()
                        .w_full()
                        .pl(44.0)
                        .justify_between()
                        .children(x_ticks.into_iter().map(|v| {
                            text(format_chart_number(v, if x_step < 1.0 { 1 } else { 0 }))
                                .font(theme.font_tabular(10.0).lh(12.0))
                                .color(sec_fg)
                        })),
                );
            if let Some(x_lbl) = self.x_label.filter(|s| !s.is_empty()) {
                axis_col = axis_col.child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .pt(2.0)
                        .child(el().w(44.0).shrink_by(0.0))
                        .child(
                            row()
                                .key(format!("{}/x-axis-label", self.key))
                                .grow(1.0)
                                .min_w(0.0)
                                .justify_center()
                                .center_y()
                                .child(
                                    text(x_lbl)
                                        .font(TextStyle::new(10.5, 600.0).lh(13.0))
                                        .color(sec_fg),
                                ),
                        ),
                );
            }
            axis_col
        } else {
            plot_host
        };

        let legend_steps = 16usize;
        let legend_bar = row()
            .w(156.0)
            .h(9.0)
            .radius(4.5)
            .clip_rounded(4.5)
            .children((0..legend_steps).map(|i| {
                let t = i as f32 / (legend_steps - 1) as f32;
                el().grow(1.0).h_full().fill(scale.sample(t, dark))
            }));
        let legend = row()
            .w_full()
            .justify_end()
            .center_y()
            .gap(6.0)
            .flex_wrap()
            .child(
                text(format!("{} (0)", loc.low))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            )
            .child(legend_bar)
            .child(
                text(format!(
                    "{} ({})",
                    loc.high,
                    format_chart_number(grid.max_density, self.decimals)
                ))
                .font(theme.font_tabular(10.5).lh(13.0))
                .color(sec_fg),
            );
        let legend = self
            .parts
            .apply_part(DensityHeatmapPart::Legend, legend, theme);

        let root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .padding(14.0)
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(body)
            .child(legend);

        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use antd_tokens::theme::AntTheme;

    use super::*;

    #[test]
    fn scale_band_filter_matches_expected_thirds() {
        let mut st = HeatmapUiState::default();
        assert!(st.band_matches(0.1) && st.band_matches(0.5) && st.band_matches(0.9));
        st.scale_band_mask = 0b001;
        assert!(st.band_matches(0.1) && !st.band_matches(0.5) && !st.band_matches(0.9));
        st.scale_band_mask = 0b101;
        assert!(st.band_matches(0.1) && !st.band_matches(0.5) && st.band_matches(0.9));
    }

    #[test]
    fn matrix_and_calendar_gap_hover_never_drops_to_none() {
        // 4 columns x 3 rows inside 459px width (row_lbl_w = 56, 3px gap -> grid_x = 59, grid_w = 400).
        let samples = (0..40)
            .map(|i| 60.0 + i as f32 * 9.8)
            .collect::<Vec<_>>();
        for x in samples {
            let hit = resolve_matrix_hover_cell(x, 45.0, 459.0, 99.0, 56.0, 4, 3);
            assert!(hit.is_some(), "gap sweep dropped hover to None at x={x}");
        }
        assert_eq!(
            resolve_matrix_hover_cell(20.0, 45.0, 459.0, 99.0, 56.0, 4, 3),
            None
        );

        // Sweeping across 3px gap between column 0 (15px) and column 1 (18px) stays Some(_).
        for x in [14.5_f32, 15.5, 16.5, 17.5, 18.5] {
            let hit = nearest_calendar_cell(x, 20.0, 8, 7, 18.0, 0.0, 0.0, 56);
            assert!(hit.is_some(), "calendar gap dropped hover at x={x}");
        }
    }

    #[test]
    fn calendar_week_headers_have_wide_boxes_and_zero_overlap() {
        let week_cal: Vec<CalendarCell> = (0..112)
            .map(|i| {
                CalendarCell::new(
                    format!("2026-W{:02}-D{}", i / 7 + 1, i % 7 + 1),
                    (i % 9) as f64,
                )
            })
            .collect();
        let headers = compute_calendar_week_headers(16, &week_cal, 15.0, 3.0);
        let labels: Vec<&str> = headers.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, vec!["W01", "W04", "W07", "W10", "W13"]);
        let total_w = 16.0 * 15.0 + 15.0 * 3.0;
        for h in &headers {
            assert!(h.width >= 36.0);
            assert!(h.x + h.width <= total_w + 0.5);
        }
        for pair in headers.windows(2) {
            assert!(pair[1].x >= pair[0].x + pair[0].width + 8.0);
        }

        let iso_cal: Vec<CalendarCell> = (0..112)
            .map(|i| {
                CalendarCell::new(
                    format!("2026-{:02}-{:02}", (i / 28) + 1, (i % 28) + 1),
                    (i % 7) as f64,
                )
            })
            .collect();
        let iso_headers = compute_calendar_week_headers(16, &iso_cal, 15.0, 3.0);
        assert!(!iso_headers.is_empty());
        for h in &iso_headers {
            assert!(h.width >= 48.0);
            assert!(h.x + h.width <= total_w + 0.5);
        }
        for pair in iso_headers.windows(2) {
            assert!(pair[1].x >= pair[0].x + pair[0].width + 8.0);
        }
    }

    #[test]
    fn builds_all_five_official_heatmap_variants_and_validates_kde() {
        let rows = vec!["R1", "R2", "R3"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        let cols = vec!["C1", "C2", "C3"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        let vals = vec![
            vec![-1.0, 0.2, 0.9],
            vec![0.1, 0.5, -0.6],
            vec![0.8, -0.4, 0.3],
        ];
        let cal: Vec<CalendarCell> = (0..56)
            .map(|i| CalendarCell::new(format!("2026-01-{:02}", (i % 28) + 1), (i as f64) - 10.0))
            .collect();
        let pts = vec![
            DensityPoint::new(0.0, 0.0).with_weight(2.0),
            DensityPoint::new(0.2, 0.1),
            DensityPoint::new(4.0, 4.0).with_weight(1.5),
            DensityPoint::new(f64::NAN, 1.0),
        ];

        // Exact 2D Gaussian KDE peaks near the weighted cluster around (0, 0).
        let grid = compute_kde_grid(&pts, 32, 24, Some(1.0), Some((-2.0, 6.0)), Some((-2.0, 6.0)), 42);
        assert_eq!(grid.values.len(), 32 * 24);
        assert!(grid.max_density > 2.0);
        let peak_near_origin = grid.sample_cell(8, 6);
        let valley = grid.sample_cell(28, 2);
        assert!(peak_near_origin > valley * 10.0);

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            // Variant 1: Square Matrix
            let _ = Heatmap::new("hm-sq", rows.clone(), cols.clone(), vals.clone())
                .shape(HeatmapShape::Square)
                .show_values_toggle(true)
                .element_select(true)
                .annotation(ChartAnnotation::text(0.8, 0.2, "Hot"))
                .build(&cx);
            // Variant 2: Circle / Dot Matrix with DivergingBlueRed
            let _ = Heatmap::new("hm-dot", rows.clone(), cols.clone(), vals.clone())
                .shape(HeatmapShape::Circle)
                .scale(HeatmapScale::DivergingBlueRed)
                .show_shape_toggle(true)
                .build(&cx);
            // Variant 3: SizeScaledRect & Diamond
            let _ = Heatmap::new("hm-rect", rows.clone(), cols.clone(), vals.clone())
                .shape(HeatmapShape::SizeScaledRect)
                .color_scale(HeatmapColorScale::Spectral)
                .build(&cx);
            let _ = Heatmap::new("hm-dia", rows.clone(), cols.clone(), vals.clone())
                .shape(HeatmapShape::Diamond)
                .build(&cx);
            // Variant 4: Continuous 2D Gaussian KDE Density Heatmap (cached in WidgetStore)
            let _ = DensityHeatmapChart::new("hm-kde", pts.clone())
                .title("KDE Density")
                .show_contours(true)
                .show_axes(true)
                .x_label("X")
                .y_label("Y")
                .build(&cx);
            assert!(
                cx.store()
                    .get::<KdeCacheEntry>(cx.scope(), "hm-kde/kde-cache")
                    .is_some()
            );
            // Variant 5: Calendar (discrete & continuous temperature)
            let _ = Heatmap::new("hm-cal-d", vec![], vec![], vec![])
                .mode(HeatmapMode::Calendar)
                .calendar_data(cal.clone())
                .build(&cx);
            let _ = Heatmap::new("hm-cal-c", vec![], vec![], vec![])
                .mode(HeatmapMode::Calendar)
                .calendar_continuous(true)
                .color_scale(HeatmapColorScale::DivergingBlueRed)
                .calendar_data(cal.clone())
                .build(&cx);
        }
    }
}
