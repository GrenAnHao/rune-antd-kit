//! Matrix & Calendar [`Heatmap`] with Sequential and Diverging color scales, interactive
//! Low/Mid/High color-scale filter stops, value-label toggle chip, declarative
//! [`ChartAnnotation`]s, element selection callbacks, WCAG AA per-cell ink contrast, hover
//! readout & highlight, and mode toggle. Strict `0-FPS` idle.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::locale::is_zh_cn_tag;
use rune::{
    Color, Cursor, El, PointerEvent, PointerHandler, Shape, StateAccess, TextStyle, Tx, TxHandler,
    col, el, row, text,
};

use super::common::{ChartTooltipRow, build_chip_button, place_tooltip_x};
use super::plot_kit::{
    AnimateType, AnnotationLayout, ChartAnimate, ChartAnnotation, ChartInteraction,
    ChartLegendPosition, ChartSelectEvent, ChartSelectFn, HighlightMode, chart_enter_progress,
    chart_select_cb, paint_annotations, render_annotation_badges, render_gliding_tooltip,
    toggle_selection_key, wrap_chart_with_legend,
};
use super::theme::{
    ChartColorScale, best_contrast_ink, chart_recessed, chart_surface, ensure_chart_aa_contrast,
    format_chart_number,
};
use crate::locale::DesktopLocale;

/// Color-ramp mapping mode for [`Heatmap`].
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
}

/// Display layout for [`Heatmap`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeatmapMode {
    #[default]
    Matrix,
    Calendar,
}

/// One day entry for [`HeatmapMode::Calendar`] (contribution calendar grid).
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
    let is_iso_month = (0..weeks).any(|w| cal.get(w * 7).is_some_and(|c| is_iso_year_month(&c.date)));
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
    hover_pos: [f32; 2],
    measured_w: f32,
    mode_override: Option<HeatmapMode>,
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
            hover_pos: [0.0, 0.0],
            measured_w: 560.0,
            mode_override: None,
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
    Legend,
}

pub type HeatmapCellFn = Rc<dyn Fn(StateAccess<'_>, usize, usize, f64, &mut Tx)>;

/// Interactive matrix & calendar heatmap with color-scale filter stops, value-label toggle chip,
/// annotations, selection callbacks, and WCAG AA dynamic cell text contrast.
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
    show_mode_toggle: bool,
    show_values_toggle: bool,
    legend_position: ChartLegendPosition,
    interaction: ChartInteraction,
    animate: ChartAnimate,
    replay_token: u64,
    scale: HeatmapScale,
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
            show_mode_toggle: false,
            show_values_toggle: true,
            legend_position: ChartLegendPosition::Bottom,
            interaction: ChartInteraction::default(),
            animate: ChartAnimate::fade_in(),
            replay_token: 0,
            scale: HeatmapScale::SequentialBlue,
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

    pub fn show_mode_toggle(mut self, show: bool) -> Self {
        self.show_mode_toggle = show;
        self
    }

    pub fn show_values_toggle(mut self, show: bool) -> Self {
        self.show_values_toggle = show;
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
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));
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
                (
                    self.min_value.unwrap_or(mn),
                    self.max_value
                        .unwrap_or(mx)
                        .max(self.min_value.unwrap_or(mn) + 1e-6),
                )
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
                Some(cell) => format!("{}: {}", cell.date, format_chart_number(cell.value, self.decimals)),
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
                    .font(theme.font_strong())
                    .color(theme.color_text)
                    .truncate(),
            );
        }
        let mut h_right = row().gap(6.0).flex_wrap().center_y();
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
            el().key(format!("{}/readout", self.key))
                .px(8.0)
                .h(22.0)
                .radius(theme.border_radius_sm)
                .fill(rec)
                .border(1.0, theme.color_border_secondary)
                .center()
                .child(
                    text(readout_str)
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
                let col_count = self.col_labels.len();
                let row_count = self.values.len().max(1);
                let mut g = col().w_full().min_w(0.0).gap(3.0);
                if col_count > 0 {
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
                }
                let mut rows_wrap = col().w_full().min_w(0.0).gap(3.0);
                for (r_idx, r_vals) in self.values.iter().enumerate() {
                    let r_label = self
                        .row_labels
                        .get(r_idx)
                        .cloned()
                        .unwrap_or_else(|| format!("R{}", r_idx + 1));
                    let mut line = row().w_full().min_w(0.0).gap(3.0).center_y().child(
                        el().w(row_lbl_w).pr(6.0).shrink_by(0.0).justify_end().child(
                            text(r_label.clone())
                                .font(TextStyle::new(11.0, 500.0).lh(14.0))
                                .color(sec_fg)
                                .truncate(),
                        ),
                    );
                    for (c_idx, &v) in r_vals.iter().enumerate().take(col_count.max(r_vals.len())) {
                        let t = ((v - lo) / span).clamp(0.0, 1.0) as f32;
                        let matched = ui.band_matches(t);
                        let skey = format!("{r_idx}:{c_idx}");
                        let is_sel = ui.selected_keys.contains(&skey);
                        let cell_bg = self.scale.sample(t, theme.dark);
                        let cell_fg = best_contrast_ink(cell_bg);
                        let is_hov = ui.hovered == Some((r_idx, c_idx));
                        let cl = self.col_labels.get(c_idx).map_or("", String::as_str).to_owned();
                        let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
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
                        let mut cell = el()
                            .key(format!("{}/cell-{r_idx}-{c_idx}", self.key))
                            .role("button")
                            .label(format!("{r_label} {cl}: {}", format_chart_number(v, self.decimals)))
                            .grow(1.0)
                            .min_w(24.0)
                            .h(self.cell_height)
                            .radius(3.0)
                            .fill(cell_bg)
                            .opacity(cell_op)
                            .border(
                                if is_hov || is_sel { 2.0 } else { 0.0 },
                                if is_sel {
                                    theme.primary.base
                                } else if is_hov {
                                    Color::WHITE
                                } else {
                                    Color::TRANSPARENT
                                },
                            )
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .keyboard_focus_only()
                            .press_on_return()
                            .center()
                            .on_hover_change_any(move |inside, _tx| {
                                let cur = st_h
                                    .get::<HeatmapUiState>(&sc_h, &k_h)
                                    .unwrap_or_default()
                                    .hovered;
                                if inside && cur != Some((r_idx, c_idx)) {
                                    st_h.update(&sc_h, &k_h, HeatmapUiState::default, |u| {
                                        u.hovered = Some((r_idx, c_idx));
                                    });
                                } else if !inside && cur == Some((r_idx, c_idx)) {
                                    st_h.update(&sc_h, &k_h, HeatmapUiState::default, |u| {
                                        u.hovered = None;
                                    });
                                }
                            })
                            .on_press(TxHandler::from_erased(move |mut sa, tx| {
                                let additive = tx.mods.shift || tx.mods.ctrl || tx.mods.cmd;
                                st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                    u.hovered = Some((r_idx, c_idx));
                                    if enable_select {
                                        toggle_selection_key(&mut u.selected_keys, skey.clone(), multi, additive);
                                    }
                                });
                                if let Some(f) = &cb_click {
                                    f(sa.reborrow(), r_idx, c_idx, v, tx);
                                }
                                if let Some(f) = &cb_sel {
                                    let idx = r_idx * col_count.max(1) + c_idx;
                                    f(sa.reborrow(), ChartSelectEvent::new(r_lbl_cb.clone(), cl_cb.clone(), idx, v), tx);
                                }
                            }));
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

                if !self.annotations.is_empty() {
                    let est_h = row_count as f32 * (self.cell_height + 3.0);
                    let layout = AnnotationLayout::cartesian(
                        row_lbl_w + 3.0,
                        0.0,
                        420.0,
                        est_h.max(24.0),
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
                                .shape(ann_shape.view_box(480.0, est_h.max(24.0))),
                        );
                    for b in render_annotation_badges(&self.key, ann_badges, 480.0, est_h.max(24.0), theme) {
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
                let grid_h = (row_count as f32 * (self.cell_height + 3.0) + 22.0).max(60.0);
                let (st_l, sc_l, k_l) = (store.clone(), scope.clone(), self.key.clone());
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                let mut wrap = el()
                    .w_full()
                    .min_w(0.0)
                    .on_layout_any(move |rect, _| {
                        let prev = st_l
                            .get::<HeatmapUiState>(&sc_l, &k_l)
                            .unwrap_or_default()
                            .measured_w;
                        if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                            st_l.update(&sc_l, &k_l, HeatmapUiState::default, |u| {
                                u.measured_w = rect[2];
                            });
                        }
                    })
                    .on_pointer_move_local_handler(PointerHandler::from_erased(
                        move |_, ev: PointerEvent, _| {
                            let cur = st_m
                                .get::<HeatmapUiState>(&sc_m, &k_m)
                                .unwrap_or_default();
                            if cur.hovered.is_some()
                                && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                                    || (ev.y - cur.hover_pos[1]).abs() > 2.0)
                            {
                                st_m.update(&sc_m, &k_m, HeatmapUiState::default, |u| {
                                    u.hover_pos = [ev.x, ev.y];
                                });
                            }
                        },
                    ))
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
                    let tx_px = place_tooltip_x(ui.hover_pos[0], grid_w, 136.0);
                    let ty_px = if ui.hover_pos[1] > grid_h * 0.58 {
                        (ui.hover_pos[1] - 58.0).max(4.0)
                    } else {
                        (ui.hover_pos[1] + 12.0).min((grid_h - 58.0).max(4.0))
                    };
                    (
                        format!("{rlbl} · {clbl}"),
                        vec![ChartTooltipRow::new(
                            if is_zh { "数值" } else { "Value" },
                            format_chart_number(val, self.decimals),
                            Some(self.scale.sample(t, theme.dark)),
                        )],
                        [tx_px, ty_px],
                    )
                });
                if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
                    wrap = wrap.child(tip);
                }
                wrap
            }
            HeatmapMode::Calendar => {
                let weeks = self
                    .calendar_weeks
                    .unwrap_or_else(|| effective_cal.len().div_ceil(7).max(4));
                let cell_sz = 15.0_f32;
                let cell_gap = 3.0_f32;
                let header_h = 15.0_f32;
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
                let grid_cols_w = weeks as f32 * cell_sz + weeks.saturating_sub(1) as f32 * cell_gap;
                let week_headers = compute_calendar_week_headers(weeks, &effective_cal, cell_sz, cell_gap);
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
                        let bucket_bg = if entry.value <= 0.0 || t < 0.01 {
                            rec
                        } else {
                            let qt = (t * 4.0).ceil().clamp(1.0, 4.0) / 4.0;
                            self.scale.sample(qt, theme.dark)
                        };
                        let is_hov = ui.hovered_cal == Some(idx);
                        let skey = format!("cal:{idx}");
                        let is_sel = ui.selected_keys.contains(&skey);
                        let (st_h, sc_h, k_h) = (store.clone(), scope.clone(), self.key.clone());
                        let (st_p, sc_p, k_p) = (store.clone(), scope.clone(), self.key.clone());
                        let val_c = entry.value;
                        let date_cb = entry.date.clone();
                        let cb_click = self.on_cell_click.clone();
                        let cb_sel = self.on_select.clone();
                        let enable_select = self.interaction.element_select;
                        let multi = self.interaction.multi_select;
                        day_els.push(
                            el().key(format!("{}/cal-{idx}", self.key))
                                .role("button")
                                .label(format!("{}: {}", entry.date, format_chart_number(entry.value, self.decimals)))
                                .size(cell_sz, cell_sz)
                                .radius(3.0)
                                .fill(bucket_bg)
                                .opacity(if matched { 1.0 } else { 0.22 })
                                .border(
                                    if is_hov || is_sel { 1.8 } else { 1.0 },
                                    if is_sel {
                                        theme.primary.base
                                    } else if is_hov {
                                        if theme.dark { Color::WHITE } else { theme.primary.base }
                                    } else {
                                        subtle_border
                                    },
                                )
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .on_hover_change_any(move |inside, _tx| {
                                    let cur = st_h
                                        .get::<HeatmapUiState>(&sc_h, &k_h)
                                        .unwrap_or_default()
                                        .hovered_cal;
                                    if inside && cur != Some(idx) {
                                        st_h.update(&sc_h, &k_h, HeatmapUiState::default, |u| {
                                            u.hovered_cal = Some(idx);
                                        });
                                    } else if !inside && cur == Some(idx) {
                                        st_h.update(&sc_h, &k_h, HeatmapUiState::default, |u| {
                                            u.hovered_cal = None;
                                        });
                                    }
                                })
                                .on_press(TxHandler::from_erased(move |mut sa, tx| {
                                    let additive = tx.mods.shift || tx.mods.ctrl || tx.mods.cmd;
                                    st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                        u.hovered_cal = Some(idx);
                                        if enable_select {
                                            toggle_selection_key(&mut u.selected_keys, skey.clone(), multi, additive);
                                        }
                                    });
                                    if let Some(f) = &cb_click {
                                        f(sa.reborrow(), d, w, val_c, tx);
                                    }
                                    if let Some(f) = &cb_sel {
                                        f(sa.reborrow(), ChartSelectEvent::new("calendar", date_cb.clone(), idx, val_c), tx);
                                    }
                                })),
                        );
                    }
                    wk_cols.push(col().gap(cell_gap).shrink_by(0.0).children(day_els));
                }
                let cal_h = header_h + cell_gap + 7.0 * (cell_sz + cell_gap);
                let grid_w = ui.measured_w.max(240.0);
                let (st_l, sc_l, k_l) = (store.clone(), scope.clone(), self.key.clone());
                let (st_m, sc_m, k_m) = (store.clone(), scope.clone(), self.key.clone());
                let mut cal_body = row()
                    .w_full()
                    .min_w(0.0)
                    .center()
                    .gap(6.0)
                    .items_start()
                    .clip_x()
                    .child(day_col)
                    .child(
                        col()
                            .gap(cell_gap)
                            .shrink_by(0.0)
                            .child(header_strip)
                            .child(row().gap(cell_gap).children(wk_cols)),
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
                let mut cal_wrap = el()
                    .w_full()
                    .min_w(0.0)
                    .py(6.0)
                    .on_layout_any(move |rect, _| {
                        let prev = st_l
                            .get::<HeatmapUiState>(&sc_l, &k_l)
                            .unwrap_or_default()
                            .measured_w;
                        if rect[2] > 120.0 && (rect[2] - prev).abs() > 1.5 {
                            st_l.update(&sc_l, &k_l, HeatmapUiState::default, |u| {
                                u.measured_w = rect[2];
                            });
                        }
                    })
                    .on_pointer_move_local_handler(PointerHandler::from_erased(
                        move |_, ev: PointerEvent, _| {
                            let cur = st_m
                                .get::<HeatmapUiState>(&sc_m, &k_m)
                                .unwrap_or_default();
                            if cur.hovered_cal.is_some()
                                && ((ev.x - cur.hover_pos[0]).abs() > 2.0
                                    || (ev.y - cur.hover_pos[1]).abs() > 2.0)
                            {
                                st_m.update(&sc_m, &k_m, HeatmapUiState::default, |u| {
                                    u.hover_pos = [ev.x, ev.y];
                                });
                            }
                        },
                    ))
                    .child(cal_body);
                let tip_content = ui
                    .hovered_cal
                    .and_then(|ci| effective_cal.get(ci))
                    .map(|entry| {
                        let t = ((entry.value - lo) / span).clamp(0.0, 1.0) as f32;
                        let swatch_c = if entry.value <= 0.0 || t < 0.01 {
                            rec
                        } else {
                            let qt = (t * 4.0).ceil().clamp(1.0, 4.0) / 4.0;
                            self.scale.sample(qt, theme.dark)
                        };
                        let tx_px = place_tooltip_x(ui.hover_pos[0], grid_w, 136.0);
                        let ty_px = if ui.hover_pos[1] > cal_h * 0.58 {
                            (ui.hover_pos[1] - 58.0).max(4.0)
                        } else {
                            (ui.hover_pos[1] + 12.0).min((cal_h - 48.0).max(4.0))
                        };
                        (
                            entry.date.clone(),
                            vec![ChartTooltipRow::new(
                                if is_zh { "计数" } else { "Count" },
                                format_chart_number(entry.value, self.decimals),
                                Some(swatch_c),
                            )],
                            [tx_px, ty_px],
                        )
                    });
                if let Some(tip) = render_gliding_tooltip(cx, &self.key, tip_content) {
                    cal_wrap = cal_wrap.child(tip);
                }
                cal_wrap
            }
        };
        let grid = self.parts.apply_part(HeatmapPart::Grid, grid, theme);

        // Interactive color-scale filter stop chips (Low / Mid / High) + gradient ramp
        let swatch_steps = 12usize;
        let legend_bar = row().w(128.0).h(8.0).radius(4.0).clip_rounded(4.0).children(
            (0..swatch_steps).map(|i| {
                let t = i as f32 / (swatch_steps - 1) as f32;
                let op = if ui.band_matches(t) { 1.0 } else { 0.22 };
                el().grow(1.0)
                    .h_full()
                    .fill(scale_alpha(self.scale.sample(t, theme.dark), op))
            }),
        );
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
                text(format!("{} ({})", loc.low, format_chart_number(lo, self.decimals)))
                    .font(theme.font_tabular(10.5).lh(13.0))
                    .color(sec_fg),
            )
            .child(legend_bar)
            .child(
                text(format!("{} ({})", loc.high, format_chart_number(hi, self.decimals)))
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
    fn calendar_week_headers_have_wide_boxes_and_zero_overlap() {
        let week_cal: Vec<CalendarCell> = (0..112)
            .map(|i| CalendarCell::new(format!("2026-W{:02}-D{}", i / 7 + 1, i % 7 + 1), (i % 9) as f64))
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
            .map(|i| CalendarCell::new(format!("2026-{:02}-{:02}", (i / 28) + 1, (i % 28) + 1), (i % 7) as f64))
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

        for (cell_sz, cell_gap) in [(10.0, 2.0), (22.0, 4.0)] {
            let hs = compute_calendar_week_headers(16, &week_cal, cell_sz, cell_gap);
            let tw = 16.0 * cell_sz + 15.0 * cell_gap;
            for h in &hs {
                assert!(h.width >= 36.0);
                assert!(h.x + h.width <= tw + 0.5);
            }
            for pair in hs.windows(2) {
                assert!(pair[1].x >= pair[0].x + pair[0].width + 8.0);
            }
        }

        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = Heatmap::new("cal-hdr-t", Vec::new(), Vec::new(), Vec::new())
                .default_mode(HeatmapMode::Calendar)
                .calendar_data(week_cal.clone())
                .build(&cx);
        }
    }

    #[test]
    fn builds_heatmap_with_scale_filters_and_annotations() {
        let rows = vec!["R1", "R2"].into_iter().map(String::from).collect::<Vec<_>>();
        let cols = vec!["C1", "C2", "C3"].into_iter().map(String::from).collect::<Vec<_>>();
        let vals = vec![vec![10.0, 50.0, 90.0], vec![25.0, 60.0, 80.0]];
        for theme in [AntTheme::light(), AntTheme::dark()] {
            let cx = UiCtx::standalone(&theme);
            let _ = Heatmap::new("hm-t", rows.clone(), cols.clone(), vals.clone())
                .show_values_toggle(true)
                .element_select(true)
                .annotation(ChartAnnotation::text(0.8, 0.2, "Hot"))
                .build(&cx);
        }
    }
}
