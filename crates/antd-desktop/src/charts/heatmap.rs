//! Matrix & Calendar [`Heatmap`] with Sequential and Diverging color scales,
//! WCAG AA per-cell ink contrast, hover readout & highlight, mode toggle, and color-scale legend.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{Color, Cursor, El, StateAccess, TextStyle, Tx, TxHandler, col, el, row, text};

use super::common::build_chip_button;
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

#[derive(Clone, Copy, Debug, Default)]
struct HeatmapUiState {
    hovered: Option<(usize, usize)>,
    hovered_cal: Option<usize>,
    mode_override: Option<HeatmapMode>,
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

/// Interactive matrix & calendar heatmap with WCAG AA dynamic cell text contrast and hover readout.
pub struct Heatmap {
    key: String,
    title: Option<String>,
    row_labels: Vec<String>,
    col_labels: Vec<String>,
    values: Vec<Vec<f64>>,
    calendar_data: Vec<CalendarCell>,
    mode: Option<HeatmapMode>,
    default_mode: HeatmapMode,
    show_mode_toggle: bool,
    scale: HeatmapScale,
    min_value: Option<f64>,
    max_value: Option<f64>,
    decimals: usize,
    show_values: bool,
    cell_height: f32,
    calendar_weeks: Option<usize>,
    on_cell_click: Option<HeatmapCellFn>,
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
            mode: None,
            default_mode: HeatmapMode::Matrix,
            show_mode_toggle: false,
            scale: HeatmapScale::SequentialBlue,
            min_value: None,
            max_value: None,
            decimals: 0,
            show_values: true,
            cell_height: 30.0,
            calendar_weeks: None,
            on_cell_click: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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
        let loc = &cx.locale_ext::<DesktopLocale>().charts;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let ui = store
            .get::<HeatmapUiState>(&scope, &self.key)
            .unwrap_or_default();
        let ctrl_mode = self.mode.is_some();
        let active_mode = self
            .mode
            .unwrap_or_else(|| ui.mode_override.unwrap_or(self.default_mode));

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
                    self.max_value.unwrap_or(mx).max(self.min_value.unwrap_or(mn) + 1e-6),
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
                let st_m = store.clone();
                let sc_m = scope.clone();
                let k_m = self.key.clone();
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
                        let cell_bg = self.scale.sample(t, theme.dark);
                        let cell_fg = best_contrast_ink(cell_bg);
                        let is_hov = ui.hovered == Some((r_idx, c_idx));
                        let cl = self.col_labels.get(c_idx).map_or("", String::as_str).to_owned();
                        let st_h = store.clone();
                        let sc_h = scope.clone();
                        let k_h = self.key.clone();
                        let st_p = store.clone();
                        let sc_p = scope.clone();
                        let k_p = self.key.clone();
                        let cb_click = self.on_cell_click.clone();
                        let mut cell = el()
                            .key(format!("{}/cell-{r_idx}-{c_idx}", self.key))
                            .role("button")
                            .label(format!("{r_label} {cl}: {}", format_chart_number(v, self.decimals)))
                            .grow(1.0)
                            .min_w(24.0)
                            .h(self.cell_height)
                            .radius(4.0)
                            .fill(cell_bg)
                            .border(
                                if is_hov { 2.0 } else { 0.0 },
                                if is_hov { theme.color_text } else { Color::TRANSPARENT },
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
                            .on_press(TxHandler::from_erased(move |sa, tx| {
                                st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                    u.hovered = Some((r_idx, c_idx));
                                });
                                if let Some(f) = &cb_click {
                                    f(sa, r_idx, c_idx, v, tx);
                                }
                            }));
                        if self.show_values {
                            cell = cell.child(
                                text(format_chart_number(v, self.decimals))
                                    .font(theme.font_tabular(10.5).lh(13.0))
                                    .color(cell_fg),
                            );
                        }
                        line = line.child(cell);
                    }
                    g = g.child(line);
                }
                g
            }
            HeatmapMode::Calendar => {
                let weeks = self
                    .calendar_weeks
                    .unwrap_or_else(|| effective_cal.len().div_ceil(7).max(4));
                let day_names = ["", "Mon", "", "Wed", "", "Fri", ""];
                let day_col = col().w(30.0).gap(3.0).shrink_by(0.0).children(
                    day_names.into_iter().map(|d| {
                        el().h(13.0).justify_end().center_y().pr(4.0).child(
                            text(d)
                                .font(TextStyle::new(9.5, 500.0).lh(12.0))
                                .color(sec_fg),
                        )
                    }),
                );
                let mut wk_cols = Vec::with_capacity(weeks);
                for w in 0..weeks {
                    let mut day_els = Vec::with_capacity(7);
                    for d in 0..7 {
                        let idx = w * 7 + d;
                        let Some(entry) = effective_cal.get(idx) else {
                            day_els.push(el().size(13.0, 13.0));
                            continue;
                        };
                        let t = ((entry.value - lo) / span).clamp(0.0, 1.0) as f32;
                        // Discrete 5-level contribution buckets
                        let bucket_bg = if entry.value <= 0.0 || t < 0.01 {
                            rec
                        } else {
                            let qt = (t * 4.0).ceil().clamp(1.0, 4.0) / 4.0;
                            self.scale.sample(qt, theme.dark)
                        };
                        let is_hov = ui.hovered_cal == Some(idx);
                        let st_h = store.clone();
                        let sc_h = scope.clone();
                        let k_h = self.key.clone();
                        let val_c = entry.value;
                        let st_p = store.clone();
                        let sc_p = scope.clone();
                        let k_p = self.key.clone();
                        let cb_click = self.on_cell_click.clone();
                        day_els.push(
                            el().key(format!("{}/cal-{idx}", self.key))
                                .role("button")
                                .label(format!("{}: {}", entry.date, format_chart_number(entry.value, self.decimals)))
                                .size(13.0, 13.0)
                                .radius(3.0)
                                .fill(bucket_bg)
                                .border(
                                    if is_hov { 1.5 } else { 1.0 },
                                    if is_hov {
                                        theme.color_text
                                    } else {
                                        theme.color_border_secondary.alpha(0.35)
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
                                .on_press(TxHandler::from_erased(move |sa, tx| {
                                    st_p.update(&sc_p, &k_p, HeatmapUiState::default, |u| {
                                        u.hovered_cal = Some(idx);
                                    });
                                    if let Some(f) = &cb_click {
                                        f(sa, d, w, val_c, tx);
                                    }
                                })),
                        );
                    }
                    wk_cols.push(col().gap(3.0).shrink_by(0.0).children(day_els));
                }
                col().w_full().min_w(0.0).gap(4.0).child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .gap(4.0)
                        .items_start()
                        .clip_x()
                        .child(day_col)
                        .child(row().gap(3.0).flex_wrap().children(wk_cols)),
                )
            }
        };
        let grid = self.parts.apply_part(HeatmapPart::Grid, grid, theme);

        // Color scale legend bar
        let swatch_steps = 12usize;
        let legend_bar = row().w(140.0).h(8.0).radius(4.0).clip_rounded(4.0).children(
            (0..swatch_steps).map(|i| {
                let t = i as f32 / (swatch_steps - 1) as f32;
                el().grow(1.0).h_full().fill(self.scale.sample(t, theme.dark))
            }),
        );
        let legend = row()
            .w_full()
            .justify_end()
            .center_y()
            .gap(6.0)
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
            .gap(10.0)
            .radius(theme.border_radius_lg)
            .fill(bg)
            .border(1.0, theme.color_border_secondary)
            .child(header)
            .child(grid)
            .child(legend);

        self.parts.apply_root(root, theme)
    }
}
