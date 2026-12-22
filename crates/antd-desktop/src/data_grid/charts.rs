//! AG Grid Enterprise Integrated Charts subset: chart data models (from pivot results or explicit
//! category/series lists) and static, zero-clock bar/line chart renderers built from Rune vector
//! elements (no external charting dependency).

use rune::{Align, Color, El, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{CircularArc, CircularArcCap};
use antd_tokens::theme::AntTheme;

use super::pivot::GridPivotResult;

/// Supported static chart types for [`render_grid_chart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridChartKind {
    #[default]
    Bar,
    Line,
    StackedBar,
    Pie,
}

/// One named numeric series aligned to the chart's categories.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridChartSeries {
    pub name: String,
    pub values: Vec<f64>,
}

impl GridChartSeries {
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self { name: name.into(), values: values.into_iter().collect() }
    }
}

/// Chart data model used by [`render_grid_chart`] and integrable with pivot results.
#[derive(Clone, Debug, PartialEq)]
pub struct GridChartModel {
    pub title: String,
    pub categories: Vec<String>,
    pub series: Vec<GridChartSeries>,
    pub width: f32,
    pub height: f32,
}

impl GridChartModel {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            categories: Vec::new(),
            series: Vec::new(),
            width: 520.0,
            height: 200.0,
        }
    }

    pub fn categories(mut self, categories: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.categories = categories.into_iter().map(Into::into).collect();
        self
    }

    pub fn series(mut self, name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        self.series.push(GridChartSeries::new(name, values));
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 200.0 {
            self.width = width;
        }
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 100.0 {
            self.height = height;
        }
        self
    }

    /// Builds a chart model from a pivot result: first row field becomes categories, each pivot
    /// value column becomes a series (total rows are excluded).
    pub fn from_pivot(result: &GridPivotResult, title: impl Into<String>) -> Self {
        let mut model = Self::new(title);
        for row_data in &result.rows {
            if row_data.is_total_row {
                continue;
            }
            model.categories.push(if row_data.row_values.is_empty() {
                row_data.id.clone()
            } else {
                row_data.row_values.join(" / ")
            });
        }
        for col_id in &result.value_columns {
            let name = result
                .columns
                .iter()
                .find(|c| &c.id == col_id)
                .and_then(|c| c.title.search_text())
                .map(str::to_owned)
                .unwrap_or_else(|| col_id.clone());
            let values: Vec<f64> = result
                .rows
                .iter()
                .filter(|r| !r.is_total_row)
                .map(|r| r.values.get(col_id).copied().unwrap_or(0.0))
                .collect();
            model.series.push(GridChartSeries { name, values });
        }
        model
    }

    pub fn max_value(&self) -> f64 {
        self.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .filter(|v| v.is_finite())
            .fold(0.0_f64, f64::max)
    }

    pub fn min_value(&self) -> f64 {
        self.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .filter(|v| v.is_finite())
            .fold(0.0_f64, f64::min)
    }

    fn is_empty(&self) -> bool {
        self.categories.is_empty() || self.series.is_empty()
    }
}

const SERIES_COLORS: [u32; 6] = [0x1677FF, 0x52C41A, 0xFAAD14, 0xF5222D, 0x722ED1, 0x13C2C2];

fn series_color(index: usize) -> Color {
    Color::srgb(SERIES_COLORS[index % SERIES_COLORS.len()])
}

fn fmt_axis(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

fn category_labels(model: &GridChartModel, theme: &AntTheme, gap: f32) -> El {
    let mut labels = row().grow(1.0).min_w(0.0).gap(gap);
    for cat in &model.categories {
        labels = labels.child(
            text(cat.clone())
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .align(Align::Center)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    }
    labels
}

fn chart_body(key: &str, y_axis: El, plot: El, labels: El) -> El {
    col()
        .key(format!("{key}-body"))
        .w_full()
        .gap(4.0)
        .child(row().w_full().gap(6.0).items_end().child(y_axis).child(plot))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(el().w(42.0).shrink_by(0.0))
                .child(labels),
        )
}

#[allow(clippy::too_many_arguments)]
fn build_bar_body(
    model: &GridChartModel,
    theme: &AntTheme,
    key: &str,
    y_axis: El,
    plot_h: f32,
    plot_w: f32,
    n_cats: usize,
    max_v: f64,
    stacked: bool,
) -> El {
    let bar_h = (plot_h - 4.0).max(20.0);
    let mut plot = row()
        .key(format!("{key}-plot"))
        .grow(1.0)
        .min_w(0.0)
        .h(plot_h)
        .items_end()
        .gap(6.0);
    for ci in 0..model.categories.len() {
        let inner = if stacked {
            let bar_w = (plot_w / n_cats as f32 * 0.6).clamp(8.0, 28.0);
            let mut stack = col()
                .key(format!("{key}-stack-{ci}"))
                .h(bar_h)
                .justify_end()
                .items_center()
                .gap(0.0);
            for (si, series) in model.series.iter().enumerate().rev() {
                let value = series.values.get(ci).copied().unwrap_or(0.0);
                let frac = if value.is_finite() { (value / max_v).clamp(0.0, 1.0) } else { 0.0 };
                let h = (frac as f32 * (bar_h - 4.0)).max(if value > 0.0 { 1.5 } else { 0.0 });
                let seg = el()
                    .key(format!("{key}-stack-bar-{si}-{ci}"))
                    .w(bar_w)
                    .h(h)
                    .fill(series_color(si))
                    .inert();
                let seg = if h > 0.0 {
                    seg.help(format!("{} · {}: {}", series.name, model.categories[ci], fmt_axis(value)))
                } else {
                    seg
                };
                stack = stack.child(seg);
            }
            stack
        } else {
            let bar_w = (plot_w / n_cats as f32 / model.series.len().max(1) as f32)
                .clamp(4.0, 18.0);
            let mut bars = row()
                .key(format!("{key}-bars-{ci}"))
                .h(bar_h)
                .items_end()
                .justify_center()
                .gap(2.0);
            for (si, series) in model.series.iter().enumerate() {
                let value = series.values.get(ci).copied().unwrap_or(0.0);
                let frac = if value.is_finite() { (value / max_v).clamp(0.0, 1.0) } else { 0.0 };
                let h = (frac as f32 * (bar_h - 4.0)).max(if value > 0.0 { 2.0 } else { 0.0 });
                let bar = el()
                    .key(format!("{key}-bar-{si}-{ci}"))
                    .w(bar_w)
                    .h(h)
                    .radius(2.0)
                    .fill(series_color(si))
                    .inert();
                let bar = if h > 0.0 {
                    bar.help(format!("{} · {}: {}", series.name, model.categories[ci], fmt_axis(value)))
                } else {
                    bar
                };
                bars = bars.child(bar);
            }
            bars
        };
        plot = plot.child(
            col()
                .key(format!("{key}-cat-{ci}"))
                .grow(1.0)
                .min_w(0.0)
                .h(plot_h)
                .justify_end()
                .items_center()
                .child(inner),
        );
    }
    chart_body(key, y_axis, plot, category_labels(model, theme, 6.0))
}

fn legend_item(key: String, color: Color, label: String, theme: &AntTheme) -> El {
    row()
        .key(key)
        .gap(4.0)
        .center_y()
        .child(el().w(10.0).h(10.0).radius(2.0).fill(color))
        .child(text(label).font(theme.font_sm()).color(theme.color_text_secondary))
}

fn build_pie_body(model: &GridChartModel, theme: &AntTheme, key: &str, plot_h: f32, empty_label: &str) -> El {
    let series = &model.series[0];
    let values: Vec<f64> = (0..model.categories.len())
        .map(|ci| {
            series
                .values
                .get(ci)
                .copied()
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(0.0)
        })
        .collect();
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return text(empty_label.to_owned())
            .key(format!("{key}-empty"))
            .h(plot_h)
            .font(theme.font_sm())
            .color(theme.color_text_tertiary);
    }
    let size = (plot_h - 8.0).clamp(96.0, 180.0);
    let mut canvas = el().key(format!("{key}-pie")).w(size).h(size);
    let mut acc = 0.0_f64;
    for (ci, &value) in values.iter().enumerate() {
        if value <= 0.0 {
            continue;
        }
        let start = -std::f32::consts::FRAC_PI_2 + (acc / total) as f32 * std::f32::consts::TAU;
        let sweep = ((value / total) as f32 * std::f32::consts::TAU).max(0.01);
        let color = series_color(ci);
        let arc = CircularArc::new(size, 1.0)
            .key(format!("{key}-pie-arc-{ci}"))
            .stroke_width((size * 0.28).clamp(18.0, 44.0))
            .start_rad(start)
            .sweep_rad(sweep)
            .cap(CircularArcCap::Butt)
            .active_color(color)
            .trail_color(color)
            .build(theme)
            .pin(Some(0.0), Some(0.0), None, None)
            .help(format!("{}: {}", model.categories[ci], fmt_axis(value)));
        canvas = canvas.child(arc);
        acc += value;
    }
    let mut legend = row()
        .key(format!("{key}-pie-legend"))
        .grow(1.0)
        .min_w(0.0)
        .flex_wrap()
        .gap(10.0)
        .center_y();
    for (ci, cat) in model.categories.iter().enumerate() {
        legend = legend.child(legend_item(
            format!("{key}-pie-legend-{ci}"),
            series_color(ci),
            format!("{} · {}", cat, fmt_axis(values[ci])),
            theme,
        ));
    }
    col()
        .key(format!("{key}-pie-body"))
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .items_center()
                .child(canvas)
                .child(legend),
        )
}

/// Renders a static bar or line chart from `model` with legend, axes and zero-FPS idle behavior.
pub fn render_grid_chart(cx: &UiCtx, key: &str, model: &GridChartModel, kind: GridChartKind) -> El {
    let theme = cx.theme();
    let empty_label = &cx.locale_ext::<crate::locale::DesktopLocale>().data_grid.no_chart_data;
    let root_w = model.width.max(240.0);
    let plot_h = (model.height - 60.0).max(80.0);
    let mut root = col()
        .key(key.to_owned())
        .role("img")
        .label(model.title.clone())
        .w(root_w)
        .gap(8.0)
        .px(12.0)
        .py(12.0)
        .radius(theme.border_radius)
        .border(1.0, theme.color_border_secondary)
        .fill(theme.color_bg_container);
    if !model.title.is_empty() {
        root = root.child(
            text(model.title.clone())
                .key(format!("{key}-title"))
                .font(theme.font_strong())
                .color(theme.color_text),
        );
    }
    if model.is_empty() {
        return root.child(
            text(empty_label.clone())
                .key(format!("{key}-empty"))
                .h(plot_h)
                .font(theme.font_sm())
                .color(theme.color_text_tertiary),
        );
    }

    if kind == GridChartKind::Pie {
        return root.child(build_pie_body(model, theme, key, plot_h, empty_label));
    }

    let mut legend = row().key(format!("{key}-legend")).gap(12.0).center_y();
    for (si, series) in model.series.iter().enumerate() {
        legend = legend.child(legend_item(
            format!("{key}-legend-{si}"),
            series_color(si),
            series.name.clone(),
            theme,
        ));
    }
    root = root.child(legend);

    let max_v = if kind == GridChartKind::StackedBar {
        (0..model.categories.len())
            .map(|ci| {
                model
                    .series
                    .iter()
                    .filter_map(|s| s.values.get(ci).copied())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
            .max(0.001)
    } else {
        model.max_value().max(0.001)
    };
    let y_axis = col()
        .key(format!("{key}-yaxis"))
        .w(42.0)
        .h(plot_h)
        .justify_between()
        .items_end()
        .child(text(fmt_axis(max_v)).font(theme.font_sm()).color(theme.color_text_tertiary))
        .child(text(fmt_axis(max_v * 0.5)).font(theme.font_sm()).color(theme.color_text_tertiary))
        .child(text("0").font(theme.font_sm()).color(theme.color_text_tertiary));

    let n_cats = model.categories.len().max(1);
    let plot_w = (root_w - 42.0 - 24.0 - 12.0).max(120.0);
    let body = match kind {
        GridChartKind::Bar => build_bar_body(
            model, theme, key, y_axis, plot_h, plot_w, n_cats, max_v, false,
        ),
        GridChartKind::StackedBar => build_bar_body(
            model, theme, key, y_axis, plot_h, plot_w, n_cats, max_v, true,
        ),
        _ => {
            let canvas_w = plot_w.max(120.0);
            let canvas_h = plot_h.max(60.0);
            let pad = 8.0_f32;
            let min_v = model.min_value().min(0.0);
            let max_v = model.max_value().max(0.001);
            let span = (max_v - min_v).max(0.001);
            let plot = |ci: usize, value: f64| -> (f32, f32) {
                let x = if n_cats <= 1 {
                    pad + (canvas_w - 2.0 * pad) * 0.5
                } else {
                    pad + (canvas_w - 2.0 * pad) * ci as f32 / (n_cats - 1) as f32
                };
                let y = pad + ((max_v - value) / span) as f32 * (canvas_h - 2.0 * pad);
                (x, y)
            };
            let mut canvas = el()
                .key(format!("{key}-plot"))
                .w(canvas_w)
                .h(canvas_h)
                .clip_x()
                .radius(theme.border_radius_sm)
                .fill(theme.color_fill_quaternary);
            for (si, series) in model.series.iter().enumerate() {
                let color = series_color(si);
                let mut prev: Option<(f32, f32)> = None;
                for ci in 0..model.categories.len() {
                    let value = series.values.get(ci).copied().unwrap_or(0.0);
                    let (x, y) = plot(ci, if value.is_finite() { value } else { 0.0 });
                    if let Some((px, py)) = prev {
                        let dx = x - px;
                        let dy = y - py;
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let angle = dy.atan2(dx);
                        canvas = canvas.child(
                            el()
                                .key(format!("{key}-line-{si}-{ci}"))
                                .w(len)
                                .h(2.0)
                                .radius(1.0)
                                .fill(color)
                                .pin(
                                    Some((px + dx * 0.5) - len * 0.5),
                                    Some((py + dy * 0.5) - 1.0),
                                    None,
                                    None,
                                )
                                .rotate(angle)
                                .inert(),
                        );
                    }
                    prev = Some((x, y));
                    let dot = el()
                        .key(format!("{key}-dot-{si}-{ci}"))
                        .w(7.0)
                        .h(7.0)
                        .radius(3.5)
                        .fill(color)
                        .pin(Some(x - 3.5), Some(y - 3.5), None, None)
                        .help(format!(
                            "{} · {}: {}",
                            series.name,
                            model.categories[ci],
                            fmt_axis(value)
                        ))
                        .inert();
                    canvas = canvas.child(dot);
                }
            }
            chart_body(key, y_axis, canvas, category_labels(model, theme, 0.0))
        }
    };
    root.child(body)
}
